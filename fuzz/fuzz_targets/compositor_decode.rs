//! Fuzz every reader of the compositor interface with the words and counts another program
//! controls. The input is read as a request's two words, a reply's two words, then the input
//! ring's consumed and produced counts. A request that decodes must rebuild to the words it was
//! read from, an acknowledgment must be read only from two zeros, and the unread bytes must be at
//! most the ring and end at the produced count.

#![no_main]

use libfuzzer_sys::fuzz_target;
use moho_abi::compositor::{self, Operation, Request, input_ring};

/// The next `N` bytes of the input, zero past its end.
fn take<const N: usize>(bytes: &mut &[u8]) -> [u8; N] {
    let mut out = [0; N];
    let count = bytes.len().min(N);
    out[..count].copy_from_slice(&bytes[..count]);
    *bytes = &bytes[count..];
    out
}

fuzz_target!(|input: &[u8]| {
    let mut bytes = input;
    let first = u64::from_le_bytes(take::<8>(&mut bytes));
    let second = u64::from_le_bytes(take::<8>(&mut bytes));
    if Request::decode(first, second).is_ok() {
        let operation = Operation::from((first >> 56) as u8);
        assert_eq!((compositor::bare(operation), second), (Ok(first), 0));
    }
    let reply_0 = u64::from_le_bytes(take::<8>(&mut bytes));
    let reply_1 = u64::from_le_bytes(take::<8>(&mut bytes));
    if compositor::acknowledged(reply_0, reply_1).is_ok() {
        assert_eq!((reply_0, reply_1), (0, 0));
    }
    let consumed = u32::from_le_bytes(take::<4>(&mut bytes));
    let produced = u32::from_le_bytes(take::<4>(&mut bytes));
    let (oldest, count) = input_ring::unread(consumed, produced);
    assert!(count <= input_ring::CAPACITY_BYTES as u32);
    assert_eq!(oldest.wrapping_add(count), produced);
});
