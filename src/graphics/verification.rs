//! Machine-checked proofs (Kani) of the graphics interface's packers and readers: a driver's
//! decoder accepts exactly the requests the module documentation defines and each rebuilds to its
//! words, a rectangle is inside a surface exactly when every pixel of it is, and a reply is refused
//! or read back exactly. Behind `#[cfg(kani)]`, so only `cargo kani` compiles them.

use crate::graphics::{
    self, DecodeError, Dimensions, DimensionsError, Rectangle, ReplyError, Request,
};

/// Falsification: replayable
/// `falsifications/graphics.verification.a_request_is_accepted_exactly_by_the_rule_and_rebuilds.patch`
/// **A driver's decoder accepts exactly the requests the documentation defines, and each rebuilds to
/// the same two words**, for every pair of words. A refusal for an unknown operation answers
/// `UnknownOperation`, and every other refusal `InvalidInput`.
#[kani::proof]
fn a_request_is_accepted_exactly_by_the_rule_and_rebuilds() {
    let word_0: u64 = kani::any();
    let word_1: u64 = kani::any();
    let opcode = word_0 >> 56;
    let low = word_0 & ((1 << 56) - 1);
    let accepted = match opcode {
        0 | 1 => low == 0 && word_1 == 0,
        2 => word_1 == 0 && (low >> 28) & 0x3fff != 0 && (low >> 42) & 0x3fff != 0,
        _ => false,
    };
    let outcome = Request::decode(word_0, word_1);
    assert!(outcome.is_ok() == accepted);
    match outcome {
        Ok(Request::Flush { rectangle }) => {
            assert!(word_1 == 0 && graphics::flush(rectangle) == word_0);
        }
        Ok(_) => {
            let operation = graphics::Operation::from(opcode as u8);
            assert!(word_1 == 0 && graphics::bare(operation) == Ok(word_0));
        }
        Err(error) => {
            let unknown = matches!(error, DecodeError::UnknownOperation { .. });
            assert!(unknown == (opcode > 2));
            assert!((error.code() == crate::service_error::Code::UnknownOperation) == unknown);
        }
    }
}

/// Falsification: replayable
/// `falsifications/graphics.verification.a_rectangle_is_inside_exactly_when_every_pixel_is.patch`
/// **A rectangle is inside a surface exactly when its right and bottom edges are**, in 64-bit
/// arithmetic, for every size and rectangle. When both sides of the size are at most 255, the first
/// and last pixels of a contained rectangle also lie below the surface's size in bytes. The offsets
/// are bounded to those sides because the solver does not finish them for every size.
#[kani::proof]
fn a_rectangle_is_inside_exactly_when_every_pixel_is() {
    let size = Dimensions::new(kani::any(), kani::any());
    let rectangle = Rectangle::new(kani::any(), kani::any(), kani::any(), kani::any());
    kani::assume(size.is_ok() && rectangle.is_ok());
    let (size, rectangle) = (size.unwrap(), rectangle.unwrap());
    let right = u64::from(rectangle.x()) + u64::from(rectangle.width());
    let bottom = u64::from(rectangle.y()) + u64::from(rectangle.height());
    let inside = right <= u64::from(size.width()) && bottom <= u64::from(size.height());
    assert!(size.contains(rectangle) == inside);
    if size.contains(rectangle) && size.width() <= 255 && size.height() <= 255 {
        let first = size.pixel_offset_bytes(rectangle.x(), rectangle.y());
        let last = size.pixel_offset_bytes(
            rectangle.x() + rectangle.width() - 1,
            rectangle.y() + rectangle.height() - 1,
        );
        assert!(matches!(first, Some(offset) if offset < size.surface_size_bytes()));
        assert!(matches!(last, Some(offset) if offset < size.surface_size_bytes()));
    }
}

/// Falsification: replayable
/// `falsifications/graphics.verification.a_reply_is_refused_or_read_back_exactly.patch`
/// **Every pair of reply words is a refusal, a reply read back exactly, or broken**: a negative `r0`
/// beside a zero `r1` is a refusal to both readers; an acknowledgment is both words zero; and a
/// size is `r0` zero with both sides of `r1` from 1 to 16,383, which rebuilds to the same words.
#[kani::proof]
fn a_reply_is_refused_or_read_back_exactly() {
    let reply_0: u64 = kani::any();
    let reply_1: u64 = kani::any();
    let refusal = reply_0 >> 63 == 1 && reply_1 == 0;
    let refused = ReplyError::Refused {
        word: reply_0 as i64,
    };
    let (width, height) = (reply_1 as u32, (reply_1 >> 32) as u32);
    let sides = (1..=16_383).contains(&width) && (1..=16_383).contains(&height);

    let acknowledged = graphics::acknowledged(reply_0, reply_1);
    assert!(acknowledged.is_ok() == (reply_0 == 0 && reply_1 == 0));
    assert!((acknowledged == Err(refused)) == refusal);

    let size = Dimensions::decode(reply_0, reply_1);
    assert!(size.is_ok() == (reply_0 == 0 && sides));
    assert!((size == Err(refused)) == refusal);
    match size {
        Ok(size) => assert!(size.words() == (reply_0, reply_1)),
        Err(error) if !refusal && reply_0 != 0 => assert!(
            error
                == ReplyError::ReservedBitsSet {
                    word_0: reply_0,
                    word_1: 0
                }
        ),
        Err(error) if !refusal => {
            assert!(error == ReplyError::Dimensions(DimensionsError::OutOfRange { width, height }));
        }
        Err(_) => {}
    }
}
