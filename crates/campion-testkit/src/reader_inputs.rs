//! Inputs that test an instance reader's handling of files it should refuse.

use proptest::prelude::*;
use proptest::sample::{Index, select};

/// Returns a strategy of files for testing that a reader returns, with a value
/// or an error, whatever it is given: arbitrary text, and `fixture`, a file the
/// reader accepts, with a few of its tokens replaced, deleted or repeated, a
/// byte inserted, or its end cut off.
///
/// Arbitrary text rarely gets past a format's header, so the mutated fixture
/// reaches the checks that follow it.
pub fn reader_inputs(fixture: &'static [u8]) -> impl Strategy<Value = Vec<u8>> {
    let mutated = prop::collection::vec(mutation(), 1..4).prop_map(move |mutations| mutate(fixture, &mutations));
    prop_oneof![any::<String>().prop_map(String::into_bytes), mutated]
}

/// One change to a fixture. A token is a run of bytes that are not ASCII
/// whitespace, together with the whitespace that follows it.
#[derive(Debug, Clone)]
enum Mutation {
    /// Replaces a token's text, keeping the whitespace after it.
    Replace {
        token: Index,
        text: Vec<u8>,
    },
    Delete {
        token: Index,
    },
    Repeat {
        token: Index,
    },
    /// Inserts a byte at `offset` within a token.
    Insert {
        token: Index,
        offset: Index,
        byte: u8,
    },
    Truncate {
        at: Index,
    },
}

fn mutation() -> impl Strategy<Value = Mutation> {
    prop_oneof![
        3 => (any::<Index>(), replacement()).prop_map(|(token, text)| Mutation::Replace { token, text }),
        1 => any::<Index>().prop_map(|token| Mutation::Delete { token }),
        1 => any::<Index>().prop_map(|token| Mutation::Repeat { token }),
        1 => (any::<Index>(), any::<Index>(), any::<u8>())
            .prop_map(|(token, offset, byte)| Mutation::Insert { token, offset, byte }),
        1 => any::<Index>().prop_map(|at| Mutation::Truncate { at }),
    ]
}

/// Returns the text that replaces a token: a value at the edge of what formats
/// take, a small integer, or a short arbitrary string.
fn replacement() -> impl Strategy<Value = Vec<u8>> {
    const EDGE_VALUES: [&str; 31] = [
        "",
        "0",
        "-0",
        "1",
        "-1",
        "2",
        "0.5",
        "-0.5",
        "1e308",
        "1e-308",
        "inf",
        "-inf",
        "nan",
        "2147483647",
        "2147483648",
        "4294967295",
        "4294967296",
        "9223372036854775807",
        "-9223372036854775808",
        "9223372036854775808",
        "18446744073709551616",
        "p",
        "c",
        "e",
        "a",
        "n",
        "{",
        "}",
        "[",
        "]",
        "\"",
    ];
    prop_oneof![
        select(&EDGE_VALUES[..]).prop_map(|text| text.as_bytes().to_vec()),
        (-3i64..20).prop_map(|value| value.to_string().into_bytes()),
        "\\PC{1,4}".prop_map(String::into_bytes),
    ]
}

/// Returns `fixture` with `mutations` applied in order.
fn mutate(fixture: &[u8], mutations: &[Mutation]) -> Vec<u8> {
    let mut tokens = split_tokens(fixture);
    for mutation in mutations {
        let count = tokens.len();
        if count == 0 {
            break;
        }
        match mutation {
            Mutation::Replace { token, text } => {
                let token = &mut tokens[token.index(count)];
                let text_end = token.iter().position(u8::is_ascii_whitespace).unwrap_or(token.len());
                token.splice(..text_end, text.iter().copied());
            }
            Mutation::Delete { token } => {
                tokens.remove(token.index(count));
            }
            Mutation::Repeat { token } => {
                let index = token.index(count);
                tokens.insert(index, tokens[index].clone());
            }
            Mutation::Insert { token, offset, byte } => {
                let token = &mut tokens[token.index(count)];
                token.insert(offset.index(token.len() + 1), *byte);
            }
            Mutation::Truncate { at } => {
                let mut bytes = tokens.concat();
                bytes.truncate(at.index(bytes.len() + 1));
                tokens = split_tokens(&bytes);
            }
        }
    }
    tokens.concat()
}

/// Splits `bytes` into tokens, each a run of non-whitespace bytes and the
/// whitespace after it. Leading whitespace forms a token of its own.
fn split_tokens(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut tokens: Vec<Vec<u8>> = Vec::new();
    let mut previous_is_whitespace = false;
    for &byte in bytes {
        let starts_token = previous_is_whitespace && !byte.is_ascii_whitespace();
        if starts_token || tokens.is_empty() {
            tokens.push(Vec::new());
        }
        tokens.last_mut().expect("a token was pushed").push(byte);
        previous_is_whitespace = byte.is_ascii_whitespace();
    }
    tokens
}
