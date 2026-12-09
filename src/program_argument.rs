//! **The argument page.** One definition of the read-only page that carries a program's argv as
//! plain bytes, shared by whoever assembles it (a shell, a test harness) and the runtime that reads
//! it, so the writer and the reader cannot drift on the layout.
//!
//! **A program written by somebody else hears its arguments as bytes, and the bytes carry no
//! authority.** Whether `rg foo src` may read `src` is decided by the access the line granted and
//! the program's own manifest, so nothing on this page is validated for meaning. The page is
//! length-prefixed, not delimited, so any byte (a zero byte, a newline, `0xff`) may appear in an argument.
//! It holds `argv[0]` too, since programs such as `ripgrep` skip the first element and `clap` treats
//! it as the program's name. It is one page because an argument line that does not fit one frame is
//! refused whole rather than truncated.
//!
//! # The layout
//! ```text
//!   offset  size  field
//!   0       8     MAGIC, b"PROGARG2"
//!   8       4     count, little-endian u32: how many arguments
//!   12      4     total, little-endian u32: how many bytes of records follow
//!   16      ...   count records, each a little-endian u32 length and then that many bytes
//! ```
//! Any byte may appear in a record, nothing past the records is read, and an argument whose record
//! does not fit what is left of [`MAXIMUM_RECORDS_BYTES`] is refused ([`BuildPageError::TooLong`]).
//! The builder then stays refused, and [`PageBuilder::finish`] writes no header, so the line is
//! refused whole and never reaches the program in part.
//!
//! A page may hold no arguments at all: [`PageBuilder::finish`] with no [`PageBuilder::push`]
//! writes a valid page of zero arguments, so a reader must expect an empty argv, with no `argv[0]`.
//!
//! # Identity
//!
//! The page is its own interface inside this crate: [`INTERFACE_ID`] 18 and [`VERSION`] 2.0 name
//! it in a program's `INTERFACES` note, apart from the system call surface. The crate's own
//! [`VERSION`](crate::VERSION) does not cover this module, and a change here moves this module's
//! [`VERSION`] and not the crate's.

//! # Examples
//!
//! A spawner writes the page, and the program's runtime reads it back:
//!
//! ```
//! use moho_abi::program_argument::{ArgumentPage, PAGE_BYTES, PageBuilder};
//!
//! # fn main() -> Result<(), Box<dyn core::error::Error>> {
//! let mut page = [0u8; PAGE_BYTES];
//! let mut builder = PageBuilder::new(&mut page);
//! for argument in [&b"rg"[..], b"ab\xffcd", b"src"] {
//!     builder.push(argument)?;
//! }
//! assert_eq!(builder.finish()?, 3);
//!
//! let arguments: Vec<&[u8]> = ArgumentPage::parse(&page)?.iter().collect();
//! assert_eq!(arguments, [&b"rg"[..], b"ab\xffcd", b"src"]);
//! # Ok(())
//! # }
//! ```

//! # A page that does not parse is refused
//!
//! [`MAGIC`] is checked first, and then every length against what is left. A zeroed frame, a page
//! belonging to something else, a page of another version, or a count that disagrees with the
//! records is refused with a [`ParseError`] that names the failed check, never read as a partial
//! argv: a program that sees half its arguments would act on a line nobody typed. That holds for
//! damage to any one field. The layout has no checksum, so a header whose `count` and `total` both
//! describe a prefix of the records is a shorter, consistent argv and reads as one (see BUGS below).

//! # Versions
//!
//! - 2, 2026-11-22 (UTC): the magic became the page's name and the version's digit. The fields
//!   after it did not move. A reader migrates by comparing the new magic. A reader built for
//!   version 1 refuses the new magic and reads no arguments, so the writer and every reader move
//!   in one change.
//! - 1: the layout above, under an unnumbered magic.

//! # BUGS
//!
//! - A secret on a command line is plain bytes on this page. The layout accepts that cost, because
//!   the argument line is what the program was asked to run.
//! - Damage to two header fields at once can read as a shorter argv. A `count` and a `total` that
//!   both describe a prefix of the records parse as exactly that prefix, since nothing in the
//!   layout can tell a consistently shortened line from a typed one. The page has one writer and
//!   maps read-only, so this is a property of the format under corruption and not an attack
//!   surface; a checksum would be a wire-format change.
//! - The environment does not ride on this page.

/// The page this layout fills. One frame.
pub const PAGE_BYTES: usize = 4096;

/// The header: [`MAGIC`], the count and the total.
pub const HEADER_BYTES: usize = 16;

/// The bytes of records one page holds, each argument's four-byte length prefix included.
pub const MAXIMUM_RECORDS_BYTES: usize = PAGE_BYTES - HEADER_BYTES;

/// The bytes one argument of `argument_length_bytes` bytes takes in the records: its four-byte length
/// prefix and then the bytes. A line fits the page when the sum of these over its arguments is at
/// most [`MAXIMUM_RECORDS_BYTES`], so a caller that checks a line before it has a page counts with
/// this function and not with a copy of the prefix width.
///
/// # Examples
///
/// ```
/// use moho_abi::program_argument::{MAXIMUM_RECORDS_BYTES, record_size_bytes};
///
/// let line = [&b"rg"[..], b"pattern", b"src"];
/// let needed: usize = line.iter().map(|argument| record_size_bytes(argument.len())).sum();
/// assert_eq!(needed, 6 + 11 + 7);
/// assert!(needed <= MAXIMUM_RECORDS_BYTES);
/// ```
#[must_use]
pub const fn record_size_bytes(argument_length_bytes: usize) -> usize {
    LENGTH_PREFIX_BYTES + argument_length_bytes
}

/// The width of the length that starts each record.
const LENGTH_PREFIX_BYTES: usize = 4;

// The header stores the record total in a `u32`, and every length in one, so the page must be small
// enough that no stored number truncates.
const _: () = assert!(MAXIMUM_RECORDS_BYTES <= u32::MAX as usize);

/// The first eight bytes of an assembled page: the page's name and then the digit of its
/// [`VERSION`], so a reader that meets a later layout refuses it at the first comparison.
pub const MAGIC: [u8; 8] = *b"PROGARG2";

// The magic's last byte is the digit of the version's breaking part, so the two cannot drift apart.
#[allow(clippy::cast_possible_truncation)]
const _: () = assert!(VERSION >> 16 <= 9 && MAGIC[7] == b'0' + (VERSION >> 16) as u8);

/// This interface's version, 2.0: the breaking part in bits 31 to 16, the additions part in bits 15
/// to 0, held at zero, so any change a peer can see raises the breaking part. It covers every number
/// a second party compiles in: [`PAGE_BYTES`], the header's three fields and their order, the
/// record format and [`MAGIC`]. `VERSION` rides on no page, only in the pair a program declares;
/// the page carries the breaking part as the digit that ends [`MAGIC`]. A break raises the
/// breaking part and the digit in one change. The digit has room up to 9, and the assertion beside
/// [`MAGIC`] refuses to compile past it, so a tenth layout re-mints the magic's name as well.
pub const VERSION: u32 = 2 << 16;

/// This interface's identity in a program's `INTERFACES` note: 18, naming the argument page. The
/// number is this interface's for good: no other interface takes it, and a format change is a new
/// version, never a new number. A program declares the pair of this id and [`VERSION`].
pub const INTERFACE_ID: u64 = 18;

/// Why [`PageBuilder`] refused to write a page.
///
/// The name `BuildPageError` and the names of its fields are provisional.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BuildPageError {
    /// The argument does not fit in what is left of the page. The line is too long to run, and
    /// nothing is truncated to make it fit.
    #[non_exhaustive]
    TooLong {
        /// The bytes the argument's record needs: its [`record_size_bytes`].
        record_size_bytes: usize,
        /// The bytes of records the page had left: [`PageBuilder::remaining_bytes`].
        remaining_bytes: usize,
    },
}

impl core::fmt::Display for BuildPageError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::TooLong {
                record_size_bytes,
                remaining_bytes,
            } => write!(
                formatter,
                "an argument record of {record_size_bytes} bytes does not fit the {remaining_bytes} \
                 bytes left on the argument page"
            ),
        }
    }
}

impl core::error::Error for BuildPageError {}

/// Why [`ArgumentPage::parse`] refused a page. Each variant names the first check the page failed.
///
/// The name `ParseError` and the names of its variants and fields are provisional.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ParseError {
    /// The page does not start with this contract's name: a zeroed frame, or a page that belongs
    /// to something else.
    ForeignMagic,
    /// The page starts with this contract's name and another version's digit: a writer built for
    /// another layout.
    #[non_exhaustive]
    OtherVersion {
        /// The digit the page carries where [`MAGIC`] ends in its own.
        digit: u8,
    },
    /// The header's total is more than the page has room for after the header.
    #[non_exhaustive]
    TotalPastPage {
        /// The total of record bytes the header states.
        total: u32,
    },
    /// A record's length runs past the total the header states.
    #[non_exhaustive]
    RecordOverruns {
        /// Where the record starts, in bytes from the start of the page.
        offset: usize,
    },
    /// The records number other than the header's count.
    #[non_exhaustive]
    CountDisagrees {
        /// The count the header states.
        count: u32,
        /// The records the total holds.
        records: u32,
    },
}

impl core::fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ForeignMagic => formatter.write_str("the page is not an argument page"),
            Self::OtherVersion { digit } => write!(
                formatter,
                "the argument page is of version digit {}, not {}",
                digit.escape_ascii(),
                MAGIC[7].escape_ascii()
            ),
            Self::TotalPastPage { total } => write!(
                formatter,
                "the argument page states {total} bytes of records, more than it has room for"
            ),
            Self::RecordOverruns { offset } => write!(
                formatter,
                "the argument record at byte {offset} runs past the stated total"
            ),
            Self::CountDisagrees { count, records } => write!(
                formatter,
                "the argument page states {count} arguments and holds {records}"
            ),
        }
    }
}

impl core::error::Error for ParseError {}

/// Assembles one argument page, in place.
///
/// It writes into a page the caller owns rather than returning one, because the one real caller
/// (the shell) writes straight into the frame it is about to send and has no stack to spare for a
/// second 4 KiB copy. Nothing is valid until [`PageBuilder::finish`] writes the header: a page
/// abandoned half-built reads as no page. Once one argument is refused, the builder is refused:
/// every later [`PageBuilder::push`] and [`PageBuilder::finish`] answer that refusal, and no header
/// is written, so a line that does not fit never reaches the program in part. [`write_page`] does
/// the same in one call. [`PageBuilder::finish`] also zeros every byte from the end of the last
/// record to the end of the page, so a page reused for a shorter line holds nothing of the longer
/// line before it.
///
/// # Examples
///
/// ```
/// use moho_abi::program_argument::{ArgumentPage, PAGE_BYTES, PageBuilder};
///
/// # fn main() -> Result<(), Box<dyn core::error::Error>> {
/// let mut page = [0u8; PAGE_BYTES];
/// let mut b = PageBuilder::new(&mut page);
/// for argument in [&b"rg"[..], b"ab\xffcd", b"src"] {
///     b.push(argument)?;
/// }
/// b.finish()?;
/// let arguments: Vec<&[u8]> = ArgumentPage::parse(&page)?.iter().collect();
/// assert_eq!(arguments, [&b"rg"[..], b"ab\xffcd", b"src"]);
/// # Ok(())
/// # }
/// ```
pub struct PageBuilder<'p> {
    page: &'p mut [u8; PAGE_BYTES],
    count: u32,
    used: usize,
    refused: Option<BuildPageError>,
}

impl core::fmt::Debug for PageBuilder<'_> {
    /// The counts and the refusal only, since the page itself is 4 KiB of bytes.
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("PageBuilder")
            .field("count", &self.count)
            .field("used", &self.used)
            .field("refused", &self.refused)
            .finish_non_exhaustive()
    }
}

impl<'p> PageBuilder<'p> {
    /// An empty argv, written over `page`. The magic is cleared first, so the page is not a valid
    /// argv again until [`Self::finish`].
    #[must_use]
    pub fn new(page: &'p mut [u8; PAGE_BYTES]) -> Self {
        page[..HEADER_BYTES].fill(0);
        PageBuilder {
            page,
            count: 0,
            used: 0,
            refused: None,
        }
    }

    /// Append one argument, or refuse it if the page cannot hold it. A refusal marks the builder,
    /// so the line it was building cannot be finished.
    ///
    /// # Errors
    ///
    /// [`BuildPageError::TooLong`] when the argument's record is longer than
    /// [`Self::remaining_bytes`], with both byte counts. The page and the count are left as they
    /// were. Once the builder has refused one argument, it answers that refusal again and writes
    /// nothing.
    pub fn push(&mut self, argument: &[u8]) -> Result<(), BuildPageError> {
        if let Some(refusal) = self.refused {
            return Err(refusal);
        }
        let need = record_size_bytes(argument.len());
        if need > self.remaining_bytes() {
            let too_long = BuildPageError::TooLong {
                record_size_bytes: need,
                remaining_bytes: self.remaining_bytes(),
            };
            self.refused = Some(too_long);
            return Err(too_long);
        }
        // `need` fits the page, which the assertion above keeps inside a `u32`.
        #[allow(clippy::cast_possible_truncation)]
        let length = argument.len() as u32;
        let at = HEADER_BYTES + self.used;
        self.page[at..at + LENGTH_PREFIX_BYTES].copy_from_slice(&length.to_le_bytes());
        self.page[at + LENGTH_PREFIX_BYTES..at + need].copy_from_slice(argument);
        self.used += need;
        self.count += 1;
        Ok(())
    }

    /// How many bytes of records the page still has room for, so an argument fits when its
    /// [`record_size_bytes`] are no more than this.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::program_argument::{MAXIMUM_RECORDS_BYTES, PAGE_BYTES, PageBuilder, record_size_bytes};
    ///
    /// # fn main() -> Result<(), Box<dyn core::error::Error>> {
    /// let mut page = [0u8; PAGE_BYTES];
    /// let mut builder = PageBuilder::new(&mut page);
    /// builder.push(b"rg")?;
    /// assert_eq!(builder.remaining_bytes(), MAXIMUM_RECORDS_BYTES - record_size_bytes(2));
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub const fn remaining_bytes(&self) -> usize {
        MAXIMUM_RECORDS_BYTES - self.used
    }

    /// Write the header, which is what makes the page an argv, and zero every byte from the end of
    /// the last record to the end of the page. Returns the count of arguments.
    ///
    /// # Errors
    ///
    /// The refusal of the first argument [`Self::push`] refused, if any. The header is then not
    /// written, and the page reads as no page.
    // The count is a convenience: a caller that has been counting its own pushes ignores it.
    #[allow(clippy::must_use_candidate)]
    pub fn finish(self) -> Result<usize, BuildPageError> {
        if let Some(refusal) = self.refused {
            return Err(refusal);
        }
        // `used` never passes `MAXIMUM_RECORDS_BYTES`, which the assertion above keeps inside a `u32`.
        #[allow(clippy::cast_possible_truncation)]
        let total = self.used as u32;
        // Past the records, the page holds zeros and nothing of an earlier line.
        self.page[HEADER_BYTES + self.used..].fill(0);
        self.page[8..12].copy_from_slice(&self.count.to_le_bytes());
        self.page[12..16].copy_from_slice(&total.to_le_bytes());
        self.page[..8].copy_from_slice(&MAGIC);
        Ok(self.count as usize)
    }
}

/// Write `arguments` over `page` as one argument page, in one call, and return their count. The
/// line is written whole or refused whole.
///
/// The name is provisional.
///
/// # Errors
///
/// [`BuildPageError::TooLong`] for the first argument that does not fit. The page then holds no
/// header, so it reads as no page and no part of the line reaches a reader.
///
/// # Examples
///
/// ```
/// use moho_abi::program_argument::{ArgumentPage, PAGE_BYTES, write_page};
///
/// # fn main() -> Result<(), Box<dyn core::error::Error>> {
/// let mut page = [0u8; PAGE_BYTES];
/// assert_eq!(write_page(&mut page, ["rg", "pattern", "src"])?, 3);
/// assert_eq!(ArgumentPage::parse(&page)?.get(1), Some(&b"pattern"[..]));
///
/// // A line too long for the page leaves no page at all.
/// assert!(write_page(&mut page, ["rg", &"x".repeat(PAGE_BYTES)]).is_err());
/// assert!(ArgumentPage::parse(&page).is_err());
/// # Ok(())
/// # }
/// ```
pub fn write_page<A: AsRef<[u8]>>(
    page: &mut [u8; PAGE_BYTES],
    arguments: impl IntoIterator<Item = A>,
) -> Result<usize, BuildPageError> {
    let mut builder = PageBuilder::new(page);
    for argument in arguments {
        builder.push(argument.as_ref())?;
    }
    builder.finish()
}

/// Whether `arguments` fit one page, so a caller can check a line before it has a page to write.
///
/// The name is provisional.
///
/// # Examples
///
/// ```
/// use moho_abi::program_argument::{MAXIMUM_RECORDS_BYTES, line_fits};
///
/// assert!(line_fits(["rg", "pattern", "src"]));
/// assert!(!line_fits([vec![0u8; MAXIMUM_RECORDS_BYTES]]));
/// ```
#[must_use]
pub fn line_fits<A: AsRef<[u8]>>(arguments: impl IntoIterator<Item = A>) -> bool {
    let mut needed: usize = 0;
    for argument in arguments {
        // The sum stops at the first argument past the page, so it never nears `usize::MAX`.
        needed += record_size_bytes(argument.as_ref().len());
        if needed > MAXIMUM_RECORDS_BYTES {
            return false;
        }
    }
    true
}

/// A parsed argument page: an argv that has already been checked whole.
///
/// Two pages are equal when they hold the same arguments in the same order, and the default is
/// [`ArgumentPage::EMPTY`]. Its `Debug` lists the arguments as escaped byte strings.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArgumentPage<'a> {
    records: &'a [u8],
    count: u32,
}

impl Default for ArgumentPage<'_> {
    fn default() -> Self {
        ArgumentPage::EMPTY
    }
}

impl core::fmt::Debug for ArgumentPage<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("ArgumentPage ")?;
        formatter
            .debug_list()
            .entries(self.iter().map(EscapedBytes))
            .finish()
    }
}

/// One argument, printed as a quoted byte string with every byte outside printable ASCII escaped.
struct EscapedBytes<'a>(&'a [u8]);

impl core::fmt::Debug for EscapedBytes<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "\"{}\"", self.0.escape_ascii())
    }
}

impl<'a> IntoIterator for ArgumentPage<'a> {
    type Item = &'a [u8];
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

impl<'a> IntoIterator for &ArgumentPage<'a> {
    type Item = &'a [u8];
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

impl<'a> ArgumentPage<'a> {
    /// No arguments.
    pub const EMPTY: ArgumentPage<'static> = ArgumentPage {
        records: &[],
        count: 0,
    };

    /// Read `page`, checked whole.
    ///
    /// # Errors
    ///
    /// A [`ParseError`] naming the first check the page failed: see the module's documentation for
    /// why a partial argv is never returned.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::program_argument::{ArgumentPage, PAGE_BYTES, PageBuilder, ParseError};
    ///
    /// # fn main() -> Result<(), Box<dyn core::error::Error>> {
    /// let mut page = [0u8; PAGE_BYTES];
    /// let mut builder = PageBuilder::new(&mut page);
    /// builder.push(b"ls")?;
    /// builder.finish()?;
    /// assert_eq!(ArgumentPage::parse(&page)?.len(), 1);
    ///
    /// // A zeroed frame is no page.
    /// assert_eq!(ArgumentPage::parse(&[0u8; PAGE_BYTES]), Err(ParseError::ForeignMagic));
    /// # Ok(())
    /// # }
    /// ```
    pub fn parse(page: &'a [u8; PAGE_BYTES]) -> Result<Self, ParseError> {
        Self::check(page)
    }

    /// The checks of [`Self::parse`], over a slice no longer than a page, so a proof can run them
    /// over a page shorter than 4 KiB.
    fn check(page: &'a [u8]) -> Result<Self, ParseError> {
        let Some((header, after)) = page.split_first_chunk::<HEADER_BYTES>() else {
            return Err(ParseError::ForeignMagic);
        };
        if header[..7] != MAGIC[..7] {
            return Err(ParseError::ForeignMagic);
        }
        if header[7] != MAGIC[7] {
            return Err(ParseError::OtherVersion { digit: header[7] });
        }
        let count = u32::from_le_bytes([header[8], header[9], header[10], header[11]]);
        let total = u32::from_le_bytes([header[12], header[13], header[14], header[15]]);
        let Some(records) = after.get(..total as usize) else {
            return Err(ParseError::TotalPastPage { total });
        };
        // Walk every record now, so the iterator below can never meet a length that overruns. The
        // walk runs until the records are used up, so its bound is the slice (each record takes at
        // least four bytes) and not a count the page chose, and the number walked must then equal
        // the count the header states.
        let mut rest = records;
        let mut walked: u32 = 0;
        while !rest.is_empty() {
            let Some((_, tail)) = split_record(rest) else {
                return Err(ParseError::RecordOverruns {
                    offset: HEADER_BYTES + (records.len() - rest.len()),
                });
            };
            rest = tail;
            walked += 1;
        }
        if walked != count {
            return Err(ParseError::CountDisagrees {
                count,
                records: walked,
            });
        }
        Ok(ArgumentPage { records, count })
    }

    /// Read the page `page` points at, checked whole as [`Self::parse`] checks it.
    ///
    /// The name is provisional.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`].
    ///
    /// # Safety
    ///
    /// `page` must point at [`PAGE_BYTES`] of readable memory that stays mapped and unwritten for
    /// `'a`. The loader maps this page read-only and nothing writes it after assembly.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::program_argument::{ArgumentPage, PAGE_BYTES, write_page};
    ///
    /// # fn main() -> Result<(), Box<dyn core::error::Error>> {
    /// let mut page = [0u8; PAGE_BYTES];
    /// write_page(&mut page, ["ls"])?;
    ///
    /// // SAFETY: `page` is a live array of `PAGE_BYTES`, readable and unwritten while `arguments`
    /// // is used.
    /// let arguments = unsafe { ArgumentPage::from_pointer(&raw const page)? };
    /// assert_eq!(arguments.first(), Some(&b"ls"[..]));
    /// # Ok(())
    /// # }
    /// ```
    pub unsafe fn from_pointer(page: *const [u8; PAGE_BYTES]) -> Result<Self, ParseError> {
        // SAFETY: the caller's contract, exactly.
        Self::parse(unsafe { &*page })
    }

    /// How many arguments.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.count as usize
    }

    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The arguments, in order. `for argument in page` and `for argument in &page` iterate the
    /// same way.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::program_argument::{ArgumentPage, PAGE_BYTES, PageBuilder};
    ///
    /// # fn main() -> Result<(), Box<dyn core::error::Error>> {
    /// let mut page = [0u8; PAGE_BYTES];
    /// let mut builder = PageBuilder::new(&mut page);
    /// for argument in [&b"rg"[..], b"src"] {
    ///     builder.push(argument)?;
    /// }
    /// builder.finish()?;
    ///
    /// let arguments = ArgumentPage::parse(&page)?;
    /// let mut lengths = arguments.iter().map(<[u8]>::len);
    /// assert_eq!(lengths.next(), Some(2));
    /// assert_eq!(lengths.next(), Some(3));
    /// assert_eq!(lengths.next(), None);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn iter(&self) -> Iter<'a> {
        Iter {
            rest: self.records,
            left: self.count,
        }
    }

    /// The first argument, `argv[0]` by convention, or `None` on a page of no arguments.
    ///
    /// The name is provisional.
    #[must_use]
    pub fn first(&self) -> Option<&'a [u8]> {
        self.iter().next()
    }

    /// The argument at `index`, counting from 0, or `None` past the last one.
    ///
    /// The layout stores lengths and no offsets, so this walks the records before `index`: its
    /// cost grows with `index`, and a caller that reads every argument uses [`Self::iter`].
    ///
    /// The name is provisional.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::program_argument::{ArgumentPage, PAGE_BYTES, PageBuilder};
    ///
    /// # fn main() -> Result<(), Box<dyn core::error::Error>> {
    /// let mut page = [0u8; PAGE_BYTES];
    /// let mut builder = PageBuilder::new(&mut page);
    /// for argument in [&b"rg"[..], b"pattern", b"src"] {
    ///     builder.push(argument)?;
    /// }
    /// builder.finish()?;
    ///
    /// let arguments = ArgumentPage::parse(&page)?;
    /// assert_eq!(arguments.get(2), Some(&b"src"[..]));
    /// assert_eq!(arguments.get(3), None);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&'a [u8]> {
        self.iter().nth(index)
    }
}

/// The arguments of an [`ArgumentPage`], in order.
#[derive(Clone, Debug)]
pub struct Iter<'a> {
    rest: &'a [u8],
    left: u32,
}

impl<'a> Iterator for Iter<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        if self.left == 0 {
            return None;
        }
        // `ArgumentPage::parse` walked these records already, so this cannot fail; answering `None`
        // rather than panicking keeps that a property of the parser and not of this line.
        let (argument, tail) = split_record(self.rest)?;
        self.rest = tail;
        self.left -= 1;
        Some(argument)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left as usize, Some(self.left as usize))
    }
}

impl ExactSizeIterator for Iter<'_> {}

impl core::iter::FusedIterator for Iter<'_> {}

/// One record off the front of `rest`: its bytes and what follows it.
fn split_record(rest: &[u8]) -> Option<(&[u8], &[u8])> {
    let len = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
    let body = rest.get(4..)?;
    (len <= body.len()).then(|| body.split_at(len))
}

#[cfg(kani)]
mod verification;

#[cfg(test)]
pub(crate) mod tests;
