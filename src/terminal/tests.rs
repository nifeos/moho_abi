use super::{
    Badge, Control, DecodeError, Note, Operation, ReplyFlags, Request, RequestError, StartFlags,
};
use crate::service_error::Code;
use crate::terminal as proto;

extern crate std;
use std::format;
use std::string::ToString;

/// Every operation the contract defines, with the least and the greatest count it takes, written
/// from the documentation rather than from the crate's own table.
const DEFINED: [(u8, u64, u64); 11] = [
    (0, 0, 0),
    (1, 0, 0xffff_ffff),
    (2, 0, 0xffff_ffff),
    (3, 1, 8),
    (4, 0, 0),
    (5, 1, 8),
    (6, 0, 1),
    (7, 0, 0),
    (8, 0, 0),
    (9, 0, 0),
    (10, 0, 0),
];

/// `ReplyFlags::RETRY` is distinguishable from every other read reply, in both shapes: a line
/// reply of length zero with no flags is an empty line, and a raw reply always carries 1 to 8
/// bytes. A bit the contract does not define leaves the answer as it was.
#[test]
fn a_retry_is_never_mistaken_for_data() {
    let retry = u64::from(ReplyFlags::RETRY);
    assert!(proto::is_retry(0, retry));
    assert!(
        proto::is_retry(0, retry | 1 << 40),
        "an unknown bit is ignored"
    );
    assert!(!proto::is_retry(0, 0), "an empty line is not a retry");
    assert!(!proto::is_retry(0, u64::from(ReplyFlags::INTERRUPTED)));
    assert!(
        !proto::is_retry(1, retry),
        "a one-byte raw read of 0x04 is data"
    );
    assert!(!proto::is_retry(u64::MAX, retry));
}

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A drifted
    /// number reassigns another operation's traffic or makes an interrupted read look like a
    /// normal empty line. `every_public_number_is_pinned` reads this module's public constants
    /// against the `PINS` this list makes, so one added without its pin fails there.
    crate::terminal::INTERFACE_ID => 25,
    crate::terminal::VERSION => 0x0002_0000,
    crate::OPERATION_SHIFT => 56,
    crate::terminal::MAXIMUM_REGISTER_BYTES => 8,
    crate::terminal::QUIESCED => 0x5155_4954,
    crate::terminal::Operation::WRITE => Operation::from(1u8),
    crate::terminal::Operation::READ_LINE => Operation::from(2u8),
    crate::terminal::Operation::BYTES => Operation::from(3u8),
    crate::terminal::Operation::INTERRUPT_COUNT => Operation::from(4u8),
    crate::terminal::Operation::PRINT => Operation::from(5u8),
    crate::terminal::Operation::RAW_MODE => Operation::from(6u8),
    crate::terminal::Operation::READ_RAW => Operation::from(7u8),
    crate::terminal::Operation::QUIESCE => Operation::from(8u8),
    crate::terminal::Operation::SUSPEND_COUNT => Operation::from(9u8),
    crate::terminal::Operation::READ_LINE_BYTES => Operation::from(10u8),
    crate::terminal::Operation::VERSION_QUERY => Operation::from(0u8),
    crate::terminal::Badge::UNBADGED => Badge::from(0u64),
    crate::terminal::Badge::RAW_ONLY => Badge::from(1u64),
    crate::terminal::Badge::STDIN => Badge::from(2u64),
    crate::terminal::Badge::SUPERVISOR => Badge::from(3u64),
    crate::terminal::ReplyFlags::EOF => ReplyFlags::from(1u64),
    crate::terminal::ReplyFlags::INTERRUPTED => ReplyFlags::from(2u64),
    crate::terminal::ReplyFlags::RETRY => ReplyFlags::from(4u64),
    crate::terminal::Control::RESUME => Control::from(1u64),
    crate::terminal::Control::QUIT => Control::from(2u64),
    crate::terminal::Control::HANDOFF => Control::from(3u64),
    crate::terminal::StartFlags::HANDOFF => StartFlags::from(1u64),
    crate::terminal::StartFlags::ABSORB => StartFlags::from(2u64),
    crate::terminal::Note::ABSORBED => Note::from(1u64),
    crate::terminal::Note::NOT_ABSORBED => Note::from(2u64),
    crate::terminal::Note::WRITTEN => Note::from(3u64),
    crate::terminal::Note::NOT_WRITTEN => Note::from(4u64),
}

/// The numbers convert to and from their words, and a number the contract does not define survives.
#[test]
fn the_wire_values_convert_to_and_from_their_words() {
    for number in 0..=10u8 {
        let operation = Operation::from(number);
        assert_eq!(u8::from(operation), number);
        assert_eq!(u64::from(operation), u64::from(number));
    }
    assert_eq!(u64::from(Operation::from(0xff)), 0xff);
    for (badge, number) in [
        (Badge::UNBADGED, 0),
        (Badge::RAW_ONLY, 1),
        (Badge::STDIN, 2),
        (Badge::SUPERVISOR, 3),
    ] {
        assert_eq!(u64::from(badge), number);
        assert_eq!(Badge::from(number), badge);
    }
    for (control, number) in [
        (Control::RESUME, 1),
        (Control::QUIT, 2),
        (Control::HANDOFF, 3),
    ] {
        assert_eq!(u64::from(control), number);
    }
    for (note, number) in [
        (Note::ABSORBED, 1),
        (Note::NOT_ABSORBED, 2),
        (Note::WRITTEN, 3),
        (Note::NOT_WRITTEN, 4),
    ] {
        assert_eq!(u64::from(note), number);
    }
    assert_eq!(Control::from(3), Control::HANDOFF);
    assert_eq!(Note::from(4), Note::NOT_WRITTEN);
    assert_eq!(ReplyFlags::from(4), ReplyFlags::RETRY);
}

/// The two start bits are the two lowest bits, one each, and `contains` reads each alone.
#[test]
fn the_two_start_bits_are_distinct_low_bits() {
    assert_eq!(u64::from(StartFlags::HANDOFF), 1);
    assert_eq!(u64::from(StartFlags::ABSORB), 2);
    let both = StartFlags::from(3);
    assert!(both.contains(StartFlags::HANDOFF) && both.contains(StartFlags::ABSORB));
    assert!(!StartFlags::from(1).contains(StartFlags::ABSORB));
    assert!(!StartFlags::from(2).contains(StartFlags::HANDOFF));
    assert!(!StartFlags::from(0).contains(StartFlags::from(3)));
    assert!(StartFlags::from(1 << 9).contains(StartFlags::from(0)));
    assert!(ReplyFlags::from(0b111).contains(ReplyFlags::from(0b101)));
    assert!(!ReplyFlags::from(0b100).contains(ReplyFlags::from(0b101)));
}

/// **Only the supervisor's badge admits a quiesce, and it admits nothing else but the version
/// query.** An unbadged copy
/// is what the shell, the login program and the input driver hold; a quiesce honored from one of
/// them stops the terminal until a supervisor that never asked says `Control::RESUME`, which is
/// never.
#[test]
fn only_the_supervisor_badge_admits_a_quiesce() {
    for badge in [0, 1, 2, 4, u64::MAX] {
        assert!(
            !proto::admits(Badge::from(badge), Operation::QUIESCE),
            "badge {badge} admitted the quiesce"
        );
    }
    assert!(proto::admits(Badge::SUPERVISOR, Operation::QUIESCE));
    for number in 0..=u8::MAX {
        let operation = Operation::from(number);
        if operation != Operation::QUIESCE && operation != Operation::VERSION_QUERY {
            assert!(
                !proto::admits(Badge::SUPERVISOR, operation),
                "the supervisor's badge admitted operation {number}"
            );
        }
    }
}

/// The unbadged surface is exactly the client operations, an allowlist like every other badge's,
/// and the two badged client surfaces are exactly what their constants say; any other badge is
/// served nothing.
#[test]
fn each_badge_admits_exactly_its_surface() {
    for number in 0..=u8::MAX {
        let operation = Operation::from(number);
        assert_eq!(
            proto::admits(Badge::UNBADGED, operation),
            matches!(number, 0..=7 | 9),
            "the unbadged surface on operation {number}"
        );
        assert_eq!(
            proto::admits(Badge::RAW_ONLY, operation),
            matches!(number, 0 | 6 | 7),
            "the raw-only badge on operation {number}"
        );
        assert_eq!(
            proto::admits(Badge::STDIN, operation),
            matches!(number, 0 | 10),
            "the stdin badge on operation {number}"
        );
        assert!(!proto::admits(Badge::from(4), operation));
    }
}

/// `request` builds a word for exactly the counts each operation takes, at both ends of each
/// range and one past them where a `usize` holds that count, and `Request::decode` reads that word
/// back.
#[test]
fn a_request_is_built_exactly_for_the_counts_its_operation_takes() {
    for (number, least, greatest) in DEFINED {
        let operation = Operation::from(number);
        for count in [least, greatest] {
            let word = proto::request(operation, count as usize).unwrap();
            assert_eq!(word, u64::from(number) << 56 | count);
            assert_eq!(proto::operation(word), operation);
            assert_eq!(proto::len(word), count as usize);
            let decoded = Request::decode(word).unwrap();
            assert_eq!(
                (decoded.operation, decoded.count),
                (operation, count as usize)
            );
        }
        let mut outside = std::vec![];
        // No `usize` holds a count past `u32::MAX` on a 32-bit pointer, so that one outside
        // value is skipped there.
        if let Some(count) = greatest
            .checked_add(1)
            .and_then(|count| usize::try_from(count).ok())
        {
            outside.push(count);
        }
        if least > 0 {
            outside.push(least as usize - 1);
        }
        for count in outside {
            assert_eq!(
                proto::request(operation, count),
                Err(RequestError::CountOutOfRange { operation, count })
            );
        }
    }
    for number in [11, 0xff] {
        let operation = Operation::from(number);
        assert_eq!(
            proto::request(operation, 0),
            Err(RequestError::UnknownOperation { operation })
        );
    }
}

/// A first word with any reserved bit (55:32) set is refused, each bit alone and all together,
/// before its count is read. An operation the contract does not define is refused first.
#[test]
fn a_reserved_bit_is_refused() {
    for word in [
        proto::request(Operation::WRITE, 0).unwrap(),
        proto::request(Operation::WRITE, 0xffff_ffff).unwrap(),
    ] {
        for bit in 32..56 {
            assert_eq!(
                Request::decode(word | 1 << bit),
                Err(DecodeError::ReservedBitsSet {
                    reserved_bits: 1 << bit
                }),
                "bit {bit} is reserved"
            );
        }
        assert_eq!(
            Request::decode(word | 0x00ff_ffff_0000_0000),
            Err(DecodeError::ReservedBitsSet {
                reserved_bits: 0x00ff_ffff_0000_0000
            })
        );
    }
}

/// A word with no reserved bit set and an operation the contract does not define is refused as
/// such, and a defined operation with a count outside its range is refused with both.
#[test]
fn an_unknown_operation_and_a_count_out_of_range_are_refused() {
    assert_eq!(
        Request::decode(11 << 56),
        Err(DecodeError::UnknownOperation {
            operation: Operation::from(11)
        })
    );
    assert_eq!(
        Request::decode(0),
        Ok(Request {
            operation: Operation::VERSION_QUERY,
            count: 0
        })
    );
    assert_eq!(
        Request::decode(1),
        Err(DecodeError::CountOutOfRange {
            operation: Operation::VERSION_QUERY,
            count: 1
        })
    );
    assert_eq!(
        Request::decode(3 << 56 | 9),
        Err(DecodeError::CountOutOfRange {
            operation: Operation::BYTES,
            count: 9
        })
    );
    assert_eq!(
        Request::decode(6 << 56 | 2),
        Err(DecodeError::CountOutOfRange {
            operation: Operation::RAW_MODE,
            count: 2
        })
    );
}

/// **A refusal answers with the code of its cause**, and the operation is checked before a
/// reserved bit, so a word that is wrong twice names the operation.
#[test]
fn each_refusal_names_its_code() {
    assert_eq!(
        Request::decode(0xff << 56 | 1 << 40),
        Err(DecodeError::UnknownOperation {
            operation: Operation::from(0xff)
        })
    );
    let refused = |word: u64| Request::decode(word).unwrap_err().code();
    assert_eq!(refused(11 << 56), Code::UnknownOperation);
    assert_eq!(refused(0xff << 56 | 1 << 40), Code::UnknownOperation);
    assert_eq!(refused(1 << 56 | 1 << 40), Code::InvalidInput);
    assert_eq!(refused(3 << 56 | 9), Code::InvalidInput);
    assert_eq!(Code::UnknownOperation.word(), -275);
    assert_eq!(Code::InvalidInput.word(), -265);
    assert_eq!(Code::BadState.word(), -276);
    assert_eq!(Code::Busy.word(), -277);
}

/// Each refusal says what it refused, and an operation prints by name.
#[test]
fn a_refusal_displays_and_an_operation_prints_by_name() {
    assert_eq!(
        DecodeError::ReservedBitsSet {
            reserved_bits: 1 << 32
        }
        .to_string(),
        "the request word sets reserved bits 0x100000000"
    );
    assert_eq!(
        DecodeError::UnknownOperation {
            operation: Operation::from(11)
        }
        .to_string(),
        "the request word carries operation 11, which the terminal contract does not define"
    );
    assert_eq!(
        DecodeError::CountOutOfRange {
            operation: Operation::BYTES,
            count: 9
        }
        .to_string(),
        "the request word carries a count of 9, outside the range Operation::BYTES takes"
    );
    assert_eq!(
        RequestError::UnknownOperation {
            operation: Operation::from(11)
        }
        .to_string(),
        "operation 11 is not one the terminal contract defines"
    );
    assert_eq!(
        RequestError::CountOutOfRange {
            operation: Operation::PRINT,
            count: 0
        }
        .to_string(),
        "a count of 0 is outside the range Operation::PRINT takes"
    );
    let names = [
        "WRITE",
        "READ_LINE",
        "BYTES",
        "INTERRUPT_COUNT",
        "PRINT",
        "RAW_MODE",
        "READ_RAW",
        "QUIESCE",
        "SUSPEND_COUNT",
        "READ_LINE_BYTES",
    ];
    for (index, name) in names.iter().enumerate() {
        let operation = Operation::from(index as u8 + 1);
        assert_eq!(operation.name(), Some(*name));
        assert_eq!(format!("{operation:?}"), format!("Operation::{name}"));
    }
    assert_eq!(Operation::from(0).name(), Some("VERSION_QUERY"));
    assert_eq!(Operation::from(11).name(), None);
    assert_eq!(format!("{:?}", Operation::from(11)), "Operation(11)");
    let error: &dyn core::error::Error = &DecodeError::UnknownOperation {
        operation: Operation::from(11),
    };
    assert!(error.source().is_none());
}

/// `pack_bytes` takes at most eight bytes, little-endian, and `unpack_bytes` gives back exactly
/// the count asked for, with the rest zero, and refuses a count no word can hold.
#[test]
fn bytes_pack_and_unpack_through_one_word() {
    assert_eq!(proto::pack_bytes(b""), (0, 0));
    assert_eq!(proto::pack_bytes(b"\x01\x02"), (0x0201, 2));
    assert_eq!(
        proto::pack_bytes(b"abcdefgh"),
        (u64::from_le_bytes(*b"abcdefgh"), 8)
    );
    assert_eq!(
        proto::pack_bytes(b"abcdefghi"),
        (u64::from_le_bytes(*b"abcdefgh"), 8)
    );

    let word = u64::from_le_bytes(*b"abcdefgh");
    assert_eq!(proto::unpack_bytes(word, 0), Some([0; 8]));
    assert_eq!(proto::unpack_bytes(word, 1), Some(*b"a\0\0\0\0\0\0\0"));
    assert_eq!(proto::unpack_bytes(word, 7), Some(*b"abcdefg\0"));
    assert_eq!(proto::unpack_bytes(word, 8), Some(*b"abcdefgh"));
    assert_eq!(proto::unpack_bytes(word, 9), None);
    assert_eq!(proto::unpack_bytes(word, usize::MAX), None);
    assert_eq!(proto::MAXIMUM_REGISTER_BYTES, 8);
}
