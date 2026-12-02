//! The byte-sink framing's tests: the round trips through the wire words, every refusal of the
//! decoder, the severity and kind fields, the send classifier, and the pinned identity.

extern crate std;

use super::*;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::byte_sink::INTERFACE_ID => 6,
    crate::byte_sink::VERSION => 0x0001_0000,
    crate::byte_sink::OPERATION_SHIFT => 56,
    crate::byte_sink::Operation::BYTES => Operation::from(0u8),
    crate::byte_sink::Operation::END_OF_STREAM => Operation::from(1u8),
    crate::byte_sink::MAXIMUM_INLINE_BYTES => 16,
    crate::byte_sink::GONE => -11,
    crate::byte_sink::SEVERITY_SHIFT => 32,
    crate::byte_sink::Severity::Emergency as i128 => 0,
    crate::byte_sink::Severity::Alert as i128 => 1,
    crate::byte_sink::Severity::Critical as i128 => 2,
    crate::byte_sink::Severity::Error as i128 => 3,
    crate::byte_sink::Severity::Warning as i128 => 4,
    crate::byte_sink::Severity::Notice as i128 => 5,
    crate::byte_sink::Severity::Informational as i128 => 6,
    crate::byte_sink::Severity::Debug as i128 => 7,
    crate::byte_sink::KIND_SHIFT => 40,
    crate::byte_sink::Kind::TEXT => Kind::from(0u8),
}

fn decode(words: MessageWords) -> Result<Message, DecodeError> {
    Message::decode(words, &mut [0u8; MAXIMUM_INLINE_BYTES])
}

/// A round trip through the wire words, at the boundaries that matter: a message that fills
/// both words, one that fills neither, and one that straddles them.
#[test]
fn bytes_survive_the_wire_words() {
    for n in 0..=MAXIMUM_INLINE_BYTES {
        let src: [u8; MAXIMUM_INLINE_BYTES] =
            core::array::from_fn(|i| (i as u8).wrapping_mul(37) ^ 0x5a);
        let (words, taken) = pack(&src[..n]);
        assert_eq!(taken, n);
        let mut out = [0u8; MAXIMUM_INLINE_BYTES];
        assert_eq!(Message::decode(words, &mut out), Ok(Message::Bytes(n)));
        assert_eq!(&out[..n], &src[..n]);
    }
}

/// The wire is fixed: the packed words of a known input are the values every sink already
/// decodes, and the opcode and end of stream occupy the bits they always did.
#[test]
fn the_packed_words_of_a_known_input_are_the_wire_values() {
    let (words, taken) = pack(b"0123456789abcdefXYZ");
    assert_eq!(taken, 16);
    assert_eq!(
        words,
        MessageWords::new(16, 0x3736_3534_3332_3130, 0x6665_6463_6261_3938)
    );
    assert_eq!(first_word(Operation::BYTES, 4), 4);
    assert_eq!(end_of_stream(), 1 << 56);
    assert_eq!(
        first_word(Operation::from(0xff), u32::MAX),
        0xff00_0000_ffff_ffff
    );
    assert_eq!(operation(0xab00_0000_0000_0001), Operation::from(0xab));
    assert_eq!(VERSION, 0x0001_0000);
    assert_eq!(INTERFACE_ID, 6);
}

/// The newtypes convert to and from their numbers without changing them.
#[test]
fn the_newtypes_and_the_words_convert_both_ways() {
    for number in [0u8, 1, 2, 0x80, 0xff] {
        assert_eq!(u8::from(Operation::from(number)), number);
        assert_eq!(u64::from(Operation::from(number)), number as u64);
        assert_eq!(u8::from(Kind::from(number)), number);
        assert_eq!(u64::from(Kind::from(number)), number as u64);
    }
    assert_eq!(u8::from(Operation::END_OF_STREAM), 1);
    let words = MessageWords::new(1, 2, 3);
    assert_eq!(<[u64; 3]>::from(words), [1, 2, 3]);
    assert_eq!(MessageWords::from([1, 2, 3]), words);
}

/// A caller handing over more than one message holds gets a full message and an honest count,
/// not a truncated write it cannot detect.
#[test]
fn pack_takes_a_full_message_and_says_so() {
    let src = [7u8; 40];
    let (MessageWords { word_zero, .. }, taken) = pack(&src);
    assert_eq!(taken, MAXIMUM_INLINE_BYTES);
    assert_eq!(len(word_zero), MAXIMUM_INLINE_BYTES);
}

/// `pack_chunks` gives the messages a hand-written `pack` loop gives, the right number of them,
/// and nothing after the last.
#[test]
fn pack_chunks_matches_a_pack_loop_at_every_length() {
    let source: [u8; 3 * MAXIMUM_INLINE_BYTES + 1] =
        core::array::from_fn(|i| (i as u8).wrapping_mul(29) ^ 0x3c);
    for length in 0..=source.len() {
        let mut chunks = pack_chunks(&source[..length]);
        let expected = length.div_ceil(MAXIMUM_INLINE_BYTES);
        assert_eq!(chunks.size_hint(), (expected, Some(expected)));
        let mut rest = &source[..length];
        let mut seen = 0;
        while !rest.is_empty() {
            let (words, taken) = pack(rest);
            rest = &rest[taken..];
            assert_eq!(chunks.next(), Some(words), "length {length}");
            seen += 1;
            assert_eq!(chunks.len(), expected - seen);
        }
        assert_eq!(chunks.next(), None);
        assert_eq!(chunks.next(), None);
    }
}

/// `pack` and `decode` run at compile time, and agree with their run-time answers.
#[test]
fn pack_and_decode_run_in_a_constant() {
    const PACKED: (MessageWords, usize) = pack(b"0123456789abcdefXYZ");
    const DECODED: ([u8; MAXIMUM_INLINE_BYTES], Result<Message, DecodeError>) = {
        let mut out = [0u8; MAXIMUM_INLINE_BYTES];
        let message = Message::decode(PACKED.0, &mut out);
        (out, message)
    };
    assert_eq!(PACKED, pack(b"0123456789abcdefXYZ"));
    assert_eq!(DECODED, (*b"0123456789abcdef", Ok(Message::Bytes(16))));
}

/// With [`Operation::BYTES`] at zero, and no kind or severity set, a bytes message's first word
/// equals its byte count.
#[test]
fn a_bytes_messages_first_word_is_its_length() {
    let (MessageWords { word_zero, .. }, _) = pack(b"abcd");
    assert_eq!(word_zero, 4);
}

/// The severity bits ride beside the count without disturbing it: every sink that reads only
/// [`len`] and [`operation`] (a terminal, a pipe, a file) decodes a severity-carrying message
/// exactly as it decoded one without, and a writer that never set a level reads as "not set",
/// never as emergency.
#[test]
fn severity_rides_beside_the_count_and_unset_is_not_emergency() {
    let (words, _) = pack(b"disk full");
    assert_eq!(severity(words.word_zero), None);
    let marked = with_severity(words.word_zero, Severity::Error);
    assert_eq!(severity(marked), Some(Severity::Error));
    assert_eq!(len(marked), 9);
    assert_eq!(operation(marked), Operation::BYTES);
    assert_eq!(kind(marked), Kind::TEXT);
    let mut out = [0u8; MAXIMUM_INLINE_BYTES];
    assert_eq!(
        Message::decode(
            MessageWords::new(marked, words.word_one, words.word_two),
            &mut out
        ),
        Ok(Message::Bytes(9))
    );
    assert_eq!(&out[..9], b"disk full");
    assert_eq!(
        severity(with_severity(words.word_zero, Severity::Emergency)),
        Some(Severity::Emergency)
    );
    assert_eq!(severity(words.word_zero | (9 << SEVERITY_SHIFT)), None);
}

/// The severity field is frozen: each level has the wire value its syslog level plus one
/// gives, and every level reads back as itself.
#[test]
fn each_severity_has_its_wire_value_and_reads_back() {
    let expected = [
        (Severity::Emergency, 1),
        (Severity::Alert, 2),
        (Severity::Critical, 3),
        (Severity::Error, 4),
        (Severity::Warning, 5),
        (Severity::Notice, 6),
        (Severity::Informational, 7),
        (Severity::Debug, 8),
    ];
    for (level, wire) in expected {
        let word_zero = with_severity(0, level);
        assert_eq!(word_zero >> SEVERITY_SHIFT, wire);
        assert_eq!(severity(word_zero), Some(level));
        assert_eq!(
            decode(MessageWords::new(word_zero, 0, 0)),
            Ok(Message::Bytes(0))
        );
    }
    for field in 9..=0xffu64 {
        assert_eq!(severity(field << SEVERITY_SHIFT), None, "field {field}");
    }
}

/// An end of stream is distinguishable from every byte count, including zero, which is the
/// property that lets one word carry both.
#[test]
fn end_of_stream_is_not_a_byte_count() {
    assert_eq!(
        decode(MessageWords::new(end_of_stream(), 0, 0)),
        Ok(Message::EndOfStream)
    );
    let (words, _) = pack(&[]);
    assert_eq!(decode(words), Ok(Message::Bytes(0)));
    assert_ne!(end_of_stream(), words.word_zero);
}

/// A length past what a message can hold, and an opcode nobody defined, are refused rather than
/// clamped. Clamping a length would turn a hostile writer's message into a plausible one.
#[test]
fn a_malformed_message_is_refused_not_repaired() {
    assert_eq!(
        decode(MessageWords::new(first_word(Operation::BYTES, 17), 0, 0)),
        Err(DecodeError::CountPastMessage { count: 17 }),
        "a byte count past MAXIMUM_INLINE_BYTES must not be clamped",
    );
    assert_eq!(
        decode(MessageWords::new(
            first_word(Operation::BYTES, u32::MAX),
            0,
            0
        )),
        Err(DecodeError::CountPastMessage { count: u32::MAX }),
    );
    assert_eq!(
        decode(MessageWords::new(first_word(Operation::from(9), 4), 0, 0)),
        Err(DecodeError::UnknownOperation {
            operation: Operation::from(9)
        })
    );
}

/// Every bit of 55:48 is refused on a bytes message, alone and beside a valid count.
#[test]
fn a_bytes_message_with_a_reserved_first_word_bit_is_refused() {
    for bit in 48..56 {
        assert_eq!(
            decode(MessageWords::new(1 << bit, 0, 0)),
            Err(DecodeError::ReservedBitsSet { word: 0 }),
            "bit {bit}",
        );
        assert_eq!(
            decode(MessageWords::new((1 << bit) | 3, 0x61_6263, 0)),
            Err(DecodeError::ReservedBitsSet { word: 0 }),
            "bit {bit} beside a count",
        );
    }
    assert_eq!(
        decode(MessageWords::new(0xff << 40, 0, 0)),
        Err(DecodeError::UnknownKind {
            kind: Kind::from(0xff)
        })
    );
}

/// A severity field of 9 to 255 is refused, and 8, debug, is the last one taken.
#[test]
fn a_severity_past_debug_is_refused() {
    assert_eq!(
        decode(MessageWords::new(8 << SEVERITY_SHIFT, 0, 0)),
        Ok(Message::Bytes(0))
    );
    for field in 9..=0xffu8 {
        assert_eq!(
            decode(MessageWords::new((field as u64) << SEVERITY_SHIFT, 0, 0)),
            Err(DecodeError::SeverityPastDebug { field }),
        );
    }
}

/// A non-zero byte past the count is refused at every count and every byte position past it,
/// and a byte at the last position the count covers is taken.
#[test]
fn a_byte_past_the_count_is_refused() {
    for count in 0..MAXIMUM_INLINE_BYTES {
        for position in 0..MAXIMUM_INLINE_BYTES {
            let value = 0x80u128 << (position * 8);
            let words = MessageWords::new(count as u64, value as u64, (value >> 64) as u64);
            let expected = if position < count {
                Ok(Message::Bytes(count))
            } else {
                Err(DecodeError::BytesPastCount {
                    count: count as u32,
                })
            };
            assert_eq!(
                decode(words),
                expected,
                "count {count}, position {position}"
            );
        }
    }
    assert_eq!(
        decode(MessageWords::new(16, u64::MAX, u64::MAX)),
        Ok(Message::Bytes(16))
    );
}

/// A refusal leaves the caller's buffer as it was.
#[test]
fn a_refusal_leaves_the_buffer_untouched() {
    let mut out = [0xeeu8; MAXIMUM_INLINE_BYTES];
    assert!(Message::decode(MessageWords::new(2, 0xffff_ffff, 0), &mut out).is_err());
    assert_eq!(out, [0xee; MAXIMUM_INLINE_BYTES]);
}

/// An end-of-stream message with a bit set in either reserved word, or anywhere in the first
/// word below the opcode, is refused rather than read as an end: a sink that took it as one
/// would accept a meaning in words the contract reserves.
#[test]
fn an_end_of_stream_with_a_non_zero_reserved_bit_is_refused() {
    for bit in 0..64 {
        assert_eq!(
            decode(MessageWords::new(end_of_stream(), 1 << bit, 0)),
            Err(DecodeError::ReservedBitsSet { word: 1 }),
            "second word, bit {bit}",
        );
        assert_eq!(
            decode(MessageWords::new(end_of_stream(), 0, 1 << bit)),
            Err(DecodeError::ReservedBitsSet { word: 2 }),
            "third word, bit {bit}",
        );
    }
    for bit in 0..OPERATION_SHIFT {
        assert_eq!(
            decode(MessageWords::new(end_of_stream() | (1 << bit), 0, 0)),
            Err(DecodeError::ReservedBitsSet { word: 0 }),
            "first word, bit {bit}",
        );
    }
    assert_eq!(
        decode(MessageWords::new(end_of_stream(), 0, 0)),
        Ok(Message::EndOfStream)
    );
}

/// Each refusal says what it refused.
#[test]
fn each_refusal_displays_its_cause() {
    extern crate std;
    use std::string::ToString;
    let cases = [
        (
            DecodeError::UnknownOperation {
                operation: Operation::from(9),
            },
            "the message's opcode 9 is not defined",
        ),
        (
            DecodeError::CountPastMessage { count: 17 },
            "the message counts 17 bytes, more than the 16 it holds",
        ),
        (
            DecodeError::ReservedBitsSet { word: 2 },
            "the message sets a reserved bit in word 2",
        ),
        (
            DecodeError::UnknownKind {
                kind: Kind::from(3),
            },
            "the message's body kind 3 is not defined",
        ),
        (
            DecodeError::SeverityPastDebug { field: 10 },
            "the message's severity field 10 is above 8",
        ),
        (
            DecodeError::BytesPastCount { count: 4 },
            "the message has a non-zero byte past its count of 4",
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
    }
    assert_eq!(SendError::Gone.to_string(), "the sink is destroyed");
    assert_eq!(SendError::NoSink.to_string(), "the program has no sink");
}

/// The distinction the whole contract exists to carry. `Gone` must not be reachable from any
/// other refusal, because a writer turns it into "end this program".
#[test]
fn gone_is_distinguishable_from_never_had_one() {
    assert_eq!(classify(0), Ok(()));
    assert_eq!(classify(16), Ok(()));
    assert_eq!(classify(GONE), Err(SendError::Gone));
    for other in [-1i64, -2, -3, -4, -5, -6, -7, -8, -9, -10, -12, -99] {
        assert_eq!(
            classify(other),
            Err(SendError::NoSink),
            "error {other} must not be read as a dead sink; only {GONE} is",
        );
    }
}

/// Setting a level replaces the one already there rather than merging with it, and leaves the
/// count and the kind alone.
#[test]
fn a_severity_set_twice_is_the_second_and_the_neighbors_are_untouched() {
    let word_zero = with_severity((0x2a << KIND_SHIFT) | 9, Severity::Notice);
    assert_eq!(severity(word_zero), Some(Severity::Notice));
    let again = with_severity(word_zero, Severity::Critical);
    assert_eq!(severity(again), Some(Severity::Critical), "not merged");
    assert_eq!(kind(again), Kind::from(0x2a));
    assert_eq!(len(again), 9);
}

/// The body kind is its own byte, between the reserved bits above it and the severity below
/// it: neither neighbor leaks in, and it reads back whole.
#[test]
fn the_kind_is_read_from_its_own_byte() {
    assert_eq!(kind(0), Kind::TEXT);
    assert_eq!(kind(0xff << KIND_SHIFT), Kind::from(0xff));
    assert_eq!(kind(3 << KIND_SHIFT), Kind::from(3));
    assert_eq!(kind((5 << SEVERITY_SHIFT) | 17), Kind::TEXT);
    assert_eq!(
        kind(0xaa << (KIND_SHIFT + 8)),
        Kind::TEXT,
        "bits above the kind byte are not it"
    );
}

/// A bytes message of a body kind this contract does not define is refused, so a future
/// structured body never prints as text through a decoder that predates it.
#[test]
fn a_bytes_message_of_another_kind_is_refused() {
    let (words, _) = pack(b"text");
    assert_eq!(decode(words), Ok(Message::Bytes(4)));
    let other = MessageWords::new(
        words.word_zero | (1 << KIND_SHIFT),
        words.word_one,
        words.word_two,
    );
    assert_eq!(
        decode(other),
        Err(DecodeError::UnknownKind {
            kind: Kind::from(1)
        })
    );
    // The severity beside the kind does not move the line between the two.
    let marked = MessageWords::new(
        with_severity(words.word_zero, Severity::Critical),
        words.word_one,
        words.word_two,
    );
    assert_eq!(decode(marked), Ok(Message::Bytes(4)));
}
