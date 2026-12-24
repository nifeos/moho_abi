use super::{
    DecodeError, Operation, ReplyError, Request, RequestError, control_page, input_ring,
    window_list,
};
use crate::compositor;
use crate::service_error::Code;

extern crate std;
use std::string::ToString;
use std::vec::Vec;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`](super::VERSION) covers them and the crate's does
    /// not. A drifted opcode makes a compositor wait where a client meant to paint; a drifted
    /// offset makes one side read another field. `every_public_number_is_pinned` reads this
    /// module's public constants against the `PINS` this list makes, so one added without its pin
    /// fails there.
    crate::compositor::INTERFACE_ID => 31,
    crate::compositor::VERSION => 0x0001_0000,
    crate::OPERATION_SHIFT => 56,
    crate::compositor::Operation::VERSION_QUERY => Operation::from(0u8),
    crate::compositor::Operation::HELLO => Operation::from(1u8),
    crate::compositor::Operation::COMMIT => Operation::from(2u8),
    crate::compositor::control_page::MAGIC => *b"COMPCTL1",
    crate::compositor::control_page::MAGIC_OFFSET_BYTES => 0,
    crate::compositor::control_page::WINDOW_OFFSET_BYTES => 8,
    crate::compositor::control_page::WIDTH_OFFSET_BYTES => 12,
    crate::compositor::control_page::HEIGHT_OFFSET_BYTES => 16,
    crate::compositor::control_page::OUTCOME_OFFSET_BYTES => 20,
    crate::compositor::control_page::ACKNOWLEDGED_OFFSET_BYTES => 24,
    crate::compositor::control_page::SEQUENCE_OFFSET_BYTES => 64,
    crate::compositor::control_page::DAMAGE_X_OFFSET_BYTES => 68,
    crate::compositor::control_page::DAMAGE_Y_OFFSET_BYTES => 72,
    crate::compositor::control_page::DAMAGE_WIDTH_OFFSET_BYTES => 76,
    crate::compositor::control_page::DAMAGE_HEIGHT_OFFSET_BYTES => 80,
    crate::compositor::control_page::DAMAGE_WHOLE => 0,
    crate::compositor::control_page::DAMAGE_CLIPPED => 1,
    crate::compositor::window_list::MAGIC => *b"WINLIST1",
    crate::compositor::window_list::MAGIC_OFFSET_BYTES => 0,
    crate::compositor::window_list::COUNT_OFFSET_BYTES => 8,
    crate::compositor::window_list::FOCUSED_OFFSET_BYTES => 12,
    crate::compositor::window_list::RECORDS_OFFSET_BYTES => 16,
    crate::compositor::window_list::RECORD_SIZE_BYTES => 16,
    crate::compositor::window_list::RECORD_X_OFFSET_BYTES => 0,
    crate::compositor::window_list::RECORD_Y_OFFSET_BYTES => 4,
    crate::compositor::window_list::RECORD_WIDTH_OFFSET_BYTES => 8,
    crate::compositor::window_list::RECORD_HEIGHT_OFFSET_BYTES => 12,
    crate::compositor::window_list::MAXIMUM_WINDOWS => 255,
    crate::compositor::input_ring::CONSUMED_OFFSET_BYTES => 0,
    crate::compositor::input_ring::PRODUCED_OFFSET_BYTES => 4,
    crate::compositor::input_ring::RING_OFFSET_BYTES => 8,
    crate::compositor::input_ring::CAPACITY_BYTES => 256,
    crate::compositor::input_ring::BYTES_WAITING => 1,
}

/// The first word of `opcode` with `low` below it, written from the table and not from the
/// builders.
fn word(opcode: u64, low: u64) -> u64 {
    opcode << 56 | low
}

/// **Each request's word sits where the table says**, and decodes to its request.
#[test]
fn the_words_sit_where_the_documentation_says() {
    for (operation, opcode, request) in [
        (Operation::VERSION_QUERY, 0, Request::VersionQuery),
        (Operation::HELLO, 1, Request::Hello),
        (Operation::COMMIT, 2, Request::Commit),
    ] {
        assert_eq!(compositor::bare(operation), Ok(word(opcode, 0)));
        assert_eq!(Request::decode(word(opcode, 0), 0), Ok(request));
    }
    assert_eq!(u8::from(Operation::COMMIT), 2);
}

/// **Every opcode past 2 is unknown**, whatever the rest of the words hold, is refused by the
/// builder, and is answered with [`Code::UnknownOperation`].
#[test]
fn every_opcode_past_two_is_unknown() {
    for opcode in 3..=0xff_u8 {
        let operation = Operation::from(opcode);
        assert_eq!(
            compositor::bare(operation),
            Err(RequestError::UnknownOperation { operation })
        );
        for (low, argument_word) in [(0, 0), (u64::MAX >> 8, u64::MAX)] {
            let error = Request::decode(word(u64::from(opcode), low), argument_word).unwrap_err();
            assert_eq!(error, DecodeError::UnknownOperation { operation });
            assert_eq!(error.code(), Code::UnknownOperation);
        }
    }
}

/// **Each reserved bit of both words is refused on its own**, with the bit named.
#[test]
fn every_reserved_bit_is_refused() {
    for opcode in 0..=2 {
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
        for bit in 0..64 {
            assert_eq!(
                Request::decode(word(opcode, 0), 1 << bit),
                Err(DecodeError::ReservedBitsSet {
                    word_0: 0,
                    word_1: 1 << bit
                }),
                "opcode {opcode}, second word bit {bit}"
            );
        }
    }
}

/// **An acknowledgment is both words zero**, a refusal, or broken.
#[test]
fn an_acknowledgment_is_zero_or_a_refusal() {
    assert_eq!(compositor::acknowledged(0, 0), Ok(()));
    for code in [
        Code::UnknownOperation,
        Code::InvalidInput,
        Code::InputOutputError,
    ] {
        let (reply_0, reply_1) = compositor::refusal(code);
        assert_eq!((reply_0, reply_1), (code.word() as u64, 0));
        assert_eq!(
            compositor::acknowledged(reply_0, reply_1),
            Err(ReplyError::Refused { word: code.word() })
        );
    }
    for bit in 0..63 {
        assert_eq!(
            compositor::acknowledged(1 << bit, 0),
            Err(ReplyError::ReservedBitsSet {
                word_0: 1 << bit,
                word_1: 0
            })
        );
    }
    for bit in 0..64 {
        assert_eq!(
            compositor::acknowledged(0, 1 << bit),
            Err(ReplyError::ReservedBitsSet {
                word_0: 0,
                word_1: 1 << bit
            })
        );
    }
    let (reply_0, _) = compositor::refusal(Code::InvalidInput);
    assert_eq!(
        compositor::acknowledged(reply_0, 5),
        Err(ReplyError::ReservedBitsSet {
            word_0: 0,
            word_1: 5
        })
    );
}

/// The fields of a page as (offset, size) spans, each after the one before and inside 4,096 bytes.
fn assert_apart_and_inside_a_page(spans: &[(usize, usize)]) {
    for pair in spans.windows(2) {
        assert!(pair[0].0 + pair[0].1 <= pair[1].0, "{pair:?} overlap");
    }
    let (offset, size) = spans[spans.len() - 1];
    assert!(offset + size <= 4_096);
}

/// **The fields of each page do not overlap and end inside 4,096 bytes.**
#[test]
fn the_fields_of_each_page_do_not_overlap() {
    assert_apart_and_inside_a_page(&[
        (control_page::MAGIC_OFFSET_BYTES, control_page::MAGIC.len()),
        (control_page::WINDOW_OFFSET_BYTES, 4),
        (control_page::WIDTH_OFFSET_BYTES, 4),
        (control_page::HEIGHT_OFFSET_BYTES, 4),
        (control_page::OUTCOME_OFFSET_BYTES, 4),
        (control_page::ACKNOWLEDGED_OFFSET_BYTES, 4),
        (control_page::SEQUENCE_OFFSET_BYTES, 4),
        (control_page::DAMAGE_X_OFFSET_BYTES, 4),
        (control_page::DAMAGE_Y_OFFSET_BYTES, 4),
        (control_page::DAMAGE_WIDTH_OFFSET_BYTES, 4),
        (control_page::DAMAGE_HEIGHT_OFFSET_BYTES, 4),
    ]);
    assert_apart_and_inside_a_page(&[
        (window_list::MAGIC_OFFSET_BYTES, window_list::MAGIC.len()),
        (window_list::COUNT_OFFSET_BYTES, 4),
        (window_list::FOCUSED_OFFSET_BYTES, 4),
        (
            window_list::RECORDS_OFFSET_BYTES,
            window_list::RECORD_SIZE_BYTES,
        ),
    ]);
    assert_apart_and_inside_a_page(&[
        (window_list::RECORD_X_OFFSET_BYTES, 4),
        (window_list::RECORD_Y_OFFSET_BYTES, 4),
        (window_list::RECORD_WIDTH_OFFSET_BYTES, 4),
        (window_list::RECORD_HEIGHT_OFFSET_BYTES, 4),
    ]);
    const { assert!(window_list::RECORD_HEIGHT_OFFSET_BYTES + 4 <= window_list::RECORD_SIZE_BYTES) };
    assert_apart_and_inside_a_page(&[
        (input_ring::CONSUMED_OFFSET_BYTES, 4),
        (input_ring::PRODUCED_OFFSET_BYTES, 4),
        (input_ring::RING_OFFSET_BYTES, input_ring::CAPACITY_BYTES),
    ]);
}

/// **The last window record ends inside the page, and one more would not.**
#[test]
fn the_page_holds_255_window_records_and_no_more() {
    let end = |records: usize| 16 + records * 16;
    let records = window_list::MAXIMUM_WINDOWS as usize;
    assert_eq!(
        window_list::RECORDS_OFFSET_BYTES + records * window_list::RECORD_SIZE_BYTES,
        end(records)
    );
    assert!(end(records) <= 4_096);
    assert!(end(records + 1) > 4_096);
}

/// **The unread bytes of a ring**: none, all, one too many, and counts that wrap.
#[test]
fn the_unread_bytes_are_at_most_the_ring() {
    for (consumed, produced, expected) in [
        (0, 0, (0, 0)),
        (7, 7, (7, 0)),
        (7, 10, (7, 3)),
        (7, 263, (7, 256)),
        (7, 264, (8, 256)),
        (u32::MAX - 1, 3, (u32::MAX - 1, 5)),
        (u32::MAX - 300, 10, (u32::MAX - 245, 256)),
        (u32::MAX - 9, 246, (u32::MAX - 9, 256)),
    ] {
        assert_eq!(
            input_ring::unread(consumed, produced),
            expected,
            "consumed {consumed}, produced {produced}"
        );
    }
}

/// **The byte of a count sits in the ring.**
#[test]
fn a_count_has_its_byte_in_the_ring() {
    for (count, offset) in [(0, 8), (1, 9), (255, 263), (256, 8), (u32::MAX, 263)] {
        assert_eq!(
            input_ring::byte_offset_bytes(count),
            offset,
            "count {count}"
        );
    }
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
        RequestError::UnknownOperation {
            operation: Operation::from(11),
        }
        .to_string(),
        ReplyError::Refused { word: -277 }.to_string(),
        ReplyError::ReservedBitsSet {
            word_0: 0x30,
            word_1: 0x40,
        }
        .to_string(),
    ]
    .into_iter()
    .collect();
    let named = ["9", "0x10", "11", "-277", "0x30"];
    for (message, number) in messages.iter().zip(named) {
        assert!(
            message.contains(number),
            "{message:?} does not name {number}"
        );
    }
    assert!(messages[1].contains("0x20") && messages[4].contains("0x40"));
}
