use super::{
    DecodeError, Dimensions, DimensionsError, Operation, Rectangle, RectangleError, ReplyError,
    Request, RequestError,
};
use crate::graphics;
use crate::service_error::Code;

extern crate std;
use std::string::ToString;
use std::vec::Vec;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`](super::VERSION) covers them and the crate's does
    /// not. A drifted opcode makes a driver answer a size where a client meant a flush; a drifted
    /// shift swaps the colors. `every_public_number_is_pinned` reads this module's public constants
    /// against the `PINS` this list makes, so one added without its pin fails there.
    crate::graphics::INTERFACE_ID => 30,
    crate::graphics::VERSION => 0x0001_0000,
    crate::OPERATION_SHIFT => 56,
    crate::graphics::BYTES_PER_PIXEL => 4,
    crate::graphics::RED_SHIFT => 16,
    crate::graphics::GREEN_SHIFT => 8,
    crate::graphics::BLUE_SHIFT => 0,
    crate::graphics::MAXIMUM_SIDE_PIXELS => 16_383,
    crate::graphics::Operation::VERSION_QUERY => Operation::from(0u8),
    crate::graphics::Operation::DIMENSIONS => Operation::from(1u8),
    crate::graphics::Operation::FLUSH => Operation::from(2u8),
}

/// The first word of `opcode` with `low` below it, written from the table and not from the
/// builders.
fn word(opcode: u64, low: u64) -> u64 {
    opcode << 56 | low
}

/// A rectangle's bits, written from the table.
fn packed(x: u64, y: u64, width: u64, height: u64) -> u64 {
    x | y << 14 | width << 28 | height << 42
}

/// **Each request's words sit where the module documentation says**, written from the text and not
/// from the constants.
#[test]
fn the_words_sit_where_the_documentation_says() {
    assert_eq!(graphics::bare(Operation::VERSION_QUERY), Ok(word(0, 0)));
    assert_eq!(graphics::bare(Operation::DIMENSIONS), Ok(word(1, 0)));
    let rectangle = Rectangle::new(5, 2, 3, 4).unwrap();
    assert_eq!(rectangle.bits(), packed(5, 2, 3, 4));
    assert_eq!(graphics::flush(rectangle), word(2, packed(5, 2, 3, 4)));
    assert_eq!(
        (
            rectangle.x(),
            rectangle.y(),
            rectangle.width(),
            rectangle.height()
        ),
        (5, 2, 3, 4)
    );
    assert_eq!(u8::from(Operation::FLUSH), 2);
}

/// **A field at its maximum packs without touching its neighbor.**
#[test]
fn each_field_packs_apart_from_its_neighbor() {
    for (x, y, width, height) in [
        (16_383, 0, 1, 1),
        (0, 16_383, 1, 1),
        (0, 0, 16_383, 1),
        (0, 0, 1, 16_383),
        (16_383, 16_383, 16_383, 16_383),
    ] {
        let rectangle = Rectangle::new(x, y, width, height).unwrap();
        let bits = packed(x.into(), y.into(), width.into(), height.into());
        assert_eq!(rectangle.bits(), bits);
        assert_eq!(Rectangle::from_bits(bits | 0xff << 56), Ok(rectangle));
    }
}

/// **The builders refuse what the interface does not carry.**
#[test]
fn the_builders_refuse_what_the_interface_does_not_carry() {
    for opcode in [2, 3, 0xff] {
        let operation = Operation::from(opcode);
        assert_eq!(
            graphics::bare(operation),
            Err(RequestError::CarriesArguments { operation })
        );
    }
}

/// **A rectangle is refused for a field past 16,383 and for an empty side**, the range first.
#[test]
fn a_rectangle_keeps_its_bounds() {
    for (x, y, width, height) in [
        (16_384, 0, 1, 1),
        (0, 16_384, 1, 1),
        (0, 0, 16_384, 1),
        (0, 0, 1, 16_384),
        (16_384, 0, 0, 0),
    ] {
        assert_eq!(
            Rectangle::new(x, y, width, height),
            Err(RectangleError::OutOfRange {
                x,
                y,
                width,
                height
            })
        );
    }
    for (width, height) in [(0, 1), (1, 0), (0, 0)] {
        assert_eq!(
            Rectangle::new(0, 0, width, height),
            Err(RectangleError::Empty { width, height })
        );
    }
    assert!(Rectangle::new(16_383, 16_383, 16_383, 16_383).is_ok());
}

/// **Every request a builder packs decodes to itself.**
#[test]
fn every_built_request_decodes_to_itself() {
    assert_eq!(Request::decode(word(0, 0), 0), Ok(Request::VersionQuery));
    assert_eq!(Request::decode(word(1, 0), 0), Ok(Request::Dimensions));
    let rectangle = Rectangle::new(7, 8, 9, 10).unwrap();
    assert_eq!(
        Request::decode(graphics::flush(rectangle), 0),
        Ok(Request::Flush { rectangle })
    );
}

/// **Every opcode past 2 is unknown**, whatever the rest of the words hold, and is answered with
/// [`Code::UnknownOperation`].
#[test]
fn every_opcode_past_two_is_unknown() {
    for opcode in 3..=0xff_u8 {
        for (low, argument_word) in [(0, 0), (u64::MAX >> 8, u64::MAX)] {
            let error = Request::decode(word(u64::from(opcode), low), argument_word).unwrap_err();
            assert_eq!(
                error,
                DecodeError::UnknownOperation {
                    operation: Operation::from(opcode)
                }
            );
            assert_eq!(error.code(), Code::UnknownOperation);
        }
    }
}

/// **Each reserved bit is refused on its own**, with the bit named, and before the rectangle is
/// read.
#[test]
fn every_reserved_bit_is_refused() {
    for opcode in 0..=1 {
        for bit in 0..56 {
            let error = Request::decode(word(opcode, 1 << bit), 0).unwrap_err();
            assert_eq!(
                error,
                DecodeError::ReservedBitsSet {
                    word_0: 1 << bit,
                    word_1: 0
                },
                "opcode {opcode}, first word bit {bit}"
            );
            assert_eq!(error.code(), Code::InvalidInput);
        }
    }
    let base = [word(0, 0), word(1, 0), word(2, packed(0, 0, 1, 1))];
    for word_0 in base {
        for bit in 0..64 {
            assert_eq!(
                Request::decode(word_0, 1 << bit),
                Err(DecodeError::ReservedBitsSet {
                    word_0: 0,
                    word_1: 1 << bit
                }),
                "first word {word_0:#x}, second word bit {bit}"
            );
        }
    }
    // A set second word beside an empty rectangle is named as the reserved bit.
    assert!(matches!(
        Request::decode(word(2, 0), 1),
        Err(DecodeError::ReservedBitsSet { .. })
    ));
}

/// **A flush of an empty rectangle is refused.**
#[test]
fn an_empty_flush_is_refused() {
    for (width, height) in [(0, 1), (1, 0), (0, 0)] {
        let error = Request::decode(word(2, packed(3, 4, width, height)), 0).unwrap_err();
        assert_eq!(
            error,
            DecodeError::Rectangle(RectangleError::Empty {
                width: width as u32,
                height: height as u32
            })
        );
        assert_eq!(error.code(), Code::InvalidInput);
    }
}

/// **A size keeps sides from 1 to 16,383.**
#[test]
fn dimensions_keep_their_bounds() {
    for side in [1, 16_383] {
        let dimensions = Dimensions::new(side, 1).unwrap();
        assert_eq!((dimensions.width(), dimensions.height()), (side, 1));
        let dimensions = Dimensions::new(1, side).unwrap();
        assert_eq!((dimensions.width(), dimensions.height()), (1, side));
    }
    for side in [0, 16_384] {
        for (width, height) in [(side, 1), (1, side)] {
            assert_eq!(
                Dimensions::new(width, height),
                Err(DimensionsError::OutOfRange { width, height })
            );
        }
    }
}

/// **The sizes and offsets of a surface that is not square, and of the largest one.**
#[test]
fn the_sizes_and_offsets_follow_the_layout() {
    let dimensions = Dimensions::new(5, 3).unwrap();
    assert_eq!(dimensions.row_size_bytes(), 20);
    assert_eq!(dimensions.surface_size_bytes(), 60);
    assert_eq!(dimensions.pixel_offset_bytes(0, 0), Some(0));
    assert_eq!(dimensions.pixel_offset_bytes(1, 1), Some(24));
    assert_eq!(dimensions.pixel_offset_bytes(4, 2), Some(56));
    assert_eq!(dimensions.pixel_offset_bytes(5, 0), None);
    assert_eq!(dimensions.pixel_offset_bytes(0, 3), None);
    let largest = Dimensions::new(16_383, 16_383).unwrap();
    assert_eq!(largest.surface_size_bytes(), 1_073_610_756);
    assert_eq!(
        largest.pixel_offset_bytes(16_382, 16_382),
        Some(1_073_610_752)
    );
}

/// **A rectangle is inside exactly to the edge**, and not one past it on either axis.
#[test]
fn contains_stops_at_the_edge() {
    let dimensions = Dimensions::new(5, 3).unwrap();
    let inside =
        |x, y, width, height| dimensions.contains(Rectangle::new(x, y, width, height).unwrap());
    assert!(inside(0, 0, 5, 3));
    assert!(inside(4, 2, 1, 1));
    assert!(!inside(1, 0, 5, 3));
    assert!(!inside(0, 1, 5, 3));
    assert!(!inside(5, 0, 1, 1));
    assert!(!inside(0, 3, 1, 1));
}

/// **The reply to a size query is read back or refused.**
#[test]
fn a_size_reply_is_read_or_refused() {
    let dimensions = Dimensions::new(1_120, 624).unwrap();
    let (reply_0, reply_1) = dimensions.words();
    assert_eq!((reply_0, reply_1), (0, 1_120 | 624 << 32));
    assert_eq!(Dimensions::decode(reply_0, reply_1), Ok(dimensions));
    for bit in 0..64 {
        // Bit 63 alone beside a nonzero second word is not a refusal.
        assert_eq!(
            Dimensions::decode(1 << bit, reply_1),
            Err(ReplyError::ReservedBitsSet {
                word_0: 1 << bit,
                word_1: 0
            })
        );
    }
    // A positive `r0`, or bit 63 clear, is no refusal beside a zero second word either.
    for bit in 0..63 {
        assert_eq!(
            Dimensions::decode(1 << bit, 0),
            Err(ReplyError::ReservedBitsSet {
                word_0: 1 << bit,
                word_1: 0
            })
        );
    }
    assert_eq!(
        Dimensions::decode(0, 0),
        Err(ReplyError::Dimensions(DimensionsError::OutOfRange {
            width: 0,
            height: 0
        }))
    );
    assert_eq!(
        Dimensions::decode(0, 1_120),
        Err(ReplyError::Dimensions(DimensionsError::OutOfRange {
            width: 1_120,
            height: 0
        }))
    );
    assert_eq!(
        Dimensions::decode(0, 16_384 | 1 << 32),
        Err(ReplyError::Dimensions(DimensionsError::OutOfRange {
            width: 16_384,
            height: 1
        }))
    );
    for code in [
        Code::UnknownOperation,
        Code::InvalidInput,
        Code::InputOutputError,
    ] {
        let (reply_0, reply_1) = graphics::refusal(code);
        assert_eq!(reply_1, 0);
        assert_eq!(
            Dimensions::decode(reply_0, reply_1),
            Err(ReplyError::Refused { word: code.word() })
        );
        assert_eq!(
            graphics::acknowledged(reply_0, reply_1),
            Err(ReplyError::Refused { word: code.word() })
        );
    }
}

/// **An acknowledgment is both words zero**, a refusal, or broken.
#[test]
fn an_acknowledgment_is_zero_or_a_refusal() {
    assert_eq!(graphics::acknowledged(0, 0), Ok(()));
    for bit in 0..63 {
        assert_eq!(
            graphics::acknowledged(1 << bit, 0),
            Err(ReplyError::ReservedBitsSet {
                word_0: 1 << bit,
                word_1: 0
            })
        );
    }
    for bit in 0..64 {
        assert_eq!(
            graphics::acknowledged(0, 1 << bit),
            Err(ReplyError::ReservedBitsSet {
                word_0: 0,
                word_1: 1 << bit
            })
        );
    }
    let (reply_0, _) = graphics::refusal(Code::InvalidInput);
    assert_eq!(
        graphics::acknowledged(reply_0, 5),
        Err(ReplyError::ReservedBitsSet {
            word_0: 0,
            word_1: 5
        })
    );
}

/// **A pixel built from the three shifts is `0x00RRGGBB`**, and in memory blue, green, red, zero.
#[test]
fn a_pixel_is_red_green_blue_from_the_top() {
    let pixel: u32 =
        0x12 << graphics::RED_SHIFT | 0x34 << graphics::GREEN_SHIFT | 0x56 << graphics::BLUE_SHIFT;
    assert_eq!(pixel, 0x0012_3456);
    assert_eq!(pixel.to_le_bytes(), [0x56, 0x34, 0x12, 0]);
}

/// **Every error says what was wrong**, naming the number it refused.
#[test]
fn every_error_names_what_it_refused() {
    let messages: Vec<std::string::String> = [
        DecodeError::UnknownOperation {
            operation: Operation::from(9),
        }
        .to_string(),
        DecodeError::ReservedBitsSet {
            word_0: 0x10,
            word_1: 0x20,
        }
        .to_string(),
        DecodeError::Rectangle(RectangleError::Empty {
            width: 0,
            height: 3,
        })
        .to_string(),
        RectangleError::OutOfRange {
            x: 11,
            y: 12,
            width: 13,
            height: 14,
        }
        .to_string(),
        RequestError::CarriesArguments {
            operation: Operation::FLUSH,
        }
        .to_string(),
        DimensionsError::OutOfRange {
            width: 15,
            height: 16,
        }
        .to_string(),
        ReplyError::Refused { word: -277 }.to_string(),
        ReplyError::ReservedBitsSet {
            word_0: 0x30,
            word_1: 0x40,
        }
        .to_string(),
        ReplyError::Dimensions(DimensionsError::OutOfRange {
            width: 17,
            height: 18,
        })
        .to_string(),
    ]
    .into_iter()
    .collect();
    let named = ["9", "0x10", "3", "11", "2", "15", "-277", "0x30", "17"];
    for (message, number) in messages.iter().zip(named) {
        assert!(
            message.contains(number),
            "{message:?} does not name {number}"
        );
    }
    assert!(messages[1].contains("0x20") && messages[7].contains("0x40"));
    assert!(messages[3].contains("12") && messages[3].contains("13") && messages[3].contains("14"));
    assert!(messages[5].contains("16") && messages[8].contains("18"));
}
