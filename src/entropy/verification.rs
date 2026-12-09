//! **Machine-checked proofs (Kani) of the request and reply words, the fill loop and the readiness
//! report**, run with `cargo kani`.

use super::*;

/// Falsification: replayable `falsifications/entropy.verification.a_step_sits_in_the_low_byte_of_its_word.patch`
/// A step sits in the low byte of its report word. For any step, [`bring_up_failure`] answers
/// a word whose low byte is the step and whose other bits are those of [`BRING_UP_FAILED`], so
/// the word is neither [`READY`] nor a count.
#[kani::proof]
fn a_step_sits_in_the_low_byte_of_its_word() {
    let byte: u8 = kani::any();
    let word = bring_up_failure(Step::from(byte));
    assert_eq!(word & 0xff, byte as u64);
    assert_eq!(word >> 8, BRING_UP_FAILED >> 8);
    assert_ne!(word, READY);
    assert!(delivered_length_bytes(word).is_none());
}

/// Falsification: replayable `falsifications/entropy.verification.a_report_word_reads_back_exactly_when_it_is_one.patch`
/// A report word reads back exactly when it is one. For any step, [`reported_readiness`] reads
/// [`bring_up_failure`] of it as that step failed, and it reads [`READY`] as ready. For any
/// word, it answers a failure exactly when bits 63:8 are those of [`BRING_UP_FAILED`], ready
/// exactly for [`READY`], and `None` for every other word.
#[kani::proof]
fn a_report_word_reads_back_exactly_when_it_is_one() {
    let byte: u8 = kani::any();
    let step = Step::from(byte);
    assert_eq!(
        reported_readiness(bring_up_failure(step)),
        Some(Readiness::Failed(step))
    );
    assert_eq!(reported_readiness(READY), Some(Readiness::Ready));
    let word: u64 = kani::any();
    match reported_readiness(word) {
        Some(Readiness::Ready) => assert_eq!(word, READY),
        Some(Readiness::Failed(failed)) => {
            assert_eq!(word, bring_up_failure(failed));
        }
        None => {
            assert_ne!(word, READY);
            assert_ne!(word >> 8, BRING_UP_FAILED >> 8);
        }
    }
}

/// Falsification: replayable `falsifications/entropy.verification.a_request_is_built_exactly_for_a_count_one_reply_carries.patch`
/// A request is built exactly for a count one reply carries, and reads back as built. For any
/// operation and any count, [`request`] answers [`RequestError::ZeroCount`] for zero and
/// [`RequestError::CountPastMaximum`] for a count above [`MAXIMUM_BYTES`]. Otherwise its word
/// carries the operation and the count, sets no reserved bit, and [`Request::decode`] reads
/// back the count of a `GET`.
#[kani::proof]
fn a_request_is_built_exactly_for_a_count_one_reply_carries() {
    let opcode: u8 = kani::any();
    let byte_count: usize = kani::any();
    match request(Operation::from(opcode), byte_count) {
        Err(RequestError::ZeroCount) => assert_eq!(byte_count, 0),
        Err(RequestError::CountPastMaximum {
            byte_count: refused,
        }) => {
            assert!(byte_count > MAXIMUM_BYTES);
            assert_eq!(refused, byte_count);
        }
        Ok(word) => {
            assert!((1..=MAXIMUM_BYTES).contains(&byte_count));
            assert_eq!(operation(word), Operation::from(opcode));
            assert_eq!((word & 0xff) as usize, byte_count);
            assert_eq!(word & RESERVED_REQUEST_BITS, 0);
            if opcode == 1 {
                let asked = Request::decode(word).unwrap();
                assert_eq!(asked.byte_count, byte_count);
                assert_eq!(asked.operation, Operation::GET);
            }
        }
    }
}

/// Falsification: replayable `falsifications/entropy.verification.decode_accepts_exactly_the_well_formed_words.patch`
/// Decoding accepts exactly the well-formed words. For any request word, [`Request::decode`]
/// answers [`DecodeError::UnknownOperation`] when the operation is neither [`Operation::GET`]
/// nor the version query. The version query it accepts exactly when bits 55:0 are clear, and
/// otherwise refuses with those bits. For a `GET` it answers [`DecodeError::ReservedBitsSet`] with those bits when any of bits 55:8 is
/// set, and [`DecodeError::CountOutOfRange`] when the count is zero or above [`MAXIMUM_BYTES`]. It
/// accepts every other word with its count.
#[kani::proof]
fn decode_accepts_exactly_the_well_formed_words() {
    let word: u64 = kani::any();
    let reserved_bits = word & 0x00ff_ffff_ffff_ff00;
    let opcode = (word >> 56) as u8;
    let byte_count = (word & 0xff) as u8;
    match Request::decode(word) {
        Err(DecodeError::ReservedBitsSet {
            reserved_bits: refused,
        }) if opcode == 0 => {
            assert_ne!(word, 0);
            assert_eq!(refused, word);
        }
        Ok(asked) if opcode == 0 => {
            assert_eq!(word, 0);
            assert_eq!(asked.operation, Operation::VERSION_QUERY);
            assert_eq!(asked.byte_count, 0);
        }
        Err(DecodeError::ReservedBitsSet {
            reserved_bits: refused,
        }) => {
            assert_eq!(opcode, 1);
            assert_ne!(reserved_bits, 0);
            assert_eq!(refused, reserved_bits);
        }
        Err(DecodeError::UnknownOperation { operation }) => {
            assert!(opcode > 1);
            assert_eq!(u8::from(operation), opcode);
        }
        Err(DecodeError::CountOutOfRange {
            byte_count: refused,
        }) => {
            assert_eq!(reserved_bits, 0);
            assert_eq!(opcode, 1);
            assert!(byte_count == 0 || byte_count > 8);
            assert_eq!(refused, byte_count);
        }
        Ok(asked) => {
            assert_eq!(reserved_bits, 0);
            assert_eq!(opcode, 1);
            assert!((1..=8).contains(&byte_count));
            assert_eq!(asked.byte_count, byte_count as usize);
        }
    }
}

/// Falsification: replayable `falsifications/entropy.verification.copying_writes_exactly_the_delivered_bytes.patch`
/// Copying writes exactly the delivered bytes, and nothing past them. For any byte count, any
/// reply word and any slice of up to twelve bytes, [`copy_delivered_bytes`] returns the least
/// of the count, [`MAXIMUM_BYTES`] and the slice's length. It writes that many low bytes of the
/// word in little-endian order and leaves every other byte of the buffer as it was.
#[kani::proof]
#[kani::unwind(13)]
fn copying_writes_exactly_the_delivered_bytes() {
    let byte_count: usize = kani::any();
    let reply_word: u64 = kani::any();
    let mut buffer: [u8; 12] = kani::any();
    let before = buffer;
    let length: usize = kani::any();
    kani::assume(length <= buffer.len());
    let copied = copy_delivered_bytes(byte_count, reply_word, &mut buffer[..length]);
    assert_eq!(copied, byte_count.min(MAXIMUM_BYTES).min(length));
    let bytes = reply_word.to_le_bytes();
    for index in 0..buffer.len() {
        if index < copied {
            assert_eq!(buffer[index], bytes[index]);
        } else {
            assert_eq!(buffer[index], before[index]);
        }
    }
}

/// Falsification: replayable `falsifications/entropy.verification.a_fill_succeeds_exactly_when_every_reply_is_full.patch`
/// A fill succeeds exactly when every reply is full, and a refusal says which kind. For any
/// slice of up to seventeen bytes and any replies, [`fill_with`] asks for the remainder clamped
/// to [`MAXIMUM_BYTES`] each time. It answers `Ok` exactly when every reply delivered what it
/// asked for, and then holds the delivered bytes in order after one request per eight bytes,
/// rounded up. Otherwise it stops at the first reply that was not full. The refusal is
/// [`FillError::NoService`], carrying that word, exactly when that reply's first word was not
/// a count, and [`FillError::WrongCount`], naming what was asked and what came, exactly when it
/// was.
#[kani::proof]
#[kani::unwind(19)]
fn a_fill_succeeds_exactly_when_every_reply_is_full() {
    let length: usize = kani::any();
    kani::assume(length <= 17);
    let mut out = [0u8; 17];
    let mut expected = [0u8; 17];
    let mut first_refusal: Option<(u64, usize)> = None;
    let mut position = 0;
    let mut calls = 0;
    let result = fill_with(&mut out[..length], |request_word| {
        let asked = Request::decode(request_word).unwrap().byte_count;
        assert_eq!(asked, (length - position).min(MAXIMUM_BYTES));
        let first_reply_word: u64 = kani::any();
        let reply_word: u64 = kani::any();
        if first_reply_word == asked as u64 {
            expected[position..position + asked]
                .copy_from_slice(&reply_word.to_le_bytes()[..asked]);
            position += asked;
        } else {
            first_refusal = Some((first_reply_word, asked));
        }
        calls += 1;
        (first_reply_word, reply_word)
    });
    match (result, first_refusal) {
        (Ok(()), None) => {
            assert_eq!(position, length);
            assert_eq!(out[..length], expected[..length]);
            assert_eq!(calls, length.div_ceil(MAXIMUM_BYTES));
        }
        (Err(FillError::NoService { code }), Some((first_reply_word, _))) => {
            assert!(first_reply_word > MAXIMUM_BYTES as u64);
            assert_eq!(code, first_reply_word);
        }
        (Err(FillError::WrongCount { asked, delivered }), Some((first_reply_word, wanted))) => {
            assert!(first_reply_word <= MAXIMUM_BYTES as u64);
            assert_eq!(delivered as u64, first_reply_word);
            assert_eq!(asked, wanted);
            assert_ne!(delivered, asked);
        }
        _ => panic!("a fill succeeds exactly when no reply was refused"),
    }
}

/// Falsification: replayable `falsifications/entropy.verification.a_reply_reads_back_as_built.patch`
/// A reply reads back as built. For any bytes up to twelve, [`reply`] answers a count of the
/// least of their number and [`MAXIMUM_BYTES`]. [`delivered_length_bytes`] accepts that count,
/// [`copy_delivered_bytes`] returns exactly those bytes in order, and every byte of the word
/// above the count is zero.
#[kani::proof]
#[kani::unwind(13)]
fn a_reply_reads_back_as_built() {
    let bytes: [u8; 12] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let (first_reply_word, reply_word) = reply(&bytes[..length]);
    let expected = length.min(MAXIMUM_BYTES);
    assert_eq!(first_reply_word, expected as u64);
    let byte_count = delivered_length_bytes(first_reply_word).unwrap();
    assert_eq!(byte_count, expected);
    let mut out = [0u8; 12];
    assert_eq!(
        copy_delivered_bytes(byte_count, reply_word, &mut out),
        expected
    );
    assert_eq!(out[..expected], bytes[..expected]);
    let word_bytes = reply_word.to_le_bytes();
    for &byte in &word_bytes[expected..] {
        assert_eq!(byte, 0);
    }
}

/// Falsification: replayable `falsifications/entropy.verification.readiness_refuses_a_repeated_first_draw_of_at_least_eight_bytes.patch`
/// Readiness refuses a repeated first draw, and only a repeated one. For any first draw of up to
/// nine bytes, [`readiness`] names [`STEP_NO_FIRST_BYTES`] for an empty draw and
/// [`STEP_FIRST_ALL_ZERO`] for a draw of zeros. It names [`STEP_FIRST_ALL_SAME`] for a draw of
/// at least [`MAXIMUM_BYTES`] bytes that repeats one nonzero value, and is [`READY`] for every
/// other draw.
#[kani::proof]
#[kani::unwind(11)]
fn readiness_refuses_a_repeated_first_draw_of_at_least_eight_bytes() {
    let first_bytes: [u8; 9] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= first_bytes.len());
    let drawn = &first_bytes[..length];
    let word = readiness(drawn.iter().copied());
    let all_zero = drawn.iter().all(|&byte| byte == 0);
    let repeated = drawn.iter().all(|&byte| byte == drawn[0]);
    if length == 0 {
        assert_eq!(word, bring_up_failure(STEP_NO_FIRST_BYTES));
    } else if all_zero {
        assert_eq!(word, bring_up_failure(STEP_FIRST_ALL_ZERO));
    } else if repeated && length >= MAXIMUM_BYTES {
        assert_eq!(word, bring_up_failure(STEP_FIRST_ALL_SAME));
    } else {
        assert_eq!(word, READY);
    }
}

/// Falsification: replayable `falsifications/entropy.verification.readiness_is_reported_exactly_when_a_first_byte_is_nonzero.patch`
/// Readiness is reported exactly when a first byte is nonzero. For any first draw of up to four
/// bytes, [`readiness`] answers [`READY`] exactly when one of them is nonzero. Otherwise it
/// names [`STEP_NO_FIRST_BYTES`] for an empty draw and [`STEP_FIRST_ALL_ZERO`] for one of
/// zeros. A draw this short is never judged for repeats.
#[kani::proof]
#[kani::unwind(6)]
fn readiness_is_reported_exactly_when_a_first_byte_is_nonzero() {
    let first_bytes: [u8; 4] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= first_bytes.len());
    let drawn = &first_bytes[..length];
    let word = readiness(drawn.iter().copied());
    if drawn.iter().any(|&byte| byte != 0) {
        assert_eq!(word, READY);
    } else if length == 0 {
        assert_eq!(word, bring_up_failure(STEP_NO_FIRST_BYTES));
    } else {
        assert_eq!(word, bring_up_failure(STEP_FIRST_ALL_ZERO));
    }
}
