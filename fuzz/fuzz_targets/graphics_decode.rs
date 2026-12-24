//! Fuzz every decoder of the graphics interface with the words a client or a driver controls. The
//! input is read as a request's two words, then a reply's two words. Every request a decoder
//! accepts must rebuild to the words it was read from, and every reply read back must give the same
//! words again.

#![no_main]

use libfuzzer_sys::fuzz_target;
use moho_abi::graphics::{self, Dimensions, Operation, Rectangle, Request};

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
    match Request::decode(first, second) {
        Ok(Request::Flush { rectangle, .. }) => {
            assert_eq!((graphics::flush(rectangle), second), (first, 0));
        }
        Ok(_) => {
            let operation = Operation::from((first >> 56) as u8);
            assert_eq!((graphics::bare(operation), second), (Ok(first), 0));
        }
        Err(_) => {}
    }
    if let Ok(rectangle) = Rectangle::from_bits(first) {
        assert_eq!(rectangle.bits(), first & 0x00ff_ffff_ffff_ffff);
    }
    let reply_0 = u64::from_le_bytes(take::<8>(&mut bytes));
    let reply_1 = u64::from_le_bytes(take::<8>(&mut bytes));
    if let Ok(dimensions) = Dimensions::decode(reply_0, reply_1) {
        assert_eq!(dimensions.words(), (reply_0, reply_1));
    }
    if graphics::acknowledged(reply_0, reply_1).is_ok() {
        assert_eq!((reply_0, reply_1), (0, 0));
    }
});
