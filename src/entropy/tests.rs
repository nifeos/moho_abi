//! The entropy contract's tests: the request and reply words, the refusals and their codes, the
//! fill loop, the readiness report, and the pinned identity.

extern crate std;

use super::*;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::entropy::INTERFACE_ID => 12,
    crate::entropy::VERSION => 0x0002_0000,
    crate::entropy::MAXIMUM_BYTES => 8,
    crate::OPERATION_SHIFT => 56,
    crate::entropy::Operation::VERSION_QUERY => Operation::from(0u8),
    crate::entropy::Operation::GET => Operation::from(1u8),
    crate::entropy::READY => 0x52_4E47_5550,
    crate::entropy::BRING_UP_FAILED => 0xDEAD_0000_0000_0000,
    crate::entropy::STEP_NO_FIRST_BYTES => Step::from(0x10u8),
    crate::entropy::STEP_FIRST_ALL_ZERO => Step::from(0x11u8),
    crate::entropy::STEP_FIRST_ALL_SAME => Step::from(0x12u8),
    crate::entropy::NO_ENTROPY => 0,
}

/// A full service: sixteen bytes in two round trips, each answered with what it asked for, in
/// order.
#[test]
fn sixteen_bytes_take_two_calls() {
    let mut calls = 0;
    let mut out = [0u8; 16];
    let got = fill_with(&mut out, |request_word| {
        calls += 1;
        let asked = Request::decode(request_word).unwrap();
        assert_eq!(asked.operation, Operation::GET);
        (asked.byte_count as u64, 0x0807_0605_0403_0201 * calls)
    });
    assert_eq!(got, Ok(()));
    assert_eq!(calls, 2);
    assert_eq!(out[..8], [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(out[8..], [2, 4, 6, 8, 10, 12, 14, 16]);
}

/// An empty slice needs no bytes, so the closure is never called.
#[test]
fn an_empty_slice_is_filled_without_a_call() {
    let mut out = [0u8; 0];
    let got = fill_with(&mut out, |_| panic!("an empty fill must not call"));
    assert_eq!(got, Ok(()));
}

/// Each of bits 55:8 is refused with the reserved bits it set, after the operation and before the
/// count is judged.
#[test]
fn reserved_request_bits_are_refused() {
    let word = request(Operation::GET, 8).unwrap();
    assert!(Request::decode(word).is_ok());
    for bit in 8..56 {
        assert_eq!(
            Request::decode(word | (1 << bit)),
            Err(DecodeError::ReservedBitsSet {
                reserved_bits: 1 << bit
            }),
            "bit {bit}"
        );
    }
    assert_eq!(
        Request::decode(0x0100_0100_0000_00ff),
        Err(DecodeError::ReservedBitsSet {
            reserved_bits: 0x0000_0100_0000_0000
        })
    );
    assert_eq!(
        Request::decode(0xff00_0100_0000_0000),
        Err(DecodeError::UnknownOperation {
            operation: Operation::from(0xff)
        })
    );
}

/// **The version query is the zero word**: it carries no count, and any bit below its operation
/// is a refusal.
#[test]
fn the_version_query_is_the_zero_word() {
    let asked = Request::decode(0).unwrap();
    assert_eq!(
        (asked.operation, asked.byte_count),
        (Operation::VERSION_QUERY, 0)
    );
    for word in [3, 1 << 8, 1 << 55] {
        assert_eq!(
            Request::decode(word),
            Err(DecodeError::ReservedBitsSet {
                reserved_bits: word
            })
        );
    }
    assert!(
        crate::served_versions::ServedVersions::current_only(VERSION).word() > MAXIMUM_BYTES as u64
    );
}

/// An operation other than `GET` is refused with the operation it carried, and a count of
/// zero or past `MAXIMUM_BYTES` with the count.
#[test]
fn an_unknown_operation_and_a_count_out_of_range_are_refused() {
    for opcode in [2u8, 0x7f, 0xff] {
        assert_eq!(
            Request::decode(request(Operation::from(opcode), 3).unwrap()),
            Err(DecodeError::UnknownOperation {
                operation: Operation::from(opcode)
            }),
            "{opcode:#x}"
        );
    }
    for byte_count in [0u8, 9, 0x80, 0xff] {
        assert_eq!(
            Request::decode((1 << OPERATION_SHIFT) | byte_count as u64),
            Err(DecodeError::CountOutOfRange { byte_count }),
            "{byte_count}"
        );
    }
    for byte_count in 1..=MAXIMUM_BYTES {
        let asked = Request::decode(request(Operation::GET, byte_count).unwrap()).unwrap();
        assert_eq!(asked.byte_count, byte_count);
    }
}

/// A reply holds zeros past the delivered count, for every length including one too long.
#[test]
fn a_reply_is_zero_past_the_delivered_bytes() {
    for length in 0..=12usize {
        let bytes = [0xffu8; 12];
        let (count, word) = reply(&bytes[..length]);
        let delivered = length.min(MAXIMUM_BYTES);
        assert_eq!(count, delivered as u64);
        for (index, byte) in word.to_le_bytes().iter().enumerate() {
            assert_eq!(
                *byte,
                if index < delivered { 0xff } else { 0 },
                "{length}/{index}"
            );
        }
    }
}

/// A short answer on the second trip refuses the whole fill, and the refusal says what was
/// asked and what came.
#[test]
fn a_short_answer_is_a_refusal() {
    let mut trip = 0;
    let got = fill_with(&mut [0u8; 16], |_| {
        trip += 1;
        (if trip == 2 { 7 } else { 8 }, 0)
    });
    assert_eq!(
        got,
        Err(FillError::WrongCount {
            asked: 8,
            delivered: 7
        })
    );
}

/// No capability: an empty slot's error in the count register, and no second call.
#[test]
fn a_missing_endpoint_is_a_refusal_after_one_call() {
    let mut calls = 0;
    let got = fill_with(&mut [0u8; 16], |_| {
        calls += 1;
        (-4i64 as u64, 0)
    });
    assert_eq!(got, Err(FillError::NoService { code: -4i64 as u64 }));
    assert_eq!(calls, 1);
}

/// A dry service (zero bytes, `NO_ENTROPY`) is a refusal too, not a loop that never ends, and
/// it is a different refusal from a missing service.
#[test]
fn a_dry_service_is_a_refusal() {
    assert_eq!(
        fill_with(&mut [0u8; 8], |_| (NO_ENTROPY, 0)),
        Err(FillError::WrongCount {
            asked: 8,
            delivered: 0
        })
    );
}

/// A length that is not a multiple of eight asks for the remainder last, not eight.
#[test]
fn the_last_request_asks_for_the_remainder() {
    let mut asked = [0usize; 3];
    let mut index = 0;
    let got = fill_with(&mut [0u8; 20], |request_word| {
        asked[index] = Request::decode(request_word).unwrap().byte_count;
        index += 1;
        (asked[index - 1] as u64, u64::MAX)
    });
    assert_eq!(got, Ok(()));
    assert_eq!(asked, [8, 8, 4]);
}

#[test]
fn a_request_round_trips_its_opcode_and_count() {
    let request_word = request(Operation::GET, 5).unwrap();
    assert_eq!(operation(request_word), Operation::GET);
    assert_eq!(Request::decode(request_word).unwrap().byte_count, 5);
}

/// Pins the wire layout as an exact word, with an operation that is not `GET`. `GET` is 1, so an
/// `operation` that ignored its input and answered 1 would pass every round trip built from it;
/// this is the one place the shift is checked against a number the protocol does not define.
#[test]
fn the_request_word_layout_is_exact() {
    let request_word = request(Operation::from(0x7f), 5).unwrap();
    assert_eq!(request_word, 0x7f00_0000_0000_0005);
    assert_eq!(operation(request_word), Operation::from(0x7f));
    assert_eq!(u8::from(operation(request_word)), 0x7f);
    assert_eq!(u64::from(Operation::GET), 1);
    assert_eq!(u64::from(Operation::from(0x7f)), 0x7f);
}

/// Every refusal is answered with the code its documentation names, whose word reads as no count,
/// and [`FillError::NoService`] carries a word that decodes back to it.
#[test]
fn a_refused_request_is_answered_with_its_code() {
    use crate::service_error::{Code, Decoded};
    let get = u64::from(Operation::GET) << OPERATION_SHIFT;
    for (request_word, code) in [
        (0x7f << OPERATION_SHIFT, Code::UnknownOperation),
        (1, Code::InvalidInput),
        (2 << OPERATION_SHIFT | 1 << 8 | 9, Code::UnknownOperation),
        (get | 1 << 8 | 1, Code::InvalidInput),
        (get | 1 << 8, Code::InvalidInput),
        (get, Code::InvalidInput),
        (get | 9, Code::InvalidInput),
    ] {
        let refusal = Request::decode(request_word).unwrap_err();
        assert_eq!(refusal.code(), code, "{request_word:#x}");
        let first_reply_word = refusal.code().word() as u64;
        assert_eq!(delivered_length_bytes(first_reply_word), None);
        let refused = fill_with(&mut [0u8; 8], |_| (first_reply_word, 0));
        let Err(FillError::NoService { code: word }) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(Code::from_word(word as i64), Some(Decoded::Code(code)));
    }
}

/// A count of zero, and every count past `MAXIMUM_BYTES`, is refused rather than clamped or
/// masked, and the refusal for a count past the maximum carries the count.
#[test]
fn request_refuses_a_zero_count_and_a_count_past_one_reply() {
    assert_eq!(request(Operation::GET, 0), Err(RequestError::ZeroCount));
    for byte_count in [9, 255, 256, 257, 512, usize::MAX] {
        assert_eq!(
            request(Operation::GET, byte_count),
            Err(RequestError::CountPastMaximum { byte_count }),
            "{byte_count}"
        );
    }
    assert_eq!(
        request(Operation::GET, MAXIMUM_BYTES),
        Ok((1 << OPERATION_SHIFT) | MAXIMUM_BYTES as u64)
    );
}

/// The property the whole error story rests on: no count the service can send collides with
/// any error the kernel can return, so "no entropy capability" is distinguishable from "no
/// entropy" without a probe. A kernel that answers a failed `CALL` with an error number from -1
/// to -8 puts one of these words in the first register.
#[test]
fn a_kernel_refusal_is_never_mistaken_for_a_byte_count() {
    for byte_count in 0..=MAXIMUM_BYTES {
        assert_eq!(delivered_length_bytes(byte_count as u64), Some(byte_count));
    }
    for error in 1i64..=8 {
        assert_eq!(
            delivered_length_bytes((-error) as u64),
            None,
            "kernel error -{error}"
        );
    }
    assert_eq!(delivered_length_bytes(MAXIMUM_BYTES as u64 + 1), None);
}

/// A reply holds the delivered bytes low and zeros above, and leaves out any past eight.
#[test]
fn a_reply_packs_its_bytes_little_endian_and_clamps() {
    assert_eq!(reply(&[]), (0, 0));
    assert_eq!(reply(&[1, 2, 3]), (3, 0x0003_0201));
    assert_eq!(reply(&[0xff; 8]), (8, u64::MAX));
    assert_eq!(
        reply(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
        (8, 0x0807_0605_0403_0201)
    );
}

/// The high bytes of the reply word are not entropy and must not reach the caller's buffer.
#[test]
fn only_the_delivered_bytes_are_copied_out() {
    let mut out = [0xAAu8; 8];
    let copied = copy_delivered_bytes(3, 0xFFFF_FFFF_FF03_0201, &mut out);
    assert_eq!(copied, 3);
    assert_eq!(out, [0x01, 0x02, 0x03, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA]);
}

/// The defect this function exists to prevent: a service holding a
/// bufferful of zeros must not be able to report [`READY`]. Asserted against every width a
/// backend draws, because the predicate is "no nonzero byte anywhere" rather than "the first
/// word is zero". A check written the second way would pass at 8 bytes and let a 256-byte
/// direct memory access (DMA) page through.
#[test]
fn an_all_zero_first_draw_is_never_ready() {
    // The three widths a backend actually draws: the instruction's eight bytes, the JH7110's
    // thirty-two, the virtio pool's bufferful. Spelled out rather than looped because the
    // predicate is "no nonzero byte anywhere", and a check written as "the first word is zero"
    // would pass at eight bytes and let a 256-byte DMA page through.
    assert_ne!(readiness([0u8; 8]), READY, "8 zero bytes reported ready");
    assert_ne!(readiness([0u8; 32]), READY, "32 zero bytes reported ready");
    assert_ne!(
        readiness([0u8; 256]),
        READY,
        "256 zero bytes reported ready"
    );
    assert_eq!(
        readiness([0u8; 32]),
        bring_up_failure(STEP_FIRST_ALL_ZERO),
        "a zero bufferful must name its own step, not just refuse to be ready",
    );
}

/// A device that gave nothing is a different failure from one that gave zeros. Both refuse
/// [`READY`]. A bench session reading the report word has to tell a gated clock from a source
/// that answered wrongly, which is what the two steps are for.
#[test]
fn nothing_at_all_and_all_zero_bytes_are_distinguishable() {
    assert_eq!(readiness([]), bring_up_failure(STEP_NO_FIRST_BYTES));
    assert_ne!(
        readiness([]),
        readiness([0; 32]),
        "a dry device and a zeroing device report the same step",
    );
    assert_eq!(BRING_UP_FAILED & 0xff, 0, "a step has room in the low bits");
}

/// One nonzero byte anywhere is enough, including the last one. A predicate that stopped
/// looking early would condemn a working device whose first bytes happened to be zeros, which
/// is the false positive this trade is trying to keep rare rather than common.
#[test]
fn a_single_nonzero_byte_anywhere_is_ready() {
    let mut first_bytes = [0u8; 32];
    first_bytes[31] = 1;
    assert_eq!(readiness(first_bytes), READY);
    first_bytes = [0u8; 32];
    first_bytes[0] = 0x80;
    assert_eq!(readiness(first_bytes), READY);
}

/// A source stuck on one nonzero value is refused, under its own step, from eight bytes up.
/// A draw that varies anywhere, a short draw and the doc example's sparse draw stay ready.
#[test]
fn a_repeated_nonzero_first_draw_is_refused_under_its_own_step() {
    let refused = bring_up_failure(STEP_FIRST_ALL_SAME);
    assert_eq!(readiness([0xffu8; 8]), refused);
    assert_eq!(readiness([0x5au8; 32]), refused);
    assert_eq!(readiness([1u8; 256]), refused);
    assert_eq!(refused, 0xDEAD_0000_0000_0012);
    assert_ne!(refused, bring_up_failure(STEP_FIRST_ALL_ZERO));
    assert_ne!(refused, bring_up_failure(STEP_NO_FIRST_BYTES));
    assert_eq!(
        readiness([0xffu8; 7]),
        READY,
        "a short draw is not judged for repeats"
    );
    assert_eq!(readiness([0, 0, 0, 7, 0]), READY);
    let mut varied = [0xffu8; 8];
    varied[7] = 0xfe;
    assert_eq!(readiness(varied), READY);
    varied = [0xffu8; 8];
    varied[0] = 0;
    assert_eq!(readiness(varied), READY);
}

/// No bring-up failure can be mistaken for the ready word or for a byte count, which is the
/// same non-overlap property [`delivered_length_bytes`] rests on, one message earlier in the handshake.
#[test]
fn a_bring_up_failure_is_never_ready_and_never_a_count() {
    for step in [
        STEP_NO_FIRST_BYTES,
        STEP_FIRST_ALL_ZERO,
        STEP_FIRST_ALL_SAME,
        Step::from(0x01),
        Step::from(0xff),
    ] {
        let word = bring_up_failure(step);
        assert_ne!(word, READY);
        assert_eq!(delivered_length_bytes(word), None);
        assert_eq!(word & 0xff, u64::from(step));
    }
}

/// The word layout is the one the type replaced: the report marker in bits 63:8 and the step
/// in bits 7:0, for every byte a step can hold, and the shared steps keep their values.
#[test]
fn a_step_sits_in_bits_seven_to_zero_of_the_report_word() {
    for byte in 0..=u8::MAX {
        let word = bring_up_failure(Step::from(byte));
        assert_eq!(word & 0xff, u64::from(byte));
        assert_eq!(word >> 8, BRING_UP_FAILED >> 8);
        assert_eq!(u8::from(Step::from(byte)), byte);
    }
    assert_eq!(bring_up_failure(Step::from(0xff)), 0xDEAD_0000_0000_00FF);
    assert_eq!(u64::from(STEP_NO_FIRST_BYTES), 0x10);
    assert_eq!(u64::from(STEP_FIRST_ALL_ZERO), 0x11);
    assert_eq!(u64::from(STEP_FIRST_ALL_SAME), 0x12);
    assert_eq!(bring_up_failure(STEP_NO_FIRST_BYTES), 0xDEAD_0000_0000_0010);
    assert_eq!(bring_up_failure(STEP_FIRST_ALL_ZERO), 0xDEAD_0000_0000_0011);
    assert_eq!(bring_up_failure(STEP_FIRST_ALL_SAME), 0xDEAD_0000_0000_0012);
}

/// Each refusal says in words what it refused.
#[test]
fn the_refusals_describe_themselves() {
    use std::string::ToString;
    assert_eq!(
        FillError::NoService { code: -4i64 as u64 }.to_string(),
        "no entropy service answered the request (code -4)"
    );
    assert_eq!(
        FillError::WrongCount {
            asked: 8,
            delivered: 3
        }
        .to_string(),
        "the entropy service delivered 3 bytes where 8 were asked for"
    );
    assert_eq!(
        RequestError::ZeroCount.to_string(),
        "a request asks for at least one byte"
    );
    assert_eq!(
        RequestError::CountPastMaximum { byte_count: 9 }.to_string(),
        "a request for 9 bytes asks for more than the 8 a reply carries"
    );
    assert_eq!(
        DecodeError::ReservedBitsSet {
            reserved_bits: 0x100
        }
        .to_string(),
        "the request word sets reserved bits 0x100"
    );
    assert_eq!(
        DecodeError::UnknownOperation {
            operation: Operation::from(2)
        }
        .to_string(),
        "the request word carries operation 2, which the entropy contract does not define"
    );
    assert_eq!(
        DecodeError::CountOutOfRange { byte_count: 0 }.to_string(),
        "the request word asks for 0 bytes, outside 1 to 8"
    );
}

/// The reader answers what the builders wrote, for every shared step and a backend's own.
#[test]
fn a_report_word_reads_back_as_built() {
    assert_eq!(reported_readiness(READY), Some(Readiness::Ready));
    for step in [
        STEP_NO_FIRST_BYTES,
        STEP_FIRST_ALL_ZERO,
        STEP_FIRST_ALL_SAME,
        Step::from(0x04),
    ] {
        assert_eq!(
            reported_readiness(bring_up_failure(step)),
            Some(Readiness::Failed(step))
        );
    }
    assert_eq!(
        reported_readiness(readiness([0u8; 8])),
        Some(Readiness::Failed(STEP_FIRST_ALL_ZERO))
    );
    assert_eq!(
        reported_readiness(readiness([7u8, 0])),
        Some(Readiness::Ready)
    );
}

/// A word that is neither ready nor a failure is not a report: counts, zero, a failure word
/// with a bit set above the step, and the neighbors of `READY`.
#[test]
fn a_word_that_is_no_report_reads_as_none() {
    for word in [
        0,
        1,
        8,
        READY + 1,
        READY - 1,
        BRING_UP_FAILED | 0x100,
        BRING_UP_FAILED >> 1,
        0xDEAD_0000_0000_0000 ^ (1 << 63),
        u64::MAX,
    ] {
        assert_eq!(reported_readiness(word), None, "{word:#x}");
    }
}

/// A short buffer is the caller's business, not a panic: `copy_delivered_bytes` fills what fits.
#[test]
fn a_short_buffer_takes_what_fits() {
    let mut out = [0u8; 2];
    assert_eq!(copy_delivered_bytes(8, u64::MAX, &mut out), 2);
    assert_eq!(out, [0xFF, 0xFF]);
}
