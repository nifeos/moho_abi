//! **The compositor interface** (window client to compositor): how a program with a window paints a
//! surface it shares with the compositor, and rings the compositor's doorbell.
//!
//! The interface is the doorbell's operations and three pages: the [`control_page`] of each client,
//! the [`window_list`] and each [`input_ring`]. Which windows exist and where, how many a
//! compositor holds and what it tells the program that started it are the compositor's own. So no
//! width or height is a number of this interface.

//! # The doorbell
//!
//! Each operation is a `CALL` of two words with a reply of two, `r0` and `r1`. The operation sits
//! in bits 63:56 of the first word and every other bit of both words is 0. Every client shares the
//! doorbell, so a request names no window: the compositor cannot tell who rang, and a client that
//! named a window could speak for another. A refusal is the word of a [`Code`] in `r0`, with `r1`
//! zero. In a reply, the compositor sends zero in every bit and word the operation does not define.
//!
//! - [`Operation::VERSION_QUERY`] replies the
//!   [`ServedVersions`](crate::served_versions::ServedVersions) word in `r0`.
//! - [`Operation::HELLO`] replies both words 0, once every client's control page is written.
//! - [`Operation::COMMIT`] replies both words 0, once the compositor has read every control page
//!   and shown what changed.
//!
//! No operation captures the screen or lists the windows, by design. Each is a page or a surface
//! mapped read-only, so whoever lacks the mapping has nothing to call.

//! # A commit
//!
//! On [`Operation::COMMIT`] the compositor takes the waiting bytes of the source's input ring, then
//! reads every control page and shows what changed.
//!
//! The sequence and acknowledged words of a control page start at 0 and are compared for
//! inequality only, so the first paint changes the sequence from 0. A client that paints again
//! before the acknowledged word equals its last sequence writes a rectangle that covers both
//! paints. The compositor writes the acknowledged word only after the display has taken the
//! pixels. When it refuses a commit with [`Code::InputOutputError`], it leaves the acknowledged
//! word as it was for every page it read, and the next commit reads those pages again.

//! # Input
//!
//! The source of keystrokes writes them in an [`input_ring`] it shares with the compositor, then
//! rings the doorbell. Each client that can have input focus shares another [`input_ring`] with the
//! compositor, and a [`notification`](crate::notification) the compositor signals. The compositor
//! may keep a byte for itself, such as one that moves focus. It puts every other byte it takes in
//! the ring of the client that has focus at that moment, writes the produced count, then signals
//! that client with [`input_ring::BYTES_WAITING`]. It drops a byte when no client with a ring has
//! focus.
//!
//! The compositor makes no call to a client, and a signal never blocks. So a client may ring the
//! doorbell at any moment, whatever waits in its ring, and a client that never takes its input
//! delays nobody. A client binds the notification to the thread that receives its requests, or
//! waits on it. After every wake from it, whichever bits the word has, the client takes every byte
//! in its ring. The commit that delivers a byte does not wait for the client, so a client that
//! paints because of its input rings the doorbell itself. The compositor ignores a signal that
//! fails, since that client has ended.

//! # The pages
//!
//! Every page is 4,096 bytes and every field is a little-endian `u32` unless its documentation says
//! otherwise. The bytes no field covers are written zero and ignored by readers. A page is memory
//! its two sides share. This crate reads and writes none of it: the caller does, in the order of
//! stores each page's module states. In every page the reader loads the field written last, then
//! an acquire fence, then the fields it covers. What a client writes is not trusted.

//! # Refusals
//!
//! The compositor refuses:
//!
//! - an operation this interface does not define with [`Code::UnknownOperation`];
//! - a set reserved bit with [`Code::InvalidInput`];
//! - a commit the display fails with [`Code::InputOutputError`].
//!
//! A compositor answers a request [`Request::decode`] refuses with [`DecodeError::code`].

//! # Identity
//!
//! [`INTERFACE_ID`] 31 and [`VERSION`] `1 << 16`. The crate's own [`VERSION`](crate::VERSION)
//! does not cover this module.
//!
//! *(The module's name, its interface id, its magics and every name in it are provisional.)*
//!
//! # Examples
//!
//! ```
//! use moho_abi::compositor::{self, Operation, Request, input_ring};
//!
//! // A client says hello, and the compositor answers once its control page is written.
//! let word_0 = compositor::bare(Operation::HELLO)?;
//! assert_eq!(Request::decode(word_0, 0), Ok(Request::Hello));
//! compositor::acknowledged(0, 0)?;
//!
//! // The client paints, writes its control page, then rings the doorbell.
//! let word_0 = compositor::bare(Operation::COMMIT)?;
//! assert_eq!(Request::decode(word_0, 0), Ok(Request::Commit));
//!
//! // The compositor finds what waits in the input ring: two bytes, from count 5.
//! let (first, count) = input_ring::unread(5, 7);
//! assert_eq!((first, count), (5, 2));
//! assert_eq!(input_ring::byte_offset_bytes(first), 13);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::service_error::Code;

/// The interface's version, 1.0: the breaking part in bits 31:16 and the additions part in bits
/// 15:0.
///
/// The version covers every number a peer compiles in: each [`Operation`] and its words, and each
/// page's magic, offsets, values, record size, bounds and signal bit. A new operation is an
/// additions change; a change to the meaning of anything already here raises the breaking part.
///
/// No request carries the version. A program declares it beside [`INTERFACE_ID`] in the note that
/// lists its interfaces, and asks a compositor which versions it serves with
/// [`Operation::VERSION_QUERY`].
pub const VERSION: u32 = 1 << 16;

/// This interface's number: 31, naming the compositor interface. The number is this interface's
/// for good; a format change is a new version, never a new number.
pub const INTERFACE_ID: u64 = 31;

/// **An operation of the compositor's doorbell**: the opcode in bits 63:56 of a request's first
/// word. A value this crate does not name survives [`From<u8>`], so a compositor can refuse it as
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
    /// **Ask which versions of this interface the compositor serves.** Both words carry nothing
    /// else. Reply `r0` = the [`ServedVersions`](crate::served_versions::ServedVersions) word.
    pub const VERSION_QUERY: Self = Self(0);
    /// **Say that a client is ready for its control page.** Both words carry nothing else. Reply
    /// `r0` = 0 and `r1` = 0, once every client's control page is written.
    pub const HELLO: Self = Self(1);
    /// **Ring the doorbell.** Both words carry nothing else. Reply `r0` = 0 and `r1` = 0, once the
    /// compositor has read every control page and shown what changed.
    pub const COMMIT: Self = Self(2);
}

/// The operation's bits of a first word.
const OPERATION_BITS: u64 = 0xff << crate::OPERATION_SHIFT;

/// **The first word of a request**: every operation of this interface carries nothing else. The
/// second word is 0.
///
/// # Errors
///
/// [`RequestError::UnknownOperation`] for an operation this crate does not name.
pub const fn bare(operation: Operation) -> Result<u64, RequestError> {
    match operation.0 {
        0..=2 => Ok((operation.0 as u64) << crate::OPERATION_SHIFT),
        _ => Err(RequestError::UnknownOperation { operation }),
    }
}

/// Why a builder refused to pack a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RequestError {
    /// The operation is not one of this interface.
    #[non_exhaustive]
    UnknownOperation {
        /// The operation passed.
        operation: Operation,
    },
}

impl core::fmt::Display for RequestError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RequestError::UnknownOperation { operation } => write!(
                formatter,
                "operation {} is not one the compositor interface defines",
                operation.0
            ),
        }
    }
}

impl core::error::Error for RequestError {}

/// **A request a compositor accepts**: an operation this interface defines, with nothing else set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Request {
    /// [`Operation::VERSION_QUERY`].
    VersionQuery,
    /// [`Operation::HELLO`].
    Hello,
    /// [`Operation::COMMIT`].
    Commit,
}

impl Request {
    /// **Read a request's two words, refusing one a compositor does not serve.** Refusing a set
    /// reserved bit, rather than ignoring it, leaves the bit free for a later version. A
    /// compositor answers a refusal with the word of [`DecodeError::code`] and does nothing else.
    ///
    /// # Errors
    ///
    /// In this order:
    ///
    /// - [`DecodeError::UnknownOperation`] when the operation is not 0 to 2.
    /// - [`DecodeError::ReservedBitsSet`] when bits 55:0 of the first word or any bit of the second
    ///   word is set.
    pub const fn decode(word_0: u64, word_1: u64) -> Result<Self, DecodeError> {
        let operation = Operation((word_0 >> crate::OPERATION_SHIFT) as u8);
        let request = match operation.0 {
            0 => Request::VersionQuery,
            1 => Request::Hello,
            2 => Request::Commit,
            _ => return Err(DecodeError::UnknownOperation { operation }),
        };
        let reserved_word_0 = word_0 & !OPERATION_BITS;
        if reserved_word_0 != 0 || word_1 != 0 {
            return Err(DecodeError::ReservedBitsSet {
                word_0: reserved_word_0,
                word_1,
            });
        }
        Ok(request)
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
        word_0: u64,
        /// The set bits of the second word the operation leaves undefined.
        word_1: u64,
    },
}

impl DecodeError {
    /// **The [`Code`] a compositor answers a refused request with**: [`Code::UnknownOperation`] for
    /// an operation this interface does not define, and [`Code::InvalidInput`] for a set reserved
    /// bit.
    #[must_use]
    pub const fn code(self) -> Code {
        match self {
            DecodeError::UnknownOperation { .. } => Code::UnknownOperation,
            DecodeError::ReservedBitsSet { .. } => Code::InvalidInput,
        }
    }
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::UnknownOperation { operation } => write!(
                formatter,
                "operation {} is not an operation of the compositor interface",
                operation.0
            ),
            DecodeError::ReservedBitsSet { word_0, word_1 } => write!(
                formatter,
                "the request sets bits its operation does not define: {word_0:#x} in the \
                 first word and {word_1:#x} in the second"
            ),
        }
    }
}

impl core::error::Error for DecodeError {}

/// The bit of a reply word that marks a refusal.
const SIGN_BIT: u64 = 1 << 63;

/// **The two words of a refusal**: the word of `code` in `r0`, and `r1` zero.
#[must_use]
pub const fn refusal(code: Code) -> (u64, u64) {
    (code.word() as u64, 0)
}

/// **Read the reply to [`Operation::HELLO`] or [`Operation::COMMIT`]**, which is both words zero.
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
            word_0: reply_0,
            word_1: reply_1,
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
            word_0: 0,
            word_1: reply_1,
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
    /// The compositor refused the request; the word is a [`Code`]'s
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
        word_0: u64,
        /// The set bits of `r1` the reply leaves undefined.
        word_1: u64,
    },
}

impl core::fmt::Display for ReplyError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ReplyError::Refused { word } => {
                write!(formatter, "the compositor refused the request ({word})")
            }
            ReplyError::ReservedBitsSet { word_0, word_1 } => write!(
                formatter,
                "the reply sets bits it does not define: {word_0:#x} in the first word and \
                 {word_1:#x} in the second"
            ),
        }
    }
}

impl core::error::Error for ReplyError {}

pub mod control_page {
    //! **The control page of one client**, shared by that client and the compositor.
    //!
    //! The compositor writes the outcome, then a release fence, then the acknowledged word. Before
    //! it answers any [`HELLO`](super::Operation::HELLO) it writes the window, the width and the
    //! height, then a release fence, then [`MAGIC`], and those stay as they are. A client may start
    //! before that, so it reads this page only after the reply to its `HELLO`. The client paints
    //! the surface and writes the damage rectangle, then a release fence, then the sequence. The
    //! compositor's acquire fence after it loads the sequence covers the surface's pixels as well
    //! as the rectangle. The outcome starts at 0. A reader loads the field written last, then an
    //! acquire fence, then the fields it covers.
    //!
    //! The client's fields start at byte 64, so the two writers share no cache line. What the
    //! client writes is not trusted. The client can write every byte of this page, the compositor's
    //! fields included. So the compositor keeps its own copy of the size and of the sequence it
    //! last showed, and never reads its own fields back.
    //!
    //! The surface is laid out as [`graphics`](crate::graphics) lays one out, for this page's width
    //! and height, each from 1 to
    //! [`MAXIMUM_SIDE_PIXELS`](crate::graphics::MAXIMUM_SIDE_PIXELS). Once a client has committed,
    //! the compositor may read its surface during any client's commit, whether or not the sequence
    //! changed. A client that is painting at that moment may see a mix of old and new pixels
    //! shown, until its own commit is read.
    //!
    //! The damage position is unsigned, since a client paints inside its own surface. A reader adds
    //! the position and the size in 64 bits, because their sum can exceed `u32::MAX`. A damage
    //! rectangle that leaves the surface is clipped and not refused, since the compositor cannot
    //! tell which caller to refuse, and the outcome says so in the page of the client that sent it.
    //! A rectangle with a zero width or height shows nothing, and its outcome is [`DAMAGE_WHOLE`].

    /// The first 8 bytes, naming this page and its version. The compositor writes it, last.
    pub const MAGIC: [u8; 8] = *b"COMPCTL1";

    /// Where [`MAGIC`] sits, 8 bytes. The compositor writes it.
    pub const MAGIC_OFFSET_BYTES: usize = 0;

    /// Where the window sits: which window this is, a label for the client's own use, which no
    /// request takes. The compositor writes it.
    pub const WINDOW_OFFSET_BYTES: usize = 8;

    /// Where the surface's width in pixels sits. The compositor writes it.
    pub const WIDTH_OFFSET_BYTES: usize = 12;

    /// Where the surface's height in pixels sits. The compositor writes it.
    pub const HEIGHT_OFFSET_BYTES: usize = 16;

    /// Where the outcome of the last commit read sits, [`DAMAGE_WHOLE`] or [`DAMAGE_CLIPPED`].
    /// The compositor writes it.
    pub const OUTCOME_OFFSET_BYTES: usize = 20;

    /// Where the sequence value the compositor last composited sits. The compositor writes it.
    pub const ACKNOWLEDGED_OFFSET_BYTES: usize = 24;

    /// Where the sequence sits, which the client changes when it has painted, and writes last.
    /// The client writes it, and it is not trusted.
    pub const SEQUENCE_OFFSET_BYTES: usize = 64;

    /// Where the painted rectangle's left edge in the surface sits. The client writes it, and it
    /// is not trusted.
    pub const DAMAGE_X_OFFSET_BYTES: usize = 68;

    /// Where the painted rectangle's top edge in the surface sits. The client writes it, and it is
    /// not trusted.
    pub const DAMAGE_Y_OFFSET_BYTES: usize = 72;

    /// Where the painted rectangle's width sits. The client writes it, and it is not trusted.
    pub const DAMAGE_WIDTH_OFFSET_BYTES: usize = 76;

    /// Where the painted rectangle's height sits. The client writes it, and it is not trusted.
    pub const DAMAGE_HEIGHT_OFFSET_BYTES: usize = 80;

    /// The outcome of a damage rectangle that was shown as written.
    pub const DAMAGE_WHOLE: u32 = 0;

    /// The outcome of a damage rectangle that left the surface and was clipped.
    pub const DAMAGE_CLIPPED: u32 = 1;
}

pub mod window_list {
    //! **The window list**, written by the compositor and mapped read-only into a holder of the
    //! right to list windows. That holder may hold no doorbell and so cannot ask a version, which
    //! is why the page carries [`MAGIC`].
    //!
    //! The compositor writes the count, the focused window and the records, then a release fence,
    //! then [`MAGIC`]. After that, version 1.0 changes only the focused window, in one store; the
    //! count and the records stay as they are. A reader loads the magic, then an acquire fence,
    //! then the fields it covers.
    //!
    //! A record is a window's position and size: its x and y, both `i32`, then its width and
    //! height. The bottom window comes first.

    /// The first 8 bytes, naming this page and its version. Written last.
    pub const MAGIC: [u8; 8] = *b"WINLIST1";

    /// Where [`MAGIC`] sits, 8 bytes.
    pub const MAGIC_OFFSET_BYTES: usize = 0;

    /// Where the number of records that follow sits, at most [`MAXIMUM_WINDOWS`].
    pub const COUNT_OFFSET_BYTES: usize = 8;

    /// Where the record that has input focus sits; a value not below the count names none.
    pub const FOCUSED_OFFSET_BYTES: usize = 12;

    /// Where the records start.
    pub const RECORDS_OFFSET_BYTES: usize = 16;

    /// The bytes of one record.
    pub const RECORD_SIZE_BYTES: usize = 16;

    /// Where a record's left edge sits, an `i32`, from the start of the record.
    pub const RECORD_X_OFFSET_BYTES: usize = 0;

    /// Where a record's top edge sits, an `i32`, from the start of the record.
    pub const RECORD_Y_OFFSET_BYTES: usize = 4;

    /// Where a record's width sits, from the start of the record.
    pub const RECORD_WIDTH_OFFSET_BYTES: usize = 8;

    /// Where a record's height sits, from the start of the record.
    pub const RECORD_HEIGHT_OFFSET_BYTES: usize = 12;

    /// The most records the page holds. It is no compositor's own limit.
    pub const MAXIMUM_WINDOWS: u32 = 255;

    // Checked by the build: the last record ends inside the page.
    const _: () =
        assert!(RECORDS_OFFSET_BYTES + MAXIMUM_WINDOWS as usize * RECORD_SIZE_BYTES <= 4_096);
}

pub mod input_ring {
    //! **An input ring**: bytes from one writer to one reader. The source of keystrokes writes one
    //! that the compositor reads, and the compositor writes one for each client that can have input
    //! focus. Only its two sides map a ring, so no client can forge a keystroke for another or read
    //! one meant for another.
    //!
    //! Both counts are wrapping `u32` counts of bytes and start at 0. The writer loads the consumed
    //! count, then an acquire fence, then writes the bytes, then a release fence, then the produced
    //! count. The reader loads the produced count, then an acquire fence, then the bytes, then a
    //! release fence, then writes the consumed count. When [`CAPACITY_BYTES`] are unread, the
    //! writer drops the new byte, so it never overwrites a byte the reader has not taken.
    //!
    //! Each side can write the whole page. So each keeps its own copy of the count it writes and
    //! never reads that back, and [`unread`] bounds what any pair of counts gives.

    /// Where the count of bytes taken sits, a wrapping count. The reader writes it.
    pub const CONSUMED_OFFSET_BYTES: usize = 0;

    /// Where the count of bytes put sits, a wrapping count. The writer writes it, after the bytes.
    pub const PRODUCED_OFFSET_BYTES: usize = 4;

    /// Where the bytes sit, [`CAPACITY_BYTES`] of them. The writer writes them.
    pub const RING_OFFSET_BYTES: usize = 8;

    /// The bytes the ring holds.
    pub const CAPACITY_BYTES: usize = 256;

    /// The bit the compositor signals a client's notification with, once the bytes and the produced
    /// count are written.
    pub const BYTES_WAITING: u64 = 1;

    // Checked by the build: the ring ends inside the page, and the wrapping count stays in step
    // with the position in the ring.
    const _: () = {
        assert!(RING_OFFSET_BYTES + CAPACITY_BYTES <= 4_096);
        assert!(CAPACITY_BYTES.is_power_of_two());
    };

    /// **The first unread count and how many bytes are unread**, never more than
    /// [`CAPACITY_BYTES`]. When the counts say more than that, which no writer that keeps the rule
    /// above causes, the newest [`CAPACITY_BYTES`] are given. The first count plus the number
    /// unread is `produced`, in wrapping arithmetic.
    #[must_use]
    pub const fn unread(consumed: u32, produced: u32) -> (u32, u32) {
        let waiting = produced.wrapping_sub(consumed);
        let capacity = CAPACITY_BYTES as u32;
        if waiting > capacity {
            return (produced.wrapping_sub(capacity), capacity);
        }
        (consumed, waiting)
    }

    /// **Where the byte of a count sits in the page**, in bytes from its first byte.
    #[must_use]
    pub const fn byte_offset_bytes(count: u32) -> usize {
        RING_OFFSET_BYTES + count as usize % CAPACITY_BYTES
    }
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
