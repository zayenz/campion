//! The packed undo trail of a working graph.
//!
//! Each change is one 8-byte header. The values a cost move overwrote go on a
//! separate value stack, two per move, and the adjacency positions of a
//! disconnected edge on a position stack. A change takes 8, 16 or 24 bytes
//! instead of the 48 of an unpacked entry. Undo copies the saved values back,
//! never recomputes them, so i64 and f64 costs restore bit for bit, including
//! after repeated writes to one entry.
//!
//! The value stack keeps its slots when changes are popped, until history is
//! dropped. A push overwrites the next slot with `clone_from` and undo
//! copies a slot back the same way, so a cost type whose values own heap
//! storage reuses that storage: after the stack first reaches a depth,
//! saving and restoring values there allocates nothing.
//!
//! A header packs, from the least significant bit:
//!
//! | bits   | field                                    |
//! |--------|------------------------------------------|
//! | 0..3   | the kind of change                       |
//! | 3..35  | a node or edge index                     |
//! | 35..63 | an option index or a bucket              |
//! | 63     | the side of an edge cost move            |
//!
//! A field that does not fit panics rather than narrowing silently. The graph
//! checks its sizes once at construction with [`check_widths`], so the checks
//! at each push only guard against a bug.

use super::{GraphEdge, Side};
use crate::model::NodeId;

const KIND_BITS: u32 = 3;
const ID_BITS: u32 = 32;
const OPTION_BITS: u32 = 28;
const POSITION_BITS: u32 = 32;
const ID_SHIFT: u32 = KIND_BITS;
const OPTION_SHIFT: u32 = ID_SHIFT + ID_BITS;
const SIDE_SHIFT: u32 = OPTION_SHIFT + OPTION_BITS;

const _: () = assert!(SIDE_SHIFT == 63, "the header fills 64 bits");
const _: () = assert!(size_of::<Entry>() == 8, "a header is 8 bytes");

/// A reversible change of a working graph, as it is pushed onto and popped
/// from the trail. A push passes the overwritten values by reference as
/// `Change<&C>`, and a pop returns where they are saved as `Change<Saved>`.
///
/// Cost moves keep the values they overwrote, because subtracting the moved
/// amount again is not exact in f64.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Change<V> {
    OptionRemoved {
        node: NodeId,
        option: usize,
    },
    /// The edge's entries were at these positions in the lists of its first
    /// and second endpoint.
    EdgeDisconnected {
        edge: GraphEdge,
        positions: [usize; 2],
    },
    /// `delta` and `unary` are the Δ entry and the stored unary cost before
    /// the move.
    EdgeMoved {
        edge: GraphEdge,
        side: Side,
        option: usize,
        delta: V,
        unary: V,
    },
    /// `projected` and `constant` are the node's projected amount and c₀
    /// before the move.
    UnaryProjected {
        node: NodeId,
        projected: V,
        constant: V,
    },
    /// The latest created edge was added.
    EdgeCreated,
    /// The latest entry of the elimination stack was pushed.
    NodeEliminated,
    /// `node` moved from the bucket `previous` of the bucket index.
    Refiled {
        node: NodeId,
        previous: usize,
    },
}

/// Where the trail saved a value that a popped cost move overwrote. It
/// stays valid until the next push.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Saved(usize);

/// The undo trail: packed headers, the values that cost moves overwrote and
/// the positions of disconnected edges, each a stack.
///
/// Equality compares the changes held, not the epoch or the reused slots.
#[derive(Debug, Clone)]
pub(super) struct Trail<C> {
    entries: Vec<Entry>,
    /// The saved values below `saved`, then slots kept for reuse.
    values: Vec<C>,
    /// How many values the changes held saved.
    saved: usize,
    positions: Vec<[u32; 2]>,
    /// How many times the trail dropped its changes.
    epoch: u64,
}

impl<C> Default for Trail<C> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            values: Vec::new(),
            saved: 0,
            positions: Vec::new(),
            epoch: 0,
        }
    }
}

impl<C: PartialEq> PartialEq for Trail<C> {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
            && self.values[..self.saved] == other.values[..other.saved]
            && self.positions == other.positions
    }
}

impl<C: Clone> Trail<C> {
    /// Returns the number of changes held.
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns how many times the trail dropped its changes, which names the
    /// history that its lengths count in.
    pub(super) fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Packs `change` onto the trail.
    ///
    /// # Panics
    ///
    /// Panics if an index, option, bucket or position does not fit its field.
    // Forced inline into the kernel writes, as `pop` is into undo.
    #[inline(always)]
    pub(super) fn push(&mut self, change: Change<&C>) {
        let entry = match change {
            Change::OptionRemoved { node, option } => {
                Entry::new(Kind::OptionRemoved, node_id(node)).with_option(option)
            }
            Change::EdgeDisconnected { edge, positions } => {
                self.positions.push(positions.map(narrow_position));
                Entry::new(Kind::EdgeDisconnected, edge_id(edge))
            }
            Change::EdgeMoved {
                edge,
                side,
                option,
                delta,
                unary,
            } => {
                self.save(delta);
                self.save(unary);
                Entry::new(Kind::EdgeMoved, edge_id(edge))
                    .with_option(option)
                    .with_side(side)
            }
            Change::UnaryProjected {
                node,
                projected,
                constant,
            } => {
                self.save(projected);
                self.save(constant);
                Entry::new(Kind::UnaryProjected, node_id(node))
            }
            Change::EdgeCreated => Entry::new(Kind::EdgeCreated, 0),
            Change::NodeEliminated => Entry::new(Kind::NodeEliminated, 0),
            Change::Refiled { node, previous } => Entry::new(Kind::Refiled, node_id(node)).with_option(previous),
        };
        self.entries.push(entry);
    }

    /// Unpacks and removes the latest change, or returns `None` if the trail
    /// is empty.
    // Measured: left out of line, the decoding made undo about 15 % slower
    // per change than the unpacked trail; inlined, it is no slower.
    #[inline(always)]
    pub(super) fn pop(&mut self) -> Option<Change<Saved>> {
        let entry = self.entries.pop()?;
        Some(match entry.kind() {
            Kind::OptionRemoved => Change::OptionRemoved {
                node: NodeId::new(entry.id()),
                option: entry.option(),
            },
            Kind::EdgeDisconnected => {
                let positions = self.positions.pop().expect("each disconnection saved its positions");
                Change::EdgeDisconnected {
                    edge: GraphEdge::new(entry.id()),
                    positions: positions.map(|position| position as usize),
                }
            }
            Kind::EdgeMoved => {
                let [delta, unary] = self.pop_values();
                Change::EdgeMoved {
                    edge: GraphEdge::new(entry.id()),
                    side: entry.side(),
                    option: entry.option(),
                    delta,
                    unary,
                }
            }
            Kind::UnaryProjected => {
                let [projected, constant] = self.pop_values();
                Change::UnaryProjected {
                    node: NodeId::new(entry.id()),
                    projected,
                    constant,
                }
            }
            Kind::EdgeCreated => Change::EdgeCreated,
            Kind::NodeEliminated => Change::NodeEliminated,
            Kind::Refiled => Change::Refiled {
                node: NodeId::new(entry.id()),
                previous: entry.option(),
            },
        })
    }

    /// Returns the value saved at `saved`.
    #[inline(always)]
    pub(super) fn value(&self, saved: Saved) -> &C {
        &self.values[saved.0]
    }

    /// Drops every change and releases the trail's memory, the reused
    /// slots included, and starts a new epoch.
    pub(super) fn drop_all(&mut self) {
        *self = Self {
            epoch: self.epoch + 1,
            ..Self::default()
        };
    }

    /// Saves `value` in the next slot, reusing the slot's storage if the
    /// stack was this deep before.
    #[inline(always)]
    fn save(&mut self, value: &C) {
        match self.values.get_mut(self.saved) {
            Some(slot) => slot.clone_from(value),
            None => self.values.push(value.clone()),
        }
        self.saved += 1;
    }

    /// Pops the two values that the latest cost move saved, in the order it
    /// saved them, and keeps their slots.
    fn pop_values(&mut self) -> [Saved; 2] {
        let start = self.saved.checked_sub(2).expect("each cost move saved two values");
        self.saved = start;
        [Saved(start), Saved(start + 1)]
    }
}

/// Checks that a graph of `node_count` nodes, at most `largest_domain`
/// options per node and `edge_count` edges fits the trail's fields. An
/// adjacency position is below the edge count, so it fits whenever the edges
/// do.
///
/// # Panics
///
/// Panics with the size that does not fit.
pub(super) fn check_widths(node_count: usize, largest_domain: usize, edge_count: usize) {
    check_count(node_count, ID_BITS, "nodes");
    check_count(largest_domain, OPTION_BITS, "options of a node");
    check_count(edge_count, ID_BITS, "edges");
}

/// Checks that the edge with index `index` fits the trail's edge field.
///
/// # Panics
///
/// Panics if it does not.
pub(super) fn check_edge(index: usize) {
    check_count(index + 1, ID_BITS, "edges");
}

fn check_count(count: usize, bits: u32, what: &str) {
    assert!(
        count as u64 <= 1 << bits,
        "{count} {what} exceed the trail's {bits}-bit field"
    );
}

/// What a header records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    OptionRemoved = 0,
    EdgeDisconnected = 1,
    EdgeMoved = 2,
    UnaryProjected = 3,
    EdgeCreated = 4,
    NodeEliminated = 5,
    Refiled = 6,
}

/// One packed header; see the module documentation for its layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry(u64);

impl Entry {
    fn new(kind: Kind, id: u64) -> Self {
        Self(kind as u64 | id << ID_SHIFT)
    }

    fn with_option(self, option: usize) -> Self {
        Self(self.0 | narrow(option, OPTION_BITS, "option") << OPTION_SHIFT)
    }

    fn with_side(self, side: Side) -> Self {
        match side {
            Side::First => self,
            Side::Second => Self(self.0 | 1 << SIDE_SHIFT),
        }
    }

    fn kind(self) -> Kind {
        match self.0 & mask(KIND_BITS) {
            0 => Kind::OptionRemoved,
            1 => Kind::EdgeDisconnected,
            2 => Kind::EdgeMoved,
            3 => Kind::UnaryProjected,
            4 => Kind::EdgeCreated,
            5 => Kind::NodeEliminated,
            6 => Kind::Refiled,
            kind => unreachable!("the trail holds no kind {kind}"),
        }
    }

    fn id(self) -> usize {
        // Masked to 32 bits, so the conversion is lossless.
        (self.0 >> ID_SHIFT & mask(ID_BITS)) as usize
    }

    fn option(self) -> usize {
        // Masked to 28 bits, so the conversion is lossless.
        (self.0 >> OPTION_SHIFT & mask(OPTION_BITS)) as usize
    }

    fn side(self) -> Side {
        if self.0 >> SIDE_SHIFT == 0 {
            Side::First
        } else {
            Side::Second
        }
    }
}

fn mask(bits: u32) -> u64 {
    (1 << bits) - 1
}

fn node_id(node: NodeId) -> u64 {
    narrow(node.index(), ID_BITS, "node")
}

fn edge_id(edge: GraphEdge) -> u64 {
    narrow(edge.index(), ID_BITS, "edge")
}

fn narrow_position(position: usize) -> u32 {
    let narrowed = narrow(position, POSITION_BITS, "adjacency position");
    u32::try_from(narrowed).expect("a 32-bit field fits u32")
}

/// Returns `value` as a field of `bits` bits.
///
/// # Panics
///
/// Panics if it does not fit.
fn narrow(value: usize, bits: u32, what: &str) -> u64 {
    // usize is at most 64 bits wide on every supported target.
    let value = value as u64;
    if value >= 1 << bits {
        exceeded(what, value, bits);
    }
    value
}

/// Kept out of line, so that the check in [`narrow`] stays cheap.
#[cold]
#[inline(never)]
fn exceeded(what: &str, value: u64, bits: u32) -> ! {
    panic!("{what} {value} exceeds the trail's {bits}-bit field");
}

#[cfg(test)]
mod tests {
    use campion_testkit::property_config;
    use proptest::prelude::*;

    use super::*;

    /// Returns `change` with each saved value replaced by `f` of it.
    fn map<V, W>(change: Change<V>, mut f: impl FnMut(V) -> W) -> Change<W> {
        match change {
            Change::OptionRemoved { node, option } => Change::OptionRemoved { node, option },
            Change::EdgeDisconnected { edge, positions } => Change::EdgeDisconnected { edge, positions },
            Change::EdgeMoved {
                edge,
                side,
                option,
                delta,
                unary,
            } => Change::EdgeMoved {
                edge,
                side,
                option,
                delta: f(delta),
                unary: f(unary),
            },
            Change::UnaryProjected {
                node,
                projected,
                constant,
            } => Change::UnaryProjected {
                node,
                projected: f(projected),
                constant: f(constant),
            },
            Change::EdgeCreated => Change::EdgeCreated,
            Change::NodeEliminated => Change::NodeEliminated,
            Change::Refiled { node, previous } => Change::Refiled { node, previous },
        }
    }

    /// Returns the change that `change` describes, with values `values`
    /// holds, from the bits of its values.
    fn bits(values: &[f64], change: Change<usize>) -> Change<u64> {
        map(change, |index| values[index].to_bits())
    }

    fn changes() -> impl Strategy<Value = Change<f64>> {
        let field = |bits: u32| prop_oneof![Just(0), Just((1_usize << bits) - 1), 0..(1_usize << bits)];
        let node = move || field(ID_BITS).prop_map(NodeId::new);
        let edge = move || field(ID_BITS).prop_map(GraphEdge::new);
        let option = move || field(OPTION_BITS);
        let side = prop_oneof![Just(Side::First), Just(Side::Second)];
        let value = || any::<u64>().prop_map(f64::from_bits);
        prop_oneof![
            (node(), option()).prop_map(|(node, option)| Change::OptionRemoved { node, option }),
            (edge(), field(POSITION_BITS), field(POSITION_BITS)).prop_map(|(edge, first, second)| {
                Change::EdgeDisconnected {
                    edge,
                    positions: [first, second],
                }
            }),
            (edge(), side, option(), value(), value()).prop_map(|(edge, side, option, delta, unary)| {
                Change::EdgeMoved {
                    edge,
                    side,
                    option,
                    delta,
                    unary,
                }
            }),
            (node(), value(), value()).prop_map(|(node, projected, constant)| Change::UnaryProjected {
                node,
                projected,
                constant,
            }),
            Just(Change::EdgeCreated),
            Just(Change::NodeEliminated),
            (node(), option()).prop_map(|(node, previous)| Change::Refiled { node, previous }),
        ]
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn changes_pop_in_reverse_bit_for_bit(changes in prop::collection::vec(changes(), 0..40)) {
            // Each change's values, indexed by the change and its value.
            let values: Vec<f64> = changes.iter().flat_map(|&change| {
                let mut values = Vec::new();
                map(change, |value| values.push(value));
                values
            }).collect();
            let mut next = 0;
            let indexed: Vec<Change<usize>> = changes.iter().map(|&change| map(change, |_| { next += 1; next - 1 })).collect();
            let mut trail = Trail::default();
            for _ in 0..2 {
                for &change in &indexed {
                    trail.push(map(change, |index| &values[index]));
                }
                prop_assert_eq!(trail.len(), changes.len());
                for &change in indexed.iter().rev() {
                    let popped = trail.pop().map(|popped| map(popped, |saved| trail.value(saved).to_bits()));
                    prop_assert_eq!(popped, Some(bits(&values, change)));
                }
                prop_assert_eq!(trail.pop(), None);
                prop_assert_eq!(&trail, &Trail::default());
            }
            // The second round reused the first round's slots.
            prop_assert_eq!(trail.values.len(), values.len());
        }
    }

    #[test]
    fn entries_take_8_16_or_24_bytes() {
        let mut trail = Trail::<i64>::default();
        trail.push(Change::NodeEliminated);
        trail.push(Change::EdgeDisconnected {
            edge: GraphEdge::new(1),
            positions: [0, 1],
        });
        trail.push(Change::UnaryProjected {
            node: NodeId::new(0),
            projected: &1,
            constant: &2,
        });
        let bytes = trail.entries.len() * size_of::<Entry>()
            + trail.values.len() * size_of::<i64>()
            + trail.positions.len() * size_of::<[u32; 2]>();
        assert_eq!(bytes, 8 + 16 + 24);
    }

    #[test]
    fn dropping_releases_memory_and_starts_an_epoch() {
        let mut trail = Trail::<i64>::default();
        trail.push(Change::UnaryProjected {
            node: NodeId::new(0),
            projected: &1,
            constant: &2,
        });

        trail.drop_all();

        assert!(trail.is_empty());
        assert_eq!(trail.epoch(), 1);
        assert_eq!(trail.values.capacity(), 0);
        assert_eq!(trail, Trail::default());
    }

    #[cfg(target_pointer_width = "64")]
    mod widths {
        use super::*;

        #[test]
        #[should_panic(expected = "node 4294967296 exceeds the trail's 32-bit field")]
        fn a_node_beyond_32_bits_panics() {
            Trail::<i64>::default().push(Change::OptionRemoved {
                node: NodeId::new(1 << 32),
                option: 0,
            });
        }

        #[test]
        #[should_panic(expected = "edge 4294967296 exceeds the trail's 32-bit field")]
        fn an_edge_beyond_32_bits_panics() {
            Trail::<i64>::default().push(Change::EdgeDisconnected {
                edge: GraphEdge::new(1 << 32),
                positions: [0, 0],
            });
        }

        #[test]
        #[should_panic(expected = "option 268435456 exceeds the trail's 28-bit field")]
        fn an_option_beyond_28_bits_panics() {
            Trail::<i64>::default().push(Change::EdgeMoved {
                edge: GraphEdge::new(0),
                side: Side::Second,
                option: 1 << 28,
                delta: &0,
                unary: &0,
            });
        }

        #[test]
        #[should_panic(expected = "adjacency position 4294967296 exceeds the trail's 32-bit field")]
        fn a_position_beyond_32_bits_panics() {
            Trail::<i64>::default().push(Change::EdgeDisconnected {
                edge: GraphEdge::new(0),
                positions: [0, 1 << 32],
            });
        }

        #[test]
        #[should_panic(expected = "4294967297 nodes exceed the trail's 32-bit field")]
        fn too_many_nodes_fail_the_width_check() {
            check_widths((1 << 32) + 1, 1, 0);
        }

        #[test]
        #[should_panic(expected = "268435457 options of a node exceed the trail's 28-bit field")]
        fn too_many_options_fail_the_width_check() {
            check_widths(1, (1 << 28) + 1, 0);
        }

        #[test]
        #[should_panic(expected = "4294967297 edges exceed the trail's 32-bit field")]
        fn too_many_edges_fail_the_width_check() {
            check_widths(1, 1, (1 << 32) + 1);
        }

        #[test]
        fn the_largest_sizes_pass_the_width_check() {
            check_widths(1 << 32, 1 << 28, 1 << 32);
        }
    }
}
