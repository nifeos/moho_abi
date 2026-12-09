//! **The entropy contract**: the request and reply that carry random bytes out of the entropy
//! service of a Moho system, defined once for the service, its clients and their tests. Entropy is
//! a capability there.
//!
//! One process, the service, holds the entropy device. A client holds an endpoint, a capability
//! that names the service and no device, and `CALL`s it: the kernel's synchronous message call,
//! one word in and two words back. The client sends a byte count and gets the bytes in the reply
//! words, at most [`MAXIMUM_BYTES`] per round trip. No shared page holds random bytes, since nobody
//! else may see them, and no byte is transformed. A backend is the driver for one kind of device.
//!
//! The interface number is [`INTERFACE_ID`] (12) and the version is [`VERSION`] (2.0).
//!
//! # Examples
//!
//! A service answers a refused request with the [`service_error`](crate::service_error) code that
//! [`DecodeError::code`] names and a second word of 0. Here `draw` stands in for the device:
//!
//! ```
//! use moho_abi::entropy::{MAXIMUM_BYTES, Operation, Request, reply, request};
//! use moho_abi::service_error::Code;
//!
//! fn handle(request_word: u64, draw: &mut impl FnMut(&mut [u8])) -> (u64, u64) {
//!     let asked = match Request::decode(request_word) {
//!         Ok(asked) => asked,
//!         Err(refusal) => return (refusal.code().word() as u64, 0),
//!     };
//!     let mut bytes = [0u8; MAXIMUM_BYTES];
//!     draw(&mut bytes[..asked.byte_count]);
//!     reply(&bytes[..asked.byte_count])
//! }
//!
//! let mut device = |out: &mut [u8]| out.fill(0xab);
//! assert_eq!(handle(request(Operation::GET, 3)?, &mut device), (3, 0x00ab_abab));
//!
//! let unknown = Code::UnknownOperation.word() as u64;
//! assert_eq!(handle(request(Operation::from(2), 3)?, &mut device), (unknown, 0));
//! let invalid = Code::InvalidInput.word() as u64;
//! assert_eq!(handle(request(Operation::GET, 3)? | (1 << 8), &mut device), (invalid, 0));
//! # Ok::<(), moho_abi::entropy::RequestError>(())
//! ```

//! # BUGS
//!
//! - An all-zero first draw is read as a dead device ([`readiness`]): wrong with probability
//!   2^-64 to 2^-2048 by source, and the safe way round. A first draw of eight or more equal
//!   nonzero bytes is read the same way: wrong with probability at most 255 in 2^64 from a uniform
//!   source.
//! - Continuous health testing of the source is not part of this contract and is a decision the
//!   project still has to make. The checks are bring-up only.
//! - No request carries [`VERSION`]. A client learns the versions a service serves by asking
//!   [`Operation::VERSION_QUERY`], and a client that does not ask is not refused at bind.

/// The most bytes one request can carry: the reply's second word.
///
/// A `CALL` replies with two words. The first is the count, so the bytes get exactly one word.
/// [`request`] refuses a larger count, and a caller that wants more bytes loops; [`fill_with`]
/// does.
pub const MAXIMUM_BYTES: usize = 8;

// A request packs its operation where every message contract of the crate puts it: bits 63:56 of
// the first `CALL` word.
use crate::OPERATION_SHIFT;

/// The protocol's version, 2.0: the breaking part in bits 31:16 and the additions part in bits
/// 15:0, which stays zero.
///
/// The version covers every number a peer compiles in: the request word (the operation in bits
/// 63:56, the reserved bits 55:8 and the byte count in bits 7:0), the two operations
/// [`Operation::VERSION_QUERY`] and [`Operation::GET`], the range of a count, the two reply words and the readiness report
/// ([`READY`], [`BRING_UP_FAILED`] and the shared steps). Any change to them that a peer can see
/// raises the breaking part, a new operation included, and is a breaking change of this module. A
/// program declares the version beside [`INTERFACE_ID`], and a client asks a service for the
/// versions it serves with [`Operation::VERSION_QUERY`].
pub const VERSION: u32 = 2 << 16;

/// This interface's number: 12, naming the entropy service request and reply.
///
/// The number is this interface's for good. No other interface takes it, and a format change is a
/// new version, never a new number. A program that speaks this interface declares the pair of
/// this id and [`VERSION`] in the note that lists its interfaces.
pub const INTERFACE_ID: u64 = 12;

/// An operation of the entropy protocol: the opcode in bits 63:56 of a request word.
///
/// A value this module does not name survives [`operation`] and [`From<u8>`], so a service can
/// refuse it as unknown.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Operation(u8);

impl Operation {
    /// **Which versions of this contract does the service serve?** The request word is 0, every
    /// bit below the operation zero. The reply's first word is the
    /// [`ServedVersions`](crate::served_versions::ServedVersions) word, always above
    /// [`MAXIMUM_BYTES`], and the second is 0. A service older than 2.0 refuses it as an unknown
    /// operation. [`request`] does not build it, since it carries no count.
    pub const VERSION_QUERY: Self = Self(0);
    /// Give me this many random bytes, from 1 to [`MAXIMUM_BYTES`].
    pub const GET: Self = Self(1);
}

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

impl From<Operation> for u64 {
    fn from(operation: Operation) -> u64 {
        operation.0 as u64
    }
}

/// Build a request word: the operation and the byte count the client wants.
///
/// A client never sends a zero count: its full answer would read as [`NO_ENTROPY`]. A service
/// answers one with [`Code::InvalidInput`](crate::service_error::Code::InvalidInput).
///
/// # Errors
///
/// - [`RequestError::ZeroCount`] for a count of zero.
/// - [`RequestError::CountPastMaximum`] for a count above [`MAXIMUM_BYTES`], which one reply
///   cannot carry. A caller that wants more bytes asks again, as [`fill_with`] does.
///
/// # Examples
///
/// ```
/// use moho_abi::entropy::{MAXIMUM_BYTES, Operation, RequestError, request};
///
/// assert_eq!(request(Operation::GET, 3), Ok(0x0100_0000_0000_0003));
/// assert_eq!(request(Operation::GET, 0), Err(RequestError::ZeroCount));
/// assert!(request(Operation::GET, MAXIMUM_BYTES + 1).is_err());
/// ```
pub const fn request(operation: Operation, byte_count: usize) -> Result<u64, RequestError> {
    if byte_count == 0 {
        return Err(RequestError::ZeroCount);
    }
    if byte_count > MAXIMUM_BYTES {
        return Err(RequestError::CountPastMaximum { byte_count });
    }
    Ok(pack_request(operation, byte_count as u8))
}

/// Why [`request`] built no word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RequestError {
    /// The count was zero. A client never asks for nothing.
    ZeroCount,
    /// The count was above [`MAXIMUM_BYTES`], more than one reply carries.
    #[non_exhaustive]
    CountPastMaximum {
        /// The count the caller asked for.
        byte_count: usize,
    },
}

impl core::fmt::Display for RequestError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RequestError::ZeroCount => formatter.write_str("a request asks for at least one byte"),
            RequestError::CountPastMaximum { byte_count } => write!(
                formatter,
                "a request for {byte_count} bytes asks for more than the {MAXIMUM_BYTES} a reply \
                 carries"
            ),
        }
    }
}

impl core::error::Error for RequestError {}

/// Pack a request word from an operation and a count that is known to be in range.
const fn pack_request(operation: Operation, byte_count: u8) -> u64 {
    ((operation.0 as u64) << OPERATION_SHIFT) | byte_count as u64
}

/// Bits 55:8 of a request word: reserved, sent as zero.
const RESERVED_REQUEST_BITS: u64 = ((1u64 << OPERATION_SHIFT) - 1) & !0xff;

/// The operation of a request word: bits 63:56, whatever the rest of the word holds.
/// [`Request::decode`] is the reader that refuses a malformed word.
///
/// # Examples
///
/// ```
/// use moho_abi::entropy::{Operation, operation, request};
///
/// assert_eq!(operation(request(Operation::GET, 4)?), Operation::GET);
/// # Ok::<(), moho_abi::entropy::RequestError>(())
/// ```
#[must_use]
pub const fn operation(request_word: u64) -> Operation {
    Operation((request_word >> OPERATION_SHIFT) as u8)
}

/// A request word a service accepts: [`Operation::GET`] and a count from 1 to
/// [`MAXIMUM_BYTES`], or [`Operation::VERSION_QUERY`] and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Request {
    /// The operation, [`Operation::GET`] or [`Operation::VERSION_QUERY`].
    pub operation: Operation,
    /// How many bytes the client asks for, from 1 to [`MAXIMUM_BYTES`], or 0 for the version
    /// query.
    pub byte_count: usize,
}

impl Request {
    /// Read a request word, refusing one a service does not answer with bytes.
    ///
    /// A service answers a refused word with the code [`DecodeError::code`] names in the first
    /// reply word and 0 in the second. Every code's word reads as a number above
    /// [`MAXIMUM_BYTES`], so [`delivered_length_bytes`] tells it from a count.
    ///
    /// # Errors
    ///
    /// The checks run in this order, and the first that fails is the refusal:
    ///
    /// - [`DecodeError::UnknownOperation`] when the operation is neither [`Operation::GET`] nor
    ///   [`Operation::VERSION_QUERY`]. The operation says what the rest of the word means, so
    ///   every service checks it first. *(Provisional ruling.)*
    /// - [`DecodeError::ReservedBitsSet`] when any of bits 55:8 is set, or, for the version query,
    ///   any of bits 55:0. Refusing what is not defined, rather than ignoring it, leaves those bits
    ///   free for a later version.
    /// - [`DecodeError::CountOutOfRange`] when the count is zero or above [`MAXIMUM_BYTES`].
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::entropy::{DecodeError, Operation, Request, request};
    ///
    /// let asked = Request::decode(request(Operation::GET, 5)?)?;
    /// assert_eq!((asked.operation, asked.byte_count), (Operation::GET, 5));
    /// assert!(matches!(
    ///     Request::decode(request(Operation::GET, 5)? | (1 << 8)),
    ///     Err(DecodeError::ReservedBitsSet { .. })
    /// ));
    /// assert!(matches!(
    ///     Request::decode((1 << 56) | 200),
    ///     Err(DecodeError::CountOutOfRange { .. })
    /// ));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub const fn decode(request_word: u64) -> Result<Self, DecodeError> {
        let operation = operation(request_word);
        if operation.0 == Operation::VERSION_QUERY.0 {
            let reserved_bits = request_word & ((1u64 << OPERATION_SHIFT) - 1);
            if reserved_bits != 0 {
                return Err(DecodeError::ReservedBitsSet { reserved_bits });
            }
            return Ok(Self {
                operation,
                byte_count: 0,
            });
        }
        if operation.0 != Operation::GET.0 {
            return Err(DecodeError::UnknownOperation { operation });
        }
        let reserved_bits = request_word & RESERVED_REQUEST_BITS;
        if reserved_bits != 0 {
            return Err(DecodeError::ReservedBitsSet { reserved_bits });
        }
        let byte_count = (request_word & 0xff) as u8;
        if byte_count == 0 || byte_count as usize > MAXIMUM_BYTES {
            return Err(DecodeError::CountOutOfRange { byte_count });
        }
        Ok(Self {
            operation,
            byte_count: byte_count as usize,
        })
    }
}

/// Why [`Request::decode`] refused a request word. Each variant is its own cause, in the order the
/// decoder checks them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DecodeError {
    /// The operation is one this contract does not define, checked before the rest of the
    /// word.
    #[non_exhaustive]
    UnknownOperation {
        /// The operation the word carries.
        operation: Operation,
    },
    /// A bit of 55:8, which the contract reserves, is set; for the version query, a bit of 55:0.
    #[non_exhaustive]
    ReservedBitsSet {
        /// The reserved bits of the word, with every other bit clear.
        reserved_bits: u64,
    },
    /// The count is zero or above [`MAXIMUM_BYTES`].
    #[non_exhaustive]
    CountOutOfRange {
        /// The count the word carries.
        byte_count: u8,
    },
}

impl DecodeError {
    /// The code the service answers this refusal with, in the reply's first word:
    /// [`UnknownOperation`](crate::service_error::Code::UnknownOperation) for an unknown operation,
    /// and [`InvalidInput`](crate::service_error::Code::InvalidInput) for a set reserved bit or a
    /// count out of range. The reply's second word is 0. *(Name provisional.)*
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::entropy::Request;
    /// use moho_abi::service_error::Code;
    ///
    /// let refused = Request::decode(0xab << 56).unwrap_err();
    /// assert_eq!(refused.code(), Code::UnknownOperation);
    /// ```
    #[must_use]
    pub const fn code(self) -> crate::service_error::Code {
        match self {
            DecodeError::UnknownOperation { .. } => crate::service_error::Code::UnknownOperation,
            DecodeError::ReservedBitsSet { .. } | DecodeError::CountOutOfRange { .. } => {
                crate::service_error::Code::InvalidInput
            }
        }
    }
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::UnknownOperation { operation } => write!(
                formatter,
                "the request word carries operation {}, which the entropy contract does not define",
                operation.0
            ),
            DecodeError::ReservedBitsSet { reserved_bits } => write!(
                formatter,
                "the request word sets reserved bits {reserved_bits:#x}"
            ),
            DecodeError::CountOutOfRange { byte_count } => write!(
                formatter,
                "the request word asks for {byte_count} bytes, outside 1 to {MAXIMUM_BYTES}"
            ),
        }
    }
}

impl core::error::Error for DecodeError {}

/// The word the entropy service SENDs on its readiness endpoint once the device is up and its
/// first bytes are in hand. ASCII `RNGUP` when the number is written in hex (`0x52_4E_47_55_50`),
/// most significant byte first. A dump of the word in little-endian memory order reads
/// `50 55 47 4e 52`.
///
/// A bring-up failure reports [`BRING_UP_FAILED`]` | step` instead, a shape any driver can share
/// for its own bring-up report. "Its first bytes are in hand" is a claim about the bytes, not
/// about the handshake. A service holding nothing, or a bufferful of zeros, must not send it, and
/// [`readiness`] makes the claim.
pub const READY: u64 = 0x_52_4E_47_55_50;

/// The word a bring-up failure reports instead of [`READY`], with the step that failed in its low
/// byte: `0xDEAD_0000_0000_0000 | step`.
///
/// It lives here rather than in each driver because it is the other half of the readiness
/// contract. A reader decoding a report word should not have to find the literal in each driver.
pub const BRING_UP_FAILED: u64 = 0xDEAD_0000_0000_0000;

/// A bring-up step: the byte in bits 7:0 of a [`BRING_UP_FAILED`] report word.
///
/// Any byte converts with [`From<u8>`], so a backend can name a step of its own (`0x01..=0x0f`)
/// and a reader can hold a step this module does not name. The type holds one byte, so a step that
/// does not fit the low byte of a report word cannot be built.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Step(u8);

impl From<u8> for Step {
    fn from(step: u8) -> Self {
        Self(step)
    }
}

impl From<Step> for u8 {
    fn from(step: Step) -> u8 {
        step.0
    }
}

impl From<Step> for u64 {
    fn from(step: Step) -> u64 {
        step.0 as u64
    }
}

/// The service asked and got nothing at all: the device never answered inside the driver's own
/// bound. A dry source, an absent one, or a register window that reads as nothing.
///
/// Steps `0x01..=0x0f` are each backend's own, so the shared steps start at `0x10` and cannot
/// collide with them. This contract reserves step `0x00` and steps `0x13..=0xff` for later
/// shared steps and assigns none of them.
pub const STEP_NO_FIRST_BYTES: Step = Step(0x10);

/// The service asked, was answered, and every byte of the answer was zero. See [`readiness`] for
/// why that is treated as a dead device rather than as randomness.
pub const STEP_FIRST_ALL_ZERO: Step = Step(0x11);

/// The service asked, was answered, and the answer was one nonzero value repeated: at least
/// [`MAXIMUM_BYTES`] bytes, every one equal to the first.
///
/// A source stuck on a latched value is the other way a generator fails at start, and it passes a
/// check that only looks for a nonzero byte. See [`readiness`].
pub const STEP_FIRST_ALL_SAME: Step = Step(0x12);

/// Build a bring-up failure's report word from the step that failed: [`BRING_UP_FAILED`] with the
/// step in bits 7:0.
///
/// A [`Step`] holds one byte, so every step fits and the word always decodes as that step. The
/// function judges no step. It builds a word for a reserved step (`0x00` or `0x13..=0xff`) as it
/// does for an assigned one, so a backend that reports a reserved step breaks the contract and no
/// check here catches it.
///
/// # Examples
///
/// ```
/// use moho_abi::entropy::{BRING_UP_FAILED, STEP_FIRST_ALL_ZERO, Step, bring_up_failure};
///
/// assert_eq!(bring_up_failure(STEP_FIRST_ALL_ZERO), BRING_UP_FAILED | 0x11);
/// assert_eq!(bring_up_failure(Step::from(0xff)), BRING_UP_FAILED | 0xff);
/// ```
pub const fn bring_up_failure(step: Step) -> u64 {
    BRING_UP_FAILED | step.0 as u64
}

/// What a report word says about a service's bring-up: it is ready, or it failed at a step.
///
/// [`reported_readiness`] reads a word into this type. A word that is neither is not a report, and
/// the reader answers `None` for it.
///
/// A later version may add a state, so a caller matches with a final arm and treats a state it does
/// not know as not ready.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Readiness {
    /// The word is [`READY`].
    Ready,
    /// The word is [`BRING_UP_FAILED`] with this step in bits 7:0.
    Failed(Step),
}

/// Read a report word back: ready, a failed step, or neither.
///
/// The answer is [`Readiness::Ready`] for [`READY`] alone, and [`Readiness::Failed`] with the step
/// for a word whose bits 63:8 are those of [`BRING_UP_FAILED`], whatever the step. Any other word
/// is not a report, so the answer is `None`; a count word, for one, never reads as a failure. The
/// reader judges no step, as [`bring_up_failure`] judges none: a reserved step reads back as the
/// step it names.
///
/// # Examples
///
/// ```
/// use moho_abi::entropy::{
///     READY, Readiness, STEP_FIRST_ALL_ZERO, bring_up_failure, readiness, reported_readiness,
/// };
///
/// assert_eq!(reported_readiness(READY), Some(Readiness::Ready));
/// assert_eq!(
///     reported_readiness(bring_up_failure(STEP_FIRST_ALL_ZERO)),
///     Some(Readiness::Failed(STEP_FIRST_ALL_ZERO)),
/// );
/// assert_eq!(reported_readiness(readiness([0, 0, 0, 7, 0])), Some(Readiness::Ready));
/// assert_eq!(reported_readiness(8), None);
/// ```
pub const fn reported_readiness(report_word: u64) -> Option<Readiness> {
    if report_word == READY {
        Some(Readiness::Ready)
    } else if report_word >> 8 == BRING_UP_FAILED >> 8 {
        Some(Readiness::Failed(Step(report_word as u8)))
    } else {
        None
    }
}

/// Decide what a service may say about itself, given the first bytes it drew.
///
/// The answer is [`READY`] only when the draw holds a nonzero byte and is not one value repeated
/// over at least [`MAXIMUM_BYTES`] bytes.
/// Otherwise it is a [`bring_up_failure`] naming which of the three shared steps failed. Every
/// backend calls this rather than composing the word itself.
///
/// `first_bytes` is an iterator because backends hold their first draw in different places. An
/// empty iterator is [`STEP_NO_FIRST_BYTES`], a different answer from a bufferful of zeros, which
/// is [`STEP_FIRST_ALL_ZERO`]. A draw of at least [`MAXIMUM_BYTES`] bytes that repeats one nonzero
/// value is [`STEP_FIRST_ALL_SAME`]. A shorter draw is not judged for repeats, since two equal
/// bytes out of two are common for a working source. This is a start-up check, not a continuous
/// health test. Refusing these draws is a deliberate correctness claim about a random variable;
/// see this module's `BUGS`.
///
/// # Examples
///
/// ```
/// use moho_abi::entropy::{
///     READY, STEP_FIRST_ALL_SAME, STEP_FIRST_ALL_ZERO, STEP_NO_FIRST_BYTES, bring_up_failure,
///     readiness,
/// };
///
/// // A device that answered with real bytes.
/// assert_eq!(readiness([0, 0, 0, 7, 0]), READY);
///
/// // A device that answered with nothing, and one that answered with zeros. Two different
/// // failures, and the report word says which.
/// assert_eq!(readiness([]), bring_up_failure(STEP_NO_FIRST_BYTES));
/// assert_eq!(readiness([0; 32]), bring_up_failure(STEP_FIRST_ALL_ZERO));
/// assert_ne!(readiness([0; 32]), READY);
///
/// // A source stuck on one nonzero value answered, and answered the same thing eight times.
/// assert_eq!(readiness([0xff; 8]), bring_up_failure(STEP_FIRST_ALL_SAME));
///
/// // A draw held in a slice is passed as an iterator of its bytes.
/// let draw: &[u8] = &[0x3c, 0x91, 0x07];
/// assert_eq!(readiness(draw.iter().copied()), READY);
/// ```
pub fn readiness(first_bytes: impl IntoIterator<Item = u8>) -> u64 {
    let mut first = 0;
    let mut count = 0usize;
    let mut all_same = true;
    let mut any_nonzero = false;
    for byte in first_bytes {
        if count == 0 {
            first = byte;
        } else if byte != first {
            all_same = false;
        }
        any_nonzero |= byte != 0;
        count = count.saturating_add(1);
    }
    if count == 0 {
        bring_up_failure(STEP_NO_FIRST_BYTES)
    } else if !any_nonzero {
        bring_up_failure(STEP_FIRST_ALL_ZERO)
    } else if all_same && count >= MAXIMUM_BYTES {
        bring_up_failure(STEP_FIRST_ALL_SAME)
    } else {
        READY
    }
}

/// The reply's first word when the service has no entropy to give. Zero bytes delivered, and the
/// second word is meaningless.
///
/// The service sends this rather than padding, repeating an earlier answer, or substituting a
/// pseudo-random stand-in. A caller that cannot be given randomness must find out, because the
/// alternative is a silent degradation that no caller should have to guess at.
pub const NO_ENTROPY: u64 = 0;

/// Read a reply's first word.
///
/// `Some(count)` when the entropy service answered, with `count` the number of valid low bytes in
/// the second word (0 means [`NO_ENTROPY`]). `None` for every word above [`MAXIMUM_BYTES`]: no
/// reply carries such a count, so the word is a refusal code, the kernel's or the service's.
///
/// The rule this rests on is the caller's. The kernel it runs on must report every failure of a
/// `CALL` as a word above [`MAXIMUM_BYTES`]. A kernel that returns a small negative error number
/// meets it, since each reads as an enormous `u64`, and then a caller holding no entropy
/// capability finds out without a probe.
///
/// # Examples
///
/// A count and a kernel error cannot be confused, and "none to give" is a third answer:
///
/// ```
/// use moho_abi::entropy::{MAXIMUM_BYTES, NO_ENTROPY, delivered_length_bytes};
///
/// // Every count the service can send.
/// for byte_count in 0..=MAXIMUM_BYTES {
///     assert_eq!(delivered_length_bytes(byte_count as u64), Some(byte_count));
/// }
/// // A small negative error number reads as an enormous u64, so none can be read as a count.
/// assert_eq!(delivered_length_bytes(-4i64 as u64), None); // an empty slot: no entropy capability
///
/// // And "the service has none to give" is a third answer, distinct from both.
/// assert_eq!(delivered_length_bytes(NO_ENTROPY), Some(0));
/// ```
#[must_use]
pub const fn delivered_length_bytes(first_reply_word: u64) -> Option<usize> {
    if first_reply_word <= MAXIMUM_BYTES as u64 {
        Some(first_reply_word as usize)
    } else {
        None
    }
}

/// Copy `byte_count` delivered bytes out of a reply's second word into `out`, returning how many
/// landed: the least of `byte_count`, [`MAXIMUM_BYTES`] and the length of `out`.
///
/// Little-endian, and only the low `byte_count` bytes are meaningful. The rest of the word is
/// zero: a service puts nothing but zeros past the delivered bytes (see [`reply`]). Those bytes
/// carry no entropy, so a caller that read them would be mixing zeros into a key and believing
/// otherwise. The returned count is the result: a caller that ignores it has filled less than it
/// thinks.
///
/// # Examples
///
/// A reply is eight bytes, so filling anything larger is a loop: a twenty-byte key is three round
/// trips, the last one short.
///
/// ```
/// use moho_abi::entropy::{
///     MAXIMUM_BYTES, Operation, Request, copy_delivered_bytes, delivered_length_bytes, request,
/// };
///
/// // Stands in for the `CALL`, whose service decodes the request word the same way.
/// fn service(request_word: u64) -> (u64, u64) {
///     let asked = Request::decode(request_word).expect("a well-formed request");
///     (asked.byte_count as u64, 0x0807_0605_0403_0201)
/// }
///
/// let mut key = [0u8; 20];
/// let mut filled = 0;
/// let mut round_trips = 0;
/// while filled < key.len() {
///     let byte_count = (key.len() - filled).min(MAXIMUM_BYTES);
///     let (first_reply_word, reply_word) = service(request(Operation::GET, byte_count)?);
///     round_trips += 1;
///     let delivered = delivered_length_bytes(first_reply_word).expect("a count, not a refusal");
///     assert_ne!(delivered, 0, "a zero count is NO_ENTROPY: fail, do not retry");
///     filled += copy_delivered_bytes(delivered, reply_word, &mut key[filled..]);
/// }
/// assert_eq!(round_trips, 3); // 8 + 8 + 4, because MAXIMUM_BYTES is 8
/// assert_eq!(&key[16..], &[0x01, 0x02, 0x03, 0x04]);
/// # Ok::<(), moho_abi::entropy::RequestError>(())
/// ```
#[must_use]
pub fn copy_delivered_bytes(byte_count: usize, reply_word: u64, out: &mut [u8]) -> usize {
    let copied = byte_count.min(MAXIMUM_BYTES).min(out.len());
    out[..copied].copy_from_slice(&reply_word.to_le_bytes()[..copied]);
    copied
}

/// Build a reply from the bytes a service delivers: the count and the word that carries them.
///
/// At most [`MAXIMUM_BYTES`] bytes are delivered, and any beyond that are left out. The word holds
/// them little-endian in its low bytes and zeros above, and a service puts nothing else in the
/// word: bytes past the delivered count are zero, so a reply never carries a byte the client did
/// not ask for, and none that another client could be handed. Reading the pair back with
/// [`delivered_length_bytes`] and [`copy_delivered_bytes`] yields the delivered bytes, so a service and
/// its tests make the reply with the same function the client reads it with.
///
/// # Examples
///
/// ```
/// use moho_abi::entropy::{copy_delivered_bytes, delivered_length_bytes, reply};
///
/// let (first_reply_word, reply_word) = reply(&[1, 2, 3]);
/// assert_eq!((first_reply_word, reply_word), (3, 0x0003_0201));
///
/// let mut out = [0u8; 8];
/// let byte_count = delivered_length_bytes(first_reply_word).expect("a count");
/// assert_eq!(copy_delivered_bytes(byte_count, reply_word, &mut out), 3);
/// assert_eq!(out[..3], [1, 2, 3]);
/// ```
#[must_use]
pub fn reply(delivered: &[u8]) -> (u64, u64) {
    let count = delivered.len().min(MAXIMUM_BYTES);
    let mut bytes = [0u8; MAXIMUM_BYTES];
    bytes[..count].copy_from_slice(&delivered[..count]);
    (count as u64, u64::from_le_bytes(bytes))
}

/// Why [`fill_with`] gave up. The two refusals call for different fixes, so they are told apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FillError {
    /// A reply's first word was not a count (see [`delivered_length_bytes`]). No service answered with
    /// bytes: the caller holds no entropy capability, the endpoint is gone, or the service refused
    /// the request.
    #[non_exhaustive]
    NoService {
        /// The first reply word: the refusal code, the kernel's or the service's, as a
        /// two's-complement `u64`. [`Code::from_word`](crate::service_error::Code::from_word) reads
        /// it, cast to an `i64`.
        code: u64,
    },
    /// A reply carried a count other than the one asked for. A count below it, zero included
    /// ([`NO_ENTROPY`]), means the service is dry. A count above it breaks the contract.
    WrongCount {
        /// The byte count the request asked for.
        asked: usize,
        /// The byte count the reply delivered.
        delivered: usize,
    },
}

impl core::fmt::Display for FillError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            FillError::NoService { code } => write!(
                formatter,
                "no entropy service answered the request (code {})",
                *code as i64
            ),
            FillError::WrongCount { asked, delivered } => write!(
                formatter,
                "the entropy service delivered {delivered} bytes where {asked} were asked for"
            ),
        }
    }
}

impl core::error::Error for FillError {}

/// Fill `out` with random bytes, one request at a time, refusing a reply of the wrong count.
/// `call` is the `CALL` on the entropy endpoint: it takes a request word and returns the two
/// reply words.
///
/// The function asks for [`MAXIMUM_BYTES`] at a time and the remainder last. The `CALL` is a
/// parameter so this module makes no system call, and the caller passes a real one.
///
/// A partial count is refused because a caller filling a key must never hold fewer random bytes
/// than it asked for and believe otherwise. A caller that can use a partial count calls
/// [`copy_delivered_bytes`] itself, as the loop in that function's example does. An empty `out`
/// returns `Ok(())` without calling `call`.
///
/// # Errors
///
/// - [`FillError::NoService`] when a reply's first word is not a count. It carries that word.
/// - [`FillError::WrongCount`] when a reply delivers other than the bytes asked for.
///
/// After a refusal `out` is unspecified and must not be used.
///
/// # Examples
///
/// ```
/// use moho_abi::entropy::{FillError, Request, fill_with};
///
/// let mut key = [0u8; 20];
/// let mut calls = 0;
/// let filled = fill_with(&mut key, |request_word| {
///     calls += 1;
///     let asked = Request::decode(request_word).expect("a well-formed request");
///     (asked.byte_count as u64, 0x0807_0605_0403_0201)
/// });
/// assert_eq!(filled, Ok(()));
/// assert_eq!(calls, 3); // 8 + 8 + 4
/// assert_eq!(key[16..], [1, 2, 3, 4]);
/// // A dry service answers a count of zero, and the fill refuses.
/// let mut out = [0u8; 4];
/// let dry = fill_with(&mut out, |_| (0, 0));
/// assert_eq!(dry, Err(FillError::WrongCount { asked: 4, delivered: 0 }));
/// ```
pub fn fill_with(out: &mut [u8], mut call: impl FnMut(u64) -> (u64, u64)) -> Result<(), FillError> {
    let mut filled = 0;
    while filled < out.len() {
        let asked = (out.len() - filled).min(MAXIMUM_BYTES);
        let (first_reply_word, reply_word) = call(pack_request(Operation::GET, asked as u8));
        let Some(delivered) = delivered_length_bytes(first_reply_word) else {
            return Err(FillError::NoService {
                code: first_reply_word,
            });
        };
        if delivered != asked {
            return Err(FillError::WrongCount { asked, delivered });
        }
        filled += copy_delivered_bytes(asked, reply_word, &mut out[filled..]);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
