//! **The audio output interface** (client to audio driver): how a program with samples to play
//! hands them to the one process that drives a sound device, and learns how far playback has got.
//!
//! The driver keeps its own ring of samples, which its device reads in a loop, and no client maps
//! it. A client shares a transfer region of [`TRANSFER_BYTES`] with the driver, writes samples
//! there and sends [`Operation::WRITE`]. The driver copies the frames into its ring and replies
//! once they are there, so a full ring holds the reply back, and that is the flow control. When
//! the ring runs dry, the driver plays silence, counts the frames it substituted, and the stream
//! goes on: the next write succeeds, and [`Operation::POSITION`] reports the count.
//!
//! Each operation is a `CALL` of two words with a reply of two, `r0` and `r1`. A refusal is the
//! word of a [`Code`] in `r0`, with `r1` zero. In a reply, the driver sends zero in every bit and
//! word the operation does not define.

//! # A session
//!
//! A client sends [`Operation::OPEN`] with the format it wants ([`Format`]) and the ring and block
//! sizes it asks for, in frames. The driver sets the nearest format it can and adjusts the sizes to
//! its limits, never refusing them, and the reply ([`Opened`]) carries what it set, the real rate
//! included. A size of [`DRIVER_DEFAULT`] asks for the driver's own. A client may then write ahead
//! of [`Operation::START`], which begins playback and zeroes both counts. [`Operation::STOP`]
//! finishes the block playing, halts, and drops what the ring still held, so the next start begins
//! from an empty ring. [`Operation::CLOSE`] stops and gives the driver up.
//!
//! The driver serves one holder at a time. A mixer that holds the driver serves this same interface
//! to many clients, so a client cannot tell which of the two it was handed. The driver refuses:
//!
//! - an open while another caller holds it with [`Code::Busy`];
//! - an open by the caller that holds it, and every other operation but the version query from a
//!   caller that does not, with [`Code::BadState`];
//! - a start while playing and a stop while stopped with [`Code::BadState`];
//! - a write while stopped that the ring's free frames cannot hold whole with [`Code::BadState`],
//!   since the start that would free them can never come from a client that waits in its write;
//! - a write of more frames than the transfer region holds in the format set
//!   ([`Format::write_bytes`]) with [`Code::InvalidInput`];
//! - every request [`Request::decode`] refuses with [`DecodeError::code`].
//!
//! A device that fails is answered [`Code::InputOutputError`], to whatever request found the
//! failure: the engine that feeds it never went idle after a halt, say, or a write was stranded
//! because nothing would wake the driver to finish it. The stream is over, and the holder may
//! reopen it with [`Operation::CLOSE`] and then [`Operation::OPEN`].
//!
//! The interface is output only. A capture interface is a later one of the same shape.

//! # Identity
//!
//! [`INTERFACE_ID`] 28 and [`VERSION`] `1 << 16`. The crate's own [`VERSION`](crate::VERSION)
//! does not cover this module.
//!
//! *(The module's name, its interface id and every name in it are provisional.)*
//!
//! # Examples
//!
//! ```
//! use moho_abi::audio_output::{self as audio, Encoding, Format, Opened, Position, Request};
//!
//! // A tone program asks for 16-bit stereo at 48 kHz and the driver's own ring and block sizes.
//! let wanted = Format::new(Encoding::Signed16LittleEndian, 2, 48_000)?;
//! let (first_word, second_word) = audio::open(wanted, audio::DRIVER_DEFAULT, audio::DRIVER_DEFAULT);
//! assert!(matches!(Request::decode(first_word, second_word), Ok(Request::Open { .. })));
//!
//! // The driver sets the rate its clock gives, a 7,680-frame ring in 960-frame blocks.
//! let set = Format::new(Encoding::Signed16LittleEndian, 2, 48_336)?;
//! let (reply_0, reply_1) = Opened::new(set, 7_680, 960)?.words();
//! let opened = Opened::decode(reply_0, reply_1)?;
//! assert_eq!(opened.format().rate_hertz(), 48_336);
//! assert_eq!(opened.format().write_bytes(960), Some(3_840));
//!
//! // Later, the client asks how far playback has got.
//! let (reply_0, reply_1) = Position::new(96_000, 480).unwrap().words();
//! let position = Position::decode(reply_0, reply_1)?;
//! assert_eq!((position.played_frames(), position.silence_frames()), (96_000, 480));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::service_error::Code;

/// The interface's version, 1.0: the breaking part in bits 31:16 and the additions part in bits
/// 15:0.
///
/// The version covers every number a peer compiles in: each [`Operation`] and its words, the
/// format's fields and bounds, each [`Encoding`], the ring's rules and [`TRANSFER_BYTES`]. A new
/// operation or encoding is an additions change; a change to the meaning of anything already here
/// raises the breaking part.
///
/// No request carries the version. A program declares it beside [`INTERFACE_ID`] in the note that
/// lists its interfaces, and asks a driver which versions it serves with
/// [`Operation::VERSION_QUERY`].
pub const VERSION: u32 = 1 << 16;

/// This interface's number: 28, naming the audio output interface. The number is this interface's
/// for good; a format change is a new version, never a new number.
pub const INTERFACE_ID: u64 = 28;

/// The transfer region a client shares with the driver, in bytes: where the samples of one
/// [`Operation::WRITE`] wait. The driver reads only the bytes of the frames the write names, and
/// treats them as data.
pub const TRANSFER_BYTES: usize = 65_536;

/// The largest ring a driver sets, in bytes: about 341 milliseconds of 16-bit stereo at 48 kHz.
pub const MAXIMUM_RING_BYTES: usize = 65_536;

/// The fewest blocks a ring holds, so the device plays one while the driver refills another.
pub const MINIMUM_RING_BLOCKS: u32 = 2;

/// The shortest block a driver sets, in milliseconds, at the rate it set.
pub const MINIMUM_BLOCK_MILLISECONDS: u32 = 1;

/// The lowest rate a format may name, in frames a second.
pub const MINIMUM_RATE_HERTZ: u32 = 4_000;

/// The highest rate a format may name, in frames a second.
pub const MAXIMUM_RATE_HERTZ: u32 = 192_000;

/// The most channels a format may name: two, interleaved left first.
pub const MAXIMUM_CHANNELS: u8 = 2;

/// The ring or block size in an [`Operation::OPEN`] that asks for the driver's own.
pub const DRIVER_DEFAULT: u32 = 0;

/// The most frames one [`Operation::WRITE`] may name: the transfer region's bytes in one-channel
/// frames. The format the driver set may hold fewer ([`Format::write_bytes`]).
pub const MAXIMUM_WRITE_FRAMES: u32 = 32_768;

// The arithmetic, checked by the build.
const _: () = {
    assert!(MAXIMUM_WRITE_FRAMES as usize * SAMPLE_BYTES == TRANSFER_BYTES);
    assert!(MINIMUM_RATE_HERTZ <= MAXIMUM_RATE_HERTZ);
    // The smallest legal ring, two blocks of a millisecond at the highest rate in stereo, fits.
    assert!(
        (MAXIMUM_RATE_HERTZ / 1_000 * MINIMUM_BLOCK_MILLISECONDS * MINIMUM_RING_BLOCKS) as usize
            * MAXIMUM_CHANNELS as usize
            * SAMPLE_BYTES
            <= MAXIMUM_RING_BYTES
    );
};

/// One sample of [`Encoding::Signed16LittleEndian`], in bytes.
const SAMPLE_BYTES: usize = 2;

/// **An operation of the audio output interface**: the opcode in bits 63:56 of a request's first
/// word. A value this crate does not name survives [`From<u8>`], so a driver can refuse it as
/// unknown ([`Request::decode`]).
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Operation(u8);

impl From<u8> for Operation {
    fn from(opcode: u8) -> Self {
        Self(opcode)
    }
}

impl From<Operation> for u8 {
    fn from(operation: Operation) -> u8 {
        operation.0
    }
}

impl Operation {
    /// **Ask which versions of this interface the driver serves.** Both words are 0, from any
    /// caller, holder or not. Reply `r0` = the
    /// [`ServedVersions`](crate::served_versions::ServedVersions) word.
    pub const VERSION_QUERY: Self = Self(0);
    /// **Take the driver and propose a format**: the [`Format`] in bits 47:0 of the first word, and
    /// in the second the ring size in frames in bits 31:0 and the block size in frames in bits
    /// 63:32, either [`DRIVER_DEFAULT`]. Reply an [`Opened`].
    pub const OPEN: Self = Self(1);
    /// **Play frames from the transfer region**: the frame count, 1 to [`MAXIMUM_WRITE_FRAMES`], in
    /// bits 31:0 of the first word, the second word 0. The samples start at the region's first
    /// byte. Reply `r0` = 0 once every frame is in the ring.
    pub const WRITE: Self = Self(2);
    /// **Ask how far playback has got.** Both words carry nothing else. Reply a [`Position`].
    pub const POSITION: Self = Self(3);
    /// **Begin playback**, zeroing both counts of [`Position`]. Both words carry nothing else.
    /// Reply `r0` = 0.
    pub const START: Self = Self(4);
    /// **Finish the block playing and halt**, dropping the frames the ring still holds. Both words
    /// carry nothing else. Reply `r0` = 0.
    pub const STOP: Self = Self(5);
    /// **Stop, and give the driver up.** Both words carry nothing else. Reply `r0` = 0.
    pub const CLOSE: Self = Self(6);
}

/// The operation's bits of a first word.
const OPERATION_BITS: u64 = 0xff << crate::OPERATION_SHIFT;
/// The format's bits: the rate in 31:0, the channels in 39:32 and the encoding in 47:40.
const FORMAT_BITS: u64 = 0xffff_ffff_ffff;
/// The frame count's bits of a write's first word.
const FRAME_COUNT_BITS: u64 = 0xffff_ffff;

/// The first word of a request: `operation` in bits 63:56 and `low` below them.
const fn first_word(operation: Operation, low: u64) -> u64 {
    ((operation.0 as u64) << crate::OPERATION_SHIFT) | low
}

/// **How the samples are laid out**: one byte from a closed set. Zero is no encoding, so a format
/// nobody wrote never reads as one.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Encoding {
    /// Signed 16-bit samples, little-endian, the channels of one frame interleaved left first.
    #[doc(alias = "S16_LE")]
    Signed16LittleEndian = 1,
}

/// **A sample format**: an [`Encoding`], one or two channels, and a rate in frames a second. Every
/// value of this type is one the interface carries; [`Format::new`] refuses any other.
///
/// In a word, the rate sits in bits 31:0, the channels in bits 39:32 and the encoding in bits
/// 47:40.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Format {
    encoding: Encoding,
    channels: u8,
    rate_hertz: u32,
}

impl Format {
    /// **A format of `channels` channels at `rate_hertz`.**
    ///
    /// # Errors
    ///
    /// [`FormatError::ChannelsOutOfRange`] for channels outside 1 to [`MAXIMUM_CHANNELS`], then
    /// [`FormatError::RateOutOfRange`] for a rate outside [`MINIMUM_RATE_HERTZ`] to
    /// [`MAXIMUM_RATE_HERTZ`].
    pub const fn new(
        encoding: Encoding,
        channels: u8,
        rate_hertz: u32,
    ) -> Result<Self, FormatError> {
        if channels < 1 || channels > MAXIMUM_CHANNELS {
            return Err(FormatError::ChannelsOutOfRange { channels });
        }
        if rate_hertz < MINIMUM_RATE_HERTZ || rate_hertz > MAXIMUM_RATE_HERTZ {
            return Err(FormatError::RateOutOfRange { rate_hertz });
        }
        Ok(Self {
            encoding,
            channels,
            rate_hertz,
        })
    }

    /// The encoding.
    #[must_use]
    pub const fn encoding(self) -> Encoding {
        self.encoding
    }

    /// The channels in a frame.
    #[must_use]
    pub const fn channels(self) -> u8 {
        self.channels
    }

    /// The rate, in frames a second.
    #[must_use]
    pub const fn rate_hertz(self) -> u32 {
        self.rate_hertz
    }

    /// One frame, in bytes: a sample of each channel.
    #[must_use]
    pub const fn frame_bytes(self) -> usize {
        self.channels as usize * SAMPLE_BYTES
    }

    /// **The bytes `frames` frames take in the transfer region**, or `None` when the region does
    /// not hold them. A driver answers a write of more with [`Code::InvalidInput`] and copies
    /// nothing.
    #[must_use]
    pub const fn write_bytes(self, frames: u32) -> Option<usize> {
        let bytes = frames as usize * self.frame_bytes();
        if bytes <= TRANSFER_BYTES {
            Some(bytes)
        } else {
            None
        }
    }

    /// The format's bits, 47:0 of a word.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.rate_hertz as u64 | (self.channels as u64) << 32 | (self.encoding as u64) << 40
    }

    /// **Read a format from bits 47:0 of `word`**, whatever the bits above hold.
    ///
    /// # Errors
    ///
    /// [`FormatError::UnknownEncoding`] for an encoding this crate does not name, then the
    /// refusals of [`Format::new`].
    pub const fn from_bits(word: u64) -> Result<Self, FormatError> {
        let encoding = match (word >> 40) as u8 {
            1 => Encoding::Signed16LittleEndian,
            value => return Err(FormatError::UnknownEncoding { value }),
        };
        Self::new(encoding, (word >> 32) as u8, word as u32)
    }
}

/// Why a format was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FormatError {
    /// The encoding byte names no [`Encoding`].
    #[non_exhaustive]
    UnknownEncoding {
        /// The byte as written.
        value: u8,
    },
    /// The channel count is outside 1 to [`MAXIMUM_CHANNELS`].
    #[non_exhaustive]
    ChannelsOutOfRange {
        /// The count as written.
        channels: u8,
    },
    /// The rate is outside [`MINIMUM_RATE_HERTZ`] to [`MAXIMUM_RATE_HERTZ`].
    #[non_exhaustive]
    RateOutOfRange {
        /// The rate as written.
        rate_hertz: u32,
    },
}

impl core::fmt::Display for FormatError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            FormatError::UnknownEncoding { value } => {
                write!(formatter, "{value} is not an encoding of this interface")
            }
            FormatError::ChannelsOutOfRange { channels } => write!(
                formatter,
                "{channels} channels is outside 1..={MAXIMUM_CHANNELS}"
            ),
            FormatError::RateOutOfRange { rate_hertz } => write!(
                formatter,
                "{rate_hertz} Hz is outside {MINIMUM_RATE_HERTZ}..={MAXIMUM_RATE_HERTZ}"
            ),
        }
    }
}

impl core::error::Error for FormatError {}

/// **The words of [`Operation::OPEN`]**: `format`, and the ring and block sizes asked for in
/// frames, each [`DRIVER_DEFAULT`] for the driver's own. The driver adjusts any size to its limits.
#[must_use]
pub const fn open(format: Format, ring_frames: u32, block_frames: u32) -> (u64, u64) {
    (
        first_word(Operation::OPEN, format.bits()),
        ring_frames as u64 | (block_frames as u64) << 32,
    )
}

/// **The first word of [`Operation::WRITE`]** of `frames` frames; the second word is 0.
///
/// # Errors
///
/// [`RequestError::FrameCountOutOfRange`] for a count outside 1 to [`MAXIMUM_WRITE_FRAMES`].
pub const fn write(frames: u32) -> Result<u64, RequestError> {
    if frames < 1 || frames > MAXIMUM_WRITE_FRAMES {
        return Err(RequestError::FrameCountOutOfRange { frames });
    }
    Ok(first_word(Operation::WRITE, frames as u64))
}

/// **The first word of an operation that carries nothing**: [`Operation::VERSION_QUERY`],
/// [`Operation::POSITION`], [`Operation::START`], [`Operation::STOP`] or [`Operation::CLOSE`]. The
/// second word is 0.
///
/// # Errors
///
/// [`RequestError::CarriesArguments`] for [`Operation::OPEN`], [`Operation::WRITE`] and an
/// operation this crate does not name.
pub const fn bare(operation: Operation) -> Result<u64, RequestError> {
    match operation.0 {
        0 | 3..=6 => Ok(first_word(operation, 0)),
        _ => Err(RequestError::CarriesArguments { operation }),
    }
}

/// Why a builder refused to pack a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RequestError {
    /// A write's frame count is outside 1 to [`MAXIMUM_WRITE_FRAMES`].
    #[non_exhaustive]
    FrameCountOutOfRange {
        /// The count passed.
        frames: u32,
    },
    /// The operation carries arguments, or is not one of this interface.
    #[non_exhaustive]
    CarriesArguments {
        /// The operation passed.
        operation: Operation,
    },
}

impl core::fmt::Display for RequestError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RequestError::FrameCountOutOfRange { frames } => write!(
                formatter,
                "frame count {frames} is outside 1..={MAXIMUM_WRITE_FRAMES}"
            ),
            RequestError::CarriesArguments { operation } => write!(
                formatter,
                "operation {} is not one that carries nothing",
                operation.0
            ),
        }
    }
}

impl core::error::Error for RequestError {}

/// **A request a driver accepts**: an operation this interface defines, with nothing set where it
/// carries nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Request {
    /// [`Operation::VERSION_QUERY`].
    VersionQuery,
    /// [`Operation::OPEN`].
    #[non_exhaustive]
    Open {
        /// The format proposed.
        format: Format,
        /// The ring size asked for, in frames, or [`DRIVER_DEFAULT`].
        ring_frames: u32,
        /// The block size asked for, in frames, or [`DRIVER_DEFAULT`].
        block_frames: u32,
    },
    /// [`Operation::WRITE`].
    #[non_exhaustive]
    Write {
        /// The frames to play, 1 to [`MAXIMUM_WRITE_FRAMES`].
        frames: u32,
    },
    /// [`Operation::POSITION`].
    Position,
    /// [`Operation::START`].
    Start,
    /// [`Operation::STOP`].
    Stop,
    /// [`Operation::CLOSE`].
    Close,
}

impl Request {
    /// **Read a request's two words, refusing one a driver does not serve.** Refusing a set
    /// reserved bit, rather than ignoring it, leaves the bit free for a later version. A driver
    /// answers a refusal with the word of [`DecodeError::code`] and does nothing else.
    ///
    /// # Errors
    ///
    /// In this order:
    ///
    /// - [`DecodeError::UnknownOperation`] when the operation is not 0 to 6.
    /// - [`DecodeError::ReservedBitsSet`] when a bit the operation does not define is set: bits
    ///   55:48 of the first word for [`Operation::OPEN`], bits 55:32 and the second word for
    ///   [`Operation::WRITE`], and bits 55:0 and the second word for every other operation.
    /// - [`DecodeError::Format`] when an open's format is one [`Format::from_bits`] refuses.
    /// - [`DecodeError::FrameCountOutOfRange`] when a write's count is 0 or past
    ///   [`MAXIMUM_WRITE_FRAMES`].
    pub const fn decode(first_word: u64, second_word: u64) -> Result<Self, DecodeError> {
        let operation = Operation((first_word >> crate::OPERATION_SHIFT) as u8);
        let (defined_first, defined_second) = match operation.0 {
            1 => (FORMAT_BITS, u64::MAX),
            2 => (FRAME_COUNT_BITS, 0),
            0 | 3..=6 => (0, 0),
            _ => return Err(DecodeError::UnknownOperation { operation }),
        };
        let reserved_first = first_word & !OPERATION_BITS & !defined_first;
        let reserved_second = second_word & !defined_second;
        if reserved_first != 0 || reserved_second != 0 {
            return Err(DecodeError::ReservedBitsSet {
                first_word: reserved_first,
                second_word: reserved_second,
            });
        }
        Ok(match operation.0 {
            1 => match Format::from_bits(first_word) {
                Ok(format) => Request::Open {
                    format,
                    ring_frames: second_word as u32,
                    block_frames: (second_word >> 32) as u32,
                },
                Err(error) => return Err(DecodeError::Format(error)),
            },
            2 => {
                let frames = first_word as u32;
                if frames < 1 || frames > MAXIMUM_WRITE_FRAMES {
                    return Err(DecodeError::FrameCountOutOfRange { frames });
                }
                Request::Write { frames }
            }
            0 => Request::VersionQuery,
            3 => Request::Position,
            4 => Request::Start,
            5 => Request::Stop,
            _ => Request::Close,
        })
    }
}

/// Why [`Request::decode`] refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DecodeError {
    /// The operation is not one this interface defines.
    #[non_exhaustive]
    UnknownOperation {
        /// The operation the first word carries.
        operation: Operation,
    },
    /// A bit the operation does not define is set.
    #[non_exhaustive]
    ReservedBitsSet {
        /// The set bits of the first word the operation leaves undefined.
        first_word: u64,
        /// The set bits of the second word the operation leaves undefined.
        second_word: u64,
    },
    /// An open's format is not one the interface carries.
    Format(FormatError),
    /// A write's frame count is 0 or past [`MAXIMUM_WRITE_FRAMES`].
    #[non_exhaustive]
    FrameCountOutOfRange {
        /// The count as sent.
        frames: u32,
    },
}

impl DecodeError {
    /// **The [`Code`] a driver answers a refused request with**: [`Code::UnknownOperation`] for an
    /// operation this interface does not define, and [`Code::InvalidInput`] for every other
    /// refusal.
    #[must_use]
    pub const fn code(self) -> Code {
        match self {
            DecodeError::UnknownOperation { .. } => Code::UnknownOperation,
            DecodeError::ReservedBitsSet { .. }
            | DecodeError::Format(_)
            | DecodeError::FrameCountOutOfRange { .. } => Code::InvalidInput,
        }
    }
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::UnknownOperation { operation } => write!(
                formatter,
                "operation {} is not an operation of the audio output interface",
                operation.0
            ),
            DecodeError::ReservedBitsSet {
                first_word,
                second_word,
            } => write!(
                formatter,
                "the request sets bits its operation does not define: {first_word:#x} in the \
                 first word and {second_word:#x} in the second"
            ),
            DecodeError::Format(error) => write!(formatter, "the format is refused: {error}"),
            DecodeError::FrameCountOutOfRange { frames } => write!(
                formatter,
                "frame count {frames} is outside 1..={MAXIMUM_WRITE_FRAMES}"
            ),
        }
    }
}

impl core::error::Error for DecodeError {}

/// **The reply to [`Operation::OPEN`]**: the format the driver set in bits 47:0 of `r0`, and the
/// ring size in frames in bits 31:0 of `r1` and the block size in frames in bits 63:32.
///
/// Every value of this type keeps the ring's rules for its format: a block lasts at least
/// [`MINIMUM_BLOCK_MILLISECONDS`], the ring is a whole number of blocks and at least
/// [`MINIMUM_RING_BLOCKS`] of them, and it takes at most [`MAXIMUM_RING_BYTES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Opened {
    format: Format,
    ring_frames: u32,
    block_frames: u32,
}

impl Opened {
    /// **What a driver set**: `format`, and a ring of `ring_frames` in blocks of `block_frames`.
    ///
    /// # Errors
    ///
    /// In this order: [`RingError::BlockTooShort`] for a block under
    /// [`MINIMUM_BLOCK_MILLISECONDS`] at the format's rate, [`RingError::TooFewBlocks`] for a ring
    /// under [`MINIMUM_RING_BLOCKS`] blocks, [`RingError::NotWholeBlocks`] for a ring that is not
    /// a whole number of blocks, and [`RingError::TooLarge`] for one past
    /// [`MAXIMUM_RING_BYTES`].
    pub const fn new(
        format: Format,
        ring_frames: u32,
        block_frames: u32,
    ) -> Result<Self, RingError> {
        let block = block_frames as u64;
        let ring = ring_frames as u64;
        if block * 1_000 < format.rate_hertz as u64 * MINIMUM_BLOCK_MILLISECONDS as u64 {
            return Err(RingError::BlockTooShort { block_frames });
        }
        if ring < block * MINIMUM_RING_BLOCKS as u64 {
            return Err(RingError::TooFewBlocks {
                ring_frames,
                block_frames,
            });
        }
        if !ring.is_multiple_of(block) {
            return Err(RingError::NotWholeBlocks {
                ring_frames,
                block_frames,
            });
        }
        if ring * format.frame_bytes() as u64 > MAXIMUM_RING_BYTES as u64 {
            return Err(RingError::TooLarge { ring_frames });
        }
        Ok(Self {
            format,
            ring_frames,
            block_frames,
        })
    }

    /// The format the driver set.
    #[must_use]
    pub const fn format(self) -> Format {
        self.format
    }

    /// The ring's size, in frames: how far ahead of the device a client can write.
    #[must_use]
    pub const fn ring_frames(self) -> u32 {
        self.ring_frames
    }

    /// A block's size, in frames: the unit the device plays and the driver refills.
    #[must_use]
    pub const fn block_frames(self) -> u32 {
        self.block_frames
    }

    /// The reply's two words, `r0` and `r1`.
    #[must_use]
    pub const fn words(self) -> (u64, u64) {
        (
            self.format.bits(),
            self.ring_frames as u64 | (self.block_frames as u64) << 32,
        )
    }

    /// **Read the reply to an open.**
    ///
    /// # Errors
    ///
    /// In this order: [`ReplyError::Refused`] when `r0` is negative and `r1` zero,
    /// [`ReplyError::ReservedBitsSet`] for bits 63:48 of `r0` or for `r1` beside a refusal,
    /// [`ReplyError::Format`] for a format [`Format::from_bits`] refuses, and [`ReplyError::Ring`]
    /// for sizes [`Opened::new`] refuses.
    pub const fn decode(reply_0: u64, reply_1: u64) -> Result<Self, ReplyError> {
        if let Err(error) = refused(reply_0, reply_1) {
            return Err(error);
        }
        if reply_0 & !FORMAT_BITS != 0 {
            return Err(ReplyError::ReservedBitsSet {
                first_word: reply_0 & !FORMAT_BITS,
                second_word: 0,
            });
        }
        let format = match Format::from_bits(reply_0) {
            Ok(format) => format,
            Err(error) => return Err(ReplyError::Format(error)),
        };
        match Self::new(format, reply_1 as u32, (reply_1 >> 32) as u32) {
            Ok(opened) => Ok(opened),
            Err(error) => Err(ReplyError::Ring(error)),
        }
    }
}

/// Why [`Opened::new`] refused a ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RingError {
    /// A block lasts less than [`MINIMUM_BLOCK_MILLISECONDS`] at the format's rate.
    #[non_exhaustive]
    BlockTooShort {
        /// The block size, in frames.
        block_frames: u32,
    },
    /// The ring holds fewer than [`MINIMUM_RING_BLOCKS`] blocks.
    #[non_exhaustive]
    TooFewBlocks {
        /// The ring size, in frames.
        ring_frames: u32,
        /// The block size, in frames.
        block_frames: u32,
    },
    /// The ring is not a whole number of blocks.
    #[non_exhaustive]
    NotWholeBlocks {
        /// The ring size, in frames.
        ring_frames: u32,
        /// The block size, in frames.
        block_frames: u32,
    },
    /// The ring takes more than [`MAXIMUM_RING_BYTES`] in the format.
    #[non_exhaustive]
    TooLarge {
        /// The ring size, in frames.
        ring_frames: u32,
    },
}

impl core::fmt::Display for RingError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RingError::BlockTooShort { block_frames } => write!(
                formatter,
                "a block of {block_frames} frames is shorter than {MINIMUM_BLOCK_MILLISECONDS} ms"
            ),
            RingError::TooFewBlocks {
                ring_frames,
                block_frames,
            } => write!(
                formatter,
                "a ring of {ring_frames} frames holds fewer than {MINIMUM_RING_BLOCKS} blocks of \
                 {block_frames}"
            ),
            RingError::NotWholeBlocks {
                ring_frames,
                block_frames,
            } => write!(
                formatter,
                "a ring of {ring_frames} frames is not a whole number of blocks of {block_frames}"
            ),
            RingError::TooLarge { ring_frames } => write!(
                formatter,
                "a ring of {ring_frames} frames takes more than {MAXIMUM_RING_BYTES} bytes"
            ),
        }
    }
}

impl core::error::Error for RingError {}

/// The bit of a reply word that marks a refusal.
const SIGN_BIT: u64 = 1 << 63;

/// **The reply to [`Operation::POSITION`]**: in `r0` the frames of the client's samples the device
/// has played since the last [`Operation::START`], and in `r1` the frames of silence the driver
/// played in their place when the ring ran dry. The two are apart, so their sum is every frame the
/// device played. Both only grow until the next start, and each stays below `2^63`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Position {
    played_frames: u64,
    silence_frames: u64,
}

impl Position {
    /// A position of `played_frames` and `silence_frames`, or `None` when either is `2^63` or
    /// more, which would read as a refusal.
    #[must_use]
    pub const fn new(played_frames: u64, silence_frames: u64) -> Option<Self> {
        if (played_frames | silence_frames) & SIGN_BIT != 0 {
            return None;
        }
        Some(Self {
            played_frames,
            silence_frames,
        })
    }

    /// The frames of the client's samples played since the last start.
    #[must_use]
    pub const fn played_frames(self) -> u64 {
        self.played_frames
    }

    /// The frames of silence played since the last start, in place of samples that were late.
    #[must_use]
    pub const fn silence_frames(self) -> u64 {
        self.silence_frames
    }

    /// The reply's two words, `r0` and `r1`.
    #[must_use]
    pub const fn words(self) -> (u64, u64) {
        (self.played_frames, self.silence_frames)
    }

    /// **Read the reply to a position query.**
    ///
    /// # Errors
    ///
    /// [`ReplyError::Refused`] when `r0` is negative and `r1` zero, then
    /// [`ReplyError::ReservedBitsSet`] for `r1` beside a refusal or for bit 63 of `r1`.
    pub const fn decode(reply_0: u64, reply_1: u64) -> Result<Self, ReplyError> {
        if let Err(error) = refused(reply_0, reply_1) {
            return Err(error);
        }
        if reply_1 & SIGN_BIT != 0 {
            return Err(ReplyError::ReservedBitsSet {
                first_word: 0,
                second_word: SIGN_BIT,
            });
        }
        Ok(Self {
            played_frames: reply_0,
            silence_frames: reply_1,
        })
    }
}

/// **The two words of a refusal**: the word of `code` in `r0`, and `r1` zero.
#[must_use]
pub const fn refusal(code: Code) -> (u64, u64) {
    (code.word() as u64, 0)
}

/// **Read the reply to [`Operation::WRITE`], [`Operation::START`], [`Operation::STOP`] or
/// [`Operation::CLOSE`]**, which is both words zero.
///
/// # Errors
///
/// [`ReplyError::Refused`] when `r0` is negative and `r1` zero, then
/// [`ReplyError::ReservedBitsSet`] for any other bit set.
pub const fn acknowledged(reply_0: u64, reply_1: u64) -> Result<(), ReplyError> {
    if let Err(error) = refused(reply_0, reply_1) {
        return Err(error);
    }
    if reply_0 != 0 || reply_1 != 0 {
        return Err(ReplyError::ReservedBitsSet {
            first_word: reply_0,
            second_word: reply_1,
        });
    }
    Ok(())
}

/// The refusal a reply's words carry, if any: a negative `r0` beside a zero `r1` is one, and a
/// negative `r0` beside anything else breaks the reply.
const fn refused(reply_0: u64, reply_1: u64) -> Result<(), ReplyError> {
    if reply_0 & SIGN_BIT == 0 {
        return Ok(());
    }
    if reply_1 != 0 {
        return Err(ReplyError::ReservedBitsSet {
            first_word: 0,
            second_word: reply_1,
        });
    }
    Err(ReplyError::Refused {
        word: reply_0 as i64,
    })
}

/// Why a reply was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReplyError {
    /// The driver refused the request; the word is a [`Code`]'s
    /// ([`Code::from_word`] reads it).
    #[non_exhaustive]
    Refused {
        /// The reply's first word.
        word: i64,
    },
    /// A bit the reply does not define is set.
    #[non_exhaustive]
    ReservedBitsSet {
        /// The set bits of `r0` the reply leaves undefined.
        first_word: u64,
        /// The set bits of `r1` the reply leaves undefined.
        second_word: u64,
    },
    /// The format set is not one the interface carries.
    Format(FormatError),
    /// The ring set breaks the ring's rules.
    Ring(RingError),
}

impl core::fmt::Display for ReplyError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ReplyError::Refused { word } => {
                write!(formatter, "the driver refused the request ({word})")
            }
            ReplyError::ReservedBitsSet {
                first_word,
                second_word,
            } => write!(
                formatter,
                "the reply sets bits it does not define: {first_word:#x} in the first word and \
                 {second_word:#x} in the second"
            ),
            ReplyError::Format(error) => write!(formatter, "the format set is refused: {error}"),
            ReplyError::Ring(error) => write!(formatter, "the ring set is refused: {error}"),
        }
    }
}

impl core::error::Error for ReplyError {}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
