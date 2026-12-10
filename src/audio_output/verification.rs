//! Machine-checked proofs (Kani) of the audio output interface's packers and readers: a driver's
//! decoder accepts exactly the requests the module documentation defines and each rebuilds to its
//! words, a format and a ring are accepted exactly by their rules, and a reply is refused or read
//! back exactly. Behind `#[cfg(kani)]`, so only `cargo kani` compiles them.

use crate::audio_output::{
    self as audio, DecodeError, Format, Opened, Position, ReplyError, Request,
};

/// Whether `word`'s format bits name a format the interface carries, written from the module
/// documentation and not from the code: encoding 1, one or two channels, a rate from 4,000 to
/// 192,000 frames a second.
fn format_is_valid(word: u64) -> bool {
    let rate = word & 0xffff_ffff;
    let channels = (word >> 32) & 0xff;
    let encoding = (word >> 40) & 0xff;
    encoding == 1 && (1..=2).contains(&channels) && (4_000..=192_000).contains(&rate)
}

/// Falsification: replayable
/// `falsifications/audio_output.verification.a_request_is_accepted_exactly_by_the_rule_and_rebuilds.patch`
/// **A driver's decoder accepts exactly the requests the documentation defines, and each rebuilds to
/// the same two words**, for every pair of words. A refusal for an unknown operation answers
/// `UnknownOperation`, and every other refusal `InvalidInput`.
#[kani::proof]
fn a_request_is_accepted_exactly_by_the_rule_and_rebuilds() {
    let first_word: u64 = kani::any();
    let second_word: u64 = kani::any();
    let opcode = first_word >> 56;
    let low = first_word & ((1 << 56) - 1);
    let accepted = match opcode {
        0 | 3..=6 => low == 0 && second_word == 0,
        1 => low >> 48 == 0 && format_is_valid(low),
        2 => second_word == 0 && (1..=32_768).contains(&low),
        _ => false,
    };
    let outcome = Request::decode(first_word, second_word);
    assert!(outcome.is_ok() == accepted);
    match outcome {
        Ok(Request::Open {
            format,
            ring_frames,
            block_frames,
        }) => assert!(audio::open(format, ring_frames, block_frames) == (first_word, second_word)),
        Ok(Request::Write { frames }) => {
            assert!(second_word == 0 && audio::write(frames) == Ok(first_word));
        }
        Ok(_) => {
            let operation = audio::Operation::from(opcode as u8);
            assert!(second_word == 0 && audio::bare(operation) == Ok(first_word));
        }
        Err(error) => {
            let unknown = matches!(error, DecodeError::UnknownOperation { .. });
            assert!(unknown == (opcode > 6));
            assert!((error.code() == crate::service_error::Code::UnknownOperation) == unknown);
        }
    }
}

/// Falsification: replayable
/// `falsifications/audio_output.verification.a_format_is_accepted_exactly_by_the_rule_and_reads_back.patch`
/// **A format is read from a word exactly when the documentation allows it**, whatever the bits
/// above 47 hold, and its bits read back to the same format.
#[kani::proof]
fn a_format_is_accepted_exactly_by_the_rule_and_reads_back() {
    let word: u64 = kani::any();
    let read = Format::from_bits(word);
    assert!(read.is_ok() == format_is_valid(word));
    if let Ok(format) = read {
        assert!(format.bits() == word & 0xffff_ffff_ffff);
        assert!(Format::from_bits(format.bits()) == Ok(format));
        assert!(format.frame_bytes() == 2 * format.channels() as usize);
    }
}

/// Falsification: replayable
/// `falsifications/audio_output.verification.a_ring_is_accepted_exactly_by_the_rule.patch` **A
/// ring is accepted exactly by its rules**, for every valid format and every pair of sizes: a
/// block of at least a millisecond, a ring of a whole number of blocks and at least two of them,
/// and at most 65,536 bytes. An accepted ring's reply reads back to itself.
#[kani::proof]
fn a_ring_is_accepted_exactly_by_the_rule() {
    let format_word: u64 = kani::any();
    kani::assume(format_is_valid(format_word));
    let format = Format::from_bits(format_word).unwrap();
    let ring: u32 = kani::any();
    let block: u32 = kani::any();
    let (rate, ring_64, block_64) = (
        u64::from(format.rate_hertz()),
        u64::from(ring),
        u64::from(block),
    );
    let accepted = block_64 * 1_000 >= rate
        && ring_64 >= 2 * block_64
        && ring_64.is_multiple_of(block_64)
        && ring_64 * u64::from(format.channels()) * 2 <= 65_536;
    let opened = Opened::new(format, ring, block);
    assert!(opened.is_ok() == accepted);
    if let Ok(opened) = opened {
        let (reply_0, reply_1) = opened.words();
        assert!(Opened::decode(reply_0, reply_1) == Ok(opened));
    }
}

/// Falsification: replayable
/// `falsifications/audio_output.verification.a_reply_is_refused_or_read_back_exactly.patch` **Every
/// pair of reply words is a refusal, a reply read back exactly, or broken**: a negative `r0` beside
/// a zero `r1` is a refusal to every reader; an acknowledgement is both words zero; a position is
/// two counts below `2^63`; and an open's reply is read only when it rebuilds to the same words.
#[kani::proof]
fn a_reply_is_refused_or_read_back_exactly() {
    let reply_0: u64 = kani::any();
    let reply_1: u64 = kani::any();
    let refusal = reply_0 >> 63 == 1 && reply_1 == 0;
    let refused = ReplyError::Refused {
        word: reply_0 as i64,
    };
    let acknowledged = audio::acknowledged(reply_0, reply_1);
    assert!(acknowledged.is_ok() == (reply_0 == 0 && reply_1 == 0));
    let position = Position::decode(reply_0, reply_1);
    assert!(position.is_ok() == ((reply_0 | reply_1) >> 63 == 0));
    if let Ok(position) = position {
        assert!(position.words() == (reply_0, reply_1));
    }
    let opened = Opened::decode(reply_0, reply_1);
    if let Ok(opened) = opened {
        assert!(opened.words() == (reply_0, reply_1));
    }
    if refusal {
        assert!(acknowledged == Err(refused));
        assert!(position == Err(refused));
        assert!(opened == Err(refused));
    } else {
        assert!(acknowledged != Err(refused));
        assert!(position != Err(refused));
        assert!(opened != Err(refused));
    }
}
