//! **The JH7110 clock and reset interface** (client to clock and reset server): the request and
//! reply words that bring one JH7110 device's clocks and resets up, defined once for the
//! server, the starters that call it and their tests.
//!
//! The JH7110 boots most of its blocks with their clocks gated and their resets asserted, and the
//! words that change that sit in three windows shared by every block of a domain. One server holds
//! those windows. A client holds an endpoint capability whose badge is its device's register base
//! physical address, as the device tree's `reg` gives it, and the server maps that badge to the
//! device's own clocks and resets and to nothing else. No request word names a device, and no
//! operation turns one off.
//!
//! A `CALL` carries two words and its reply two. Request word 0 carries the [`Operation`] in bits
//! 63:56 ([`OPERATION_SHIFT`]) and, for the two reads, the device's own
//! clock or reset index in bits 7:0. Request word 1 carries [`Operation::SET_RATE`]'s most hertz.
//! Reply word 0 is a [`Status`], reply word 1 the operation's answer.
//!
//! # Identity
//!
//! [`INTERFACE_ID`] 24 and [`VERSION`] `1 << 16`. The crate's own [`VERSION`](crate::VERSION)
//! does not cover this module.
//!
//! *(The module's name and every name in it but `Operation`, `request` and `OPERATION_SHIFT` are
//! provisional.)*
//!
//! # Examples
//!
//! A server answers a bring-up whose clocks all came up and whose one reset stayed held:
//!
//! ```
//! use moho_abi::jh7110_clock_and_reset::{Operation, Request, Status, Summary, request};
//!
//! fn serve(first_word: u64, second_word: u64) -> (u64, u64) {
//!     match Request::decode(first_word, second_word) {
//!         Ok(Request::BringUp) => {
//!             let summary = Summary {
//!                 clocks_in_plan: 2,
//!                 clocks_running: 2,
//!                 resets_in_plan: 1,
//!                 resets_released: 0,
//!                 already_up: false,
//!                 refused: 0,
//!             };
//!             (summary.status().into(), summary.word())
//!         }
//!         Ok(_) => (Status::UNKNOWN_OPERATION.into(), 0),
//!         Err(refusal) => (refusal.status().into(), 0),
//!     }
//! }
//!
//! let (status, word) = serve(request(Operation::BRING_UP, 0)?, 0);
//! assert_eq!(Status::from(status), Status::RESET_HELD);
//! assert_eq!(Summary::decode(word).map(|s| s.resets_released), Ok(0));
//!
//! // A reset index on an operation that reads none is refused before it reaches the silicon.
//! let malformed = request(Operation::BRING_UP, 0)? | 1;
//! assert_eq!(serve(malformed, 0), (Status::MALFORMED_REQUEST.into(), 0));
//! # Ok::<(), moho_abi::jh7110_clock_and_reset::RequestError>(())
//! ```

//! # BUGS
//!
//! - A refusal is a [`Status`] of this interface, not a [`service_error`](crate::service_error)
//!   code: which statuses become which codes, and which stay the protocol's outcomes, is not
//!   decided yet.
//! - No request carries [`VERSION`]. A client learns the versions a server serves by asking
//!   [`Operation::VERSION_QUERY`], and a client that does not ask is not refused at bind.

use crate::OPERATION_SHIFT;

/// The interface's version, 1.0: the breaking part in bits 31:16 and the additions part in bits
/// 15:0, held at zero, so any change a peer can see raises the breaking part.
///
/// It covers every number a second party compiles in: [`OPERATION_SHIFT`]
/// and each [`Operation`]'s opcode, the index's place in bits 7:0 and which operations read it,
/// which operation reads request word 1, the reserved bits [`Request::decode`] refuses, each
/// [`Status`]'s number, and the [`Summary`]'s layout. `VERSION` rides in no message, only in the
/// pair a program declares beside [`INTERFACE_ID`].
pub const VERSION: u32 = 1 << 16;

/// This interface's identity in a program's `INTERFACES` note: 24, naming the JH7110 clock and
/// reset requests and replies. The number is this interface's for good: no other interface takes
/// it, and a format change is a new version, never a new number.
pub const INTERFACE_ID: u64 = 24;

/// **An operation of the clock and reset interface**: the opcode in bits 63:56 of request word 0,
/// built by [`request`]. A value this module does not name survives [`operation`] and
/// [`From<u8>`], and [`Request::decode`] refuses it as [`DecodeError::UnknownOperation`].
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Operation(u8);

impl Operation {
    /// **Which versions of this interface does the server serve?** No arguments. The reply is
    /// [`Status::DONE`] and, in reply word 1, the
    /// [`ServedVersions`](crate::served_versions::ServedVersions) word for the versions it serves.
    pub const VERSION_QUERY: Self = Self(0);
    /// **Bring the device up**: enable each of its clocks, each parent choice taken before its
    /// clock's enable, then release each of its resets, in the server's plan order. No arguments.
    /// Idempotent, since firmware may have started the block, so a client whose call failed calls
    /// again. Reply word 1 is the [`Summary`]'s word, whatever the status.
    pub const BRING_UP: Self = Self(1);
    /// **Read one of the device's clock words**, by the device's own clock index in word 0 bits
    /// 7:0 (its position in the plan, not the domain's clock number). Reply word 1 is the raw
    /// word.
    pub const READ_CLOCK: Self = Self(2);
    /// **Read one of the device's resets**, by the device's own reset index in word 0 bits 7:0.
    /// Reply word 1 is that line's own status bit alone: 1 when the line is released, 0 when it is
    /// held. The other 31 lines of the status word belong to other devices, so the reply carries
    /// none of them.
    pub const READ_RESET: Self = Self(3);
    /// **Run the device's one rated clock at no more than request word 1's hertz.** Reply word 1 is
    /// the hertz it now runs at. Served only for a device with a rated clock, such as the card
    /// clock of a Secure Digital (SD) and Multi-Media Card (MMC) controller.
    pub const SET_RATE: Self = Self(4);

    /// Whether this operation reads a clock or reset index from bits 7:0 of request word 0.
    const fn takes_index(self) -> bool {
        self.0 == Self::READ_CLOCK.0 || self.0 == Self::READ_RESET.0
    }

    /// Whether this operation is one this interface defines.
    const fn is_defined(self) -> bool {
        self.0 <= Self::SET_RATE.0
    }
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

/// **Build request word 0**: `operation` and, for [`Operation::READ_CLOCK`] and
/// [`Operation::READ_RESET`], the device's own `index`. Request word 1 is
/// [`Operation::SET_RATE`]'s most hertz, and 0 for every other operation.
///
/// # Errors
///
/// - [`RequestError::UnknownOperation`] for an operation this interface does not define.
/// - [`RequestError::IndexNotRead`] for a nonzero `index` on an operation that reads none, a word
///   a server would refuse.
///
/// # Examples
///
/// ```
/// use moho_abi::jh7110_clock_and_reset::{Operation, RequestError, index, operation, request};
///
/// let word = request(Operation::READ_CLOCK, 2)?;
/// assert_eq!((operation(word), index(word)), (Operation::READ_CLOCK, 2));
/// assert!(matches!(
///     request(Operation::BRING_UP, 1),
///     Err(RequestError::IndexNotRead { .. })
/// ));
/// # Ok::<(), RequestError>(())
/// ```
pub const fn request(operation: Operation, index: u8) -> Result<u64, RequestError> {
    if !operation.is_defined() {
        return Err(RequestError::UnknownOperation { operation });
    }
    if index != 0 && !operation.takes_index() {
        return Err(RequestError::IndexNotRead { operation });
    }
    // `+` and not `|`: the index sits below bit 8 and the operation above bit 55, so the two
    // agree, and a sum has no equivalent mutant.
    Ok(((operation.0 as u64) << OPERATION_SHIFT) + index as u64)
}

/// Why [`request`] built no word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RequestError {
    /// The operation is not one this interface defines.
    #[non_exhaustive]
    UnknownOperation {
        /// The operation passed.
        operation: Operation,
    },
    /// A nonzero index on an operation that reads none.
    #[non_exhaustive]
    IndexNotRead {
        /// The operation passed.
        operation: Operation,
    },
}

impl core::fmt::Display for RequestError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RequestError::UnknownOperation { operation } => write!(
                formatter,
                "operation {} is not one this interface defines",
                operation.0
            ),
            RequestError::IndexNotRead { operation } => write!(
                formatter,
                "operation {} reads no index, so the index must be 0",
                operation.0
            ),
        }
    }
}

impl core::error::Error for RequestError {}

/// The operation of request word 0: bits 63:56, whatever the rest of the word holds.
/// [`Request::decode`] is the reader that refuses a malformed request.
#[must_use]
pub const fn operation(first_word: u64) -> Operation {
    Operation((first_word >> OPERATION_SHIFT) as u8)
}

/// The device's own clock or reset index in request word 0: bits 7:0, whatever the rest of the
/// word holds.
#[must_use]
pub const fn index(first_word: u64) -> u8 {
    first_word as u8
}

/// Request word 0's bits 55:8, which carry no meaning for any operation.
const RESERVED_FIRST_WORD_BITS: u64 = ((1 << OPERATION_SHIFT) - 1) & !0xff;

/// **A request a server accepts**: an operation this interface defines, with nothing set where it
/// carries nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Request {
    /// [`Operation::VERSION_QUERY`].
    VersionQuery,
    /// [`Operation::BRING_UP`].
    BringUp,
    /// [`Operation::READ_CLOCK`] of the device's clock at `index`.
    ReadClock {
        /// The device's own clock index.
        index: u8,
    },
    /// [`Operation::READ_RESET`] of the device's reset at `index`.
    ReadReset {
        /// The device's own reset index.
        index: u8,
    },
    /// [`Operation::SET_RATE`] at no more than `most_hertz`.
    SetRate {
        /// The highest rate the client accepts, in hertz.
        most_hertz: u64,
    },
}

impl Request {
    /// **Read a request's two words**, refusing an operation this interface does not define, then
    /// any bit the operation gives no meaning: request word 0's bits 55:8, its index unless the
    /// operation is [`Operation::READ_CLOCK`] or [`Operation::READ_RESET`], and request word 1
    /// unless the operation is [`Operation::SET_RATE`]. So a bit nobody defined never reaches the
    /// silicon, and a later version can give it a meaning.
    ///
    /// # Errors
    ///
    /// [`DecodeError::UnknownOperation`] when the opcode is not one of the five, whatever the
    /// other bits hold; otherwise [`DecodeError::ReservedBitsSet`] naming the set bits of each word
    /// that the operation leaves undefined.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::jh7110_clock_and_reset::{DecodeError, Operation, Request, request};
    ///
    /// let word = request(Operation::SET_RATE, 0)?;
    /// assert_eq!(
    ///     Request::decode(word, 50_000_000),
    ///     Ok(Request::SetRate { most_hertz: 50_000_000 })
    /// );
    /// // Word 1 on a read.
    /// let word = request(Operation::READ_CLOCK, 2)?;
    /// assert!(matches!(
    ///     Request::decode(word, 7),
    ///     Err(DecodeError::ReservedBitsSet { .. })
    /// ));
    /// # Ok::<(), moho_abi::jh7110_clock_and_reset::RequestError>(())
    /// ```
    pub const fn decode(first_word: u64, second_word: u64) -> Result<Request, DecodeError> {
        let operation = operation(first_word);
        if !operation.is_defined() {
            return Err(DecodeError::UnknownOperation { operation });
        }
        let index_bits = if operation.takes_index() { 0 } else { 0xff };
        let first_word_reserved = first_word & (RESERVED_FIRST_WORD_BITS + index_bits);
        let second_word_reserved = if operation.0 == Operation::SET_RATE.0 {
            0
        } else {
            second_word
        };
        if first_word_reserved != 0 || second_word_reserved != 0 {
            return Err(DecodeError::ReservedBitsSet {
                first_word: first_word_reserved,
                second_word: second_word_reserved,
            });
        }
        let index = index(first_word);
        Ok(match operation {
            Operation::VERSION_QUERY => Request::VersionQuery,
            Operation::BRING_UP => Request::BringUp,
            Operation::READ_CLOCK => Request::ReadClock { index },
            Operation::READ_RESET => Request::ReadReset { index },
            _ => Request::SetRate {
                most_hertz: second_word,
            },
        })
    }
}

/// Why [`Request::decode`] refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DecodeError {
    /// The operation is not one this interface defines. The decoder checks it first, so a word
    /// that also sets a reserved bit is refused for this.
    #[non_exhaustive]
    UnknownOperation {
        /// The operation request word 0 carries.
        operation: Operation,
    },
    /// A bit the operation does not define is set.
    #[non_exhaustive]
    ReservedBitsSet {
        /// The set bits of request word 0 the operation leaves undefined.
        first_word: u64,
        /// The set bits of request word 1 the operation leaves undefined.
        second_word: u64,
    },
}

impl DecodeError {
    /// **The [`Status`] a server answers a refused request with**: [`Status::UNKNOWN_OPERATION`]
    /// for an operation this interface does not define, and [`Status::MALFORMED_REQUEST`] for a
    /// set reserved bit.
    #[must_use]
    pub const fn status(self) -> Status {
        match self {
            DecodeError::UnknownOperation { .. } => Status::UNKNOWN_OPERATION,
            DecodeError::ReservedBitsSet { .. } => Status::MALFORMED_REQUEST,
        }
    }
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::UnknownOperation { operation } => write!(
                formatter,
                "operation {} is not one this interface defines",
                operation.0
            ),
            DecodeError::ReservedBitsSet {
                first_word,
                second_word,
            } => write!(
                formatter,
                "the request sets bits its operation does not define: {first_word:#x} in word 0, \
                 {second_word:#x} in word 1"
            ),
        }
    }
}

impl core::error::Error for DecodeError {}

/// **What reply word 0 says**, a small non-negative number. A kernel failure of the `CALL` itself
/// is a small negative, enormous as a `u64`, so it is none of these. A value this module does not
/// name survives `From<u64>`.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Status(u64);

impl Status {
    /// Done.
    pub const DONE: Self = Self(0);
    /// The badge names no device this server serves, badge 0 included.
    pub const UNKNOWN_DEVICE: Self = Self(1);
    /// An operation this server does not know.
    pub const UNKNOWN_OPERATION: Self = Self(2);
    /// An enable bit did not read back set.
    pub const CLOCK_NOT_RUNNING: Self = Self(3);
    /// A reset did not read released within the poll bound.
    pub const RESET_HELD: Self = Self(4);
    /// A read named a clock or reset beyond the device's own.
    pub const INDEX_OUT_OF_RANGE: Self = Self(5);
    /// [`Operation::SET_RATE`] on a device with no rated clock.
    pub const NO_RATED_CLOCK: Self = Self(6);
    /// No divider gives a rate at or below the one asked.
    pub const NO_RATE_AT_OR_BELOW: Self = Self(7);
    /// The request set a bit its operation gives no meaning ([`Request::decode`]).
    pub const MALFORMED_REQUEST: Self = Self(8);
}

impl From<u64> for Status {
    fn from(word: u64) -> Self {
        Self(word)
    }
}

impl From<Status> for u64 {
    fn from(status: Status) -> u64 {
        status.0
    }
}

/// **What a bring-up did**, reply word 1 of [`Operation::BRING_UP`], sent whatever the status so a
/// failure is diagnosable. Bits 7:0 count the clocks the plan enables, 15:8 those reading back as
/// running, 23:16 the resets in the plan, 31:24 those released. Bit 32 says the device was already
/// up before the call. Bits 47:40 count steps the server refused. The rest is zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Summary {
    /// The clocks the plan enables.
    pub clocks_in_plan: u8,
    /// Of those, the ones whose enable bit read back set.
    pub clocks_running: u8,
    /// The resets the plan releases.
    pub resets_in_plan: u8,
    /// Of those, the ones that read released within the poll bound.
    pub resets_released: u8,
    /// Every clock read enabled and every reset released before the call wrote anything.
    pub already_up: bool,
    /// Steps the server refused to store: a plan and a domain that disagree.
    pub refused: u8,
}

/// The bits [`Summary::word`] may set. A word with any other bit set came from no server.
const SUMMARY_BITS: u64 = 0xffff_ffff + (1 << 32) + (0xff << 40);

impl Summary {
    /// **The summary as reply word 1.**
    ///
    /// ```
    /// use moho_abi::jh7110_clock_and_reset::Summary;
    ///
    /// // An Ethernet controller's bring-up: six clocks enabled and running, two resets released.
    /// let summary = Summary {
    ///     clocks_in_plan: 6,
    ///     clocks_running: 6,
    ///     resets_in_plan: 2,
    ///     resets_released: 2,
    ///     already_up: false,
    ///     refused: 0,
    /// };
    /// assert_eq!(summary.word(), 0x0202_0606);
    /// assert_eq!(Summary::decode(summary.word()), Ok(summary));
    /// ```
    #[must_use]
    pub const fn word(&self) -> u64 {
        // `+` and not `|`: the fields do not overlap, so the two agree, and a sum has no
        // equivalent mutant.
        self.clocks_in_plan as u64
            + ((self.clocks_running as u64) << 8)
            + ((self.resets_in_plan as u64) << 16)
            + ((self.resets_released as u64) << 24)
            + ((self.already_up as u64) << 32)
            + ((self.refused as u64) << 40)
    }

    /// **Read reply word 1 of a bring-up.**
    ///
    /// # Errors
    ///
    /// [`SummaryError::ReservedBitsSet`] when a bit outside the layout is set, which no server
    /// sends.
    pub const fn decode(word: u64) -> Result<Summary, SummaryError> {
        let reserved = word & !SUMMARY_BITS;
        if reserved != 0 {
            return Err(SummaryError::ReservedBitsSet { bits: reserved });
        }
        Ok(Summary {
            clocks_in_plan: word as u8,
            clocks_running: (word >> 8) as u8,
            resets_in_plan: (word >> 16) as u8,
            resets_released: (word >> 24) as u8,
            already_up: word >> 32 & 1 != 0,
            refused: (word >> 40) as u8,
        })
    }

    /// **The status a bring-up with this summary answers**: [`Status::CLOCK_NOT_RUNNING`] when a
    /// clock did not read back running, else [`Status::RESET_HELD`] when a reset stayed held, else
    /// [`Status::DONE`]. A clock comes first because the plan enables every clock before it
    /// releases any reset, and a reset behind a gated clock may never release. A refused step
    /// changes no status: it is counted in [`Summary::refused`] and nothing more.
    #[must_use]
    pub const fn status(&self) -> Status {
        if self.clocks_running < self.clocks_in_plan {
            Status::CLOCK_NOT_RUNNING
        } else if self.resets_released < self.resets_in_plan {
            Status::RESET_HELD
        } else {
            Status::DONE
        }
    }
}

/// Why [`Summary::decode`] read no summary from a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SummaryError {
    /// A bit outside the summary's layout is set.
    #[non_exhaustive]
    ReservedBitsSet {
        /// The set bits outside the layout.
        bits: u64,
    },
}

impl core::fmt::Display for SummaryError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SummaryError::ReservedBitsSet { bits } => write!(
                formatter,
                "the summary word sets bits outside its layout: {bits:#x}"
            ),
        }
    }
}

impl core::error::Error for SummaryError {}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
