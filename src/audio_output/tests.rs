use super::{
    DecodeError, Encoding, Format, FormatError, Opened, Operation, Position, ReplyError, Request,
    RequestError, RingError,
};
use crate::audio_output as audio;
use crate::service_error::Code;

extern crate std;
use std::string::ToString;
use std::vec::Vec;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`](super::VERSION) covers them and the crate's does
    /// not. A drifted opcode makes a driver start what a client meant to stop; a drifted bound lets
    /// one side send a ring or a write the other refuses. `every_public_number_is_pinned` reads this
    /// module's public constants against the `PINS` this list makes, so one added without its pin
    /// fails there.
    crate::audio_output::INTERFACE_ID => 28,
    crate::audio_output::VERSION => 0x0001_0000,
    crate::OPERATION_SHIFT => 56,
    crate::audio_output::TRANSFER_BYTES => 65_536,
    crate::audio_output::MAXIMUM_RING_BYTES => 65_536,
    crate::audio_output::MINIMUM_RING_BLOCKS => 2,
    crate::audio_output::MINIMUM_BLOCK_MILLISECONDS => 1,
    crate::audio_output::MINIMUM_RATE_HERTZ => 4_000,
    crate::audio_output::MAXIMUM_RATE_HERTZ => 192_000,
    crate::audio_output::MAXIMUM_CHANNELS => 2,
    crate::audio_output::DRIVER_DEFAULT => 0,
    crate::audio_output::MAXIMUM_WRITE_FRAMES => 32_768,
    crate::audio_output::Operation::VERSION_QUERY => Operation::from(0u8),
    crate::audio_output::Operation::OPEN => Operation::from(1u8),
    crate::audio_output::Operation::WRITE => Operation::from(2u8),
    crate::audio_output::Operation::POSITION => Operation::from(3u8),
    crate::audio_output::Operation::START => Operation::from(4u8),
    crate::audio_output::Operation::STOP => Operation::from(5u8),
    crate::audio_output::Operation::CLOSE => Operation::from(6u8),
    crate::audio_output::Encoding::Signed16LittleEndian as i128 => 1,
}

/// A small deterministic generator (xorshift64), so the fuzz-shaped tests below cover many inputs
/// without a dependency and fail the same way on every run.
struct Inputs(u64);

impl Inputs {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// A word with each byte zero half the time, so the accepting paths are reached as often as
    /// the refusals.
    fn sparse_word(&mut self) -> u64 {
        let mut word = self.next();
        let mask = self.next();
        for byte in 0..8 {
            if mask >> byte & 1 == 0 {
                word &= !(0xff << (byte * 8));
            }
        }
        word
    }
}

/// 16-bit stereo at 48 kHz, the format the tests use most.
fn stereo() -> Format {
    Format::new(Encoding::Signed16LittleEndian, 2, 48_000).unwrap()
}

/// The first word of `opcode` with `low` below it, written from the table and not from the
/// builders.
fn word(opcode: u64, low: u64) -> u64 {
    opcode << 56 | low
}

/// **Each operation's words sit where the module documentation says**, written from the text and
/// not from the constants.
#[test]
fn the_words_sit_where_the_documentation_says() {
    for (operation, opcode) in [
        (Operation::VERSION_QUERY, 0),
        (Operation::POSITION, 3),
        (Operation::START, 4),
        (Operation::STOP, 5),
        (Operation::CLOSE, 6),
    ] {
        assert_eq!(audio::bare(operation), Ok(word(opcode, 0)));
        assert_eq!(u8::from(operation), opcode as u8);
    }
    let format = stereo();
    assert_eq!(format.bits(), 48_000 | 2 << 32 | 1 << 40);
    assert_eq!(
        audio::open(format, 7_680, 960),
        (word(1, 48_000 | 2 << 32 | 1 << 40), 7_680 | 960 << 32)
    );
    assert_eq!(audio::write(1), Ok(word(2, 1)));
    assert_eq!(audio::write(32_768), Ok(word(2, 32_768)));
}

/// **The builders refuse what the interface does not carry.**
#[test]
fn the_builders_refuse_what_the_interface_does_not_carry() {
    assert_eq!(
        audio::write(0),
        Err(RequestError::FrameCountOutOfRange { frames: 0 })
    );
    assert_eq!(
        audio::write(32_769),
        Err(RequestError::FrameCountOutOfRange { frames: 32_769 })
    );
    for opcode in [1, 2, 7, 0xff] {
        let operation = Operation::from(opcode);
        assert_eq!(
            audio::bare(operation),
            Err(RequestError::CarriesArguments { operation })
        );
    }
}

/// **Every request a builder packs decodes to itself.**
#[test]
fn every_built_request_decodes_to_itself() {
    let format = Format::new(Encoding::Signed16LittleEndian, 1, 4_000).unwrap();
    for (ring, block) in [(0, 0), (u32::MAX, u32::MAX), (7_680, 960), (1, 0)] {
        let (first, sizes_word) = audio::open(format, ring, block);
        let Ok(Request::Open {
            format: read,
            ring_frames,
            block_frames,
        }) = Request::decode(first, sizes_word)
        else {
            panic!("an open did not decode");
        };
        assert_eq!((read, ring_frames, block_frames), (format, ring, block));
    }
    for frames in [1, 2, 960, 32_767, 32_768] {
        let first = audio::write(frames).unwrap();
        assert!(matches!(
            Request::decode(first, 0),
            Ok(Request::Write { frames: read }) if read == frames
        ));
    }
    let bare = [
        (Operation::VERSION_QUERY, Request::VersionQuery),
        (Operation::POSITION, Request::Position),
        (Operation::START, Request::Start),
        (Operation::STOP, Request::Stop),
        (Operation::CLOSE, Request::Close),
    ];
    for (operation, request) in bare {
        assert_eq!(
            Request::decode(audio::bare(operation).unwrap(), 0),
            Ok(request)
        );
    }
}

/// **Every opcode past 6 is unknown**, whatever the rest of the words hold, and is answered with
/// [`Code::UnknownOperation`].
#[test]
fn every_opcode_past_six_is_unknown() {
    for opcode in 7..=0xff_u8 {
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

/// **Each reserved bit of each operation is refused on its own**, with the bit named, and before
/// the arguments are read.
#[test]
fn every_reserved_bit_is_refused() {
    for opcode in 0..=6_u64 {
        let (defined_word_0, defined_word_1): (u64, u64) = match opcode {
            1 => ((1 << 48) - 1, u64::MAX),
            2 => (u64::from(u32::MAX), 0),
            _ => (0, 0),
        };
        // A valid base, so only the one bit makes it wrong.
        let (base_word_0, base_word_1) = match opcode {
            1 => audio::open(stereo(), 0, 0),
            2 => (audio::write(1).unwrap(), 0),
            _ => (word(opcode, 0), 0),
        };
        for bit in 0..56 {
            if defined_word_0 >> bit & 1 == 0 {
                let error = Request::decode(base_word_0 | 1 << bit, base_word_1).unwrap_err();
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
        for bit in 0..64 {
            if defined_word_1 >> bit & 1 == 0 {
                assert_eq!(
                    Request::decode(base_word_0, base_word_1 | 1 << bit),
                    Err(DecodeError::ReservedBitsSet {
                        word_0: 0,
                        word_1: 1 << bit
                    }),
                    "opcode {opcode}, second word bit {bit}"
                );
            }
        }
    }
    // A reserved bit beside a bad frame count is named as the reserved bit.
    assert!(matches!(
        Request::decode(word(2, 1 << 40), 0),
        Err(DecodeError::ReservedBitsSet { .. })
    ));
}

/// **An open's format is refused field by field**, in the documented order.
#[test]
fn an_open_with_a_bad_format_is_refused() {
    let open = |format: u64| Request::decode(word(1, format), 0);
    for value in [0_u8, 2, 0xff] {
        assert_eq!(
            open(48_000 | 2 << 32 | u64::from(value) << 40),
            Err(DecodeError::Format(FormatError::UnknownEncoding { value }))
        );
    }
    // The encoding is read before the channels.
    assert_eq!(
        open(48_000),
        Err(DecodeError::Format(FormatError::UnknownEncoding {
            value: 0
        }))
    );
    for channels in [0_u8, 3, 0xff] {
        assert_eq!(
            open(48_000 | u64::from(channels) << 32 | 1 << 40),
            Err(DecodeError::Format(FormatError::ChannelsOutOfRange {
                channels
            }))
        );
    }
    // The channels are read before the rate.
    assert_eq!(
        open(1 << 40),
        Err(DecodeError::Format(FormatError::ChannelsOutOfRange {
            channels: 0
        }))
    );
    for rate_hertz in [0, 3_999, 192_001, u32::MAX] {
        let error = open(u64::from(rate_hertz) | 1 << 32 | 1 << 40).unwrap_err();
        assert_eq!(
            error,
            DecodeError::Format(FormatError::RateOutOfRange { rate_hertz })
        );
        assert_eq!(error.code(), Code::InvalidInput);
    }
    for rate_hertz in [4_000_u32, 44_100, 48_000, 192_000] {
        assert!(open(u64::from(rate_hertz) | 1 << 32 | 1 << 40).is_ok());
    }
}

/// **A write of no frames or of more than the region's one-channel frames is refused.**
#[test]
fn a_write_out_of_range_is_refused() {
    for frames in [0, 32_769, u32::MAX] {
        let error = Request::decode(word(2, u64::from(frames)), 0).unwrap_err();
        assert_eq!(error, DecodeError::FrameCountOutOfRange { frames });
        assert_eq!(error.code(), Code::InvalidInput);
    }
}

/// **Decoding agrees with the documented rule on many words**, accepted ones rebuilding to the
/// same words.
#[test]
fn decode_agrees_with_the_rule_on_many_words() {
    let mut inputs = Inputs(0x2545_f491_4f6c_dd1d);
    let mut accepted = 0;
    for _ in 0..200_000 {
        let opcode = inputs.next() % 9;
        let first = word(opcode, inputs.sparse_word() >> 8);
        let argument_word = if inputs.next() & 1 == 0 {
            0
        } else {
            inputs.sparse_word()
        };
        let low = first & ((1 << 56) - 1);
        let expected = match opcode {
            0 | 3..=6 => low == 0 && argument_word == 0,
            1 => low >> 48 == 0 && Format::from_bits(low).is_ok(),
            2 => argument_word == 0 && (1..=32_768).contains(&low),
            _ => false,
        };
        let decoded = Request::decode(first, argument_word);
        assert_eq!(decoded.is_ok(), expected, "{first:#x} {argument_word:#x}");
        let rebuilt = match decoded {
            Ok(Request::Open {
                format,
                ring_frames,
                block_frames,
            }) => audio::open(format, ring_frames, block_frames),
            Ok(Request::Write { frames }) => (audio::write(frames).unwrap(), 0),
            Ok(_) => (audio::bare(Operation::from(opcode as u8)).unwrap(), 0),
            Err(_) => continue,
        };
        assert_eq!(rebuilt, (first, argument_word));
        accepted += 1;
    }
    assert!(accepted > 500, "only {accepted} words were accepted");
}

/// **A format reads back from its bits**, and refuses what [`Format::new`] refuses.
#[test]
fn a_format_reads_back_from_its_bits() {
    for channels in 0..=3 {
        for rate_hertz in [0, 3_999, 4_000, 8_000, 44_100, 192_000, 192_001] {
            let made = Format::new(Encoding::Signed16LittleEndian, channels, rate_hertz);
            let read = Format::from_bits(
                u64::from(rate_hertz) | u64::from(channels) << 32 | 1 << 40 | 0xff << 56,
            );
            assert_eq!(made, read);
            if let Ok(format) = made {
                assert_eq!(Format::from_bits(format.bits()), Ok(format));
                assert_eq!(format.channels(), channels);
                assert_eq!(format.rate_hertz(), rate_hertz);
                assert_eq!(format.encoding(), Encoding::Signed16LittleEndian);
                assert_eq!(format.frame_bytes(), usize::from(channels) * 2);
            }
        }
    }
}

/// **A write's bytes fit the transfer region exactly when the format says they do.** A frame
/// count whose byte size does not fit a 32-bit `usize` is `None`, neither a wrapped count nor a
/// panic.
#[test]
fn write_bytes_fit_the_region() {
    let mono = Format::new(Encoding::Signed16LittleEndian, 1, 48_000).unwrap();
    assert_eq!(mono.write_bytes(32_768), Some(65_536));
    assert_eq!(mono.write_bytes(32_769), None);
    assert_eq!(stereo().write_bytes(16_384), Some(65_536));
    assert_eq!(stereo().write_bytes(16_385), None);
    assert_eq!(stereo().write_bytes(0), Some(0));
    assert_eq!(stereo().write_bytes(0x4000_0000), None);
    assert_eq!(mono.write_bytes(0x8000_0000), None);
    assert_eq!(stereo().write_bytes(u32::MAX), None);
}

/// **A ring is accepted exactly by its four rules**, refused in the documented order.
#[test]
fn a_ring_keeps_its_rules() {
    let format = stereo();
    assert!(Opened::new(format, 7_680, 960).is_ok());
    // 48 frames is a millisecond at 48 kHz; 47 is not.
    assert!(Opened::new(format, 96, 48).is_ok());
    assert_eq!(
        Opened::new(format, 94, 47),
        Err(RingError::BlockTooShort { block_frames: 47 })
    );
    assert_eq!(
        Opened::new(format, 0, 0),
        Err(RingError::BlockTooShort { block_frames: 0 })
    );
    assert_eq!(
        Opened::new(format, 959, 960),
        Err(RingError::TooFewBlocks {
            ring_frames: 959,
            block_frames: 960
        })
    );
    assert_eq!(
        Opened::new(format, 960, 960),
        Err(RingError::TooFewBlocks {
            ring_frames: 960,
            block_frames: 960
        })
    );
    assert_eq!(
        Opened::new(format, 2_000, 960),
        Err(RingError::NotWholeBlocks {
            ring_frames: 2_000,
            block_frames: 960
        })
    );
    // 16,384 stereo frames are 65,536 bytes; 16,386 are past them.
    assert!(Opened::new(format, 16_384, 1_024).is_ok());
    assert_eq!(
        Opened::new(format, 16_386, 2_731 * 3 + 193),
        Err(RingError::TooFewBlocks {
            ring_frames: 16_386,
            block_frames: 8_386
        })
    );
    assert_eq!(
        Opened::new(format, 16_386, 8_193),
        Err(RingError::TooLarge {
            ring_frames: 16_386
        })
    );
    assert_eq!(
        Opened::new(format, u32::MAX - 1, u32::MAX / 2),
        Err(RingError::TooLarge {
            ring_frames: u32::MAX - 1
        })
    );
    let mono = Format::new(Encoding::Signed16LittleEndian, 1, 48_000).unwrap();
    assert!(Opened::new(mono, 32_768, 1_024).is_ok());
}

/// **A ring is accepted exactly by the rule on many sizes.**
#[test]
fn a_ring_agrees_with_the_rule_on_many_sizes() {
    let mut inputs = Inputs(0x853c_49e6_748f_ea9b);
    for _ in 0..100_000 {
        let format = Format::new(
            Encoding::Signed16LittleEndian,
            1 + (inputs.next() % 2) as u8,
            4_000 + (inputs.next() % 188_001) as u32,
        )
        .unwrap();
        let block = (inputs.next() % 20_000) as u32;
        let ring = if inputs.next() & 1 == 0 {
            block.saturating_mul(1 + (inputs.next() % 20) as u32)
        } else {
            (inputs.next() % 40_000) as u32
        };
        let (rate, block_64, ring_64) = (
            u64::from(format.rate_hertz()),
            u64::from(block),
            u64::from(ring),
        );
        let expected = block_64 * 1_000 >= rate
            && ring_64 >= 2 * block_64
            && ring_64.is_multiple_of(block_64)
            && ring_64 * format.frame_bytes() as u64 <= 65_536;
        let opened = Opened::new(format, ring, block);
        assert_eq!(opened.is_ok(), expected, "{format:?} {ring} {block}");
        if let Ok(opened) = opened {
            let (reply_0, reply_1) = opened.words();
            assert_eq!(Opened::decode(reply_0, reply_1), Ok(opened));
            assert_eq!(
                (opened.format(), opened.ring_frames(), opened.block_frames()),
                (format, ring, block)
            );
        }
    }
}

/// **The reply to an open is read back or refused**, never read with a bit it does not define.
#[test]
fn an_open_reply_is_read_or_refused() {
    let opened = Opened::new(stereo(), 7_680, 960).unwrap();
    let (reply_0, reply_1) = opened.words();
    assert_eq!(reply_0, 48_000 | 2 << 32 | 1 << 40);
    assert_eq!(reply_1, 7_680 | 960 << 32);
    assert_eq!(Opened::decode(reply_0, reply_1), Ok(opened));
    for bit in 48..63 {
        assert_eq!(
            Opened::decode(reply_0 | 1 << bit, reply_1),
            Err(ReplyError::ReservedBitsSet {
                word_0: 1 << bit,
                word_1: 0
            })
        );
    }
    assert_eq!(
        Opened::decode(reply_0 & !(0xff << 40), reply_1),
        Err(ReplyError::Format(FormatError::UnknownEncoding {
            value: 0
        }))
    );
    assert_eq!(
        Opened::decode(reply_0, 7_681 | 960 << 32),
        Err(ReplyError::Ring(RingError::NotWholeBlocks {
            ring_frames: 7_681,
            block_frames: 960
        }))
    );
    for code in [
        Code::Busy,
        Code::BadState,
        Code::InvalidInput,
        Code::InputOutputError,
    ] {
        let (reply_0, reply_1) = audio::refusal(code);
        assert_eq!(reply_1, 0);
        let error = Opened::decode(reply_0, reply_1).unwrap_err();
        assert_eq!(error, ReplyError::Refused { word: code.word() });
        let ReplyError::Refused { word } = error else {
            unreachable!()
        };
        assert_eq!(
            Code::from_word(word),
            Some(crate::service_error::Decoded::Code(code))
        );
    }
    // A refusal with a second word is broken, not a refusal.
    let (busy, _) = audio::refusal(Code::Busy);
    assert_eq!(
        Opened::decode(busy, 1),
        Err(ReplyError::ReservedBitsSet {
            word_0: 0,
            word_1: 1
        })
    );
}

/// **A position reads back as sent**, and a count of `2^63` or more is neither made nor read.
#[test]
fn a_position_reads_back_as_sent() {
    for (played, silence) in [(0, 0), (1, 0), (0, 1), (i64::MAX as u64, i64::MAX as u64)] {
        let position = Position::new(played, silence).unwrap();
        assert_eq!(position.words(), (played, silence));
        assert_eq!(Position::decode(played, silence), Ok(position));
        assert_eq!(position.played_frames(), played);
        assert_eq!(position.silence_frames(), silence);
    }
    assert_eq!(Position::new(1 << 63, 0), None);
    assert_eq!(Position::new(0, 1 << 63), None);
    assert_eq!(
        Position::decode(0, 1 << 63),
        Err(ReplyError::ReservedBitsSet {
            word_0: 0,
            word_1: 1 << 63
        })
    );
    let (reply_0, reply_1) = audio::refusal(Code::BadState);
    assert_eq!(
        Position::decode(reply_0, reply_1),
        Err(ReplyError::Refused {
            word: Code::BadState.word()
        })
    );
    assert_eq!(
        Position::decode(reply_0, 5),
        Err(ReplyError::ReservedBitsSet {
            word_0: 0,
            word_1: 5
        })
    );
}

/// **An acknowledgment is both words zero**, a refusal, or broken.
#[test]
fn an_acknowledgment_is_zero_or_a_refusal() {
    assert_eq!(audio::acknowledged(0, 0), Ok(()));
    assert_eq!(
        audio::acknowledged(1, 0),
        Err(ReplyError::ReservedBitsSet {
            word_0: 1,
            word_1: 0
        })
    );
    assert_eq!(
        audio::acknowledged(0, 1),
        Err(ReplyError::ReservedBitsSet {
            word_0: 0,
            word_1: 1
        })
    );
    for code in [Code::InvalidInput, Code::InputOutputError] {
        let (reply_0, reply_1) = audio::refusal(code);
        assert_eq!(
            audio::acknowledged(reply_0, reply_1),
            Err(ReplyError::Refused { word: code.word() })
        );
    }
}

/// **Every reply reader agrees with the rule on many words.**
#[test]
fn the_reply_readers_agree_with_the_rule_on_many_words() {
    let mut inputs = Inputs(0xda94_2042_e4dd_58b5);
    for _ in 0..200_000 {
        let reply_0 = inputs.sparse_word();
        let reply_1 = if inputs.next() & 1 == 0 {
            0
        } else {
            inputs.sparse_word()
        };
        let negative = reply_0 >> 63 == 1;
        let refusal = negative && reply_1 == 0;
        let refused = Err(ReplyError::Refused {
            word: reply_0 as i64,
        });
        assert_eq!(
            audio::acknowledged(reply_0, reply_1).is_ok(),
            reply_0 == 0 && reply_1 == 0
        );
        assert_eq!(
            Position::decode(reply_0, reply_1).is_ok(),
            !negative && reply_1 >> 63 == 0
        );
        if refusal {
            assert_eq!(audio::acknowledged(reply_0, reply_1), refused);
            assert_eq!(
                Position::decode(reply_0, reply_1),
                refused.map(|()| unreachable!())
            );
            assert_eq!(
                Opened::decode(reply_0, reply_1),
                refused.map(|()| unreachable!())
            );
        }
        if let Ok(opened) = Opened::decode(reply_0, reply_1) {
            assert_eq!(opened.words(), (reply_0, reply_1));
        }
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
        DecodeError::Format(FormatError::RateOutOfRange { rate_hertz: 3 }).to_string(),
        DecodeError::FrameCountOutOfRange { frames: 40_000 }.to_string(),
        FormatError::UnknownEncoding { value: 7 }.to_string(),
        FormatError::ChannelsOutOfRange { channels: 5 }.to_string(),
        RequestError::FrameCountOutOfRange { frames: 0 }.to_string(),
        RequestError::CarriesArguments {
            operation: Operation::OPEN,
        }
        .to_string(),
        RingError::BlockTooShort { block_frames: 11 }.to_string(),
        RingError::TooFewBlocks {
            ring_frames: 12,
            block_frames: 13,
        }
        .to_string(),
        RingError::NotWholeBlocks {
            ring_frames: 14,
            block_frames: 15,
        }
        .to_string(),
        RingError::TooLarge { ring_frames: 16 }.to_string(),
        ReplyError::Refused { word: -277 }.to_string(),
        ReplyError::ReservedBitsSet {
            word_0: 0x30,
            word_1: 0x40,
        }
        .to_string(),
        ReplyError::Format(FormatError::ChannelsOutOfRange { channels: 17 }).to_string(),
        ReplyError::Ring(RingError::TooLarge { ring_frames: 18 }).to_string(),
    ]
    .into_iter()
    .collect();
    let named = [
        "9", "0x10", "3 Hz", "40000", "7", "5", "0", "1", "11", "12", "14", "16", "-277", "0x30",
        "17", "18",
    ];
    for (message, number) in messages.iter().zip(named) {
        assert!(
            message.contains(number),
            "{message:?} does not name {number}"
        );
    }
    assert!(messages[1].contains("0x20") && messages[13].contains("0x40"));
}
