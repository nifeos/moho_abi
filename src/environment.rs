//! The read-only page that carries a process's time zone (`TZ`), locale (`LANG`) and terminal type
//! (`TERM`), defined once for the program that writes it (a process starter or a test harness) and
//! the start-up code that reads it.
//!
//! The page is inert configuration, so the items below call it the inert-configuration page, and
//! this crate's README calls it the environment page: settings that change how a program formats
//! and shows text, and never what it may run or reach. A value reaches the page only as a member of
//! a closed list in [`domain`], which [`PageBuilder`]'s setters enforce, because once a value is
//! bytes on a page nothing can tell a password from a time zone. The writer finishes the page
//! before any reader maps it, and [`ConfigurationView::read`] checks [`MAGIC`] first, so it refuses
//! a zeroed or foreign frame with a [`ReadError`] before any key is read.
//!
//! Every list member fits its field, and a `const` assertion fails the build when a list grows past
//! it, so the writer never cuts a value short. The reader answers only a member of its key's list,
//! so a page another writer produced cannot hand a program a value outside the closed set.

//! # Layout
//!
//! [`PAGE_CONTENT_BYTES`] (107) bytes, each value a length byte and a fixed field:
//!
//! ```text
//!   0..8      MAGIC, the bytes ENVCONF1
//!   8         TZ length         TIME_ZONE_LENGTH_OFFSET_BYTES
//!   9..49     TZ, 40 at most    TIME_ZONE_OFFSET_BYTES
//!   49        LANG length       LOCALE_LENGTH_OFFSET_BYTES
//!   50..74    LANG, 24 at most  LOCALE_OFFSET_BYTES
//!   74        TERM length       TERMINAL_TYPE_LENGTH_OFFSET_BYTES
//!   75..107   TERM, 32 at most  TERMINAL_TYPE_OFFSET_BYTES
//! ```
//!
//! A length of zero means the key was never set, and the writer leaves every byte past a value zero.
//!
//! # Examples
//!
//! ```
//! use moho_abi::environment::{ConfigurationView, PageBuilder};
//!
//! let page = PageBuilder::new().time_zone("UTC")?.terminal_type("vt100")?.build();
//! let read = ConfigurationView::read(&page)?;
//! assert_eq!(read.time_zone(), Some("UTC"));
//! assert_eq!(read.locale(), None);
//! # Ok::<(), Box<dyn core::error::Error>>(())
//! ```

//! # BUGS
//!
//! - The lists are short, not the Internet Assigned Numbers Authority (IANA), glibc or terminfo
//!   lists, which would be a dependency decision. A zone, locale or terminal type missing from them
//!   enters through a pull request that names the real IANA, glibc or terminfo entry.
//! - A lookup is exact, so a loose spelling such as `utc` or `en_US.utf8` is refused. A caller that
//!   holds one maps it to the list's spelling before it calls a setter.
//!   `KNOWN_LOCALES` spells the codeset `UTF-8`, as glibc's `LANG` does, while `locale -a` prints
//!   `utf8`; nobody has verified whether `setlocale` normalizes the two.

/// The curated, validated domains that each declared key must belong to.
///
/// See the `environment` module's `BUGS` section for what "curated" means here: every value listed
/// is real and checkable, and the lists are short by design rather than by neglect.
pub mod domain {
    /// A non-exhaustive but real subset of IANA timezone identifiers. Grown on demand; see the
    /// `environment` module's `BUGS` section.
    #[doc(alias = "TZ")]
    pub const KNOWN_TIME_ZONES: &[&str] = &[
        "UTC",
        "America/New_York",
        "America/Chicago",
        "America/Denver",
        "America/Los_Angeles",
        "America/Anchorage",
        "America/Sao_Paulo",
        "Europe/London",
        "Europe/Paris",
        "Europe/Berlin",
        "Europe/Moscow",
        "Africa/Cairo",
        "Africa/Johannesburg",
        "Asia/Tokyo",
        "Asia/Shanghai",
        "Asia/Kolkata",
        "Asia/Dubai",
        "Asia/Singapore",
        "Australia/Sydney",
        "Pacific/Auckland",
    ];

    /// A non-exhaustive but real subset of Portable Operating System Interface (POSIX) and glibc locale identifiers.
    #[doc(alias = "LANG")]
    pub const KNOWN_LOCALES: &[&str] = &[
        "C",
        "POSIX",
        "en_US",
        "en_US.UTF-8",
        "en_GB",
        "en_GB.UTF-8",
        "de_DE.UTF-8",
        "fr_FR.UTF-8",
        "es_ES.UTF-8",
        "ja_JP.UTF-8",
        "zh_CN.UTF-8",
        "pt_BR.UTF-8",
    ];

    /// A non-exhaustive but real subset of terminfo terminal type names.
    #[doc(alias = "TERM")]
    pub const KNOWN_TERMINAL_TYPES: &[&str] = &[
        "dumb",
        "vt100",
        "vt220",
        "ansi",
        "linux",
        "xterm",
        "xterm-256color",
        "screen",
        "screen-256color",
        "tmux",
        "tmux-256color",
    ];

    /// Whether `s` is a member of [`KNOWN_TIME_ZONES`].
    pub const fn is_known_time_zone(s: &str) -> bool {
        super::member_matching(KNOWN_TIME_ZONES, s.as_bytes()).is_some()
    }

    /// Whether `s` is a member of [`KNOWN_LOCALES`].
    pub const fn is_known_locale(s: &str) -> bool {
        super::member_matching(KNOWN_LOCALES, s.as_bytes()).is_some()
    }

    /// Whether `s` is a member of [`KNOWN_TERMINAL_TYPES`].
    pub const fn is_known_terminal_type(s: &str) -> bool {
        super::member_matching(KNOWN_TERMINAL_TYPES, s.as_bytes()).is_some()
    }
}

/// The page's first eight bytes, so a reader can tell an assembled config page from a zeroed
/// frame or from somebody else's page. ASCII, ends unpadded at 8 bytes so the ASCII reads
/// straight in a hex dump.
pub const MAGIC: [u8; 8] = *b"ENVCONF1";

/// This interface's version, 1.0: the breaking part in bits 31 to 16, the additions part in bits 15
/// to 0, held at zero, so any change a peer can see raises the breaking part. It covers every
/// number a second party compiles in: the 107-byte layout and its offsets, [`MAGIC`], the three
/// field widths and the three lists of accepted values, since a reader built before a new member
/// reads it as no value. `VERSION` rides on no page, only in the pair a program declares. The
/// magic's last digit is the breaking part, and a reader's check is the magic itself: a break
/// raises both in one change.
pub const VERSION: u32 = 1 << 16;

/// This interface's identity in a program's `INTERFACES` note: 13, naming the inert-configuration
/// page. The number is this interface's for good: no other interface takes it, and a format change
/// is a new version, never a new number. A program declares the pair of this id and
/// [`VERSION`].
pub const INTERFACE_ID: u64 = 13;

/// The most bytes a `TZ` value may occupy. Longer than every entry in [`domain::KNOWN_TIME_ZONES`]
/// today (the longest canonical IANA names run to 30 bytes, and the longest backward link,
/// `America/Argentina/ComodRivadavia`, to 32), so a curated list can grow toward the real database's longer names without a
/// layout change.
#[doc(alias = "TZ")]
pub const MAXIMUM_TIME_ZONE_BYTES: usize = 40;

/// The most bytes a `LANG` value may occupy. Covers every entry in [`domain::KNOWN_LOCALES`] with
/// headroom for a codeset suffix this module does not carry yet (`en_US.ISO8859-1` is 16 bytes).
#[doc(alias = "LANG")]
pub const MAXIMUM_LOCALE_BYTES: usize = 24;

/// The most bytes a `TERM` value may occupy. Covers every entry in [`domain::KNOWN_TERMINAL_TYPES`]
/// (`screen-256color` is the longest at 15) and the longer common terminfo names (such as
/// `screen.xterm-256color`, 21 bytes) with headroom to grow.
#[doc(alias = "TERM")]
pub const MAXIMUM_TERMINAL_TYPE_BYTES: usize = 32;

/// Where [`MAGIC`] starts: byte 0 of the page.
pub const MAGIC_OFFSET_BYTES: usize = 0;
/// Where the length byte of `TZ` sits: byte 8.
pub const TIME_ZONE_LENGTH_OFFSET_BYTES: usize = MAGIC_OFFSET_BYTES + 8;
/// Where the field of `TZ` starts: byte 9, [`MAXIMUM_TIME_ZONE_BYTES`] long.
pub const TIME_ZONE_OFFSET_BYTES: usize = TIME_ZONE_LENGTH_OFFSET_BYTES + 1;
/// Where the length byte of `LANG` sits: byte 49.
pub const LOCALE_LENGTH_OFFSET_BYTES: usize = TIME_ZONE_OFFSET_BYTES + MAXIMUM_TIME_ZONE_BYTES;
/// Where the field of `LANG` starts: byte 50, [`MAXIMUM_LOCALE_BYTES`] long.
pub const LOCALE_OFFSET_BYTES: usize = LOCALE_LENGTH_OFFSET_BYTES + 1;
/// Where the length byte of `TERM` sits: byte 74.
pub const TERMINAL_TYPE_LENGTH_OFFSET_BYTES: usize = LOCALE_OFFSET_BYTES + MAXIMUM_LOCALE_BYTES;
/// Where the field of `TERM` starts: byte 75, [`MAXIMUM_TERMINAL_TYPE_BYTES`] long.
pub const TERMINAL_TYPE_OFFSET_BYTES: usize = TERMINAL_TYPE_LENGTH_OFFSET_BYTES + 1;

/// The whole page's size in bytes: magic, then one length-prefixed field per declared key, 8 + 1 +
/// 40 + 1 + 24 + 1 + 32 = 107 bytes. Well under one frame (4096 bytes), the unit a reader maps it as.
pub const PAGE_CONTENT_BYTES: usize = TERMINAL_TYPE_OFFSET_BYTES + MAXIMUM_TERMINAL_TYPE_BYTES;

/// Why [`PageBuilder`] refused a value: it is not a member of its key's list in [`domain`].
///
/// The writer handles it where it assembles the page, so no value is dropped without a word. The
/// enum is `#[non_exhaustive]`, so a `match` on it needs a wildcard arm.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Error {
    /// The `TZ` value is not in [`domain::KNOWN_TIME_ZONES`].
    UnknownTimeZone,
    /// The `LANG` value is not in [`domain::KNOWN_LOCALES`].
    UnknownLocale,
    /// The `TERM` value is not in [`domain::KNOWN_TERMINAL_TYPES`].
    UnknownTerminalType,
}

/// Assemble an inert-configuration page. Each setter validates against its key's [`domain`]
/// before accepting the value, so a page this type builds can never carry a value outside its
/// key's closed set. A setter takes any `&str` and keeps the list's own `&'static str` member
/// equal to it, so the builder borrows nothing from its caller. A key never given a value stays
/// absent: [`ConfigurationView`] reads it back as `None`, not as an empty string.
///
/// # Examples
///
/// Assembling is validate-then-write; the builder refuses a value outside the domain before it reaches the page:
///
/// ```
/// use moho_abi::environment::{ConfigurationPage, Error, PageBuilder};
///
/// let page = PageBuilder::new()
///     .time_zone("America/Los_Angeles")?
///     .locale("en_US.UTF-8")?
///     .terminal_type("xterm-256color")?
///     .build();
///
/// // SAFETY: `page` is a live buffer of exactly `PAGE_CONTENT_BYTES`, alive for this block.
/// let mapped = unsafe { ConfigurationPage::new(&page) };
/// let read = mapped.view().expect("a page the builder wrote");
/// assert_eq!(read.time_zone(), Some("America/Los_Angeles"));
/// assert_eq!(read.locale(), Some("en_US.UTF-8"));
/// assert_eq!(read.terminal_type(), Some("xterm-256color"));
///
/// // The builder refuses a value outside the domain when it builds the page, not carried through
/// // disguised as configuration.
/// assert_eq!(
///     PageBuilder::new().time_zone("definitely-not-a-timezone"),
///     Err(Error::UnknownTimeZone),
/// );
/// # Ok::<(), Error>(())
/// ```
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct PageBuilder {
    tz: Option<&'static str>,
    lang: Option<&'static str>,
    term: Option<&'static str>,
}

impl PageBuilder {
    /// A builder with every key undeclared.
    pub const fn new() -> Self {
        PageBuilder {
            tz: None,
            lang: None,
            term: None,
        }
    }

    /// Declare `TZ`.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownTimeZone`] when `value` is not a member of [`domain::KNOWN_TIME_ZONES`].
    #[doc(alias = "TZ")]
    pub const fn time_zone(mut self, value: &str) -> Result<Self, Error> {
        match member_matching(domain::KNOWN_TIME_ZONES, value.as_bytes()) {
            Some(member) => {
                self.tz = Some(member);
                Ok(self)
            }
            None => Err(Error::UnknownTimeZone),
        }
    }

    /// Declare `LANG`.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownLocale`] when `value` is not a member of [`domain::KNOWN_LOCALES`].
    #[doc(alias = "LANG")]
    pub const fn locale(mut self, value: &str) -> Result<Self, Error> {
        match member_matching(domain::KNOWN_LOCALES, value.as_bytes()) {
            Some(member) => {
                self.lang = Some(member);
                Ok(self)
            }
            None => Err(Error::UnknownLocale),
        }
    }

    /// Declare `TERM`.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownTerminalType`] when `value` is not a member of [`domain::KNOWN_TERMINAL_TYPES`].
    #[doc(alias = "TERM")]
    pub const fn terminal_type(mut self, value: &str) -> Result<Self, Error> {
        match member_matching(domain::KNOWN_TERMINAL_TYPES, value.as_bytes()) {
            Some(member) => {
                self.term = Some(member);
                Ok(self)
            }
            None => Err(Error::UnknownTerminalType),
        }
    }

    /// Write the declared keys into a fresh page buffer. Bytes for a key never declared stay
    /// zero, which is what [`ConfigurationView`] reads as absent. A `const fn`, so a fixed
    /// configuration builds in a `const`.
    pub const fn build(&self) -> [u8; PAGE_CONTENT_BYTES] {
        let mut page = [0u8; PAGE_CONTENT_BYTES];
        self.build_into(&mut page);
        page
    }

    /// Write the declared keys into `page`, a frame the caller already holds, as [`build`] does
    /// without the copy. Every byte of `page` is written, so whatever it held before is gone.
    ///
    /// [`build`]: Self::build
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::environment::{ConfigurationView, PAGE_CONTENT_BYTES, PageBuilder};
    ///
    /// let mut frame = [0xffu8; PAGE_CONTENT_BYTES];
    /// PageBuilder::new().locale("C")?.build_into(&mut frame);
    /// let read = ConfigurationView::read(&frame)?;
    /// assert_eq!(read.locale(), Some("C"));
    /// assert_eq!(read.time_zone(), None);
    /// # Ok::<(), Box<dyn core::error::Error>>(())
    /// ```
    pub const fn build_into(&self, page: &mut [u8; PAGE_CONTENT_BYTES]) {
        *page = [0u8; PAGE_CONTENT_BYTES];
        write_bytes(page, MAGIC_OFFSET_BYTES, &MAGIC);
        write_field(
            page,
            TIME_ZONE_LENGTH_OFFSET_BYTES,
            TIME_ZONE_OFFSET_BYTES,
            MAXIMUM_TIME_ZONE_BYTES,
            self.tz,
        );
        write_field(
            page,
            LOCALE_LENGTH_OFFSET_BYTES,
            LOCALE_OFFSET_BYTES,
            MAXIMUM_LOCALE_BYTES,
            self.lang,
        );
        write_field(
            page,
            TERMINAL_TYPE_LENGTH_OFFSET_BYTES,
            TERMINAL_TYPE_OFFSET_BYTES,
            MAXIMUM_TERMINAL_TYPE_BYTES,
            self.term,
        );
    }
}

/// The member of `list` whose bytes are exactly `bytes`, or `None`. Recursive rather than a loop,
/// so it runs in a `const`.
const fn member_matching(list: &'static [&'static str], bytes: &[u8]) -> Option<&'static str> {
    match list {
        [] => None,
        [first, rest @ ..] => {
            if same_bytes(first.as_bytes(), bytes) {
                Some(*first)
            } else {
                member_matching(rest, bytes)
            }
        }
    }
}

/// Whether `left` and `right` hold the same bytes, usable in a `const`.
const fn same_bytes(left: &[u8], right: &[u8]) -> bool {
    match (left, right) {
        ([], []) => true,
        ([left_first, left_rest @ ..], [right_first, right_rest @ ..]) => {
            *left_first == *right_first && same_bytes(left_rest, right_rest)
        }
        _ => false,
    }
}

/// Copy `bytes` into `page` from `offset` on.
const fn write_bytes(page: &mut [u8], offset: usize, bytes: &[u8]) {
    let (_, tail) = page.split_at_mut(offset);
    let (field, _) = tail.split_at_mut(bytes.len());
    field.copy_from_slice(bytes);
}

/// Whether every member of `list` fits in `maximum_bytes`, usable in a `const` assertion.
const fn every_member_fits(list: &[&str], maximum_bytes: usize) -> bool {
    let mut index = 0;
    while index < list.len() {
        if list[index].len() > maximum_bytes {
            return false;
        }
        index += 1;
    }
    true
}

const _: () = assert!(
    every_member_fits(domain::KNOWN_TIME_ZONES, MAXIMUM_TIME_ZONE_BYTES),
    "a time zone in KNOWN_TIME_ZONES is longer than MAXIMUM_TIME_ZONE_BYTES"
);
const _: () = assert!(
    every_member_fits(domain::KNOWN_LOCALES, MAXIMUM_LOCALE_BYTES),
    "a locale in KNOWN_LOCALES is longer than MAXIMUM_LOCALE_BYTES"
);
const _: () = assert!(
    every_member_fits(domain::KNOWN_TERMINAL_TYPES, MAXIMUM_TERMINAL_TYPE_BYTES),
    "a terminal type in KNOWN_TERMINAL_TYPES is longer than MAXIMUM_TERMINAL_TYPE_BYTES"
);

/// Write one length-prefixed field. A value longer than `maximum_bytes` is a defect in a domain
/// list, which the `const` assertion above refuses to compile, so this asserts instead of cutting
/// a real value short.
const fn write_field(
    page: &mut [u8],
    length_offset: usize,
    value_offset: usize,
    maximum_bytes: usize,
    value: Option<&str>,
) {
    let Some(value) = value else { return };
    let bytes = value.as_bytes();
    assert!(bytes.len() <= maximum_bytes);
    let n = bytes.len();
    page[length_offset] = n as u8;
    write_bytes(page, value_offset, bytes);
}

/// The bytes of one length-prefixed field. `None` for a zero length (the key was never declared)
/// or for a length past the field's maximum, which [`write_field`] never writes: the bytes beyond the
/// field belong to the next field or lie off the page, and a foreign or corrupt page might claim
/// them. Never panics, whatever the page and the length byte hold.
fn field_bytes(
    page: &[u8],
    length_offset: usize,
    value_offset: usize,
    maximum_bytes: usize,
) -> Option<&[u8]> {
    let n = *page.get(length_offset)? as usize;
    if n == 0 || n > maximum_bytes {
        return None;
    }
    page.get(value_offset..value_offset.checked_add(n)?)
}

/// The member of `list` that one length-prefixed field holds, or `None` when [`field_bytes`] is
/// `None` or when the field's bytes are not exactly a member. The caller has checked the magic.
/// The answer is the list's own string, so a reader never holds bytes the page supplied, and no
/// UTF-8 decoding is needed: a member is valid UTF-8, and two strings are equal exactly when their
/// bytes are.
fn member_on_page(
    page: &[u8; PAGE_CONTENT_BYTES],
    length_offset: usize,
    value_offset: usize,
    maximum_bytes: usize,
    list: &'static [&'static str],
) -> Option<&'static str> {
    let bytes = field_bytes(page, length_offset, value_offset, maximum_bytes)?;
    list.iter()
        .copied()
        .find(|member| holds_exactly(bytes, member))
}

/// Whether `bytes` are exactly `member`'s bytes. The comparison runs over `member`'s length, which
/// the list fixes, and never over a length the page supplies.
fn holds_exactly(bytes: &[u8], member: &str) -> bool {
    bytes.len() == member.len() && bytes.get(..member.len()) == Some(member.as_bytes())
}

/// **The inert-configuration page, read from bytes the caller already holds.** The safe reader: a
/// host program, a test or a reader that has copied the page reads it through this, and never
/// writes `unsafe`. [`read`](Self::read) checks the magic once, and each accessor answers `None`
/// only for a key the page does not carry.
///
/// # Examples
///
/// ```
/// use moho_abi::environment::{ConfigurationView, PAGE_CONTENT_BYTES, PageBuilder, ReadError};
///
/// let page = PageBuilder::new().time_zone("UTC")?.build();
/// let read = ConfigurationView::read(&page)?;
/// assert_eq!(read.time_zone(), Some("UTC"));
/// assert_eq!(read.locale(), None);
///
/// let zeroed = [0u8; PAGE_CONTENT_BYTES];
/// assert_eq!(ConfigurationView::read(&zeroed), Err(ReadError::ForeignMagic));
///
/// // A whole frame reads as well, through `TryFrom`.
/// let mut frame = [0u8; 4096];
/// frame[..PAGE_CONTENT_BYTES].copy_from_slice(&page);
/// assert_eq!(ConfigurationView::try_from(&frame[..])?.time_zone(), Some("UTC"));
/// # Ok::<(), Box<dyn core::error::Error>>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConfigurationView<'a> {
    page: &'a [u8; PAGE_CONTENT_BYTES],
}

impl<'a> ConfigurationView<'a> {
    /// Read the page held in `page`, refusing a page that does not start with [`MAGIC`].
    ///
    /// # Errors
    ///
    /// [`ReadError::OtherVersion`] when the first seven bytes are the magic's and the eighth, the
    /// version digit, is not, and [`ReadError::ForeignMagic`] for any other start, a zeroed frame
    /// included.
    pub const fn read(page: &'a [u8; PAGE_CONTENT_BYTES]) -> Result<Self, ReadError> {
        let (_, from_magic) = page.split_at(MAGIC_OFFSET_BYTES);
        let Some(found) = from_magic.first_chunk::<8>() else {
            return Err(ReadError::ForeignMagic);
        };
        // The first seven bytes name the contract and the eighth is its version digit.
        if u64::from_be_bytes(*found) >> 8 != u64::from_be_bytes(MAGIC) >> 8 {
            return Err(ReadError::ForeignMagic);
        }
        let digit = found[7];
        if digit != MAGIC[7] {
            return Err(ReadError::OtherVersion { digit });
        }
        Ok(ConfigurationView { page })
    }

    /// `TZ`, or `None` if `TZ` was never declared onto the page or its bytes are not a member of
    /// [`domain::KNOWN_TIME_ZONES`]. A reader never sees a value outside
    /// that set, whoever wrote the page.
    #[doc(alias = "TZ")]
    pub fn time_zone(&self) -> Option<&'static str> {
        member_on_page(
            self.page,
            TIME_ZONE_LENGTH_OFFSET_BYTES,
            TIME_ZONE_OFFSET_BYTES,
            MAXIMUM_TIME_ZONE_BYTES,
            domain::KNOWN_TIME_ZONES,
        )
    }

    /// `LANG`, or `None` for the same reasons [`time_zone`](Self::time_zone) can be `None`, with
    /// [`domain::KNOWN_LOCALES`] as the set.
    #[doc(alias = "LANG")]
    pub fn locale(&self) -> Option<&'static str> {
        member_on_page(
            self.page,
            LOCALE_LENGTH_OFFSET_BYTES,
            LOCALE_OFFSET_BYTES,
            MAXIMUM_LOCALE_BYTES,
            domain::KNOWN_LOCALES,
        )
    }

    /// `TERM`, or `None` for the same reasons [`time_zone`](Self::time_zone) can be `None`, with
    /// [`domain::KNOWN_TERMINAL_TYPES`] as the set.
    #[doc(alias = "TERM")]
    pub fn terminal_type(&self) -> Option<&'static str> {
        member_on_page(
            self.page,
            TERMINAL_TYPE_LENGTH_OFFSET_BYTES,
            TERMINAL_TYPE_OFFSET_BYTES,
            MAXIMUM_TERMINAL_TYPE_BYTES,
            domain::KNOWN_TERMINAL_TYPES,
        )
    }
}

/// Reads the first [`PAGE_CONTENT_BYTES`] bytes of a slice, such as a whole frame, as
/// [`ConfigurationView::read`] does.
///
/// # Errors
///
/// [`ReadError::TooShort`] for a slice shorter than [`PAGE_CONTENT_BYTES`], and otherwise what
/// [`ConfigurationView::read`] refuses.
impl<'a> TryFrom<&'a [u8]> for ConfigurationView<'a> {
    type Error = ReadError;

    fn try_from(bytes: &'a [u8]) -> Result<Self, ReadError> {
        match bytes.first_chunk::<PAGE_CONTENT_BYTES>() {
            Some(page) => ConfigurationView::read(page),
            None => Err(ReadError::TooShort {
                length_bytes: bytes.len(),
            }),
        }
    }
}

/// Why [`ConfigurationView::read`] refused a page.
///
/// The enum is `#[non_exhaustive]`, so a `match` on it needs a wildcard arm.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum ReadError {
    /// The page does not start with the bytes of [`MAGIC`]: a zeroed frame, or another
    /// interface's page.
    ForeignMagic,
    /// The page starts with [`MAGIC`] but for its version digit, `digit`: a page of another
    /// version of this interface, which this module does not read.
    #[non_exhaustive]
    OtherVersion {
        /// The page's eighth byte, where [`MAGIC`] holds this version's digit.
        digit: u8,
    },
    /// The slice is shorter than [`PAGE_CONTENT_BYTES`].
    #[non_exhaustive]
    TooShort {
        /// The slice's length in bytes.
        length_bytes: usize,
    },
}

impl core::fmt::Display for ReadError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ReadError::ForeignMagic => {
                formatter.write_str("the page does not start with the magic ENVCONF1")
            }
            ReadError::OtherVersion { digit } => write!(
                formatter,
                "the page is version {} of the configuration page, not {}",
                char::from(*digit).escape_default(),
                char::from(MAGIC[7])
            ),
            ReadError::TooShort { length_bytes } => write!(
                formatter,
                "the slice holds {length_bytes} bytes, fewer than the page's {PAGE_CONTENT_BYTES}"
            ),
        }
    }
}

impl core::error::Error for ReadError {}

/// **The inert-configuration page**, as seen through one process's read-only mapping of it. The
/// page has exactly one writer, which finishes before any reader maps it. It exists for a reader
/// that holds a pointer rather than bytes, and [`view`](Self::view) reads it as
/// [`ConfigurationView`].
///
/// # Examples
///
/// An undeclared key reads as absent, and an unassembled frame as no page at all:
///
/// ```
/// use moho_abi::environment::{ConfigurationPage, PAGE_CONTENT_BYTES, PageBuilder, ReadError};
///
/// let page = PageBuilder::new().time_zone("UTC")?.build(); // LANG and TERM left undeclared
/// // SAFETY: `page` is a live buffer of exactly `PAGE_CONTENT_BYTES`, alive for this block.
/// let mapped = unsafe { ConfigurationPage::new(&page) };
/// let read = mapped.view()?;
/// assert_eq!(read.time_zone(), Some("UTC"));
/// assert_eq!(read.locale(), None);
/// assert_eq!(read.terminal_type(), None);
///
/// let zeroed = [0u8; PAGE_CONTENT_BYTES];
/// // SAFETY: as above.
/// let nothing = unsafe { ConfigurationPage::new(&zeroed) };
/// assert_eq!(nothing.view(), Err(ReadError::ForeignMagic));
/// # Ok::<(), Box<dyn core::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConfigurationPage {
    base: *const [u8; PAGE_CONTENT_BYTES],
}

// SAFETY: the whole point of the page is that the process that assembled it and the process
// that reads it are different address spaces; every access is a plain read of immutable bytes
// (see the module docs), so there is no mutable aliasing to protect against.
unsafe impl Send for ConfigurationPage {}
// SAFETY: as `Send` above.
unsafe impl Sync for ConfigurationPage {}

impl ConfigurationPage {
    /// Name the configuration page mapped at `virtual_address`.
    ///
    /// # Safety
    ///
    /// `virtual_address` must point to [`PAGE_CONTENT_BYTES`] mapped bytes (an assembled page, or
    /// a zeroed frame, which [`view`](Self::view) refuses), and they must stay mapped and unwritten
    /// by this process for as long as the caller uses this value. A page mapped read-only meets the
    /// last condition by construction.
    pub const unsafe fn new(virtual_address: *const [u8; PAGE_CONTENT_BYTES]) -> Self {
        ConfigurationPage {
            base: virtual_address,
        }
    }

    /// The mapped bytes, read through [`ConfigurationView::read`].
    ///
    /// # Errors
    ///
    /// What [`ConfigurationView::read`] refuses.
    pub fn view(&self) -> Result<ConfigurationView<'_>, ReadError> {
        // SAFETY: `new`'s contract: `base` names `PAGE_CONTENT_BYTES` mapped, stable bytes, and an
        // array of bytes has an alignment of one.
        ConfigurationView::read(unsafe { &*self.base })
    }
}

/// Prints the three answers, not the page's bytes.
impl core::fmt::Debug for ConfigurationView<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("ConfigurationView")
            .field("time_zone", &self.time_zone())
            .field("locale", &self.locale())
            .field("terminal_type", &self.terminal_type())
            .finish()
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Error::UnknownTimeZone => "TZ is not a member of KNOWN_TIME_ZONES",
            Error::UnknownLocale => "LANG is not a member of KNOWN_LOCALES",
            Error::UnknownTerminalType => "TERM is not a member of KNOWN_TERMINAL_TYPES",
        })
    }
}

impl core::error::Error for Error {}

#[cfg(kani)]
mod verification;

#[cfg(test)]
pub(crate) mod tests;
