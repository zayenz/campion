//! A reader for the part of [HDF5](https://support.hdfgroup.org/documentation/hdf5/latest/_f_m_t3.html)
//! that OpenGM files use, which `formats/opengm.md` of this crate lists. It
//! refuses the rest of HDF5 by the name of the feature.
//!
//! Files are untrusted. Every byte range goes through [`Hdf5::block`], which
//! checks it against the file and counts it. The parts of a sound file do not
//! overlap, so more bytes than the file has mean that its addresses form a loop
//! or share parts. The count therefore bounds the time and the memory of a read.
//! Checksums are not verified.

use std::collections::BTreeMap;

use super::ReadErrorKind;

const SIGNATURE: &[u8] = b"\x89HDF\r\n\x1a\n";

/// The address of something that the file does not store.
const UNDEFINED: u64 = u64::MAX;

/// The type numbers of the header messages that matter here.
mod message {
    pub(super) const DATASPACE: u64 = 1;
    pub(super) const LINK_INFO: u64 = 2;
    pub(super) const DATATYPE: u64 = 3;
    pub(super) const LINK: u64 = 6;
    pub(super) const EXTERNAL_FILES: u64 = 7;
    pub(super) const LAYOUT: u64 = 8;
    pub(super) const FILTERS: u64 = 11;
    pub(super) const CONTINUATION: u64 = 16;
    pub(super) const SYMBOL_TABLE: u64 = 17;
}

/// The message flag for a body that is stored somewhere else.
const SHARED: u64 = 2;

/// The kind of symbol that names another object rather than having an address.
const SOFT_LINK: u64 = 2;

/// The addresses of the objects in a group, by name.
pub(super) type Links = BTreeMap<String, u64>;

/// The number types that OpenGM stores, all little-endian.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NumberType {
    U64,
    I64,
    F32,
    F64,
}

struct Message<'a> {
    kind: u64,
    body: Fields<'a>,
}

/// An object in a group of the old form.
struct Symbol {
    /// Where the name starts in the group's heap.
    name_offset: u64,
    target: u64,
    /// What else the entry holds, such as [`SOFT_LINK`].
    cache: u64,
}

#[derive(Clone, Copy)]
enum HeaderForm {
    Version1,
    /// `has_order` says whether each message also has its creation order.
    Version2 {
        has_order: bool,
    },
}

/// An HDF5 file in memory.
pub(super) struct Hdf5<'a> {
    bytes: &'a [u8],
    /// How many bytes the parts still to read can have.
    unread: usize,
}

impl<'a> Hdf5<'a> {
    /// Opens a file and returns the links of its root group.
    pub(super) fn open(bytes: &'a [u8]) -> Result<(Self, Links), ReadErrorKind> {
        let mut file = Self {
            bytes,
            unread: bytes.len(),
        };
        let Some(rest) = bytes.strip_prefix(SIGNATURE) else {
            return Err(if has_user_block(bytes) {
                unsupported("a user block")
            } else {
                damaged("the file is not HDF5")
            });
        };
        let mut fields = Fields(rest);
        let version = fields.number(1)?;
        let sizes = match version {
            // Skips the versions of three other structures.
            0 => fields.skip(4)?.number(2)?,
            2 | 3 => fields.number(2)?,
            _ => return Err(unsupported(format!("superblock version {version}"))),
        };
        if sizes != 0x0808 {
            return Err(unsupported("addresses or lengths that are not 8 bytes long"));
        }
        // Skips the B-tree sizes and the flags.
        fields.skip(if version == 0 { 9 } else { 1 })?;
        if fields.number(8)? != 0 {
            return Err(unsupported("a user block"));
        }
        // Skips the address of the free space or of the superblock's extension.
        let end = fields.skip(8)?.number(8)?;
        if end > bytes.len() as u64 {
            return Err(damaged("the HDF5 file is cut short"));
        }
        let root = match version {
            // Skips the driver's address and the offset of the root's empty name.
            0 => fields.skip(16)?.number(8)?,
            _ => fields.number(8)?,
        };
        let links = file.group(root)?;
        Ok((file, links))
    }

    /// Returns the links of the group whose object header is at `address`.
    pub(super) fn group(&mut self, address: u64) -> Result<Links, ReadErrorKind> {
        let mut links = Links::new();
        let mut is_group = false;
        for Message { kind, mut body } in self.messages(address)? {
            match kind {
                message::SYMBOL_TABLE => self.read_symbol_table(body.number(8)?, body.number(8)?, &mut links)?,
                message::LINK_INFO => {
                    let tracks_order = body.skip(1)?.number(1)? & 1 != 0;
                    if body.skip(if tracks_order { 8 } else { 0 })?.number(8)? != UNDEFINED {
                        return Err(unsupported("dense link storage"));
                    }
                }
                message::LINK => {
                    let (name, target) = parse_link(body)?;
                    links.insert(name, target);
                }
                _ => continue,
            }
            is_group = true;
        }
        if !is_group {
            return Err(damaged("an HDF5 object is not a group as expected"));
        }
        Ok(links)
    }

    /// Reads a list of unsigned integers.
    pub(super) fn integers(&mut self, address: u64) -> Result<Vec<u64>, ReadErrorKind> {
        let (number_type, data) = self.dataset(address)?;
        if number_type != NumberType::U64 {
            return Err(unsupported("indices that are not unsigned 64-bit integers"));
        }
        Ok(words(data).map(u64::from_le_bytes).collect())
    }

    /// Reads a list of numbers, each as the nearest `f64`.
    pub(super) fn floats(&mut self, address: u64) -> Result<Vec<f64>, ReadErrorKind> {
        let (number_type, data) = self.dataset(address)?;
        Ok(match number_type {
            NumberType::U64 => words(data).map(|word| u64::from_le_bytes(word) as f64).collect(),
            NumberType::I64 => words(data).map(|word| i64::from_le_bytes(word) as f64).collect(),
            NumberType::F32 => words(data).map(|word| f32::from_le_bytes(word).into()).collect(),
            NumberType::F64 => words(data).map(f64::from_le_bytes).collect(),
        })
    }

    /// Returns the `length` bytes at `address`, which no other part may share.
    fn block(&mut self, address: u64, length: u64) -> Result<&'a [u8], ReadErrorKind> {
        let outside = || damaged("an address or length in the HDF5 file points outside it");
        let start = usize::try_from(address).map_err(|_| outside())?;
        let length = usize::try_from(length).map_err(|_| outside())?;
        let end = start.checked_add(length).ok_or_else(outside)?;
        let block = self.bytes.get(start..end).ok_or_else(outside)?;
        self.unread = (self.unread.checked_sub(length))
            .ok_or_else(|| damaged("the parts of the HDF5 file overlap or form a loop"))?;
        Ok(block)
    }

    /// Returns the messages of the object header at `address`, of version 1 or 2.
    fn messages(&mut self, address: u64) -> Result<Vec<Message<'a>>, ReadErrorKind> {
        let (form, first_block) = self.header_start(address)?;
        let (kind_width, header_width) = match form {
            HeaderForm::Version1 => (2, 8),
            HeaderForm::Version2 { has_order: false } => (1, 4),
            HeaderForm::Version2 { has_order: true } => (1, 6),
        };
        let mut messages = Vec::new();
        let mut blocks = vec![first_block];
        while let Some(block) = blocks.pop() {
            let mut fields = Fields(block);
            // A block can end in a gap too small for a message.
            while fields.0.len() >= header_width {
                let mut header = Fields(fields.take(header_width)?);
                let (kind, size, flags) = (header.number(kind_width)?, header.number(2)?, header.number(1)?);
                let mut body = Fields(fields.take(size as usize)?);
                if flags & SHARED != 0 {
                    return Err(unsupported("shared header messages"));
                }
                if kind != message::CONTINUATION {
                    messages.push(Message { kind, body });
                    continue;
                }
                let block = self.block(body.number(8)?, body.number(8)?)?;
                blocks.push(match form {
                    HeaderForm::Version1 => block,
                    // The messages stand between a signature and a checksum.
                    HeaderForm::Version2 { .. } => (block.strip_prefix(b"OCHK"))
                        .and_then(|block| block.split_last_chunk::<4>())
                        .map(|(messages, _)| messages)
                        .ok_or_else(|| damaged("an object header of the HDF5 file continues in the wrong place"))?,
                });
            }
        }
        Ok(messages)
    }

    /// Returns the form of the object header at `address`, and the first block of
    /// its messages.
    fn header_start(&mut self, address: u64) -> Result<(HeaderForm, &'a [u8]), ReadErrorKind> {
        let start = self.block(address, 4)?;
        if start != b"OHDR" {
            // Version 1 starts with the version, a zero and the message count.
            if start[0] != 1 {
                return Err(damaged("an address in the HDF5 file does not lead to an object header"));
            }
            // Skips the reference count.
            let size = Fields(self.block(after(address, 4)?, 8)?).skip(4)?.number(4)?;
            return Ok((HeaderForm::Version1, self.block(after(address, 16)?, size)?));
        }
        let mut prefix = Fields(self.block(after(address, 4)?, 2)?);
        let (version, flags) = (prefix.number(1)?, prefix.number(1)?);
        if version != 2 {
            return Err(unsupported(format!("object header version {version}")));
        }
        let times = if flags & 0x20 != 0 { 16 } else { 0 };
        let limits = if flags & 0x10 != 0 { 4 } else { 0 };
        let size_address = after(address, 6 + times + limits)?;
        let size_width = 1 << (flags & 3);
        let size = Fields(self.block(size_address, size_width)?).number(size_width as usize)?;
        let form = HeaderForm::Version2 {
            has_order: flags & 0x04 != 0,
        };
        Ok((form, self.block(after(size_address, size_width)?, size)?))
    }

    /// Adds the links of a group in the old form: a B-tree of symbol nodes, with
    /// the names in a heap.
    fn read_symbol_table(&mut self, tree: u64, heap: u64, links: &mut Links) -> Result<(), ReadErrorKind> {
        let mut heap = self.signed_block(heap, b"HEAP", 32)?;
        // Skips the version and the free list.
        let (size, address) = (heap.skip(4)?.number(8)?, heap.skip(8)?.number(8)?);
        let names = self.block(address, size)?;
        // Names that overlap could add up to far more than the heap.
        let mut unread_names = names.len();

        for Symbol {
            name_offset,
            target,
            cache,
        } in self.symbols(tree)?
        {
            if cache == SOFT_LINK {
                return Err(unsupported("soft links"));
            }
            let start = usize::try_from(name_offset).ok();
            let name = (start.and_then(|start| names.get(start..)))
                .and_then(|rest| rest.split(|&byte| byte == 0).next())
                .ok_or_else(|| damaged("a name in the HDF5 file is outside its heap"))?;
            unread_names =
                (unread_names.checked_sub(name.len())).ok_or_else(|| damaged("the names of the HDF5 file overlap"))?;
            links.insert(String::from_utf8_lossy(name).into_owned(), target);
        }
        Ok(())
    }

    /// Returns the entries of all symbol nodes in the B-tree whose root is at
    /// `address`.
    fn symbols(&mut self, address: u64) -> Result<Vec<Symbol>, ReadErrorKind> {
        let mut symbols = Vec::new();
        let mut nodes = vec![address];
        while let Some(address) = nodes.pop() {
            let is_inner = (self.bytes.get(address as usize..)).is_some_and(|node| node.starts_with(b"TREE"));
            if is_inner {
                let count = self.signed_block(address, b"TREE", 24)?.skip(2)?.number(2)?;
                let mut children = Fields(self.block(after(address, 24)?, 16 * count)?);
                for _ in 0..count {
                    // Skips the key before each child.
                    nodes.push(children.skip(8)?.number(8)?);
                }
            } else {
                let count = self.signed_block(address, b"SNOD", 8)?.skip(2)?.number(2)?;
                let mut entries = Fields(self.block(after(address, 8)?, 40 * count)?);
                for _ in 0..count {
                    symbols.push(Symbol {
                        name_offset: entries.number(8)?,
                        target: entries.number(8)?,
                        cache: entries.number(4)?,
                    });
                    entries.skip(20)?;
                }
            }
        }
        Ok(symbols)
    }

    /// Returns the fields after `signature` in the `length` bytes at `address`.
    fn signed_block(&mut self, address: u64, signature: &[u8], length: u64) -> Result<Fields<'a>, ReadErrorKind> {
        let block = self.block(address, length)?;
        let fields = block.strip_prefix(signature);
        fields.map(Fields).ok_or_else(|| {
            damaged(format!(
                "the HDF5 file has no {} where an address points to one",
                String::from_utf8_lossy(signature)
            ))
        })
    }

    /// Returns the type and the bytes of a one-dimensional dataset.
    fn dataset(&mut self, address: u64) -> Result<(NumberType, &'a [u8]), ReadErrorKind> {
        let (mut length, mut number_type, mut storage) = (None, None, None);
        for Message { kind, body } in self.messages(address)? {
            match kind {
                message::DATASPACE => length = Some(parse_length(body)?),
                message::DATATYPE => number_type = Some(parse_number_type(body)?),
                message::LAYOUT => storage = Some(parse_storage(body)?),
                message::FILTERS => return Err(unsupported("compressed or otherwise filtered data")),
                message::EXTERNAL_FILES => return Err(unsupported("data in external files")),
                _ => {}
            }
        }
        let (Some(length), Some(number_type), Some((address, size))) = (length, number_type, storage) else {
            return Err(damaged("an HDF5 object is not a dataset as expected"));
        };
        if length == 0 {
            return Ok((number_type, &[]));
        }
        if address == UNDEFINED {
            return Err(unsupported("a dataset without stored data"));
        }
        let width = if number_type == NumberType::F32 { 4 } else { 8 };
        if length.checked_mul(width) != Some(size) {
            return Err(damaged("a dataset of the HDF5 file has another size than its shape"));
        }
        Ok((number_type, self.block(address, size)?))
    }
}

/// Returns whether an HDF5 file starts after bytes of its user's own, which take
/// 512 bytes or a larger power of two.
fn has_user_block(bytes: &[u8]) -> bool {
    std::iter::successors(Some(512_usize), |size| size.checked_mul(2))
        .map_while(|size| bytes.get(size..))
        .any(|rest| rest.starts_with(SIGNATURE))
}

/// Returns the name and the target of a link message.
fn parse_link(mut body: Fields) -> Result<(String, u64), ReadErrorKind> {
    let version = body.number(1)?;
    if version != 1 {
        return Err(unsupported(format!("link message version {version}")));
    }
    let flags = body.number(1)?;
    let is_hard = flags & 0x08 == 0 || body.number(1)? == 0;
    if !is_hard {
        return Err(unsupported("soft or external links"));
    }
    // Skips the creation order and the character set.
    body.skip(if flags & 0x04 != 0 { 8 } else { 0 })?;
    body.skip(if flags & 0x10 != 0 { 1 } else { 0 })?;
    let length = body.number(1 << (flags & 3))?;
    let name = body.take(usize::try_from(length).map_err(|_| too_short())?)?;
    Ok((String::from_utf8_lossy(name).into_owned(), body.number(8)?))
}

/// Returns the length of a dataspace with one dimension.
fn parse_length(mut body: Fields) -> Result<u64, ReadErrorKind> {
    let (version, rank) = (body.number(1)?, body.number(1)?);
    if rank != 1 {
        return Err(unsupported(format!("a dataset with {rank} dimensions")));
    }
    match version {
        1 => body.skip(6)?.number(8),
        2 => body.skip(2)?.number(8),
        _ => Err(unsupported(format!("dataspace version {version}"))),
    }
}

/// Returns the address and the size of contiguous data.
fn parse_storage(mut body: Fields) -> Result<(u64, u64), ReadErrorKind> {
    let version = body.number(1)?;
    if !matches!(version, 3 | 4) {
        return Err(unsupported(format!("data layout version {version}")));
    }
    match body.number(1)? {
        0 => Err(unsupported("compact data")),
        1 => Ok((body.number(8)?, body.number(8)?)),
        2 => Err(unsupported("chunked data")),
        3 => Err(unsupported("virtual datasets")),
        class => Err(damaged(format!("the HDF5 file has the unknown data layout {class}"))),
    }
}

/// Compares a datatype message, whole apart from its version, with those of the
/// four types. That leaves no other byte order, width or bit layout to misread.
fn parse_number_type(mut body: Fields) -> Result<NumberType, ReadErrorKind> {
    // The version is in the upper half of the first byte and the class in the
    // lower one. The properties of a number are the same in every version.
    let class = body.number(1)? & 0x0f;
    let flags = body.number(3)?;
    let size = body.number(4)?;
    // For both classes the first bit is the byte order. An integer then has its
    // sign, and a float its normalisation and the position of its sign bit. The
    // properties are the offset and count of the used bits, and for a float the
    // positions and sizes of exponent and mantissa, and the exponent's bias.
    let found = match class {
        0 => (class, flags, size, body.number(4)?, 0, 0),
        1 => (class, flags, size, body.number(4)?, body.number(4)?, body.number(4)?),
        _ => return Err(unsupported("data that is not numbers")),
    };
    match found {
        (0, 0, 8, 0x40_0000, 0, 0) => Ok(NumberType::U64),
        (0, 8, 8, 0x40_0000, 0, 0) => Ok(NumberType::I64),
        (1, 0x1f20, 4, 0x20_0000, 0x1700_0817, 127) => Ok(NumberType::F32),
        (1, 0x3f20, 8, 0x40_0000, 0x3400_0b34, 1023) => Ok(NumberType::F64),
        _ => Err(unsupported(
            "numbers other than little-endian 64-bit integers and 32- or 64-bit floats",
        )),
    }
}

/// Reads little-endian fields from the front of a block.
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], ReadErrorKind> {
        let (taken, rest) = self.0.split_at_checked(length).ok_or_else(too_short)?;
        self.0 = rest;
        Ok(taken)
    }

    fn skip(&mut self, length: usize) -> Result<&mut Self, ReadErrorKind> {
        self.take(length)?;
        Ok(self)
    }

    /// Reads an unsigned integer of `width` bytes, at most 8.
    fn number(&mut self, width: usize) -> Result<u64, ReadErrorKind> {
        let bytes = self.take(width)?;
        Ok(bytes
            .iter()
            .rev()
            .fold(0, |number, &byte| number << 8 | u64::from(byte)))
    }
}

/// Splits data, whose length is a multiple of `N`, into numbers of `N` bytes.
fn words<const N: usize>(data: &[u8]) -> impl Iterator<Item = [u8; N]> {
    data.as_chunks().0.iter().copied()
}

fn after(address: u64, length: u64) -> Result<u64, ReadErrorKind> {
    address
        .checked_add(length)
        .ok_or_else(|| damaged("an address in the HDF5 file is out of range"))
}

fn too_short() -> ReadErrorKind {
    damaged("a structure of the HDF5 file ends too early")
}

fn damaged(message: impl Into<String>) -> ReadErrorKind {
    ReadErrorKind::Layout {
        message: message.into(),
    }
}

fn unsupported(feature: impl Into<String>) -> ReadErrorKind {
    ReadErrorKind::UnsupportedHdf5Feature {
        feature: feature.into(),
    }
}
