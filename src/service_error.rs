//! **What a service answers when it refuses a request**: one table of codes in `-256..=-4095`,
//! apart from the kernel's [`Error`](crate::Error) in `-1..=-255`, that every service's reply words
//! use, and the decoder a client reads them with. *(Module, type and function names provisional.)*
//!
//! A service answers a refused request with a negative reply word, the same way the kernel answers
//! a refused system call, and the two ranges never meet:
//!
//! - `0..=i64::MAX` is a result (a length, a handle, a packed value) and never a refusal.
//! - `-1..=-255` is the kernel's, the words of [`crate::Error`]. No service sends one.
//! - [`FIRST_SERVICE_CODE`]`..=`[`LAST_SERVICE_CODE`], `-256..=-4095`, is a service's refusal, a
//!   [`Code`]. Codes run down from -256 without gaps; a code added later takes the next free
//!   number, and a retired number is never reused.
//! - Any word below -4095 breaks the protocol.
//!
//! A server translates its own failures into a [`Code`] once, where it builds the reply, and sends
//! [`Code::word`]. A client reads the word back with [`Code::from_word`].
//!
//! Each code carries the `errno.h` name of the error it stands for, as FreeBSD spells it, as a
//! documentation alias, so a search for `ENOENT` finds [`Code::NotFound`] and one for `ENOATTR`
//! finds [`Code::AttributeNotFound`]. The numbers are this crate's, not any `errno.h`'s.
//!
//! # Examples
//!
//! ```
//! use moho_abi::service_error::{Code, Decoded};
//!
//! // The server refuses an open of a name that is not there.
//! let reply = Code::NotFound.word();
//! assert_eq!(reply, -257);
//!
//! // The client reads the word back.
//! match Code::from_word(reply) {
//!     None => unreachable!("a refusal is never a result"),
//!     Some(Decoded::Code(Code::NotFound)) => { /* create it instead */ }
//!     Some(other) => panic!("{other:?}"),
//! }
//!
//! // A read that moved 4096 bytes is a result, not a refusal.
//! assert_eq!(Code::from_word(4096), None);
//! ```

/// The first word of the services' range, -256, and the number of the first [`Code`].
/// *(Name provisional.)*
pub const FIRST_SERVICE_CODE: i64 = -256;

/// The last word of the services' range, -4095. A word below it breaks the protocol
/// ([`Decoded::ProtocolViolation`]). *(Name provisional.)*
pub const LAST_SERVICE_CODE: i64 = -4095;

/// **Why a service refused a request**, sent as the reply's negative first word. One code per
/// meaning that can reach a reply; each says what went wrong, spelled as `std::io::ErrorKind`
/// spells it where the kind means the same thing.
///
/// A code added later is an addition: a client built before it reads its word as
/// [`Decoded::Unrecognized`], a failure it cannot name.
///
/// *(Type and variant names provisional; the ruling fixes the numbers.)*
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i64)]
#[non_exhaustive]
pub enum Code {
    /// The capability does not carry that right.
    #[doc(alias = "EPERM")]
    PermissionDenied = -256,
    /// No such name.
    #[doc(alias = "ENOENT")]
    NotFound = -257,
    /// The device or the engine failed under the request.
    #[doc(alias = "EIO")]
    InputOutputError = -258,
    /// An attribute value over the stored bound.
    #[doc(alias = "E2BIG")]
    ValueTooLarge = -259,
    /// A handle this capability never minted.
    #[doc(alias = "EBADF")]
    BadHandle = -260,
    /// Another node holds the name.
    #[doc(alias = "EEXIST")]
    AlreadyExists = -261,
    /// The request crosses a mount point.
    #[doc(alias = "EXDEV")]
    CrossesDevices = -262,
    /// The request needs a directory.
    #[doc(alias = "ENOTDIR")]
    NotADirectory = -263,
    /// The request needs a file.
    #[doc(alias = "EISDIR")]
    IsADirectory = -264,
    /// An argument a known operation cannot take: a request the protocol cannot resolve.
    #[doc(alias = "EINVAL")]
    InvalidInput = -265,
    /// As many handles open as this client may hold.
    #[doc(alias = "EMFILE")]
    TooManyOpenFiles = -266,
    /// An offset or a size past what a file can hold.
    #[doc(alias = "EFBIG")]
    FileTooLarge = -267,
    /// No space left.
    #[doc(alias = "ENOSPC")]
    StorageFull = -268,
    /// Read-only through this capability, or on this device.
    #[doc(alias = "EROFS")]
    ReadOnlyFilesystem = -269,
    /// An attribute name refused, or a value buffer too short for the value.
    #[doc(alias = "ERANGE")]
    InvalidAttributeName = -270,
    /// This server or capability knows the operation and does not do it.
    #[doc(alias = "ENOTSUP", alias = "EOPNOTSUPP")]
    Unsupported = -271,
    /// The directory still has entries.
    #[doc(alias = "ENOTEMPTY")]
    DirectoryNotEmpty = -272,
    /// A symbolic link, which a grant never follows.
    #[doc(alias = "ELOOP")]
    FilesystemLoop = -273,
    /// The named attribute is not set.
    #[doc(alias = "ENOATTR")]
    AttributeNotFound = -274,
    /// An operation number the protocol does not carry: the server predates the verb, or the
    /// request is not one of its protocol's. A server decodes the operation before any other
    /// field of the word, so this answer comes first.
    #[doc(alias = "ENOTTY")]
    UnknownOperation = -275,
    /// The request is valid, but the object's current state forbids it. Change the state first;
    /// repeating the request does not help. A terminal answers a raw read outside raw mode this
    /// way.
    ///
    /// POSIX spells the nearest case `EINVAL` on an object in the wrong state, and Zircon has
    /// `ZX_ERR_BAD_STATE`. It differs from [`Code::InvalidInput`], whose request is itself
    /// malformed, and from [`Code::Busy`], which clears by waiting.
    #[doc(alias = "ZX_ERR_BAD_STATE")]
    BadState = -276,
    /// The request is valid and becomes acceptable once an outstanding operation completes. Wait,
    /// then retry. A terminal answers a second parked read this way.
    ///
    /// POSIX spells it `EBUSY`, and Zircon `ZX_ERR_SHOULD_WAIT`.
    #[doc(alias = "EBUSY", alias = "ZX_ERR_SHOULD_WAIT")]
    Busy = -277,
}

/// **What a reply's refusal word decodes to**: a code this crate names, a number in the services'
/// range it does not, or a word no service may send. *(Name provisional.)*
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Decoded {
    /// A known code.
    Code(Code),
    /// A negative word that is not a known code and not below [`LAST_SERVICE_CODE`]: a code added
    /// after this crate was built, or a word in the kernel's range `-1..=-255`, which no service
    /// sends. The word is kept so a caller that can receive the kernel's own refusal can decode it
    /// with [`crate::Error`].
    Unrecognized(i64),
    /// A word below [`LAST_SERVICE_CODE`]. It breaks the protocol; it is never read as a result
    /// and never truncated into a code.
    ProtocolViolation,
}

impl Code {
    /// The reply word that carries this code: its number, which is negative.
    ///
    /// ```
    /// use moho_abi::service_error::{Code, FIRST_SERVICE_CODE};
    ///
    /// assert_eq!(Code::PermissionDenied.word(), FIRST_SERVICE_CODE);
    /// assert_eq!(Code::UnknownOperation.word(), -275);
    /// assert_eq!(Code::BadState.word(), -276);
    /// assert_eq!(Code::Busy.word(), -277);
    /// ```
    /// *(Name provisional.)*
    pub const fn word(self) -> i64 {
        self as i64
    }

    /// Read a reply's first word: `None` for a result (`0..=i64::MAX`), and otherwise what the
    /// refusal decodes to. A negative word is never `None`, so a refusal cannot pass for a result.
    ///
    /// ```
    /// use moho_abi::service_error::{Code, Decoded};
    ///
    /// assert_eq!(Code::from_word(0), None);
    /// assert_eq!(Code::from_word(-263), Some(Decoded::Code(Code::NotADirectory)));
    /// // A code added after this crate was built.
    /// assert_eq!(Code::from_word(-300), Some(Decoded::Unrecognized(-300)));
    /// // Past the services' range.
    /// assert_eq!(Code::from_word(-4096), Some(Decoded::ProtocolViolation));
    /// assert_eq!(Code::from_word(i64::MIN), Some(Decoded::ProtocolViolation));
    /// ```
    /// *(Name provisional.)*
    pub const fn from_word(word: i64) -> Option<Decoded> {
        if word >= 0 {
            return None;
        }
        if word < LAST_SERVICE_CODE {
            return Some(Decoded::ProtocolViolation);
        }
        Some(match word {
            -256 => Decoded::Code(Code::PermissionDenied),
            -257 => Decoded::Code(Code::NotFound),
            -258 => Decoded::Code(Code::InputOutputError),
            -259 => Decoded::Code(Code::ValueTooLarge),
            -260 => Decoded::Code(Code::BadHandle),
            -261 => Decoded::Code(Code::AlreadyExists),
            -262 => Decoded::Code(Code::CrossesDevices),
            -263 => Decoded::Code(Code::NotADirectory),
            -264 => Decoded::Code(Code::IsADirectory),
            -265 => Decoded::Code(Code::InvalidInput),
            -266 => Decoded::Code(Code::TooManyOpenFiles),
            -267 => Decoded::Code(Code::FileTooLarge),
            -268 => Decoded::Code(Code::StorageFull),
            -269 => Decoded::Code(Code::ReadOnlyFilesystem),
            -270 => Decoded::Code(Code::InvalidAttributeName),
            -271 => Decoded::Code(Code::Unsupported),
            -272 => Decoded::Code(Code::DirectoryNotEmpty),
            -273 => Decoded::Code(Code::FilesystemLoop),
            -274 => Decoded::Code(Code::AttributeNotFound),
            -275 => Decoded::Code(Code::UnknownOperation),
            -276 => Decoded::Code(Code::BadState),
            -277 => Decoded::Code(Code::Busy),
            _ => Decoded::Unrecognized(word),
        })
    }
}

impl core::fmt::Display for Code {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Code::PermissionDenied => "the capability does not carry that right",
            Code::NotFound => "no such name",
            Code::InputOutputError => "the device or the engine failed under the request",
            Code::ValueTooLarge => "an attribute value over the stored bound",
            Code::BadHandle => "a handle this capability never minted",
            Code::AlreadyExists => "another node holds the name",
            Code::CrossesDevices => "the request crosses a mount point",
            Code::NotADirectory => "the request needs a directory",
            Code::IsADirectory => "the request needs a file",
            Code::InvalidInput => "an argument the operation cannot take",
            Code::TooManyOpenFiles => "as many handles open as this client may hold",
            Code::FileTooLarge => "an offset or a size past what a file can hold",
            Code::StorageFull => "no space left",
            Code::ReadOnlyFilesystem => "read-only through this capability, or on this device",
            Code::InvalidAttributeName => {
                "an attribute name refused, or a value buffer too short for the value"
            }
            Code::Unsupported => "this server or capability does not do that",
            Code::DirectoryNotEmpty => "the directory still has entries",
            Code::FilesystemLoop => "a symbolic link, which a grant never follows",
            Code::AttributeNotFound => "the named attribute is not set",
            Code::UnknownOperation => "an operation number the protocol does not carry",
            Code::BadState => "the object's state forbids the request; change the state first",
            Code::Busy => "an outstanding operation holds the object; wait and retry",
        })
    }
}

impl core::error::Error for Code {}

#[cfg(test)]
mod tests;
