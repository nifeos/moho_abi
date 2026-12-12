//! The JH7110 clock and reset interface's tests: the request words and their decoder, the
//! statuses, the bring-up summary, and the pinned identity.

use super::*;

extern crate std;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::jh7110_clock_and_reset::VERSION => 0x0001_0000,
    crate::jh7110_clock_and_reset::INTERFACE_ID => 24,
    crate::OPERATION_SHIFT => 56,
    crate::jh7110_clock_and_reset::Operation::VERSION_QUERY => Operation::from(0u8),
    crate::jh7110_clock_and_reset::Operation::BRING_UP => Operation::from(1u8),
    crate::jh7110_clock_and_reset::Operation::READ_CLOCK => Operation::from(2u8),
    crate::jh7110_clock_and_reset::Operation::READ_RESET => Operation::from(3u8),
    crate::jh7110_clock_and_reset::Operation::SET_RATE => Operation::from(4u8),
    crate::jh7110_clock_and_reset::Status::DONE => Status::from(0u64),
    crate::jh7110_clock_and_reset::Status::UNKNOWN_DEVICE => Status::from(1u64),
    crate::jh7110_clock_and_reset::Status::UNKNOWN_OPERATION => Status::from(2u64),
    crate::jh7110_clock_and_reset::Status::CLOCK_NOT_RUNNING => Status::from(3u64),
    crate::jh7110_clock_and_reset::Status::RESET_HELD => Status::from(4u64),
    crate::jh7110_clock_and_reset::Status::INDEX_OUT_OF_RANGE => Status::from(5u64),
    crate::jh7110_clock_and_reset::Status::NO_RATED_CLOCK => Status::from(6u64),
    crate::jh7110_clock_and_reset::Status::NO_RATE_AT_OR_BELOW => Status::from(7u64),
    crate::jh7110_clock_and_reset::Status::MALFORMED_REQUEST => Status::from(8u64),
}

/// Every opcode the interface defines, in one place: a list repeated per property will one day be
/// missing an entry in exactly the property that would have caught it.
const OPERATIONS: &[Operation] = &[
    Operation::VERSION_QUERY,
    Operation::BRING_UP,
    Operation::READ_CLOCK,
    Operation::READ_RESET,
    Operation::SET_RATE,
];

/// Every status the interface defines, in number order.
const STATUSES: &[Status] = &[
    Status::DONE,
    Status::UNKNOWN_DEVICE,
    Status::UNKNOWN_OPERATION,
    Status::CLOCK_NOT_RUNNING,
    Status::RESET_HELD,
    Status::INDEX_OUT_OF_RANGE,
    Status::NO_RATED_CLOCK,
    Status::NO_RATE_AT_OR_BELOW,
    Status::MALFORMED_REQUEST,
];

#[test]
fn the_operation_sits_in_bits_63_to_56_and_the_index_in_bits_7_to_0() {
    assert_eq!(
        request(Operation::READ_RESET, 0xab),
        Ok(0x0300_0000_0000_00ab)
    );
    for &each in OPERATIONS {
        let index_value = if each.takes_index() { 0xff } else { 0 };
        let word = request(each, index_value).unwrap();
        assert_eq!(operation(word), each);
        assert_eq!(index(word), index_value);
    }
    // The extractors read their fields whatever the reserved bits hold; the decoder refuses them.
    assert_eq!(index(0x0200_ffff_ffff_ff05), 5);
    assert_eq!(operation(0x0200_ffff_ffff_ff05), Operation::READ_CLOCK);
    assert!(Request::decode(0x0200_ffff_ffff_ff05, 0).is_err());
}

#[test]
fn request_refuses_an_unknown_operation_and_an_index_no_operation_reads() {
    for opcode in [5u8, 0x7f, 0xff] {
        let unknown = Operation::from(opcode);
        assert_eq!(
            request(unknown, 0),
            Err(RequestError::UnknownOperation { operation: unknown })
        );
    }
    for each in [
        Operation::VERSION_QUERY,
        Operation::BRING_UP,
        Operation::SET_RATE,
    ] {
        assert!(request(each, 0).is_ok());
        assert_eq!(
            request(each, 1),
            Err(RequestError::IndexNotRead { operation: each })
        );
    }
}

#[test]
fn every_request_decodes_to_what_was_built() {
    let built = |each, index_value| request(each, index_value).unwrap();
    assert_eq!(
        Request::decode(built(Operation::VERSION_QUERY, 0), 0),
        Ok(Request::VersionQuery)
    );
    assert_eq!(
        Request::decode(built(Operation::BRING_UP, 0), 0),
        Ok(Request::BringUp)
    );
    assert_eq!(
        Request::decode(built(Operation::READ_CLOCK, 0xff), 0),
        Ok(Request::ReadClock { index: 0xff })
    );
    assert_eq!(
        Request::decode(built(Operation::READ_RESET, 3), 0),
        Ok(Request::ReadReset { index: 3 })
    );
    assert_eq!(
        Request::decode(built(Operation::SET_RATE, 0), u64::MAX),
        Ok(Request::SetRate {
            most_hertz: u64::MAX
        })
    );
    // An empty pair of words asks for versions and changes nothing.
    assert_eq!(Request::decode(0, 0), Ok(Request::VersionQuery));
}

/// The decoder refuses an opcode the interface does not define before it looks at anything else,
/// so an unknown request is never answered as if it were a known one.
#[test]
fn an_unknown_opcode_is_refused_first() {
    for opcode in [5u8, 0x7f, 0xff] {
        let unknown = Operation::from(opcode);
        let refusal = Request::decode((opcode as u64) << OPERATION_SHIFT | 0xffff, u64::MAX);
        assert_eq!(
            refusal,
            Err(DecodeError::UnknownOperation { operation: unknown })
        );
        assert_eq!(refusal.unwrap_err().status(), Status::UNKNOWN_OPERATION);
    }
}

#[test]
fn a_request_may_set_only_the_bits_its_operation_defines() {
    // Each of bits 55:8 alone makes a word malformed, whatever the operation.
    for bit in 8..56 {
        for &each in OPERATIONS {
            let word = request(each, 0).unwrap() | 1 << bit;
            assert_eq!(
                Request::decode(word, 0),
                Err(DecodeError::ReservedBitsSet {
                    first_word: 1 << bit,
                    second_word: 0
                }),
                "bit {bit}"
            );
        }
    }
    // The index belongs to the two reads alone.
    for each in [
        Operation::VERSION_QUERY,
        Operation::BRING_UP,
        Operation::SET_RATE,
    ] {
        let refusal = Request::decode(request(each, 0).unwrap() | 0x80, 0);
        assert_eq!(
            refusal,
            Err(DecodeError::ReservedBitsSet {
                first_word: 0x80,
                second_word: 0
            })
        );
        assert_eq!(refusal.unwrap_err().status(), Status::MALFORMED_REQUEST);
    }
    // Word 1 belongs to set rate alone.
    for each in [
        Operation::VERSION_QUERY,
        Operation::BRING_UP,
        Operation::READ_CLOCK,
        Operation::READ_RESET,
    ] {
        assert_eq!(
            Request::decode(request(each, 0).unwrap(), 1 << 63),
            Err(DecodeError::ReservedBitsSet {
                first_word: 0,
                second_word: 1 << 63
            })
        );
    }
    assert!(Request::decode(request(Operation::SET_RATE, 0).unwrap(), 0).is_ok());
}

#[test]
fn opcodes_and_statuses_are_distinct() {
    for (i, a) in OPERATIONS.iter().enumerate() {
        for b in &OPERATIONS[i + 1..] {
            assert_ne!(a, b, "two opcodes share a number");
        }
    }
    for (number, &status) in STATUSES.iter().enumerate() {
        assert_eq!(u64::from(status), number as u64);
    }
}

#[test]
fn an_operation_converts_to_its_opcode_both_ways() {
    for opcode in [0u8, 1, 4, 0x80, 0xff] {
        let each = Operation::from(opcode);
        assert_eq!(u8::from(each), opcode);
        assert_eq!(u64::from(each), opcode as u64);
    }
}

#[test]
fn a_kernel_error_is_no_status() {
    for error in 1..=16i64 {
        let word = Status::from((-error) as u64);
        assert!(!STATUSES.contains(&word));
    }
}

#[test]
fn the_summary_fields_sit_where_their_documentation_puts_them() {
    let word = |summary: Summary| summary.word();
    let one = |field: fn(&mut Summary)| {
        let mut summary = Summary::default();
        field(&mut summary);
        word(summary)
    };
    assert_eq!(one(|s| s.clocks_in_plan = 0xff), 0xff);
    assert_eq!(one(|s| s.clocks_running = 0xff), 0xff << 8);
    assert_eq!(one(|s| s.resets_in_plan = 0xff), 0xff << 16);
    assert_eq!(one(|s| s.resets_released = 0xff), 0xff << 24);
    assert_eq!(one(|s| s.already_up = true), 1 << 32);
    assert_eq!(one(|s| s.refused = 0xff), 0xff << 40);
}

#[test]
fn a_summary_round_trips_and_a_stray_bit_is_refused() {
    let summary = Summary {
        clocks_in_plan: 3,
        clocks_running: 2,
        resets_in_plan: 1,
        resets_released: 0,
        already_up: true,
        refused: 4,
    };
    assert_eq!(Summary::decode(summary.word()), Ok(summary));
    for stray in (33..40).chain(48..64) {
        assert_eq!(
            Summary::decode(summary.word() | 1 << stray),
            Err(SummaryError::ReservedBitsSet { bits: 1 << stray }),
            "bit {stray}"
        );
    }
}

#[test]
fn a_gated_clock_outranks_a_held_reset() {
    let up = Summary {
        clocks_in_plan: 2,
        clocks_running: 2,
        resets_in_plan: 1,
        resets_released: 1,
        ..Summary::default()
    };
    assert_eq!(up.status(), Status::DONE);
    let held = Summary {
        resets_released: 0,
        ..up
    };
    assert_eq!(held.status(), Status::RESET_HELD);
    let gated = Summary {
        clocks_running: 1,
        resets_released: 0,
        ..up
    };
    assert_eq!(gated.status(), Status::CLOCK_NOT_RUNNING);
    // A refused step is counted, and changes no status.
    assert_eq!(Summary { refused: 3, ..up }.status(), Status::DONE);
}

#[test]
fn every_error_says_what_it_refused() {
    let message = |error: &dyn core::error::Error| std::format!("{error}");
    assert!(
        message(&RequestError::IndexNotRead {
            operation: Operation::BRING_UP
        })
        .contains("operation 1")
    );
    assert!(
        message(&RequestError::UnknownOperation {
            operation: Operation::from(9u8)
        })
        .contains("operation 9")
    );
    assert!(
        message(&DecodeError::UnknownOperation {
            operation: Operation::from(7u8)
        })
        .contains("operation 7")
    );
    assert!(
        message(&DecodeError::ReservedBitsSet {
            first_word: 0x100,
            second_word: 0
        })
        .contains("0x100")
    );
    assert!(message(&SummaryError::ReservedBitsSet { bits: 1 << 63 }).contains("0x8000"));
}
