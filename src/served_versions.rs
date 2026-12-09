//! **Which versions of an interface a server serves**: the answer every message contract of this
//! crate gives to its operation 0, the version query, so a client learns at connect time whether
//! the server it holds can serve it.
//!
//! A client and a server of one contract iterate apart: each is built and released when its owner
//! chooses. A client declares the minimum version it needs, not the version it was built against,
//! and asks. A server answers with the set it serves: its current version and, for one release
//! after a breaking change, the newest version of the generation before. So a client built
//! against 2.1 runs on a server at 2.4, and on a server at 3.0 that still serves 2.4, and is
//! refused by one that serves 3.0 alone.
//!
//! # The query and its answer
//!
//! A one-way contract, such as [`crate::byte_sink`], is exempt: it has no reply to answer in, so
//! its operation 0 keeps its own meaning, and a program declares its version where its parent
//! starts it. Every message contract with a reply reserves operation 0 for the query, with every
//! other bit of its request zero. The server answers in the reply word that carries an operation's
//! result, with [`ServedVersions::word`]:
//!
//! | bits | holds |
//! |---|---|
//! | 31:0 | the current version, an [`InterfaceVersion`] word, never zero |
//! | 63:32 | the previous generation's version, or zero when the server serves one generation |
//!
//! Each half is an [`InterfaceVersion`] word, the breaking part high. Both breaking parts are below
//! `0x8000`, so bit 63 is clear and the word reads as a result, never as a refusal of
//! [`crate::service_error`]. The previous generation's breaking part is below the current one's,
//! so a set holds at most one version per generation and at most two in all.
//!
//! A server that predates the query refuses it as an unknown operation, the refusal its contract
//! gives every operation it does not define. A client reads that as a server too old to say.
//!
//! Which generation a client speaks, when a server serves two, is the contract's own business: the
//! query carries no argument, and a contract that serves two generations defines how a client
//! picks one when it first does.
//!
//! The module and every item in it are named provisionally.

#![forbid(unsafe_code)]

use crate::interfaces_note::InterfaceVersion;

/// The breaking parts a set may hold lie below this, so bit 63 of the reply word stays clear.
const BREAKING_LIMIT: u16 = 0x8000;

/// **The versions one server serves**: its current version and, for one release after a breaking
/// change, the newest version of the generation before.
///
/// Every value of this type is a set a server may answer: the current version is not zero, each
/// breaking part is below `0x8000`, and a previous version's breaking part is below the current
/// one's. The constructors and [`ServedVersions::from_word`] refuse anything else.
///
/// # Examples
///
/// ```
/// use moho_abi::interfaces_note::InterfaceVersion;
/// use moho_abi::served_versions::ServedVersions;
///
/// // A server that broke to 3.0 serves 2.4 for one more release.
/// let served = ServedVersions::with_previous(0x0003_0000, 0x0002_0004);
/// let word = served.word();
/// assert_eq!(word, 0x0002_0004_0003_0000);
///
/// // A client that needs 2.1 reads the reply word and is served at 2.4.
/// let answer = ServedVersions::from_word(word)?;
/// assert_eq!(answer.serving(0x0002_0001), Ok(InterfaceVersion::new(2, 4)));
/// // A client that needs 2.5, or 1.0, is not.
/// assert!(answer.serving(0x0002_0005).is_err());
/// assert!(answer.serving(0x0001_0000).is_err());
/// # Ok::<(), moho_abi::served_versions::DecodeError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ServedVersions {
    current: InterfaceVersion,
    previous: Option<InterfaceVersion>,
}

/// **Why a word is not a set of served versions**, or why a constructor refused its versions.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum DecodeError {
    /// The current version is zero, which no interface is at.
    NoCurrentVersion,
    /// A breaking part is `0x8000` or more, which would set bit 63 and read as a refusal.
    BreakingPartTooLarge {
        /// The version word whose breaking part is too large.
        version: u32,
    },
    /// The previous version's breaking part is not below the current one's.
    PreviousNotOlder {
        /// The current version word.
        current: u32,
        /// The previous version word.
        previous: u32,
    },
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::NoCurrentVersion => write!(f, "the set names no current version"),
            DecodeError::BreakingPartTooLarge { version } => write!(
                f,
                "version {version:#x} has a breaking part of 0x8000 or more"
            ),
            DecodeError::PreviousNotOlder { current, previous } => write!(
                f,
                "previous version {previous:#x} is not of a generation before current version \
                 {current:#x}"
            ),
        }
    }
}

impl core::error::Error for DecodeError {}

/// **A server's set does not serve the minimum a client needs.** It names both sides: the
/// minimum, and the served set as its reply word.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub struct NotServed {
    /// The minimum version the client needs, an [`InterfaceVersion`] word.
    pub minimum: u32,
    /// The set the server serves, as [`ServedVersions::word`] packs it.
    pub served: u64,
}

impl core::fmt::Display for NotServed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let current = self.served as u32;
        let previous = (self.served >> 32) as u32;
        write!(
            f,
            "needs version {:#x}, and the server serves {current:#x}",
            self.minimum
        )?;
        if previous != 0 {
            write!(f, " and {previous:#x}")?;
        }
        Ok(())
    }
}

impl core::error::Error for NotServed {}

impl ServedVersions {
    /// **A set of `current` and, when there is one, `previous`**, refusing a set no server may
    /// answer.
    ///
    /// # Errors
    ///
    /// [`DecodeError::NoCurrentVersion`] when `current` is zero,
    /// [`DecodeError::BreakingPartTooLarge`] when a breaking part is `0x8000` or more, and
    /// [`DecodeError::PreviousNotOlder`] when `previous`'s breaking part is not below `current`'s.
    pub const fn new(current: u32, previous: Option<u32>) -> Result<Self, DecodeError> {
        if current == 0 {
            return Err(DecodeError::NoCurrentVersion);
        }
        let current_pair = InterfaceVersion::from_word(current);
        if current_pair.breaking >= BREAKING_LIMIT {
            return Err(DecodeError::BreakingPartTooLarge { version: current });
        }
        let previous = match previous {
            None => None,
            Some(word) => {
                let pair = InterfaceVersion::from_word(word);
                if pair.breaking >= BREAKING_LIMIT {
                    return Err(DecodeError::BreakingPartTooLarge { version: word });
                }
                if pair.breaking >= current_pair.breaking {
                    return Err(DecodeError::PreviousNotOlder {
                        current,
                        previous: word,
                    });
                }
                Some(pair)
            }
        };
        Ok(Self {
            current: current_pair,
            previous,
        })
    }

    /// **The set of one version**, what a server that serves one generation answers. Pass the
    /// contract's `VERSION`.
    ///
    /// # Panics
    ///
    /// When [`ServedVersions::new`] refuses `current`. In a constant that is a compile error.
    #[must_use]
    pub const fn current_only(current: u32) -> Self {
        match Self::new(current, None) {
            Ok(set) => set,
            Err(_) => panic!("a served version is not zero and its breaking part is below 0x8000"),
        }
    }

    /// **The set of `current` and the previous generation's `previous`**, what a server answers
    /// for one release after a breaking change.
    ///
    /// # Panics
    ///
    /// When [`ServedVersions::new`] refuses the pair. In a constant that is a compile error.
    #[must_use]
    pub const fn with_previous(current: u32, previous: u32) -> Self {
        match Self::new(current, Some(previous)) {
            Ok(set) => set,
            Err(_) => panic!(
                "a served set holds a current version and an older generation's, each breaking \
                 part below 0x8000"
            ),
        }
    }

    /// The current version.
    #[must_use]
    pub const fn current(self) -> InterfaceVersion {
        self.current
    }

    /// The previous generation's version, when the server still serves one.
    #[must_use]
    pub const fn previous(self) -> Option<InterfaceVersion> {
        self.previous
    }

    /// **The set as the reply word**: the current version in bits 31:0, the previous one in bits
    /// 63:32 or zero there.
    #[must_use]
    pub const fn word(self) -> u64 {
        let previous = match self.previous {
            Some(pair) => pair.word() as u64,
            None => 0,
        };
        // `+` and not `|`: the halves do not overlap, so the two agree, and a sum has no
        // equivalent mutant.
        (previous << 32) + self.current.word() as u64
    }

    /// **Read a reply word**, [`ServedVersions::word`]'s inverse.
    ///
    /// # Errors
    ///
    /// The refusals of [`ServedVersions::new`], so every word this accepts is one a server could
    /// have sent, and it encodes back to itself.
    pub const fn from_word(word: u64) -> Result<Self, DecodeError> {
        let previous = (word >> 32) as u32;
        Self::new(
            word as u32,
            if previous == 0 { None } else { Some(previous) },
        )
    }

    /// **The version this set serves a client that needs `minimum`**: the served version whose
    /// breaking part equals `minimum`'s and whose additions part is at least `minimum`'s.
    ///
    /// # Errors
    ///
    /// [`NotServed`], naming `minimum` and this set, when no version in the set serves it.
    pub const fn serving(self, minimum: u32) -> Result<InterfaceVersion, NotServed> {
        let needed = InterfaceVersion::from_word(minimum);
        if needed.is_served_by(self.current) {
            return Ok(self.current);
        }
        if let Some(previous) = self.previous
            && needed.is_served_by(previous)
        {
            return Ok(previous);
        }
        Err(NotServed {
            minimum,
            served: self.word(),
        })
    }
}

#[cfg(test)]
mod tests;

#[cfg(kani)]
mod verification;
