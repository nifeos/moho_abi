//! **Grant declarations.** What a program declares it can receive, as types, and the capability slot
//! numbers its spawner grants into. A program's [`Manifest`] says what it may be granted: an integer
//! argument, memory, a file, a directory, its words, its streams, and the services it is endowed with
//! rather than given on the line. The slot numbers ([`DOMAIN_SLOT`], [`DIAGNOSTICS_SLOT`] and their
//! neighbors) say where a program finds each of those services, and [`narrow_by_verb`] narrows a
//! manifest to what one verb of the program needs, so `list` and `install` can be one program that
//! holds different authority per line. The spawner endows from a manifest, a planner binds a command
//! line against one, and a program reads its slots from the same numbers, so none of the three keeps a
//! copy.
//!
//! [`page_verb`] reads a line's verb from the argument page, which
//! [`program_argument`] lays out. [`rm_options`] and [`rm_report`] hold the numbers one program,
//! `rm`, shares with the shell that plans its line.
//!
//! # Identity
//!
//! The numbers are their own interface inside this crate: [`INTERFACE_ID`] 17 and [`VERSION`] 1.0 name
//! it in a program's `INTERFACES` note, apart from the system call surface. The crate's own
//! [`VERSION`](crate::VERSION) does not cover this module, and a change here moves this module's
//! [`VERSION`] and not the crate's.
//!
//! `examples/narrow_by_verb.rs` declares a package manager and narrows it by verb.

use core::fmt;
use core::ops::{BitAnd, BitOr};
use memory_address_kinds::VirtualCpuAddress;

use crate::program_argument;

/// This interface's version, 1.0: the breaking part in bits 31 to 16, the additions part in bits 15
/// to 0, held at zero, so any change a peer can see raises the breaking part. It covers every
/// number a second party compiles in:
///
/// - the capability slot numbers: [`DOMAIN_SLOT`], [`DIAGNOSTICS_SLOT`], [`ENTROPY_SLOT`],
///   [`NETWORK_SLOT`], [`MACHINE_SLOT`], [`SHARE_SLOT`], [`REBOOT_SLOT`], [`SYNC_SLOT`],
///   [`INSTALLER_SLOT`], [`INSTALLER_REPLY_SLOT`], [`CATALOG_SLOT`], [`INDEX_SOURCES_SLOT`],
///   [`SHELL_CONFIGURATION_SLOT`] and [`POWER_MANAGEMENT_CHIP_ROUTE_SLOT`];
/// - [`SHELL_CONFIGURATION_VIRTUAL_ADDRESS`];
/// - each bit of [`ManifestAuthorities`], which a verb record carries;
/// - [`MAXIMUM_VERB_BYTES`], and the key [`verb_key`] joins two words into;
/// - [`MAXIMUM_DECLARED_SHORT_OPTIONS`], and the order of an option set's letters, which numbers
///   their bits;
/// - the rights [`WordGrant::rights`] and [`IndexStoreDeclaration::rights`] answer;
/// - `rm`'s option bits in [`rm_options`], and its verdict slot and status words in [`rm_report`].
///
/// `VERSION` rides in no message, only in the pair a program declares. The types, such as
/// [`Manifest`], are compiled in and travel in no layout this module fixes, so a new field or
/// variant is a breaking release of the crate and not of this version.
pub const VERSION: u32 = 1 << 16;

/// This interface's identity in a program's `INTERFACES` note: 17, naming the capability slot
/// numbers the progenitor grants into and a program reads, and the rest [`VERSION`] covers. The
/// number is this interface's for good: no other interface takes it, and a format change is a new
/// version, never a new number. A program declares the pair of this id and [`VERSION`].
pub const INTERFACE_ID: u64 = 17;

/// **Why [`ShortOptions::try_new`] refuses an option set**: one
/// variant for each of its three rules. A variant that points at one letter carries the letter's
/// `offset` in the input.
///
/// **Provisional name**, as are its variants and their fields.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[non_exhaustive]
pub enum ShortOptionsError {
    /// More than [`MAXIMUM_DECLARED_SHORT_OPTIONS`] letters.
    TooManyLetters,
    /// A byte that is not an ASCII letter or digit.
    #[non_exhaustive]
    NotALetterOrDigit {
        /// Where the byte sits in the input, counted from zero.
        offset: usize,
    },
    /// A letter that an earlier position already holds.
    #[non_exhaustive]
    RepeatedLetter {
        /// Where the second copy sits in the input, counted from zero.
        offset: usize,
    },
}

impl fmt::Display for ShortOptionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShortOptionsError::TooManyLetters => write!(
                f,
                "an option set holds more than {MAXIMUM_DECLARED_SHORT_OPTIONS} letters"
            ),
            ShortOptionsError::NotALetterOrDigit { offset } => {
                write!(
                    f,
                    "the byte at offset {offset} is not an ASCII letter or digit"
                )
            }
            ShortOptionsError::RepeatedLetter { offset } => {
                write!(f, "the letter at offset {offset} repeats an earlier letter")
            }
        }
    }
}

impl core::error::Error for ShortOptionsError {}

/// **Why [`Manifest::check`] refuses a manifest**: one variant for each
/// rule a manifest must keep with itself.
///
/// **Provisional name**, as are its variants and their fields.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[non_exhaustive]
pub enum ManifestError {
    /// The directory grant names a widening option that the manifest's
    /// [`short_options`](Manifest::short_options) do not hold. A planner would read the
    /// option as no widening and say nothing.
    #[non_exhaustive]
    UndeclaredSubtreeOption {
        /// The option letter the directory grant names.
        letter: u8,
    },
    /// The memory grant's fewest pages exceed its most, so no budget satisfies it.
    MemoryMinimumAboveMaximum,
    /// A verb table holds the same verb twice, so the later entry could never be found.
    #[non_exhaustive]
    RepeatedVerb {
        /// The later entry's position in the table, counted from zero.
        index: usize,
    },
    /// A verb names an authority the manifest does not declare, which the verb would never hold.
    /// [`ManifestAuthorities::INDEXES_WRITE`] counts as declared only for an index store held read
    /// and written.
    #[non_exhaustive]
    UndeclaredAuthority {
        /// The entry's position in the table, counted from zero.
        index: usize,
        /// The authorities the entry names and the manifest does not declare; never empty.
        undeclared: ManifestAuthorities,
    },
    /// A verb names [`ManifestAuthorities::INDEXES_WRITE`] without
    /// [`ManifestAuthorities::INDEXES`], and so holds no index store at all.
    #[non_exhaustive]
    IndexWriteWithoutRead {
        /// The entry's position in the table, counted from zero.
        index: usize,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManifestError::UndeclaredSubtreeOption { letter } => write!(
                f,
                "the directory grant widens on option {:?}, which the manifest does not declare",
                char::from(*letter)
            ),
            ManifestError::MemoryMinimumAboveMaximum => {
                f.write_str("the memory grant's minimum exceeds its maximum")
            }
            ManifestError::RepeatedVerb { index } => {
                write!(f, "verb table entry {index} repeats an earlier verb")
            }
            ManifestError::UndeclaredAuthority { index, undeclared } => {
                write!(f, "verb table entry {index} names ")?;
                for (i, (name, _)) in undeclared.iter_names().enumerate() {
                    if i > 0 {
                        f.write_str(" | ")?;
                    }
                    f.write_str(name)?;
                }
                f.write_str(", which the manifest does not declare")
            }
            ManifestError::IndexWriteWithoutRead { index } => write!(
                f,
                "verb table entry {index} writes the index store without reading it"
            ),
        }
    }
}

impl core::error::Error for ManifestError {}

/// **Why [`Verb::try_new`] refuses a verb**: one variant for each of its
/// three rules.
///
/// **Provisional name**, as are its variants and their fields.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[non_exhaustive]
pub enum VerbError {
    /// No bytes.
    Empty,
    /// More than [`MAXIMUM_VERB_BYTES`] bytes.
    TooLong,
    /// A space that does not stand alone between two words: the first or last byte, or a second
    /// space.
    #[non_exhaustive]
    MisplacedSpace {
        /// Where the space sits in the input, counted from zero.
        offset: usize,
    },
}

impl fmt::Display for VerbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VerbError::Empty => f.write_str("a verb is empty"),
            VerbError::TooLong => {
                write!(f, "a verb is longer than {MAXIMUM_VERB_BYTES} bytes")
            }
            VerbError::MisplacedSpace { offset } => write!(
                f,
                "the space at offset {offset} does not stand alone between two words"
            ),
        }
    }
}

impl core::error::Error for VerbError {}

/// **Why [`ManifestAuthorities::try_from`](ManifestAuthorities) refuses a `u16`**: a bit
/// that names no authority. [`unknown_bits`](Self::unknown_bits) answers which.
///
/// **Provisional name**, as is its method.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct UnknownAuthorityBitsError {
    pub(crate) unknown: u16,
}

impl UnknownAuthorityBitsError {
    /// The bits of the refused value that name no authority; never zero.
    ///
    /// ```
    /// use moho_abi::grant::ManifestAuthorities;
    /// let refused = ManifestAuthorities::try_from(1u16 << 12 | 1).unwrap_err();
    /// assert_eq!(refused.unknown_bits(), 1 << 12);
    /// ```
    pub const fn unknown_bits(self) -> u16 {
        self.unknown
    }
}

impl fmt::Display for UnknownAuthorityBitsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bits {:#06x} name no authority", self.unknown)
    }
}

impl core::error::Error for UnknownAuthorityBitsError {}

/// **What a program's output slot carries.** Declared per program because this system has two
/// conventions for "a program said something" and they are not interchangeable; see
/// [`Manifest::output`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum OutputDeclaration {
    /// Nothing. The program holds no output capability (a program that reports through a shared
    /// page, for one). A planner refuses to redirect it or to pipe it, because there is no slot to
    /// substitute.
    Silent,
    /// One or more raw `u64` answers on the result endpoint, read by the shell and rendered by it.
    /// Older than the sink contract and still right for an integer; not redirectable.
    Words,
    /// The sink contract ([`byte_sink`](crate::byte_sink)): self-framing byte messages ending in `OPERATION_END_OF_STREAM`. The
    /// only output that `>` and `|` can substitute, because it is the only one whose meaning does
    /// not depend on who is reading it.
    Bytes,
    /// [`Bytes`](OutputDeclaration::Bytes) **and a second byte stream** for this program's own
    /// diagnostics, in the capability table slot [`DIAGNOSTICS_SLOT`].
    ///
    /// This is what `2>` binds to: the program says it has a second stream, a tool that lists what
    /// a program holds prints it, and a program that says nothing has no second stream to name.
    /// The slot is one constant every declarer shares, so it is the same in every wiring and no
    /// manifest can name a slot the spawner does not.
    BytesAndDiagnostics,
}

impl OutputDeclaration {
    /// **Whether `>` and `|` have anything to substitute**, which is what the operators' check asks.
    /// A declared second stream does not change the answer: the first stream is still the sink
    /// contract, and a redirection still names where *it* goes.
    ///
    /// ```
    /// use moho_abi::grant::OutputDeclaration;
    /// assert!(OutputDeclaration::Bytes.is_byte_stream());
    /// assert!(!OutputDeclaration::Words.is_byte_stream());
    /// ```
    pub const fn is_byte_stream(self) -> bool {
        matches!(
            self,
            OutputDeclaration::Bytes | OutputDeclaration::BytesAndDiagnostics
        )
    }

    /// The capability table slot this program's declared second stream lands in, which is always
    /// [`DIAGNOSTICS_SLOT`], or `None` for a program that declares none. `Some` is the whole of
    /// what makes `2>` legal on a command line.
    ///
    /// ```
    /// use moho_abi::grant::{DIAGNOSTICS_SLOT, OutputDeclaration};
    /// const SLOT: Option<u64> = OutputDeclaration::BytesAndDiagnostics.diagnostics_slot();
    /// assert_eq!(SLOT, Some(DIAGNOSTICS_SLOT));
    /// assert_eq!(OutputDeclaration::Bytes.diagnostics_slot(), None);
    /// ```
    pub const fn diagnostics_slot(self) -> Option<u64> {
        match self {
            OutputDeclaration::BytesAndDiagnostics => Some(DIAGNOSTICS_SLOT),
            _ => None,
        }
    }
}

/// **Whether a program reads an input stream**: the `<` and the right-hand end of `|`.
///
/// The asymmetry with [`OutputDeclaration`] is deliberate and it is a fact about the two directions.
/// Output has three shapes because the system grew two of them before the sink contract existed.
/// Input has one shape, because nothing read a stream at all until this type existed: the source
/// contract is the sink contract received rather than sent, and there was never a chance for a
/// second convention to establish itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum InputDeclaration {
    /// The program reads nothing. A planner refuses a line that gives it an input, rather than
    /// hand it a capability it would never receive on, because a slot nobody reads is authority
    /// that moved for no reason.
    Forbidden,
    /// The program reads an input stream and cannot do anything without one. A planner refuses a
    /// line that gives it none **at the prompt**, which is a check Unix cannot make.
    Required {
        /// **Whether this program's output may begin before its input has ended.** `wc` counts to
        /// end of stream and then prints one line, so it is `false`; a filter that transforms as it
        /// reads is `true`.
        ///
        /// It decides whether this shell can run a line at all: a `SEND` blocks on its one receiver,
        /// so a shell feeding a stage cannot also receive from it. A `false` stage is a barrier that
        /// absorbs the whole stream first, and a planner refuses a chain that has none.
        writes_while_reading: bool,
    },
}

/// A program that takes no short options. Spelled once so a manifest reads as a declaration rather
/// than as an empty literal repeated six times.
pub const NO_SHORT_OPTIONS: ShortOptions = ShortOptions::new(b"");

/// **The most short options one program may declare.** Sixteen, which is far above the three `rm`
/// declares and well inside a 64-bit word with one bit per option, which is how a planner hands
/// the options a line typed to the spawner. A planner's bound on what one line may type is its
/// own, and separate.
///
/// A bound at all because a manifest is also bytes a program carries (a program carries its
/// manifest in an Executable and Linkable Format (ELF) note), and a decoded manifest has to hold
/// its letters by value rather than point at a `'static` string the program's bytes are not.
pub const MAXIMUM_DECLARED_SHORT_OPTIONS: usize = 16;

/// **The short options a program declares, as their letters in bit order** ([`Manifest::short_options`]).
///
/// A value rather than a `&'static [u8]`, because a manifest read out
/// of a program's own bytes has no `'static` string to point at, so the letters are held inline.
/// Every constructor checks the same three things, so a manifest compiled in and a manifest decoded
/// from a note cannot disagree about what a well-formed option set is: at most
/// [`MAXIMUM_DECLARED_SHORT_OPTIONS`] letters, each an ASCII letter or digit, and no letter twice
/// (a repeated letter would give one option two bits, and a planner would read only the first).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct ShortOptions {
    letters: [u8; MAXIMUM_DECLARED_SHORT_OPTIONS],
    length_bytes: u8,
}

impl ShortOptions {
    /// The option set `letters` spells.
    ///
    /// # Errors
    ///
    /// The length first, then each letter in turn. The first letter that breaks a rule decides the
    /// error, so `aa-` is a repeated letter at offset 1:
    ///
    /// - [`ShortOptionsError::TooManyLetters`] for more than [`MAXIMUM_DECLARED_SHORT_OPTIONS`]
    ///   letters;
    /// - [`ShortOptionsError::NotALetterOrDigit`] for a byte that is not an ASCII letter or digit;
    /// - [`ShortOptionsError::RepeatedLetter`] for a letter an earlier position holds.
    ///
    /// ```
    /// use moho_abi::grant::{ShortOptions, ShortOptionsError};
    /// let options = ShortOptions::try_new(b"rf")?;
    /// assert_eq!(options.letters(), b"rf");
    /// assert!(matches!(
    ///     ShortOptions::try_new(b"rr"),
    ///     Err(ShortOptionsError::RepeatedLetter { offset: 1, .. })
    /// ));
    /// # Ok::<(), ShortOptionsError>(())
    /// ```
    pub const fn try_new(letters: &[u8]) -> Result<Self, ShortOptionsError> {
        if letters.len() > MAXIMUM_DECLARED_SHORT_OPTIONS {
            return Err(ShortOptionsError::TooManyLetters);
        }
        let mut out = [0u8; MAXIMUM_DECLARED_SHORT_OPTIONS];
        // The walk peels one element off the front of a slice, so no counter can stall it. A letter
        // seen before is found in a table, not by a second walk, which the prover unrolls badly.
        let mut seen = [false; 256];
        let mut rest = letters;
        while let [first, tail @ ..] = rest {
            let i = letters.len() - rest.len();
            let l = *first;
            if !l.is_ascii_alphanumeric() {
                return Err(ShortOptionsError::NotALetterOrDigit { offset: i });
            }
            if seen[l as usize] {
                return Err(ShortOptionsError::RepeatedLetter { offset: i });
            }
            seen[l as usize] = true;
            out[i] = l;
            rest = tail;
        }
        Ok(Self {
            letters: out,
            length_bytes: letters.len() as u8,
        })
    }

    /// [`try_new`](Self::try_new) for a manifest written in source, where a bad option set is a
    /// compile error rather than a value.
    ///
    /// # Panics
    ///
    /// When [`try_new`](Self::try_new) refuses `letters`. In a `const` that panic is a compile
    /// error; a caller holding letters it did not write calls [`try_new`](Self::try_new) instead.
    ///
    /// ```
    /// use moho_abi::grant::ShortOptions;
    /// const RM: ShortOptions = ShortOptions::new(b"rf");
    /// assert_eq!(RM.letters(), b"rf");
    /// ```
    pub const fn new(letters: &[u8]) -> Self {
        match Self::try_new(letters) {
            Ok(f) => f,
            Err(_) => panic!("an option set is at most 16 distinct ASCII letters or digits"),
        }
    }

    /// The letters, in bit order.
    pub const fn letters(&self) -> &[u8] {
        self.letters.split_at(self.length_bytes as usize).0
    }

    /// Whether `letter` is one of the set's letters.
    const fn holds(&self, letter: u8) -> bool {
        let mut rest = self.letters();
        while let [first, tail @ ..] = rest {
            if *first == letter {
                return true;
            }
            rest = tail;
        }
        false
    }
}

impl TryFrom<&[u8]> for ShortOptions {
    type Error = ShortOptionsError;

    /// [`ShortOptions::try_new`].
    fn try_from(letters: &[u8]) -> Result<Self, Self::Error> {
        Self::try_new(letters)
    }
}

/// **The capability table slot a declared diagnostic stream lands in**, for the programs that
/// declare one at all.
///
/// One constant every declarer shares: the manifest declares whether there is a second stream, and
/// a program that declares none has no slot. Eight, above every ordinary grant, at a slot the
/// spawner names rather than the next free one.
pub const DIAGNOSTICS_SLOT: u64 = 8;

/// **The capability table slot a process-domain capability lands in**, for the programs that
/// declare [`Manifest::domain`].
///
/// Seven, just below [`DIAGNOSTICS_SLOT`], placed for that constant's reason. A program spawned
/// without the declaration holds an empty slot here and is refused by the kernel rather than shown
/// an empty domain.
pub const DOMAIN_SLOT: u64 = 7;

/// **The capability table slot a client view of the entropy service lands in**, for
/// the programs that declare [`Manifest::entropy`].
///
/// Nine, one past [`DIAGNOSTICS_SLOT`], placed for that constant's reason and above the shell's own
/// seven positional capabilities. A program spawned without the declaration holds an empty slot
/// here: its first `CALL` finds no capability there, which `entropy_contract::delivered_length_bytes`
/// reads as `None`.
pub const ENTROPY_SLOT: u64 = 9;

/// **The capability table slot a client view of the network stack lands in**, for the programs
/// that declare [`Manifest::network`].
///
/// Ten, one past [`ENTROPY_SLOT`], for that constant's reasons: a named slot rather than the next
/// free one, above the shell's own seven positional capabilities, and far below the slots the
/// kernel reserves for its own use. A program spawned without the declaration holds an empty slot
/// here, and its first `CALL` finds no capability there.
pub const NETWORK_SLOT: u64 = 10;

/// **Where the boot shell holds the inert-configuration page** (inert configuration is a
/// validated page), so a tool that lists what a program holds can print the values a child
/// declaring [`Manifest::configuration`] would read rather than only that it would read some.
///
/// The spawner places the **same page** it endows every such child with here, `READ` only, and
/// maps it at [`SHELL_CONFIGURATION_VIRTUAL_ADDRESS`], so the preview cannot drift from the child.
/// A shell started any other way (a `login` session, a test) finds it empty and says it cannot see
/// the values.
pub const SHELL_CONFIGURATION_SLOT: u64 = 21;

/// **Where the boot shell's view of the inert-configuration page is mapped**, read-only
/// ([`SHELL_CONFIGURATION_SLOT`]). One page above the shell's clock (`0x00d0_0000`), so both share one page
/// table and this mapping costs the spawner no table page of its own. A constant here rather than
/// one in each binary, because the spawner maps it and the shell reads through it, and an
/// address two binaries agree on belongs in a crate both depend on.
pub const SHELL_CONFIGURATION_VIRTUAL_ADDRESS: VirtualCpuAddress =
    VirtualCpuAddress::new(0x0000_0000_00d0_1000);

/// **Where a program that declares [`Manifest::installer`] finds the installer endpoint** (a
/// package manager holds an installer endpoint, not the spawn endpoint). Fifteen, one past [`SYNC_SLOT`], for
/// [`ENTROPY_SLOT`]'s reasons, and above the fixed low slots of the `std` layout
/// ([`StartupContract::Std`]), so the same number in either layout. `WRITE` alone: the holder may send a request and may not receive
/// another's or pass the endpoint on.
pub const INSTALLER_SLOT: u64 = 15;

/// **Where the same program finds the endpoint the spawner answers its requests on**.
/// `READ` alone. A request on the spawn endpoint is answered on the shell's
/// result endpoint, which the shell is reading while this program runs, so an installer request
/// is answered on an endpoint of the holder's own, made from its job's region when it is built.
pub const INSTALLER_REPLY_SLOT: u64 = 16;

/// **Where a program that declares [`Manifest::catalog`] finds the catalog page's capability**,
/// `READ`, beside the page's mapping at the address the `std` layout fixes. The mapping is what
/// the program reads; the slot is what it probes before reading, so a copy run
/// without the grant says so instead of faulting on an unmapped page. Seventeen, one past
/// [`INSTALLER_REPLY_SLOT`].
pub const CATALOG_SLOT: u64 = 17;

/// **Where a program that holds [`Manifest::index_store`] finds the index sources page's capability**,
/// `READ`, beside the page's mapping at the address the `std` layout fixes, for [`CATALOG_SLOT`]'s
/// reason. Eighteen, one past it. The index store's directory grant is at the `std` layout's one
/// directory slot.
pub const INDEX_SOURCES_SLOT: u64 = 18;

/// **Where a program that declares [`Manifest::machine_statistics`] finds the machine statistics page's
/// capability** (`free` sees the machine and your share). Eleven, one past [`NETWORK_SLOT`], for
/// that constant's reasons. The page itself is mapped at the address its contract fixes; the
/// capability is here so a tool that lists what a program holds has a slot to print, and so the
/// grant is visible in the table.
pub const MACHINE_SLOT: u64 = 11;

/// **Where a program that declares [`Manifest::job_budget`] finds its `ENUMERATE` view of this prompt's
/// job budget**. Twelve, one past [`MACHINE_SLOT`].
pub const SHARE_SLOT: u64 = 12;

/// **Where a program that declares [`Manifest::reboot`] finds the reboot object**. Thirteen, one
/// past [`SHARE_SLOT`], for [`ENTROPY_SLOT`]'s reasons: a named slot rather than the next free one,
/// and far below the slots the kernel reserves. `WRITE` alone, so the holder can invoke it and
/// cannot hand it on.
pub const REBOOT_SLOT: u64 = 13;

/// **Where a program that declares [`Manifest::sync`] finds its sync-only capability**.
/// Fourteen, one past [`REBOOT_SLOT`], for [`ENTROPY_SLOT`]'s reasons. `WRITE`
/// alone, the right to `CALL` the file server.
pub const SYNC_SLOT: u64 = 14;

/// **Where a program that declares [`Manifest::reboot`] finds the board's
/// PMIC (power management integrated circuit) route**, on a board
/// that has one. The route runs in userspace, and restarting the machine is a kernel object the
/// spawner hands out. Twenty-three; this module assigns no slot 19, 20 or 22. Empty
/// everywhere else, which is every machine CI boots. `WRITE` alone, the right to `CALL` the route.
/// The reboot declaration carries it, since restarting the board is the only thing the route does.
pub const POWER_MANAGEMENT_CHIP_ROUTE_SLOT: u64 = 23;

/// A program's expectation about the integer argument (the `9` of `count 9`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ProgramArgumentDeclaration {
    /// The program consumes an argument; a planner refuses a line that omits it.
    Required,
    /// The program takes no argument; a planner refuses a line that supplies one.
    Forbidden,
    /// **The program hears the line's words as its argv, as bytes.** Every word after the
    /// program's name, up to the first operator, reaches it unquoted after `argv[0]`, unclassified,
    /// since these bytes carry no authority; such a manifest declares no positional grant. A word
    /// that names something is granted it as the [`WordGrant`] says. Only a `std` program can read
    /// an argv, from the argument page [`program_argument`] lays out.
    Words(WordGrant),
}

impl ProgramArgumentDeclaration {
    /// Whether the program hears the line as its argv ([`ProgramArgumentDeclaration::Words`]).
    pub const fn hears_words(&self) -> bool {
        matches!(self, ProgramArgumentDeclaration::Words(_))
    }
}

/// **What a word that names an existing file is granted**, or, with [`WordGrant::Create`], a
/// word that names a file to create. Carried inside [`ProgramArgumentDeclaration::Words`] so a program that hears no words cannot declare one.
///
/// Every variant grants the named names and nothing else, with the walk below a named directory
/// (`DESCEND`), since a program handed `src` means to read what is in it. An unvouched program gets
/// [`WordGrant::ReadOnly`] whatever it declares; no mark widens that. "The file's directory" is
/// not a variant: a line names it, `.` included (`rg pattern .`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum WordGrant {
    /// Read, list and walk what was named. `rg`'s.
    ReadOnly,
    /// And write what was named.
    ReadWrite,
    /// And write it, and create a name that does not resolve yet (`cc -o main`). A word
    /// that names nothing is still designated, as a name the program may create.
    Create,
}

/// The rights bits share no bit: enumerate (0), read (1), write (2), create (3) and descend (5)
/// are five single bits, which the compiler checks here; the mutation exclusions for
/// [`WordGrant::rights`] name this constant. The constant-assertion lint is off on purpose: the
/// assertion is constant by construction, and the compiler checking it is its job.
#[allow(clippy::assertions_on_constants, clippy::eq_op)]
// The constant is private, so nothing reads it but the mutation exclusion that names it.
#[allow(dead_code)]
const RIGHTS_BITS_DO_NOT_OVERLAP: () = assert!((1u64 | 2 | 32) + 4 + 8 == 1 | 2 | 4 | 8 | 32);

impl WordGrant {
    /// The rights a caretaker asks the file service for, as `file_system_contract::directory`'s bits. Spelled
    /// as numbers here because this module does not link the filesystem contract; a consumer that
    /// links both pins them to its constants.
    pub const fn rights(self) -> u64 {
        const ENUMERATE: u64 = 1 << 0;
        const READ: u64 = 1 << 1;
        const WRITE: u64 = 1 << 2;
        const CREATE: u64 = 1 << 3;
        const DESCEND: u64 = 1 << 5;
        let read = ENUMERATE | READ | DESCEND;
        match self {
            WordGrant::ReadOnly => read,
            WordGrant::ReadWrite => read | WRITE,
            WordGrant::Create => read | WRITE | CREATE,
        }
    }
}

/// A program's expectation about a memory grant (`--mem N`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum MemoryGrantDeclaration {
    /// The program takes no memory grant; a planner refuses a line that supplies one.
    Forbidden,
    /// The program must be granted a budget in `[minimum_pages, maximum_pages]`, both ends included. A
    /// planner refuses a line that omits it or asks for a budget outside the range, and
    /// [`Manifest::check`] refuses a range whose `minimum_pages` exceeds its `maximum_pages`.
    Required {
        /// The fewest pages the program accepts.
        minimum_pages: u64,
        /// The most pages the program accepts.
        maximum_pages: u64,
    },
}

/// A program's expectation about a **file grant**: designation is authorization.
///
/// The manifest declares the direction and the command line designates the file, so `wc
/// report.txt` reads and `tee report.txt` writes with no flag either way. This enum also decides
/// that a bare token is a file at all. One file, not a list: a program needing two needs a manifest
/// that says so.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum FileGrantDeclaration {
    /// The program takes no file; a planner refuses a line that names one.
    Forbidden,
    /// The program is granted exactly one file, `writable` or not. A planner refuses a line that
    /// names none.
    Required {
        /// Whether the program needs to write the file.
        writable: bool,
    },
}

/// A program's expectation about a **directory grant**, such as `rm -r`'s.
///
/// The rung above [`FileGrantDeclaration`]: the program is granted a capability to the directory
/// that holds what the command names, because removing a name is an operation on that directory.
/// The planned grant narrows it to the names the line designates.
/// The fields say what the program will do, not the filesystem contract's rights: the shell
/// translates, so a command line is checked without linking the filesystem.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum DirectoryGrantDeclaration {
    /// The program takes no directory.
    Forbidden,
    /// The program is granted a capability to the directory that holds what the command names,
    /// carrying the authority to **take names out of it** and nothing else.
    ///
    /// `subtree_option`, when the option it names is on the command line, widens that to walking and
    /// listing what is underneath, which is what a recursive removal needs at every level. The
    /// widening is the point rather than a convenience: **typing `-r` visibly hands over more**, and
    /// a program run without it holds a capability that cannot even see a subdirectory, let alone
    /// descend into one.
    Required {
        /// The short option that widens the grant to the subtree, if the program declares one.
        subtree_option: Option<u8>,
    },
}

impl Manifest {
    /// **Whether the manifest agrees with itself and with its verb table**, and if not, the first
    /// rule it breaks. A manifest that fails here is a bug in whoever wrote it, and a caller that
    /// builds manifests checks this before planning. A program with no verbs passes an empty
    /// `verbs`.
    ///
    /// **Provisional name.**
    ///
    /// # Errors
    ///
    /// Checked in this order:
    ///
    /// - [`ManifestError::UndeclaredSubtreeOption`] when the directory grant names a widening
    ///   option that [`short_options`](Manifest::short_options) does not hold, since a planner
    ///   would read an undeclared one as no widening and say nothing;
    /// - [`ManifestError::MemoryMinimumAboveMaximum`] when the memory grant's range is empty;
    /// - then for each entry of `verbs` in order: [`ManifestError::RepeatedVerb`] when an earlier
    ///   entry holds its verb, [`ManifestError::IndexWriteWithoutRead`] when it names the index
    ///   store's write without its read, and [`ManifestError::UndeclaredAuthority`] when it names
    ///   an authority the manifest does not declare.
    ///
    /// [`Verb`] checks a verb's spelling; [`VerbGrant`] shows a table refused.
    ///
    /// ```
    /// use moho_abi::grant::*;
    /// let rm = Manifest {
    ///     directory: DirectoryGrantDeclaration::Required { subtree_option: Some(b'r') },
    ///     short_options: ShortOptions::new(b"rf"),
    ///     program_argument: ProgramArgumentDeclaration::Forbidden,
    ///     memory_grant: MemoryGrantDeclaration::Forbidden, file: FileGrantDeclaration::Forbidden,
    ///     output: OutputDeclaration::Bytes, input: InputDeclaration::Forbidden,
    ///     index_store: IndexStoreDeclaration::Forbidden, startup: StartupContract::Native,
    ///     reports: true, interruptible: false, clock: false, domain: false, configuration: false,
    ///     entropy: false, network: false, machine_statistics: false, job_budget: false, reboot: false,
    ///     sync: false, installer: false, catalog: false, activation_directory: false,
    ///     console_input: false,
    /// };
    /// assert_eq!(rm.check(&[]), Ok(()));
    /// let undeclared = Manifest { short_options: ShortOptions::new(b"f"), ..rm };
    /// assert!(matches!(undeclared.check(&[]), Err(ManifestError::UndeclaredSubtreeOption { .. })));
    /// ```
    pub const fn check(&self, verbs: &[VerbGrant]) -> Result<(), ManifestError> {
        if let DirectoryGrantDeclaration::Required {
            subtree_option: Some(letter),
        } = self.directory
            && !self.short_options.holds(letter)
        {
            return Err(ManifestError::UndeclaredSubtreeOption { letter });
        }
        if let MemoryGrantDeclaration::Required {
            minimum_pages,
            maximum_pages,
        } = self.memory_grant
            && minimum_pages > maximum_pages
        {
            return Err(ManifestError::MemoryMinimumAboveMaximum);
        }
        let declared = declared_authorities(self);
        let mut rest = verbs;
        while let [first, tail @ ..] = rest {
            let entry = *first;
            let index = verbs.len() - rest.len();
            let mut earlier = verbs.split_at(index).0;
            while let [prior, more @ ..] = earlier {
                if prior.verb.is(&entry.verb) {
                    return Err(ManifestError::RepeatedVerb { index });
                }
                earlier = more;
            }
            let indexes = ManifestAuthorities::INDEXES;
            if entry
                .authorities
                .contains(ManifestAuthorities::INDEXES_WRITE)
                && !entry.authorities.contains(indexes)
            {
                return Err(ManifestError::IndexWriteWithoutRead { index });
            }
            let undeclared = entry.authorities.difference(declared);
            if !undeclared.is_empty() {
                return Err(ManifestError::UndeclaredAuthority { index, undeclared });
            }
            rest = tail;
        }
        Ok(())
    }

    /// Whether [`check`](Self::check) finds nothing wrong with the manifest and `verbs`.
    ///
    /// ```
    /// use moho_abi::grant::*;
    /// let one_to_four_pages = Manifest {
    ///     memory_grant: MemoryGrantDeclaration::Required { minimum_pages: 1, maximum_pages: 4 },
    ///     program_argument: ProgramArgumentDeclaration::Forbidden,
    ///     file: FileGrantDeclaration::Forbidden, directory: DirectoryGrantDeclaration::Forbidden,
    ///     short_options: NO_SHORT_OPTIONS, output: OutputDeclaration::Bytes,
    ///     input: InputDeclaration::Forbidden, index_store: IndexStoreDeclaration::Forbidden,
    ///     startup: StartupContract::Native,
    ///     reports: true, interruptible: false, clock: false, domain: false, configuration: false,
    ///     entropy: false, network: false, machine_statistics: false, job_budget: false, reboot: false,
    ///     sync: false, installer: false, catalog: false, activation_directory: false,
    ///     console_input: false,
    /// };
    /// assert!(one_to_four_pages.is_well_formed(&[]));
    /// let four_to_one = MemoryGrantDeclaration::Required { minimum_pages: 4, maximum_pages: 1 };
    /// assert!(!Manifest { memory_grant: four_to_one, ..one_to_four_pages }.is_well_formed(&[]));
    /// ```
    pub const fn is_well_formed(&self, verbs: &[VerbGrant]) -> bool {
        self.check(verbs).is_ok()
    }
}

/// A program's manifest, in the style of the Shill scripting language's capability contracts: the
/// endowment it declares it expects. The shell checks the command's grants against this at spawn,
/// so a mismatch is a refusal at the prompt rather than a mystery hang inside a program that did
/// not get what it needed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Manifest {
    /// What the program takes as its integer argument.
    pub program_argument: ProgramArgumentDeclaration,
    /// What the program takes as a memory grant.
    pub memory_grant: MemoryGrantDeclaration,
    /// A per-file grant. See [`FileGrantDeclaration`] for why the direction lives here
    /// and the name lives on the command line.
    pub file: FileGrantDeclaration,
    /// A per-**directory** grant, such as `rm -r`'s. See [`DirectoryGrantDeclaration`]: the program is handed a
    /// capability to the directory holding what the command names, because what it does (taking a
    /// name out) is an operation on a directory and not on a file.
    pub directory: DirectoryGrantDeclaration,
    /// **The short options this program accepts**, as their letters, in the order their bits are
    /// numbered in the word a planner hands the spawner. Empty for a program that takes none, which
    /// is most programs.
    ///
    /// The manifest owns this so the shell refuses `-q` at the prompt rather than pass a letter
    /// along to be ignored. An option is not authority by itself, but `subtree_option` lets one
    /// widen a grant, and that widening is checked and printed before anything is spawned.
    pub short_options: ShortOptions,
    /// **What this program's output slot carries.** A slot is a capability, but what
    /// travels over it is a convention, and `>` and `|` only make sense for one of them: a program
    /// that answers with a number in a register cannot have a file put behind it, because a file
    /// sink would receive a word it has no way to read as bytes.
    ///
    /// Declaring it is what lets a planner refuse `count 5 > out.txt` at the prompt instead of
    /// leaving a file full of nothing. Unix has no equivalent because on Unix every program's
    /// stdout is bytes by construction; here the register fastpath is real and older than the sink
    /// contract, so the two conventions coexist and the manifest is where they are told apart.
    pub output: OutputDeclaration,
    /// **Whether this program reads an input stream.** See [`InputDeclaration`]: a program
    /// that declares [`InputDeclaration::Required`] and is given nothing would block forever on a receive,
    /// and that is a mistake the shell can catch at the prompt.
    pub input: InputDeclaration,
    /// Endowed with the shared result endpoint (so it can report back). Most programs report;
    /// the field exists so a program that does not can drop the channel it never uses.
    pub reports: bool,
    /// Granted a per-job interrupt channel so `^C` can reach it. A
    /// long-running or interactive program declares this and the shell wires the two-tier interrupt
    /// path for it; a program that finishes in one step declares `false` and is simply
    /// waited on. "Granted by default to interactive programs" is expressed here, per program.
    pub interruptible: bool,
    /// **Endowed a read-only mapping of the wall clock**, with no object through which to set or
    /// propose the time: reading the clock is a page. The first of the fields for what a command
    /// line cannot designate.
    pub clock: bool,
    /// **Endowed a view over the supervision domain it is spawned into.**
    ///
    /// [`clock`](Manifest::clock)'s family. It lands in [`DOMAIN_SLOT`] carrying `READ`, which is
    /// what the kernel's survey of a domain takes; without it the kernel refuses the survey, and
    /// `ps` prints that apart from an empty domain.
    pub domain: bool,
    /// **Endowed a read-only mapping of the inert-configuration page** (the [`environment`](crate::environment)
    /// page, which holds what environment variables hold elsewhere).
    ///
    /// [`clock`](Manifest::clock)'s family: a read-only mapping of the three inert values
    /// (`TZ`, `LANG`, `TERM`), with no object through which to change what a shell hands its
    /// children. `printenv` declares it.
    pub configuration: bool,
    /// **Endowed a client view of the entropy service** (`entropy_contract`).
    ///
    /// [`clock`](Manifest::clock)'s family, as an endpoint rather than a page. It lands in
    /// [`ENTROPY_SLOT`] carrying `WRITE` alone, the right to `CALL`: no other client's request, and
    /// no `GRANT` to pass it on. Without it the first `CALL` fails and
    /// `entropy_contract::delivered_length_bytes` reports `None`. Ambient entropy would be ambient
    /// authority, so entropy is a capability.
    pub entropy: bool,
    /// **Endowed a client view of the network stack** (the requests are `socket_contract`'s).
    ///
    /// [`entropy`](Manifest::entropy)'s shape, one service over: `WRITE` at [`NETWORK_SLOT`], the
    /// right to `CALL` the socket contract, and the declaration is the whole of who may reach the
    /// network from this prompt. It reaches no other program's sockets, each being its own
    /// capability, and the stack holds
    /// `socket_contract::NO_PORT_GRANT`, so a declaring program can connect out and cannot listen.
    pub network: bool,
    /// **Endowed the machine statistics page** (`machine_statistics_contract`): a read-only mapping
    /// at that crate's `PAGE_VIRTUAL_ADDRESS`, and
    /// the page's capability at [`MACHINE_SLOT`] carrying `READ`.
    ///
    /// [`clock`](Manifest::clock)'s family. A login may hold it by default and the machine's owner
    /// may withhold it: the shell holds the page and sends it with each spawn request, so a
    /// withheld session's programs say they cannot see the machine.
    pub machine_statistics: bool,
    /// **Endowed a view of this prompt's job budget, narrowed to `ENUMERATE`**, at [`SHARE_SLOT`]: the region every job this shell runs is carved
    /// from, which the holder can ask what was spent from and on what, and which the holder
    /// cannot spend, split or destroy. `free`'s "yours" line and `slabtop`'s table.
    pub job_budget: bool,
    /// **Endowed the reboot object** (restarting the machine is a kernel object the spawner
    /// hands out), at [`REBOOT_SLOT`], and
    /// the board's PMIC route at [`POWER_MANAGEMENT_CHIP_ROUTE_SLOT`] on a board that has one.
    ///
    /// The authority to restart the machine: the kernel grants the spawner the one there is.
    /// Without the declaration the kernel refuses the invoke, the slot being empty. It syncs
    /// nothing; the program syncs through [`Manifest::sync`]. A system grants it to the one
    /// program that restarts the machine and lets no installed image declare it.
    pub reboot: bool,
    /// **Endowed a sync-only capability to the file server**, at [`SYNC_SLOT`]: an endpoint the
    /// file server binds for syncing alone (`file_system_contract`), so it answers a sync and
    /// refuses every other request. It names no directory and reaches no file. The spawner makes
    /// one for the job from a client window the job holds until it is reaped, places it, and
    /// keeps no copy.
    ///
    /// Only the program that restarts the machine declares it, and no installed image can,
    /// because a sync stalls every client's queue.
    pub sync: bool,
    /// **Endowed the installer endpoint** (a package manager holds an installer endpoint, not the
    /// spawn endpoint), at
    /// [`INSTALLER_SLOT`], and the endpoint its answers come back on at [`INSTALLER_REPLY_SLOT`].
    ///
    /// The spawner's own endpoint, badged for this job and narrowed to `WRITE`: it serves
    /// install, remove and rollback and refuses every other request, so the holder can change what
    /// is installed and cannot run anything. Only the owner's console (the boot prompt) grants it;
    /// no image can declare it.
    ///
    /// A verb that names [`ManifestAuthorities::INSTALLER`]
    /// keeps [`console_input`](Manifest::console_input) as well, since an install asks the owner
    /// through it.
    pub installer: bool,
    /// **Endowed a read-only copy of the image's package catalog**, mapped at the address the
    /// `std` layout fixes: the `<stem> <digest>` lines the image vouches for, which the kernel's
    /// measurement of the archive covers. What a package manager resolves a name against and
    /// lists, until an index replaces it. Knowledge and not authority: the spawner checks every
    /// install against its own copy.
    pub catalog: bool,
    /// **Endowed the machine's index store**: a directory grant on
    /// `activation/indexes`, placed where a line's own directory grant would go, and a read-only
    /// copy of the image's index sources mapped at the address the `std` layout fixes. The
    /// spawner installs from the copy a package manager writes there. Only the owner's console
    /// grants it and no image may declare it; a line that designates its own directory (an
    /// install from a package file in the current directory) gets that one instead, the `std`
    /// layout having one directory slot.
    pub index_store: IndexStoreDeclaration,
    /// **Endowed the activation directory, read only**: a directory grant on `activation/`, at the
    /// `std` layout's one directory slot in place of the index store. It holds the table of
    /// installed programs and, beneath it, the index store, so one grant shows what is installed
    /// and what the index copy offers. A package manager's list of available upgrades holds it, to
    /// say which installed packages the index offers newer.
    ///
    /// Read only, and still the owner's console's to grant, as [`index_store`](Manifest::index_store) is.
    /// No image or note may carry it, and a verb holding it holds no index store
    /// ([`narrow_by_verb`]), since there is one slot.
    pub activation_directory: bool,
    /// **Whether the program's standard input is the owner's console.** The spawner places the
    /// terminal endpoint, badged `terminal_contract::STDIN_BADGE`, at the `std` layout's standard
    /// input slot, and the program reads the lines typed while it runs: what a package manager
    /// asks the owner's yes through before an install. Only a program the system itself lists may
    /// hold it, as only the owner's console grants the installer: no installed image may declare
    /// it and no note may carry it.
    ///
    /// No authority bit of its own: it rides with
    /// [`ManifestAuthorities::INSTALLER`], so
    /// [`narrow_by_verb`] keeps it exactly when it keeps
    /// [`installer`](Manifest::installer).
    pub console_input: bool,
    /// **Which runtime contract the program was built against**, and so where it expects each
    /// capability to be. See [`StartupContract`].
    ///
    /// Not an authority, and so not a row in a listing of what a program holds: the same grants
    /// land in different slots. It is here because the spawner has to know it before it builds
    /// the child, and the manifest is the one declaration that travels with a program, whether it
    /// comes from the archive or from a package.
    pub startup: StartupContract,
}

/// **How much of the machine's index store a program holds**; [`Manifest::index_store`] says what the
/// store is. A package manager's update writes the copy, and its list and install only read it,
/// so a verb chooses between the two
/// ([`ManifestAuthorities::INDEXES_WRITE`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum IndexStoreDeclaration {
    /// None of it. Every program but a package manager.
    Forbidden,
    /// The copies read, the sources page mapped.
    ReadOnly,
    /// The copies read and written.
    ReadWrite,
}

impl IndexStoreDeclaration {
    /// The rights the store's directory is opened with, as `file_system_contract::directory`'s bits:
    /// [`WordGrant::ReadOnly`]'s for reading, and [`WordGrant::Create`]'s for writing, since the
    /// first `update` creates the copy. `None` for [`IndexStoreDeclaration::Forbidden`].
    pub const fn rights(self) -> Option<u64> {
        match self {
            IndexStoreDeclaration::Forbidden => None,
            IndexStoreDeclaration::ReadOnly => Some(WordGrant::ReadOnly.rights()),
            IndexStoreDeclaration::ReadWrite => Some(WordGrant::Create.rights()),
        }
    }
}

/// **Where a program expects its capabilities**: in the order its spawner lists them, or at the
/// slots the system's `std` fixes.
///
/// A native program reads its capabilities by position, and the spawner fills them from slot 0
/// upward in the order it documents. A `std` program cannot: the code reading its slots is the
/// standard library, written once for every program, so each authority has a fixed slot and an
/// empty slot means "not given". The two layouts
/// disagree about slot 0 (the output, or the heap's budget), so a `std` program built in the native
/// layout would take its stdout endpoint for an allocator and fail on its first `println!`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum StartupContract {
    /// Capabilities in order, the output first. A program written against the system's own
    /// runtime rather than `std`.
    Native,
    /// The `std` layout's fixed slots, its shared pages, and a heap carved from a region it
    /// fixes. A program built with `-Zbuild-std` for the system's own target.
    Std,
}

/// **The authorities a verb table may hand out**, as bits. Each names one of [`Manifest`]'s fields
/// the spawner endows from the manifest rather than from the line: nothing a person designates, so
/// a verb is the only thing on the line that can choose among them. A verb never widens:
/// [`narrow_by_verb`] keeps a field only when the manifest declares it **and** the verb names it.
///
/// The set operations are those of the `bitflags` crate, with the same names and meanings, and
/// [`Default`] is the empty set.
///
/// ```
/// use moho_abi::grant::ManifestAuthorities;
/// let install = ManifestAuthorities::CATALOG | ManifestAuthorities::NETWORK;
/// let list = install.difference(ManifestAuthorities::NETWORK);
/// assert_eq!(list, ManifestAuthorities::CATALOG);
/// assert_eq!(install & list, list);
/// assert!(ManifestAuthorities::default().is_empty());
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct ManifestAuthorities(u16);

impl ManifestAuthorities {
    /// Nothing. What a word that is no verb in the table is granted.
    pub const NONE: ManifestAuthorities = ManifestAuthorities(0);
    /// [`Manifest::clock`].
    pub const CLOCK: ManifestAuthorities = ManifestAuthorities(1 << 0);
    /// [`Manifest::configuration`].
    pub const CONFIGURATION: ManifestAuthorities = ManifestAuthorities(1 << 1);
    /// [`Manifest::entropy`].
    pub const ENTROPY: ManifestAuthorities = ManifestAuthorities(1 << 2);
    /// [`Manifest::network`].
    pub const NETWORK: ManifestAuthorities = ManifestAuthorities(1 << 3);
    /// [`Manifest::domain`].
    pub const DOMAIN: ManifestAuthorities = ManifestAuthorities(1 << 4);
    /// [`Manifest::machine_statistics`].
    pub const MACHINE: ManifestAuthorities = ManifestAuthorities(1 << 5);
    /// [`Manifest::job_budget`].
    pub const SHARE: ManifestAuthorities = ManifestAuthorities(1 << 6);
    /// [`Manifest::installer`], and with it [`Manifest::console_input`], which has no bit of its
    /// own: a verb that names this keeps both, and a verb that does not keeps neither.
    pub const INSTALLER: ManifestAuthorities = ManifestAuthorities(1 << 7);
    /// [`Manifest::catalog`].
    pub const CATALOG: ManifestAuthorities = ManifestAuthorities(1 << 8);
    /// [`Manifest::index_store`], read only.
    pub const INDEXES: ManifestAuthorities = ManifestAuthorities(1 << 9);
    /// [`Manifest::index_store`], read and written: a package manager's update. Holds nothing without
    /// [`ManifestAuthorities::INDEXES`].
    pub const INDEXES_WRITE: ManifestAuthorities = ManifestAuthorities(1 << 10);
    /// [`Manifest::activation_directory`]: `activation/`, read only, in place of the index store
    /// (a package manager's list of available upgrades).
    pub const ACTIVATION: ManifestAuthorities = ManifestAuthorities(1 << 11);
    /// Every bit above, and no other.
    pub const ALL: ManifestAuthorities = ManifestAuthorities((1 << 12) - 1);

    /// Every bit in either set.
    pub const fn union(self, other: ManifestAuthorities) -> ManifestAuthorities {
        ManifestAuthorities(self.0 | other.0)
    }

    /// Whether every bit of `other` is in this set.
    pub const fn contains(self, other: ManifestAuthorities) -> bool {
        self.0 & other.0 == other.0
    }

    /// The bits, as a verb record carries them.
    pub const fn bits(self) -> u16 {
        self.0
    }

    /// Every bit in both sets: what [`narrow_by_verb`] keeps of a manifest's authorities.
    pub const fn intersection(self, other: ManifestAuthorities) -> ManifestAuthorities {
        ManifestAuthorities(self.0 & other.0)
    }

    /// Every bit of this set that is not in `other`.
    pub const fn difference(self, other: ManifestAuthorities) -> ManifestAuthorities {
        ManifestAuthorities(self.0 & !other.0)
    }

    /// Whether the set holds no bit.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The set these bits name, or `None` if any bit names no authority.
    /// Its `TryFrom<u16>` answers which bits instead.
    ///
    /// ```
    /// use moho_abi::grant::ManifestAuthorities;
    /// let read = ManifestAuthorities::CATALOG.union(ManifestAuthorities::INDEXES);
    /// assert_eq!(ManifestAuthorities::from_bits(read.bits()), Some(read));
    /// assert_eq!(ManifestAuthorities::from_bits(1 << 12), None);
    /// ```
    pub const fn from_bits(bits: u16) -> Option<ManifestAuthorities> {
        if bits & !ManifestAuthorities::ALL.0 == 0 {
            Some(ManifestAuthorities(bits))
        } else {
            None
        }
    }

    /// **Each authority in the set, with its constant's name**, lowest bit first.
    ///
    /// **Provisional name**, after the `bitflags` crate's method of the same name and meaning.
    ///
    /// ```
    /// use moho_abi::grant::ManifestAuthorities;
    /// let install = ManifestAuthorities::CATALOG | ManifestAuthorities::NETWORK;
    /// let mut names = install.iter_names();
    /// assert_eq!(names.next(), Some(("NETWORK", ManifestAuthorities::NETWORK)));
    /// assert_eq!(names.next(), Some(("CATALOG", ManifestAuthorities::CATALOG)));
    /// assert_eq!(names.next(), None);
    /// ```
    pub fn iter_names(self) -> impl Iterator<Item = (&'static str, ManifestAuthorities)> {
        NAMED_AUTHORITIES
            .iter()
            .copied()
            .filter(move |&(_, one)| self.contains(one))
    }

    /// **The one authority a constant's name spells**, such as `"NETWORK"`, or `None` for any
    /// other string. `NONE` and `ALL` name sets, not one authority, and answer `None`.
    ///
    /// **Provisional name**, after the `bitflags` crate's method of the same name and meaning.
    ///
    /// ```
    /// use moho_abi::grant::ManifestAuthorities;
    /// assert_eq!(ManifestAuthorities::from_name("SHARE"), Some(ManifestAuthorities::SHARE));
    /// assert_eq!(ManifestAuthorities::from_name("share"), None);
    /// ```
    pub fn from_name(name: &str) -> Option<ManifestAuthorities> {
        NAMED_AUTHORITIES
            .iter()
            .find(|&&(n, _)| n == name)
            .map(|&(_, one)| one)
    }
}

/// Each single authority and its constant's name, lowest bit first.
const NAMED_AUTHORITIES: [(&str, ManifestAuthorities); 12] = [
    ("CLOCK", ManifestAuthorities::CLOCK),
    ("CONFIGURATION", ManifestAuthorities::CONFIGURATION),
    ("ENTROPY", ManifestAuthorities::ENTROPY),
    ("NETWORK", ManifestAuthorities::NETWORK),
    ("DOMAIN", ManifestAuthorities::DOMAIN),
    ("MACHINE", ManifestAuthorities::MACHINE),
    ("SHARE", ManifestAuthorities::SHARE),
    ("INSTALLER", ManifestAuthorities::INSTALLER),
    ("CATALOG", ManifestAuthorities::CATALOG),
    ("INDEXES", ManifestAuthorities::INDEXES),
    ("INDEXES_WRITE", ManifestAuthorities::INDEXES_WRITE),
    ("ACTIVATION", ManifestAuthorities::ACTIVATION),
];

impl Default for ManifestAuthorities {
    /// [`ManifestAuthorities::NONE`].
    fn default() -> Self {
        ManifestAuthorities::NONE
    }
}

impl BitOr for ManifestAuthorities {
    type Output = ManifestAuthorities;

    /// [`ManifestAuthorities::union`].
    fn bitor(self, other: ManifestAuthorities) -> ManifestAuthorities {
        self.union(other)
    }
}

impl BitAnd for ManifestAuthorities {
    type Output = ManifestAuthorities;

    /// [`ManifestAuthorities::intersection`].
    fn bitand(self, other: ManifestAuthorities) -> ManifestAuthorities {
        self.intersection(other)
    }
}

impl TryFrom<u16> for ManifestAuthorities {
    type Error = UnknownAuthorityBitsError;

    /// The set `bits` names.
    ///
    /// # Errors
    ///
    /// [`UnknownAuthorityBitsError`] when any bit names no authority; it carries those bits.
    fn try_from(bits: u16) -> Result<Self, Self::Error> {
        ManifestAuthorities::from_bits(bits).ok_or(UnknownAuthorityBitsError {
            unknown: bits & !ManifestAuthorities::ALL.0,
        })
    }
}

/// **A verb, checked**: the word a line gives after a program's name, or that word, one space and
/// the word after it, for a verb whose option changes what it holds (`list -u`). Held inline, at
/// most [`MAXIMUM_VERB_BYTES`] bytes, so a table decoded from bytes needs no allocation.
///
/// [`try_new`](Verb::try_new) refuses a verb no line can spell: an empty one, one longer than
/// [`MAXIMUM_VERB_BYTES`], and one whose spaces do not separate exactly two words.
///
/// **Provisional name.**
///
/// ```
/// use moho_abi::grant::Verb;
/// const LIST_UPGRADES: Verb = Verb::new(b"list -u");
/// assert_eq!(LIST_UPGRADES.as_bytes(), b"list -u");
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Verb {
    bytes: [u8; MAXIMUM_VERB_BYTES],
    length_bytes: u8,
}

impl Verb {
    /// **A verb from its bytes**, if it is one a line can spell.
    ///
    /// # Errors
    ///
    /// Checked in this order:
    ///
    /// - [`VerbError::Empty`] for no bytes;
    /// - [`VerbError::TooLong`] for more than [`MAXIMUM_VERB_BYTES`];
    /// - [`VerbError::MisplacedSpace`] for a space that does not stand alone between two words:
    ///   a first or last byte, or a second space. It carries the space's offset.
    ///
    /// ```
    /// use moho_abi::grant::{Verb, VerbError};
    /// assert_eq!(Verb::try_new(b"install")?.as_bytes(), b"install");
    /// assert_eq!(Verb::try_new(b""), Err(VerbError::Empty));
    /// assert_eq!(Verb::try_new(b"seventeen-bytes-a"), Err(VerbError::TooLong));
    /// assert!(matches!(
    ///     Verb::try_new(b"list -u -a"),
    ///     Err(VerbError::MisplacedSpace { offset: 7, .. })
    /// ));
    /// # Ok::<(), VerbError>(())
    /// ```
    pub const fn try_new(verb: &[u8]) -> Result<Verb, VerbError> {
        if verb.is_empty() {
            return Err(VerbError::Empty);
        }
        if verb.len() > MAXIMUM_VERB_BYTES {
            return Err(VerbError::TooLong);
        }
        let mut bytes = [0u8; MAXIMUM_VERB_BYTES];
        let mut spaces = 0;
        let mut rest = verb;
        while let [byte, tail @ ..] = rest {
            let i = verb.len() - rest.len();
            if *byte == b' ' {
                spaces += 1;
                if i == 0 || i + 1 == verb.len() || spaces > 1 {
                    return Err(VerbError::MisplacedSpace { offset: i });
                }
            }
            bytes[i] = *byte;
            rest = tail;
        }
        Ok(Verb {
            bytes,
            length_bytes: verb.len() as u8,
        })
    }

    /// [`try_new`](Verb::try_new) for a table written in source, where a bad verb is a compile
    /// error rather than a value.
    ///
    /// # Panics
    ///
    /// When [`try_new`](Verb::try_new) refuses `verb`. In a `const` that panic is a compile
    /// error; a caller holding bytes it did not write calls [`try_new`](Verb::try_new) instead.
    ///
    /// ```
    /// use moho_abi::grant::Verb;
    /// const INSTALL: Verb = Verb::new(b"install");
    /// assert_eq!(INSTALL.as_bytes(), b"install");
    /// ```
    pub const fn new(verb: &[u8]) -> Verb {
        match Verb::try_new(verb) {
            Ok(v) => v,
            Err(_) => panic!("a verb is one or two words of at most 16 bytes, one space between"),
        }
    }

    /// The verb's bytes, as a line spells it.
    pub const fn as_bytes(&self) -> &[u8] {
        self.bytes.split_at(self.length_bytes as usize).0
    }

    /// Whether `other` is the same verb, for a `const` caller, which `==` is not yet.
    pub(crate) const fn is(&self, other: &Verb) -> bool {
        if self.length_bytes != other.length_bytes {
            return false;
        }
        let length = self.length_bytes as usize;
        let mut mine = self.bytes.split_at(length).0;
        let mut theirs = other.bytes.split_at(length).0;
        while let ([a, rest_mine @ ..], [b, rest_theirs @ ..]) = (mine, theirs) {
            if *a != *b {
                return false;
            }
            mine = rest_mine;
            theirs = rest_theirs;
        }
        true
    }
}

impl TryFrom<&[u8]> for Verb {
    type Error = VerbError;

    /// [`Verb::try_new`].
    ///
    /// # Errors
    ///
    /// Those of [`Verb::try_new`].
    fn try_from(verb: &[u8]) -> Result<Self, Self::Error> {
        Verb::try_new(verb)
    }
}

/// **One verb and what it is granted**: a package manager's `list` reads the catalog and nothing
/// else; its `install` also holds the installer and the network. A list of these pairs is the
/// whole of a verb table, in the spawner's row for a program or in the manifest a program carries
/// as bytes, whose verb record is the same list. [`Manifest::check`] checks a table against its
/// manifest.
///
/// ```
/// use moho_abi::grant::*;
/// let list = VerbGrant { verb: Verb::new(b"list"), authorities: ManifestAuthorities::CATALOG };
/// let install = VerbGrant { verb: Verb::new(b"install"), authorities: ManifestAuthorities::NETWORK };
/// let catalog = Manifest {
///     catalog: true,
///     program_argument: ProgramArgumentDeclaration::Forbidden,
///     memory_grant: MemoryGrantDeclaration::Forbidden, file: FileGrantDeclaration::Forbidden,
///     directory: DirectoryGrantDeclaration::Forbidden, short_options: NO_SHORT_OPTIONS,
///     output: OutputDeclaration::Bytes, input: InputDeclaration::Forbidden,
///     index_store: IndexStoreDeclaration::Forbidden, startup: StartupContract::Native,
///     reports: true, interruptible: false, clock: false, domain: false, configuration: false,
///     entropy: false, network: false, machine_statistics: false, job_budget: false, reboot: false,
///     sync: false, installer: false, activation_directory: false, console_input: false,
/// };
/// assert_eq!(catalog.check(&[list]), Ok(()));
/// assert!(matches!(
///     catalog.check(&[list, install]),
///     Err(ManifestError::UndeclaredAuthority { index: 1, .. })
/// ));
/// assert!(matches!(
///     catalog.check(&[list, list]),
///     Err(ManifestError::RepeatedVerb { index: 1, .. })
/// ));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct VerbGrant {
    /// The verb. [`narrow_by_verb`] tries a line's two words first and then the first alone.
    pub verb: Verb,
    /// What a line with this verb is endowed with, of what the manifest declares.
    pub authorities: ManifestAuthorities,
}

/// The longest verb a verb table may hold, in bytes: a verb record a program carries gives each
/// sixteen.
pub const MAXIMUM_VERB_BYTES: usize = 16;

/// **The authorities `m` declares**: the bit of each field [`ManifestAuthorities`] names that the
/// manifest sets, [`ManifestAuthorities::INDEXES`] for an index store held at all, and
/// [`ManifestAuthorities::INDEXES_WRITE`] for one held read and written.
pub(crate) const fn declared_authorities(m: &Manifest) -> ManifestAuthorities {
    bit(m.clock, ManifestAuthorities::CLOCK)
        .union(bit(m.configuration, ManifestAuthorities::CONFIGURATION))
        .union(bit(m.entropy, ManifestAuthorities::ENTROPY))
        .union(bit(m.network, ManifestAuthorities::NETWORK))
        .union(bit(m.domain, ManifestAuthorities::DOMAIN))
        .union(bit(m.machine_statistics, ManifestAuthorities::MACHINE))
        .union(bit(m.job_budget, ManifestAuthorities::SHARE))
        .union(bit(m.installer, ManifestAuthorities::INSTALLER))
        .union(bit(m.catalog, ManifestAuthorities::CATALOG))
        .union(bit(
            !matches!(m.index_store, IndexStoreDeclaration::Forbidden),
            ManifestAuthorities::INDEXES,
        ))
        .union(bit(
            matches!(m.index_store, IndexStoreDeclaration::ReadWrite),
            ManifestAuthorities::INDEXES_WRITE,
        ))
        .union(bit(m.activation_directory, ManifestAuthorities::ACTIVATION))
}

/// `authority` when `declared`, and nothing otherwise.
const fn bit(declared: bool, authority: ManifestAuthorities) -> ManifestAuthorities {
    if declared {
        authority
    } else {
        ManifestAuthorities::NONE
    }
}

/// **A manifest narrowed by the verb a line used**, so one program can serve every verb: each field
/// [`ManifestAuthorities`] names is kept only when the manifest declares it and the verb's entry
/// names it. A `verb` not in the table, or none, keeps none of them, and so does an empty table: the
/// program runs holding only what no verb chooses, and says what it takes. A caller whose program
/// has no verbs endows from the manifest itself and does not call this.
///
/// `verb` is one word, or a verb and its option joined by one space, the key [`verb_key`] builds.
/// The entry that spells all of `verb` wins; with none, the entry for the bytes before the first
/// space does. So `list -x` narrows as `list` when the table has no `list -x`.
///
/// So a package manager's `list` cannot reach the installer or the network, just as `watch` holds
/// exactly what `ps` holds when they are two programs. The shell calls this to plan and preview,
/// and the spawner to endow, each with the word it read from the same argv, so they agree.
///
/// Two fields follow a bit that is not their own:
///
/// - [`Manifest::console_input`] is kept exactly when [`ManifestAuthorities::INSTALLER`] is, since
///   the owner's yes to an install is the one thing read through it;
/// - [`Manifest::index_store`] is kept read and written only under both
///   [`ManifestAuthorities::INDEXES`] and [`ManifestAuthorities::INDEXES_WRITE`], read only under
///   [`ManifestAuthorities::INDEXES`], and not at all otherwise.
///
/// **What a verb cannot take away.** These fields have no bit, so the narrowed manifest keeps them
/// as declared under every verb, under a word that is no verb, and under no word at all:
/// [`reports`](Manifest::reports), [`interruptible`](Manifest::interruptible),
/// [`reboot`](Manifest::reboot), [`sync`](Manifest::sync),
/// [`program_argument`](Manifest::program_argument), [`memory_grant`](Manifest::memory_grant),
/// [`file`](Manifest::file), [`directory`](Manifest::directory),
/// [`short_options`](Manifest::short_options), [`output`](Manifest::output),
/// [`input`](Manifest::input) and [`startup`](Manifest::startup).
pub fn narrow_by_verb(m: &Manifest, verbs: &[VerbGrant], verb: Option<&[u8]>) -> Manifest {
    let first = verb.map(|v| v.split(|&b| b == b' ').next().unwrap_or(v));
    let find = |key: Option<&[u8]>| verbs.iter().find(|v| Some(v.verb.as_bytes()) == key);
    let g = find(verb)
        .or_else(|| find(first))
        .map_or(ManifestAuthorities::NONE, |v| v.authorities);
    Manifest {
        clock: m.clock && g.contains(ManifestAuthorities::CLOCK),
        configuration: m.configuration && g.contains(ManifestAuthorities::CONFIGURATION),
        entropy: m.entropy && g.contains(ManifestAuthorities::ENTROPY),
        network: m.network && g.contains(ManifestAuthorities::NETWORK),
        domain: m.domain && g.contains(ManifestAuthorities::DOMAIN),
        machine_statistics: m.machine_statistics && g.contains(ManifestAuthorities::MACHINE),
        job_budget: m.job_budget && g.contains(ManifestAuthorities::SHARE),
        installer: m.installer && g.contains(ManifestAuthorities::INSTALLER),
        catalog: m.catalog && g.contains(ManifestAuthorities::CATALOG),
        activation_directory: m.activation_directory && g.contains(ManifestAuthorities::ACTIVATION),
        // **Standard input rides with the installer**: the owner's yes at install is the one thing
        // read through it, so a verb that holds no installer reads nothing typed.
        console_input: m.console_input && g.contains(ManifestAuthorities::INSTALLER),
        index_store: match m.index_store {
            IndexStoreDeclaration::ReadWrite
                if g.contains(
                    ManifestAuthorities::INDEXES.union(ManifestAuthorities::INDEXES_WRITE),
                ) =>
            {
                IndexStoreDeclaration::ReadWrite
            }
            IndexStoreDeclaration::ReadWrite | IndexStoreDeclaration::ReadOnly
                if g.contains(ManifestAuthorities::INDEXES) =>
            {
                IndexStoreDeclaration::ReadOnly
            }
            _ => IndexStoreDeclaration::Forbidden,
        },
        ..*m
    }
}

/// **The key [`narrow_by_verb`] looks up for a verb and the word after it**, copied into `out`: the
/// verb, then a space and the word after it when both fit in [`MAXIMUM_VERB_BYTES`] bytes, which is the
/// key a verb with an option has (`list -u`). `None` for an empty verb, one longer than
/// [`MAXIMUM_VERB_BYTES`], or one that holds a space itself. The word after it is not checked: an
/// empty one, or one that does not fit, leaves the verb alone as the key. One that holds a space
/// makes a key no [`Verb`] spells, so [`narrow_by_verb`] falls back to the verb.
/// [`page_verb`] reads its two words off an argument page, and a planner that reads them off a
/// command line calls this with the same two.
///
/// ```
/// use moho_abi::grant::{MAXIMUM_VERB_BYTES, verb_key};
/// let mut out = [0u8; MAXIMUM_VERB_BYTES];
/// assert_eq!(verb_key(b"list", Some(b"-u"), &mut out), Some(&b"list -u"[..]));
/// assert_eq!(verb_key(b"list", None, &mut out), Some(&b"list"[..]));
/// assert_eq!(verb_key(b"two words", None, &mut out), None);
/// ```
pub fn verb_key<'o>(
    verb: &[u8],
    option: Option<&[u8]>,
    out: &'o mut [u8; MAXIMUM_VERB_BYTES],
) -> Option<&'o [u8]> {
    if verb.is_empty() || verb.len() > MAXIMUM_VERB_BYTES || verb.contains(&b' ') {
        return None;
    }
    out[..verb.len()].copy_from_slice(verb);
    let mut len = verb.len();
    if let Some(option) =
        option.filter(|o| !o.is_empty() && len + 1 + o.len() <= MAXIMUM_VERB_BYTES)
    {
        out[len] = b' ';
        out[len + 1..len + 1 + option.len()].copy_from_slice(option);
        len += 1 + option.len();
    }
    Some(&out[..len])
}

/// **The verb on an argument page**: its `argv[1]`, and `argv[2]` after a space when both fit,
/// as the program will read them. A planner that assembles the page from a line reads the verb off
/// the same page, which is what the spawner holds. `None` for a page that does not parse or has no
/// `argv[1]`, and whenever [`verb_key`] refuses `argv[1]`: an empty word, one longer than
/// [`MAXIMUM_VERB_BYTES`] or one holding a space. Words past `argv[2]` are not read, and `argv[2]`
/// is treated as [`verb_key`] treats the word after its verb.
///
/// ```
/// use moho_abi::grant::{MAXIMUM_VERB_BYTES, page_verb};
/// use moho_abi::program_argument::{PAGE_BYTES, PageBuilder};
/// let mut page = [0u8; PAGE_BYTES];
/// let mut builder = PageBuilder::new(&mut page);
/// for word in ["packages", "list", "-u"] {
///     builder.push(word.as_bytes()).map_err(|_| "the page is full")?;
/// }
/// builder.finish().map_err(|_| "the page is full")?;
/// let mut out = [0u8; MAXIMUM_VERB_BYTES];
/// assert_eq!(page_verb(&page, &mut out), Some(&b"list -u"[..]));
/// # Ok::<(), &str>(())
/// ```
pub fn page_verb<'o>(page: &[u8], out: &'o mut [u8; MAXIMUM_VERB_BYTES]) -> Option<&'o [u8]> {
    let arguments = parse(page)?;
    let mut words = arguments.iter().skip(1);
    let verb = words.next()?;
    verb_key(verb, words.next(), out)
}

/// The argument page `page` holds, or `None` when it is not one page long or does not parse.
fn parse(page: &[u8]) -> Option<program_argument::ArgumentPage<'_>> {
    let page: &[u8; program_argument::PAGE_BYTES] = page.try_into().ok()?;
    program_argument::ArgumentPage::parse(page).ok()
}

/// **`rm`'s options**, by the bit each occupies in the short-option word a planner hands the
/// program, which is the letter's position in `rm`'s manifest ([`ShortOptions`]). The shell that
/// plans the line, the program that reads the word and their tests share this one numbering, so
/// the program and the prompt cannot disagree on what `-r` means.
///
/// **Provisional name**, as are the module's constants.
pub mod rm_options {
    /// `-r`: recurse. It is also the option that widens `rm`'s directory grant to the subtree, so
    /// typing it visibly widens the grant.
    pub const RECURSIVE: u64 = 0b001;
    /// `-f`: ignore a name that is not there, and do not let its absence change the exit status.
    /// It is **not** "ignore errors": a removal that fails for any other reason still reports.
    pub const FORCE: u64 = 0b010;
    /// `-v`: say what was removed. It exists because the default says nothing.
    pub const VERBOSE: u64 = 0b100;
}

/// **What the `rm` program reports**: lines of text on its report endpoint under the
/// [`byte_sink`](crate::byte_sink) framing, then its verdict on an endpoint of its own.
///
/// - A line is framed as a program's standard output is: word 0 is the byte count (at most 16)
///   and words 1 and 2 hold the bytes, little-endian. Diagnostics always go out this way; `-v`
///   adds one line per name removed.
/// - The report ends with the byte sink's end of stream,
///   ([`end_of_stream`](crate::byte_sink::end_of_stream), 0, 0), whose two words after the first
///   are reserved and carry nothing.
/// - The verdict goes out once, after that end of stream, on [`VERDICT_SLOT`](rm_report::VERDICT_SLOT):
///   word 0 is the exit status, word 1 how many names were removed, word 2 is 0. A send returns
///   only once its message is received, so by the time the verdict goes out every line and the end
///   of stream are already with the reader. A reader drains the report to its end and only then
///   receives the verdict, and a run whose report holds only the end of stream printed nothing.
/// - A spawner that wants no verdict leaves the slot empty. The send is then refused, and the
///   program exits as it would have anyway.
///
/// **Provisional name**, as are [`OK`](rm_report::OK) and [`status`](rm_report::status).
pub mod rm_report {
    /// The slot `rm` sends its verdict on: after the directory at 0 and the report at 1. It is a
    /// separate endpoint, rather than words on the report stream, because the report is a byte sink
    /// that a word counter or a terminal may hold, and a verdict there would be a meaning those sinks
    /// cannot read.
    pub const VERDICT_SLOT: u64 = 2;

    /// The exit status of a run in which everything named was removed. `rm(1)`: "exits 0 if all
    /// of the named files or file hierarchies were removed".
    pub const OK: u64 = 0;

    /// A non-zero exit status **is the errno of the first failure**, rather than a generic 1.
    ///
    /// `rm(1)` promises only "a value >0", so this is a choice, and it is the one that costs
    /// nothing and says more: a test that expected `EROFS` and got `ENOENT` has learned that the
    /// walk stopped somewhere else than it thought. The sentence the filesystem contract gives for
    /// that number is what the program prints as its diagnostic, so the status word and the text a
    /// person reads come from the same decision.
    pub const fn status(errno: i32) -> u64 {
        errno as u64
    }
}

#[cfg(kani)]
mod verification;

#[cfg(test)]
pub(crate) mod tests;
