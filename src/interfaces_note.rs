//! **The note that declares the minimum version of each interface a program needs.** A program
//! carries one Executable and Linkable Format (ELF) note listing each interface it links as a pair
//! of an id and a version: by default the version it was built against, or an older one of the
//! same generation the program declares with [`DeclaredInterface::with_minimum`]. The host that
//! spawns the program decodes the note and refuses a program that declares a version of an
//! interface the host does not serve.
//!
//! The note is a compatibility check and not an authority check. A program with no note declares
//! nothing, and the host spawns it without a check. The host compares only the interfaces it serves,
//! and carries the other entries unread.
//!
//! # The note
//!
//! The note has type [`INTERFACES`] (4), a type of its own and not a descriptor format, and the owner
//! string [`OWNER`]. [`carry_interfaces!`](crate::carry_interfaces) places it in [`NOTE_SECTION`]. Its descriptor is
//! little-endian: a format word ([`DESCRIPTOR_FORMAT`], 2; the reader also accepts
//! [`DESCRIPTOR_FORMAT_ONE`], 1), a count word, then `count` records of [`INTERFACE_RECORD_BYTES`]
//! (12) bytes: an interface id (`u64`, strictly ascending) and that interface's version (`u32`). One
//! list has one encoding, and the decoder refuses a count past [`MAXIMUM_INTERFACES`] (64). In
//! format 2 a record's version is an [`InterfaceVersion`] pair, breaking part high: a host serves a
//! program when the breaking parts are equal and the program's additions part is at most the
//! host's. In format 1 it is one plain number that must be equal.
//!
//! - Write with [`encode_interfaces`], a `const fn` that refuses an unsorted or repeated list by
//!   panicking, which in a constant is a compile error.
//! - Declare with [`carry_interfaces!`](crate::carry_interfaces), one line at module scope, once per program.
//! - Read with [`Interfaces::decode`], which is `const`, returns [`Interfaces`] or an [`Error`] and
//!   never panics.
//! - Check with [`Interfaces::check_served`], or a host's whole table with
//!   [`Interfaces::check_served_table`].
//!
//! The examples sit with [`encode_interfaces`], [`Interfaces::decode`] and the check functions, and the
//! crate README lists what the note leaves open.

#![forbid(unsafe_code)]

/// **The note's owner string**, without its null (NUL) terminator. A reader matches the note by
/// this owner and the type [`INTERFACES`]. The owner names the operating system that reads the
/// note, and the sibling manifest-note crate holds the same bytes; this crate repeats them so that
/// it depends on nothing. The name is provisional.
pub const OWNER: &[u8] = b"nife"; // wire literal

/// **The input section [`carry_interfaces!`](crate::carry_interfaces) places the note in**: the manifest note section, which
/// a family of manifest notes shares. The link script keeps it in a `PT_NOTE` segment. The name is
/// provisional.
pub const NOTE_SECTION: &str = ".note.nife.manifest"; // wire literal

/// `OWNER` with its NUL terminator, padded to the note's 4-byte alignment.
const NAME_FIELD_BYTES: usize = 8;

/// The note's three header words.
const HEADER_BYTES: usize = 12;

/// Why a descriptor was refused. A later descriptor format may add a cause, so a match on it
/// needs a wildcard arm.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Error {
    /// Fewer than four bytes, so not even a format word.
    NoFormat,
    /// A descriptor format this reader does not know. A later layout is refused rather than guessed at.
    UnknownFormat,
    /// A descriptor that is not exactly as long as its count says: cut short, or with bytes after
    /// the last record.
    WrongLength,
    /// The count word holds more than [`MAXIMUM_INTERFACES`].
    #[non_exhaustive]
    TooManyInterfaces {
        /// The byte offset of the count word in the descriptor.
        offset: usize,
    },
    /// A record's id is not greater than the id before it: the ids do not strictly ascend.
    #[non_exhaustive]
    IdsNotAscending {
        /// The byte offset in the descriptor of the record whose id is out of order.
        offset: usize,
    },
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::NoFormat => f.write_str("interfaces descriptor too short to hold a format word"),
            Error::UnknownFormat => f.write_str("unknown interfaces descriptor format"),
            Error::WrongLength => {
                f.write_str("interfaces descriptor length disagrees with its count")
            }
            Error::TooManyInterfaces { offset } => write!(
                f,
                "interfaces count at byte {offset} exceeds {MAXIMUM_INTERFACES}"
            ),
            Error::IdsNotAscending { offset } => write!(
                f,
                "interface id at byte {offset} does not ascend from the one before"
            ),
        }
    }
}

impl core::error::Error for Error {}

/// Four bytes at `at`, in order. `const` because a note is built at compile time.
const fn put4(out: &mut [u8], at: usize, v: [u8; 4]) {
    let mut i = 0;
    while i < 4 {
        out[at + i] = v[i];
        i += 1;
    }
}

/// The note type that carries the interfaces a program needs: `4`.
pub const INTERFACES: u32 = 4;

/// **This interface's number**: `21`. It is this interface's for good: no other interface takes
/// it, and a format change is a new [`VERSION`], never a new number. The system that reads the
/// note holds the table of numbers. A program declares the pair of this id and [`VERSION`].
pub const INTERFACE_ID: u64 = 21;

/// **This interface's version**, as a pair like every contract's: the breaking part in bits 31 to
/// 16 (2) and the additions part in bits 15 to 0 (0). A second party compiles in the note type
/// ([`INTERFACES`]), the owner string ([`OWNER`]), the section ([`NOTE_SECTION`]), the descriptor
/// formats ([`DESCRIPTOR_FORMAT`] and [`DESCRIPTOR_FORMAT_ONE`]), the record size
/// ([`INTERFACE_RECORD_BYTES`]), the bound ([`MAXIMUM_INTERFACES`]) and the layout of a record, so a
/// change to any of them raises the breaking part. The descriptor's format word is a number of its
/// own, and it rides in the note; this word rides in no message, only in the `INTERFACES` note of a
/// program that links this module.
pub const VERSION: u32 = 2 << 16;

/// The first format of the [`INTERFACES`] descriptor, the descriptor's own format word and not
/// [`VERSION`]. A record's version is one plain number, and
/// the host compares it for equality. The reader still accepts it.
pub const DESCRIPTOR_FORMAT_ONE: u32 = 1;

/// The format of the [`INTERFACES`] descriptor this module writes: a plain 2, the first word of the
/// descriptor. A record's version is an [`InterfaceVersion`] pair held in one `u32`. The reader
/// accepts this format and
/// [`DESCRIPTOR_FORMAT_ONE`].
pub const DESCRIPTOR_FORMAT: u32 = 2;

/// **A version of an interface, as a pair**: a breaking part and an additions part. The breaking
/// part changes when a change can break a program built against an older one. The additions part
/// counts changes that only add, and a program built against an older additions part keeps
/// working.
///
/// The pair travels as one `u32` of two 16-bit halves, the breaking part in the high half and the
/// additions part in the low half, so comparing two words as numbers orders their versions.
///
/// ```
/// use moho_abi::interfaces_note::InterfaceVersion;
/// let program = InterfaceVersion::new(2, 3);
/// assert_eq!(program.word(), 0x0002_0003);
/// assert!(program.is_served_by(InterfaceVersion::new(2, 3)));
/// assert!(program.is_served_by(InterfaceVersion::new(2, 9)));
/// assert!(!program.is_served_by(InterfaceVersion::new(2, 2)));
/// assert!(!program.is_served_by(InterfaceVersion::new(3, 9)));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct InterfaceVersion {
    /// The breaking part, the high half of the word. It must match the provider's exactly.
    pub breaking: u16,
    /// The additions part, the low half of the word. It must be at most the provider's.
    pub additions: u16,
}

impl InterfaceVersion {
    /// The pair with these two parts.
    pub const fn new(breaking: u16, additions: u16) -> Self {
        Self {
            breaking,
            additions,
        }
    }

    /// The pair held in `word`: the high half is the breaking part, the low half the additions
    /// part. Every word is a pair.
    pub const fn from_word(word: u32) -> Self {
        Self {
            breaking: (word >> 16) as u16,
            additions: (word & 0xffff) as u16,
        }
    }

    /// The pair as one word, breaking part in the high half.
    pub const fn word(self) -> u32 {
        let (high, low) = (self.breaking.to_le_bytes(), self.additions.to_le_bytes());
        u32::from_le_bytes([low[0], low[1], high[0], high[1]])
    }

    /// **Whether a provider at `provider` can serve a program built against this version.** The
    /// breaking parts must be equal, and this additions part must be at most the provider's.
    pub const fn is_served_by(self, provider: Self) -> bool {
        self.breaking == provider.breaking && self.additions <= provider.additions
    }
}

/// The most interfaces one note may declare: 64, far past the handful a program links, and a bound
/// on what a malformed count can make a reader walk.
pub const MAXIMUM_INTERFACES: usize = 64;

/// One record: the interface id, then its version, little-endian.
pub const INTERFACE_RECORD_BYTES: usize = 12;

/// One declared interface: the id its crate owns and the minimum version the program needs.
///
/// Written as a struct literal, the version is the crate's version constant, the version the
/// program was built against, and that is the default. A program that uses nothing a later
/// addition brought declares an older minimum of the same generation with
/// [`DeclaredInterface::with_minimum`], so it also runs where the host is older.
///
/// The order is by `id`, then by `version`, the order a descriptor lists its records in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DeclaredInterface {
    /// The crate's `INTERFACE_ID`.
    pub id: u64,
    /// The minimum version the program needs: the crate's version constant when the program was
    /// built, or an older one of the same generation. In a descriptor format 2 it is an
    /// [`InterfaceVersion`] word; in a descriptor format 1 it is a plain number.
    pub version: u32,
}

impl DeclaredInterface {
    /// **Declare that a program needs only `minimum` of the interface `id`, though it was built
    /// against `built`.** Pass the interface's own `INTERFACE_ID` and `VERSION` and the oldest
    /// version whose items the program uses. The name is provisional.
    ///
    /// # Panics
    ///
    /// When `minimum`'s breaking part differs from `built`'s, or its additions part is past
    /// `built`'s: a program cannot need a generation it was not built against, nor an addition its
    /// build did not have. In a constant, where [`carry_interfaces!`](crate::carry_interfaces)
    /// evaluates it, that is a compile error.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::interfaces_note::DeclaredInterface;
    ///
    /// // Built against 2.4 and using nothing past 2.1: a host at 2.1 runs it.
    /// const TOP_NEEDS: DeclaredInterface = DeclaredInterface::with_minimum(4, 0x0002_0004, 0x0002_0001);
    /// assert_eq!(TOP_NEEDS, DeclaredInterface { id: 4, version: 0x0002_0001 });
    /// ```
    ///
    /// ```compile_fail
    /// use moho_abi::interfaces_note::DeclaredInterface;
    /// // A minimum past the build is refused when the constant is evaluated.
    /// const WRONG: DeclaredInterface = DeclaredInterface::with_minimum(4, 0x0002_0001, 0x0002_0004);
    /// let _ = WRONG;
    /// ```
    #[must_use]
    pub const fn with_minimum(id: u64, built: u32, minimum: u32) -> Self {
        let (built_pair, minimum_pair) = (
            InterfaceVersion::from_word(built),
            InterfaceVersion::from_word(minimum),
        );
        assert!(
            minimum_pair.is_served_by(built_pair),
            "a declared minimum is of the generation the program was built against, and no newer"
        );
        Self {
            id,
            version: minimum,
        }
    }
}

/// An [`INTERFACES`] descriptor's length for `count` records.
///
/// # Examples
///
/// ```
/// use moho_abi::interfaces_note::descriptor_size_bytes;
/// assert_eq!(descriptor_size_bytes(0), 8);
/// assert_eq!(descriptor_size_bytes(2), 8 + 2 * 12);
/// ```
pub const fn descriptor_size_bytes(count: usize) -> usize {
    8 + count * INTERFACE_RECORD_BYTES
}

/// The bytes of an interface list, as descriptor format [`DESCRIPTOR_FORMAT`] (2). A `const fn`,
/// so a program's list is computed by the compiler; `LEN` is [`descriptor_size_bytes`] of the list's
/// length.
///
/// # Panics
///
/// On a `LEN` that is not [`descriptor_size_bytes`] of the list's length, more than
/// [`MAXIMUM_INTERFACES`] entries, or ids that do not strictly ascend. In a constant the panic is a
/// compile error.
///
/// # Examples
///
/// ```
/// use moho_abi::interfaces_note::{DeclaredInterface, Interfaces, encode_interfaces, descriptor_size_bytes};
/// let bytes: [u8; descriptor_size_bytes(2)] = encode_interfaces(&[
///     DeclaredInterface { id: 1, version: 3 },
///     DeclaredInterface { id: 9, version: 1 },
/// ]);
/// assert_eq!(Interfaces::decode(&bytes)?.len(), 2);
/// # Ok::<(), moho_abi::interfaces_note::Error>(())
/// ```
pub const fn encode_interfaces<const LEN: usize>(list: &[DeclaredInterface]) -> [u8; LEN] {
    encode_interfaces_format(DESCRIPTOR_FORMAT, list)
}

/// The bytes of an interface list as descriptor format `descriptor_format`, which is
/// [`DESCRIPTOR_FORMAT_ONE`] or [`DESCRIPTOR_FORMAT`]. The two layouts are identical byte for
/// byte except the first word. The version only changes how a host reads each record's version.
///
/// # Panics
///
/// On any other `descriptor_format`, and on everything [`encode_interfaces`] panics on.
///
/// # Examples
///
/// ```
/// use moho_abi::interfaces_note::{
///     DeclaredInterface, DESCRIPTOR_FORMAT_ONE, Interfaces, descriptor_size_bytes,
///     encode_interfaces_format,
/// };
/// let bytes: [u8; descriptor_size_bytes(1)] = encode_interfaces_format(
///     DESCRIPTOR_FORMAT_ONE,
///     &[DeclaredInterface { id: 4, version: 7 }],
/// );
/// assert_eq!(Interfaces::decode(&bytes)?.descriptor_format(), DESCRIPTOR_FORMAT_ONE);
/// # Ok::<(), moho_abi::interfaces_note::Error>(())
/// ```
pub const fn encode_interfaces_format<const LEN: usize>(
    descriptor_format: u32,
    list: &[DeclaredInterface],
) -> [u8; LEN] {
    assert!(
        descriptor_format == DESCRIPTOR_FORMAT_ONE || descriptor_format == DESCRIPTOR_FORMAT,
        "a descriptor format is 1 or 2"
    );
    assert!(
        list.len() <= MAXIMUM_INTERFACES,
        "an interface list holds at most 64 entries"
    );
    assert!(
        LEN == descriptor_size_bytes(list.len()),
        "LEN must be descriptor_size_bytes(list.len())"
    );
    let mut out = [0u8; LEN];
    write_descriptor(&mut out, 0, descriptor_format, list);
    out
}

/// Write the descriptor for `list` into `out` at `at`. The caller checked the version, the count and
/// that `out` has room for [`descriptor_size_bytes`] there.
const fn write_descriptor(
    out: &mut [u8],
    at: usize,
    descriptor_format: u32,
    list: &[DeclaredInterface],
) {
    put4(out, at, descriptor_format.to_le_bytes());
    put4(out, at + 4, (list.len() as u32).to_le_bytes());
    let mut i = 0;
    while i < list.len() {
        if i > 0 {
            assert!(
                list[i - 1].id < list[i].id,
                "interface ids strictly ascend, each once"
            );
        }
        let at = at + 8 + i * INTERFACE_RECORD_BYTES;
        let id = list[i].id.to_le_bytes();
        put4(out, at, [id[0], id[1], id[2], id[3]]);
        put4(out, at + 4, [id[4], id[5], id[6], id[7]]);
        put4(out, at + 8, list[i].version.to_le_bytes());
        i += 1;
    }
}

/// **A decoded interface list**: a view of the descriptor [`Interfaces::decode`] checked whole.
///
/// `for entry in list` walks it, as [`Interfaces::iter`] does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Interfaces<'a> {
    descriptor_format: u32,
    records: &'a [u8],
}

impl<'a> Interfaces<'a> {
    /// The descriptor format this list was read from: [`DESCRIPTOR_FORMAT_ONE`] or
    /// [`DESCRIPTOR_FORMAT`]. It decides how [`Interfaces::check_served`] compares a version.
    pub const fn descriptor_format(&self) -> u32 {
        self.descriptor_format
    }

    /// How many interfaces.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::interfaces_note::{DeclaredInterface, Interfaces, descriptor_size_bytes, encode_interfaces};
    /// let bytes: [u8; descriptor_size_bytes(2)] = encode_interfaces(&[
    ///     DeclaredInterface { id: 1, version: 3 },
    ///     DeclaredInterface { id: 9, version: 1 },
    /// ]);
    /// assert_eq!(Interfaces::decode(&bytes)?.len(), 2);
    /// # Ok::<(), moho_abi::interfaces_note::Error>(())
    /// ```
    pub const fn len(&self) -> usize {
        self.records.len() / INTERFACE_RECORD_BYTES
    }

    /// Whether the list is empty, which a descriptor may say.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::interfaces_note::{Interfaces, descriptor_size_bytes, encode_interfaces};
    /// let bytes: [u8; descriptor_size_bytes(0)] = encode_interfaces(&[]);
    /// assert!(Interfaces::decode(&bytes)?.is_empty());
    /// # Ok::<(), moho_abi::interfaces_note::Error>(())
    /// ```
    pub const fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The declared interfaces in ascending id order. They come by value, not by reference: the
    /// iterator decodes each record from the descriptor's bytes as it goes, so none is stored to
    /// borrow.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::interfaces_note::{DeclaredInterface, Interfaces, descriptor_size_bytes, encode_interfaces};
    /// const LIST: [DeclaredInterface; 2] = [
    ///     DeclaredInterface { id: 1, version: 3 },
    ///     DeclaredInterface { id: 9, version: 1 },
    /// ];
    /// let bytes: [u8; descriptor_size_bytes(2)] = encode_interfaces(&LIST);
    /// let list = Interfaces::decode(&bytes)?;
    /// assert!(list.iter().eq(LIST));
    /// assert_eq!(list.iter().rev().next(), Some(LIST[1]));
    /// # Ok::<(), moho_abi::interfaces_note::Error>(())
    /// ```
    pub fn iter(&self) -> Iter<'a> {
        Iter {
            records: self.records.as_chunks::<INTERFACE_RECORD_BYTES>().0.iter(),
        }
    }

    /// The version declared for `id`, or `None` when the program declares nothing about it. A
    /// linear walk: a list holds at most 64 records.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::interfaces_note::{DeclaredInterface, Interfaces, encode_interfaces, descriptor_size_bytes};
    /// let bytes: [u8; descriptor_size_bytes(1)] = encode_interfaces(&[DeclaredInterface { id: 4, version: 7 }]);
    /// let list = Interfaces::decode(&bytes)?;
    /// assert_eq!(list.version_of(4), Some(7));
    /// assert_eq!(list.version_of(5), None);
    /// # Ok::<(), moho_abi::interfaces_note::Error>(())
    /// ```
    pub const fn version_of(&self, id: u64) -> Option<u32> {
        let mut i = 0;
        while i < self.len() {
            let entry = record_at(self.records, i);
            if entry.id == id {
                return Some(entry.version);
            }
            i += 1;
        }
        None
    }
}

/// **The declared interfaces of an [`Interfaces`] list**, in ascending id order, by value. Made by
/// [`Interfaces::iter`] and by `for entry in list`. It knows its length and walks from either end.
/// The name is provisional.
#[derive(Clone, Debug)]
pub struct Iter<'a> {
    records: core::slice::Iter<'a, [u8; INTERFACE_RECORD_BYTES]>,
}

impl Iterator for Iter<'_> {
    type Item = DeclaredInterface;

    fn next(&mut self) -> Option<DeclaredInterface> {
        self.records.next().map(|r| record_at(r, 0))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.records.size_hint()
    }
}

impl DoubleEndedIterator for Iter<'_> {
    fn next_back(&mut self) -> Option<DeclaredInterface> {
        self.records.next_back().map(|r| record_at(r, 0))
    }
}

impl ExactSizeIterator for Iter<'_> {}

impl core::iter::FusedIterator for Iter<'_> {}

impl<'a> IntoIterator for Interfaces<'a> {
    type Item = DeclaredInterface;
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

impl<'a> IntoIterator for &Interfaces<'a> {
    type Item = DeclaredInterface;
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

/// The record at index `i` of `records`. `const`, so it indexes byte by byte.
const fn record_at(records: &[u8], i: usize) -> DeclaredInterface {
    let r = i * INTERFACE_RECORD_BYTES;
    DeclaredInterface {
        id: u64::from_le_bytes([
            records[r],
            records[r + 1],
            records[r + 2],
            records[r + 3],
            records[r + 4],
            records[r + 5],
            records[r + 6],
            records[r + 7],
        ]),
        version: u32::from_le_bytes([
            records[r + 8],
            records[r + 9],
            records[r + 10],
            records[r + 11],
        ]),
    }
}

impl<'a> Interfaces<'a> {
    /// **An [`INTERFACES`] descriptor, decoded**, or why not. It reads descriptor formats 1 and 2. A
    /// descriptor format other than those, a count past
    /// [`MAXIMUM_INTERFACES`] or one that disagrees with the length, and ids that do not strictly
    /// ascend all refuse, so no second spelling of a list decodes. A `const fn`, so a program can
    /// assert at compile time what a descriptor declares.
    ///
    /// # Errors
    ///
    /// - [`Error::NoFormat`] when `d` is shorter than the format word.
    /// - [`Error::UnknownFormat`] when the format word is neither 1 nor 2.
    /// - [`Error::TooManyInterfaces`] when the count is past [`MAXIMUM_INTERFACES`].
    /// - [`Error::WrongLength`] when `d` is not exactly as long as its count says.
    /// - [`Error::IdsNotAscending`] when a record's id does not exceed the one before it.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::interfaces_note::{Error, Interfaces};
    /// assert_eq!(Interfaces::decode(&[1, 0]), Err(Error::NoFormat));
    /// assert_eq!(Interfaces::decode(&[7, 0, 0, 0, 0, 0, 0, 0]), Err(Error::UnknownFormat));
    /// assert!(Interfaces::decode(&[1, 0, 0, 0, 0, 0, 0, 0])?.is_empty());
    /// # Ok::<(), Error>(())
    /// ```
    pub const fn decode(d: &'a [u8]) -> Result<Self, Error> {
        let Some((format, rest)) = d.split_first_chunk::<4>() else {
            return Err(Error::NoFormat);
        };
        let descriptor_format = u32::from_le_bytes(*format);
        if descriptor_format != DESCRIPTOR_FORMAT_ONE && descriptor_format != DESCRIPTOR_FORMAT {
            return Err(Error::UnknownFormat);
        }
        let Some((count, records)) = rest.split_first_chunk::<4>() else {
            return Err(Error::WrongLength);
        };
        let count = u32::from_le_bytes(*count) as usize;
        if count > MAXIMUM_INTERFACES {
            return Err(Error::TooManyInterfaces { offset: 4 });
        }
        if d.len() != descriptor_size_bytes(count) {
            return Err(Error::WrongLength);
        }
        let mut i = 1;
        while i < count {
            if record_at(records, i - 1).id >= record_at(records, i).id {
                return Err(Error::IdsNotAscending {
                    offset: descriptor_size_bytes(i),
                });
            }
            i += 1;
        }
        Ok(Self {
            descriptor_format,
            records,
        })
    }
}

/// **A program was built against a version of an interface that its host does not serve**, with
/// both sides: what the program declared and what the host serves. The host refuses a spawn with
/// it, so the error names both. [`Interfaces::check_served`] and
/// [`Interfaces::check_served_table`] return it. The name is provisional.
///
/// The fields stay readable. The struct is `#[non_exhaustive]`, so only this crate builds one and a
/// later field breaks no caller; a pattern on it needs `..`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub struct CheckServedError {
    /// The interface's `INTERFACE_ID`.
    pub interface: u64,
    /// The version the program declared.
    pub declared: u32,
    /// The version the host serves.
    pub served: u32,
}

impl core::fmt::Display for CheckServedError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "interface {} declared at version {:#x}, which a host at version {:#x} does not serve",
            self.interface, self.declared, self.served
        )
    }
}

impl core::error::Error for CheckServedError {}

impl Interfaces<'_> {
    /// **Whether this list's entry for `interface` is a version the host serves.** `served` is the
    /// host's version word. `Ok` when the host serves the entry, and also when the list declares
    /// nothing about `interface`: this function compares an entry and has none to compare. A host
    /// that requires the entry refuses its absence itself, with [`Interfaces::version_of`]; `Ok`
    /// here does not mean the program may run. How the entry compares depends on the descriptor
    /// version:
    ///
    /// - Descriptor format 1: equality. Either side of `served` refuses.
    /// - Descriptor format 2: both words are [`InterfaceVersion`] pairs. The breaking parts must be
    ///   equal, and the program's additions part must be at most the host's.
    ///
    /// # Errors
    ///
    /// [`CheckServedError`], naming both words, when the list declares `interface` at a version a
    /// host at `served` does not serve.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::interfaces_note::{DeclaredInterface, Interfaces, encode_interfaces, descriptor_size_bytes};
    /// let bytes: [u8; descriptor_size_bytes(1)] = encode_interfaces(&[DeclaredInterface { id: 4, version: 7 }]);
    /// let list = Interfaces::decode(&bytes)?;
    /// // Descriptor format 2: the entry is the pair 0.7, so a host at 0.8 serves it.
    /// assert!(list.check_served(4, 7).is_ok());
    /// assert!(list.check_served(4, 8).is_ok());
    /// assert!(list.check_served(4, 6).is_err());
    /// assert!(list.check_served(4, 0x0001_0007).is_err(), "a different breaking part");
    /// assert!(list.check_served(5, 1).is_ok(), "no entry, nothing to refuse");
    /// # Ok::<(), moho_abi::interfaces_note::Error>(())
    /// ```
    pub const fn check_served(&self, interface: u64, served: u32) -> Result<(), CheckServedError> {
        match self.version_of(interface) {
            Some(declared) if !self.serves(declared, served) => Err(CheckServedError {
                interface,
                declared,
                served,
            }),
            _ => Ok(()),
        }
    }

    /// **[`Interfaces::check_served`] for a host's whole served table, in one walk.** `served`
    /// lists each interface the host serves as a [`DeclaredInterface`] of its id and the host's
    /// version word, in strictly ascending id order. The walk merges the two ascending lists, so it
    /// reads each record once where a call of `check_served` per interface restarts from the first.
    /// An interface on one side only passes, as it does in `check_served`. The name is
    /// provisional.
    ///
    /// # Errors
    ///
    /// [`CheckServedError`] for the entry with the lowest id that the host does not serve.
    ///
    /// # Panics
    ///
    /// When the ids of `served` do not strictly ascend. A host's table is its own constant, so the
    /// order is the caller's to keep.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::interfaces_note::{DeclaredInterface, Interfaces, descriptor_size_bytes, encode_interfaces};
    /// let bytes: [u8; descriptor_size_bytes(2)] = encode_interfaces(&[
    ///     DeclaredInterface { id: 4, version: 7 },
    ///     DeclaredInterface { id: 9, version: 1 },
    /// ]);
    /// let list = Interfaces::decode(&bytes)?;
    /// let host = [
    ///     DeclaredInterface { id: 2, version: 5 },
    ///     DeclaredInterface { id: 4, version: 8 },
    ///     DeclaredInterface { id: 9, version: 1 },
    /// ];
    /// assert_eq!(list.check_served_table(&host), Ok(()));
    /// let older = [DeclaredInterface { id: 4, version: 6 }];
    /// assert_eq!(list.check_served_table(&older).unwrap_err().interface, 4);
    /// # Ok::<(), moho_abi::interfaces_note::Error>(())
    /// ```
    pub const fn check_served_table(
        &self,
        served: &[DeclaredInterface],
    ) -> Result<(), CheckServedError> {
        let mut j = 1;
        while j < served.len() {
            assert!(
                served[j - 1].id < served[j].id,
                "served interface ids strictly ascend, each once"
            );
            j += 1;
        }
        let (mut i, mut j) = (0, 0);
        while i < self.len() && j < served.len() {
            let entry = record_at(self.records, i);
            let host = served[j];
            if entry.id < host.id {
                i += 1;
            } else if entry.id > host.id {
                j += 1;
            } else if self.serves(entry.version, host.version) {
                // The next step passes the host entry, whose id is now below the list's.
                i += 1;
            } else {
                return Err(CheckServedError {
                    interface: entry.id,
                    declared: entry.version,
                    served: host.version,
                });
            }
        }
        Ok(())
    }

    /// Whether a host at `served` serves a record that declares `declared`, by this list's
    /// descriptor format.
    const fn serves(&self, declared: u32, served: u32) -> bool {
        if self.descriptor_format == DESCRIPTOR_FORMAT_ONE {
            declared == served
        } else {
            InterfaceVersion::from_word(declared).is_served_by(InterfaceVersion::from_word(served))
        }
    }
}

/// How long a whole [`INTERFACES`] note is for `count` records: header, owner and descriptor. Every
/// part is a multiple of four, so there is no trailing pad.
///
/// # Examples
///
/// ```
/// use moho_abi::interfaces_note::{descriptor_size_bytes, note_size_bytes};
/// assert_eq!(note_size_bytes(1), 12 + 8 + descriptor_size_bytes(1));
/// ```
pub const fn note_size_bytes(count: usize) -> usize {
    HEADER_BYTES + NAME_FIELD_BYTES + descriptor_size_bytes(count)
}

/// **A whole [`INTERFACES`] note**, what [`carry_interfaces!`](crate::carry_interfaces) places. `N` is
/// [`note_size_bytes`] of the list. The bytes are private, so only [`InterfacesNote::of`] makes one;
/// read them with [`InterfacesNote::as_bytes`].
#[derive(Clone, PartialEq, Eq, Debug)]
#[repr(C, align(4))]
pub struct InterfacesNote<const N: usize>([u8; N]);

impl<const N: usize> InterfacesNote<N> {
    /// The note declaring `list`.
    ///
    /// # Panics
    ///
    /// On an `N` that is not [`note_size_bytes`] of the list, and on everything [`encode_interfaces`]
    /// panics on. In a constant the panic is a compile error.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::interfaces_note::{DeclaredInterface, InterfacesNote, OWNER, note_size_bytes};
    /// const NOTE: InterfacesNote<{ note_size_bytes(1) }> =
    ///     InterfacesNote::of(&[DeclaredInterface { id: 4, version: 7 }]);
    /// assert_eq!(NOTE.as_bytes().len(), note_size_bytes(1));
    /// assert_eq!(&NOTE.as_bytes()[12..12 + OWNER.len()], OWNER);
    /// ```
    pub const fn of(list: &[DeclaredInterface]) -> Self {
        assert!(
            N == note_size_bytes(list.len()),
            "N must be note_size_bytes(list.len())"
        );
        assert!(
            list.len() <= MAXIMUM_INTERFACES,
            "an interface list holds at most 64 entries"
        );
        let descriptor = N - HEADER_BYTES - NAME_FIELD_BYTES;
        let mut out = [0u8; N];
        put4(&mut out, 0, ((OWNER.len() + 1) as u32).to_le_bytes());
        put4(&mut out, 4, (descriptor as u32).to_le_bytes());
        put4(&mut out, 8, INTERFACES.to_le_bytes());
        put4(
            &mut out,
            HEADER_BYTES,
            [OWNER[0], OWNER[1], OWNER[2], OWNER[3]],
        );
        write_descriptor(
            &mut out,
            HEADER_BYTES + NAME_FIELD_BYTES,
            DESCRIPTOR_FORMAT,
            list,
        );
        Self(out)
    }

    /// The note's bytes, as a loader reads them.
    pub const fn as_bytes(&self) -> &[u8; N] {
        &self.0
    }
}

#[cfg(kani)]
mod verification;

#[cfg(test)]
pub(crate) mod tests;
