//! **The graphics interface** (client to display driver): how a program that draws shares a surface
//! of pixels with the driver of a display, asks its size and says which rectangle changed.
//!
//! The client and the driver share the surface's memory. The client draws into it, then sends
//! [`Operation::FLUSH`] with the rectangle it changed, and the driver gives those pixels to the
//! screen. The surface's size is the driver's to say ([`Operation::DIMENSIONS`]), so no width or
//! height is a number of this interface. The interface fixes how a size and a rectangle are
//! carried, the largest side they can carry, and how pixels are laid out in a surface of any size.
//!
//! Each operation is a `CALL` of two words with a reply of two, `r0` and `r1`, and the second word
//! of every request is 0. A refusal is the word of a [`Code`] in `r0`, with `r1` zero. In a reply,
//! the driver sends zero in every bit and word the operation does not define.

//! # The surface
//!
//! The surface is memory the client and the driver share. It starts at the first byte of the shared
//! region: rows from the top, pixels from the left, [`BYTES_PER_PIXEL`] bytes each, with no padding
//! between rows, so a row is `width * 4` bytes. How the two come to share it is outside the
//! interface. The size does not change while a driver serves.
//!
//! A pixel is a little-endian `u32`, `0x00RRGGBB`: its colors sit at [`RED_SHIFT`], [`GREEN_SHIFT`]
//! and [`BLUE_SHIFT`]. The client writes the top byte zero and the driver ignores it.

//! # A flush
//!
//! A flush asks the driver to show the pixels of one rectangle. The driver may read the surface at
//! any time, and shows what it read. The reply says that the rectangle's pixels, as they stood when
//! the request was sent, were given to the screen. A client that writes a rectangle before its
//! flush is answered may see a mix of the two shown.
//!
//! A flush is refused, never clamped, when its rectangle is empty or leaves the surface, so a
//! client whose arithmetic is wrong learns it. The driver treats pixels as data and trusts no word:
//! it checks each rectangle with [`Dimensions::contains`].

//! # Refusals
//!
//! The driver refuses:
//!
//! - an operation this interface does not define with [`Code::UnknownOperation`];
//! - a set reserved bit, an empty rectangle and a rectangle that leaves the surface with
//!   [`Code::InvalidInput`];
//! - a flush the device fails with [`Code::InputOutputError`].
//!
//! A driver answers a request [`Request::decode`] refuses with [`DecodeError::code`].

//! # Identity
//!
//! [`INTERFACE_ID`] 30 and [`VERSION`] `1 << 16`. The crate's own [`VERSION`](crate::VERSION)
//! does not cover this module.
//!
//! *(The module's name, its interface id and every name in it are provisional.)*
//!
//! # Examples
//!
//! ```
//! use moho_abi::graphics::{self, Dimensions, Operation, Rectangle, Request};
//!
//! // A client asks the size of the surface.
//! let word_0 = graphics::bare(Operation::DIMENSIONS)?;
//! assert_eq!(Request::decode(word_0, 0), Ok(Request::Dimensions));
//!
//! // The driver of a screen of 640 by 480 pixels answers, and the client reads it.
//! let (reply_0, reply_1) = Dimensions::new(640, 480)?.words();
//! let dimensions = Dimensions::decode(reply_0, reply_1)?;
//! assert_eq!(dimensions.row_size_bytes(), 2_560);
//!
//! // The client draws, then asks for the rectangle it changed to be shown.
//! let changed = Rectangle::new(10, 20, 100, 50)?;
//! assert!(dimensions.contains(changed));
//! let word_0 = graphics::flush(changed);
//! assert!(matches!(Request::decode(word_0, 0), Ok(Request::Flush { .. })));
//! graphics::acknowledged(0, 0)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::service_error::Code;

/// The interface's version, 1.0: the breaking part in bits 31:16 and the additions part in bits
/// 15:0.
///
/// The version covers every number a peer compiles in: each [`Operation`] and its words, the
/// rectangle's and the size's packing, [`MAXIMUM_SIDE_PIXELS`], [`BYTES_PER_PIXEL`] and the pixel's
/// shifts. A new operation is an additions change; a change to the meaning of anything already here
/// raises the breaking part.
///
/// No request carries the version. A program declares it beside [`INTERFACE_ID`] in the note that
/// lists its interfaces, and asks a driver which versions it serves with
/// [`Operation::VERSION_QUERY`].
pub const VERSION: u32 = 1 << 16;

/// This interface's number: 30, naming the graphics interface. The number is this interface's for
/// good; a format change is a new version, never a new number.
pub const INTERFACE_ID: u64 = 30;

/// The bytes of one pixel of the surface.
pub const BYTES_PER_PIXEL: usize = 4;

/// Where the red byte sits in a pixel, in bits from the low end.
pub const RED_SHIFT: u32 = 16;

/// Where the green byte sits in a pixel, in bits from the low end.
pub const GREEN_SHIFT: u32 = 8;

/// Where the blue byte sits in a pixel, in bits from the low end.
pub const BLUE_SHIFT: u32 = 0;

/// The largest width or height of a surface, in pixels: the largest value 14 bits hold. It bounds
/// each field of a [`Rectangle`] too.
pub const MAXIMUM_SIDE_PIXELS: u32 = 16_383;

// The arithmetic, checked by the build: the largest surface's bytes fit a 32-bit `usize`, and a
// side fits the 14 bits a rectangle gives each field.
const _: () = {
    let side = MAXIMUM_SIDE_PIXELS as u64;
    assert!(side * side * BYTES_PER_PIXEL as u64 == 1_073_610_756);
    assert!(side * side * BYTES_PER_PIXEL as u64 <= u32::MAX as u64);
    assert!(side == FIELD_MASK);
};

/// **An operation of the graphics interface**: the opcode in bits 63:56 of a request's first word.
/// A value this crate does not name survives [`From<u8>`], so a driver can refuse it as unknown
/// ([`Request::decode`]).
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
    /// **Ask which versions of this interface the driver serves.** Both words carry nothing else.
    /// Reply `r0` = the [`ServedVersions`](crate::served_versions::ServedVersions) word.
    pub const VERSION_QUERY: Self = Self(0);
    /// **Ask the size of the surface.** Both words carry nothing else. Reply a [`Dimensions`].
    pub const DIMENSIONS: Self = Self(1);
    /// **Show the pixels of one rectangle**: a [`Rectangle`] in bits 55:0 of the first word, the
    /// second word 0. Reply `r0` = 0 and `r1` = 0.
    pub const FLUSH: Self = Self(2);
}

/// The operation's bits of a first word.
const OPERATION_BITS: u64 = 0xff << crate::OPERATION_SHIFT;
/// The rectangle's bits of a flush's first word.
const RECTANGLE_BITS: u64 = !OPERATION_BITS;
/// The bits of one field of a rectangle.
const FIELD_MASK: u64 = 0x3fff;
/// Where a rectangle's `y` sits.
const Y_SHIFT: u32 = 14;
/// Where a rectangle's width sits.
const WIDTH_SHIFT: u32 = 28;
/// Where a rectangle's height sits.
const HEIGHT_SHIFT: u32 = 42;

/// The first word of a request: `operation` in bits 63:56 and `low` below them.
const fn request_word(operation: Operation, low: u64) -> u64 {
    ((operation.0 as u64) << crate::OPERATION_SHIFT) | low
}

/// **A rectangle of pixels**: its left column `x`, its top row `y`, its width and its height. Every
/// value of this type has a nonzero width and height, and no field past [`MAXIMUM_SIDE_PIXELS`].
/// Whether it lies inside a surface is [`Dimensions::contains`].
///
/// In a word, `x` sits in bits 13:0, `y` in bits 27:14, the width in bits 41:28 and the height in
/// bits 55:42.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rectangle {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl Rectangle {
    /// **A rectangle of `width` by `height` pixels whose top left pixel is (`x`, `y`).**
    ///
    /// # Errors
    ///
    /// [`RectangleError::OutOfRange`] for any field past [`MAXIMUM_SIDE_PIXELS`], then
    /// [`RectangleError::Empty`] for a width or height of 0.
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Result<Self, RectangleError> {
        if x > MAXIMUM_SIDE_PIXELS
            || y > MAXIMUM_SIDE_PIXELS
            || width > MAXIMUM_SIDE_PIXELS
            || height > MAXIMUM_SIDE_PIXELS
        {
            return Err(RectangleError::OutOfRange {
                x,
                y,
                width,
                height,
            });
        }
        if width == 0 || height == 0 {
            return Err(RectangleError::Empty { width, height });
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    /// **Read a rectangle from bits 55:0 of `word`**, whatever the bits above hold.
    ///
    /// # Errors
    ///
    /// [`RectangleError::Empty`] for a width or height of 0.
    pub const fn from_bits(word: u64) -> Result<Self, RectangleError> {
        Self::new(
            (word & FIELD_MASK) as u32,
            (word >> Y_SHIFT & FIELD_MASK) as u32,
            (word >> WIDTH_SHIFT & FIELD_MASK) as u32,
            (word >> HEIGHT_SHIFT & FIELD_MASK) as u32,
        )
    }

    /// The rectangle's bits, 55:0 of a word.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.x as u64
            | (self.y as u64) << Y_SHIFT
            | (self.width as u64) << WIDTH_SHIFT
            | (self.height as u64) << HEIGHT_SHIFT
    }

    /// The left column, in pixels from the surface's left edge.
    #[must_use]
    pub const fn x(self) -> u32 {
        self.x
    }

    /// The top row, in pixels from the surface's top edge.
    #[must_use]
    pub const fn y(self) -> u32 {
        self.y
    }

    /// The width, in pixels.
    #[must_use]
    pub const fn width(self) -> u32 {
        self.width
    }

    /// The height, in pixels.
    #[must_use]
    pub const fn height(self) -> u32 {
        self.height
    }
}

/// Why a rectangle was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RectangleError {
    /// The width or the height is 0.
    #[non_exhaustive]
    Empty {
        /// The width as written.
        width: u32,
        /// The height as written.
        height: u32,
    },
    /// A field is past [`MAXIMUM_SIDE_PIXELS`].
    #[non_exhaustive]
    OutOfRange {
        /// The left column as written.
        x: u32,
        /// The top row as written.
        y: u32,
        /// The width as written.
        width: u32,
        /// The height as written.
        height: u32,
    },
}

impl core::fmt::Display for RectangleError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RectangleError::Empty { width, height } => {
                write!(
                    formatter,
                    "a rectangle of {width} by {height} pixels is empty"
                )
            }
            RectangleError::OutOfRange {
                x,
                y,
                width,
                height,
            } => write!(
                formatter,
                "a rectangle at ({x}, {y}) of {width} by {height} pixels has a field past \
                 {MAXIMUM_SIDE_PIXELS}"
            ),
        }
    }
}

impl core::error::Error for RectangleError {}

/// **The size of a surface**, in pixels. Every value of this type has sides from 1 to
/// [`MAXIMUM_SIDE_PIXELS`].
///
/// In a reply, `r0` is 0 and `r1` holds the width in bits 31:0 and the height in bits 63:32.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dimensions {
    width: u32,
    height: u32,
}

impl Dimensions {
    /// **The size of a surface of `width` by `height` pixels.**
    ///
    /// # Errors
    ///
    /// [`DimensionsError::OutOfRange`] for a side of 0 or past [`MAXIMUM_SIDE_PIXELS`].
    pub const fn new(width: u32, height: u32) -> Result<Self, DimensionsError> {
        if width == 0 || width > MAXIMUM_SIDE_PIXELS || height == 0 || height > MAXIMUM_SIDE_PIXELS
        {
            return Err(DimensionsError::OutOfRange { width, height });
        }
        Ok(Self { width, height })
    }

    /// The width, in pixels.
    #[must_use]
    pub const fn width(self) -> u32 {
        self.width
    }

    /// The height, in pixels.
    #[must_use]
    pub const fn height(self) -> u32 {
        self.height
    }

    /// One row of the surface, in bytes.
    #[must_use]
    pub const fn row_size_bytes(self) -> usize {
        self.width as usize * BYTES_PER_PIXEL
    }

    /// The whole surface, in bytes.
    #[must_use]
    pub const fn surface_size_bytes(self) -> usize {
        self.row_size_bytes() * self.height as usize
    }

    /// **Whether every pixel of `rectangle` lies inside the surface.** A driver answers a flush of a
    /// rectangle that does not with [`Code::InvalidInput`] and shows nothing.
    #[must_use]
    pub const fn contains(self, rectangle: Rectangle) -> bool {
        rectangle.x + rectangle.width <= self.width && rectangle.y + rectangle.height <= self.height
    }

    /// **Where the pixel (`x`, `y`) starts in the surface**, in bytes from its first byte, or `None`
    /// outside the surface.
    #[must_use]
    pub const fn pixel_offset_bytes(self, x: u32, y: u32) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        Some(y as usize * self.row_size_bytes() + x as usize * BYTES_PER_PIXEL)
    }

    /// The reply's two words, `r0` and `r1`.
    #[must_use]
    pub const fn words(self) -> (u64, u64) {
        (0, self.width as u64 | (self.height as u64) << 32)
    }

    /// **Read the reply to a size query.**
    ///
    /// # Errors
    ///
    /// In this order: [`ReplyError::Refused`] when `r0` is negative and `r1` zero,
    /// [`ReplyError::ReservedBitsSet`] for any other nonzero `r0`, and [`ReplyError::Dimensions`]
    /// for a side [`Dimensions::new`] refuses.
    pub const fn decode(reply_0: u64, reply_1: u64) -> Result<Self, ReplyError> {
        if reply_0 & SIGN_BIT != 0 && reply_1 == 0 {
            return Err(ReplyError::Refused {
                word: reply_0 as i64,
            });
        }
        if reply_0 != 0 {
            return Err(ReplyError::ReservedBitsSet {
                word_0: reply_0,
                word_1: 0,
            });
        }
        match Self::new(reply_1 as u32, (reply_1 >> 32) as u32) {
            Ok(dimensions) => Ok(dimensions),
            Err(error) => Err(ReplyError::Dimensions(error)),
        }
    }
}

/// Why [`Dimensions::new`] refused a size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DimensionsError {
    /// A side is 0 or past [`MAXIMUM_SIDE_PIXELS`].
    #[non_exhaustive]
    OutOfRange {
        /// The width as written.
        width: u32,
        /// The height as written.
        height: u32,
    },
}

impl core::fmt::Display for DimensionsError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DimensionsError::OutOfRange { width, height } => write!(
                formatter,
                "a surface of {width} by {height} pixels has a side outside \
                 1..={MAXIMUM_SIDE_PIXELS}"
            ),
        }
    }
}

impl core::error::Error for DimensionsError {}

/// **The first word of an operation that carries nothing**: [`Operation::VERSION_QUERY`] or
/// [`Operation::DIMENSIONS`]. The second word is 0.
///
/// # Errors
///
/// [`RequestError::CarriesArguments`] for [`Operation::FLUSH`] and an operation this crate does not
/// name.
pub const fn bare(operation: Operation) -> Result<u64, RequestError> {
    match operation.0 {
        0 | 1 => Ok(request_word(operation, 0)),
        _ => Err(RequestError::CarriesArguments { operation }),
    }
}

/// **The first word of [`Operation::FLUSH`]** of `rectangle`; the second word is 0.
#[must_use]
pub const fn flush(rectangle: Rectangle) -> u64 {
    request_word(Operation::FLUSH, rectangle.bits())
}

/// Why a builder refused to pack a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RequestError {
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
    /// [`Operation::DIMENSIONS`].
    Dimensions,
    /// [`Operation::FLUSH`].
    #[non_exhaustive]
    Flush {
        /// The rectangle to show.
        rectangle: Rectangle,
    },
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
    /// - [`DecodeError::UnknownOperation`] when the operation is not 0 to 2.
    /// - [`DecodeError::ReservedBitsSet`] when a bit the operation does not define is set: the
    ///   second word for every operation, and bits 55:0 of the first word for every operation but
    ///   [`Operation::FLUSH`].
    /// - [`DecodeError::Rectangle`] when a flush's rectangle is one [`Rectangle::from_bits`]
    ///   refuses.
    pub const fn decode(word_0: u64, word_1: u64) -> Result<Self, DecodeError> {
        let operation = Operation((word_0 >> crate::OPERATION_SHIFT) as u8);
        let defined_word_0 = match operation.0 {
            0 | 1 => 0,
            2 => RECTANGLE_BITS,
            _ => return Err(DecodeError::UnknownOperation { operation }),
        };
        let reserved_word_0 = word_0 & !OPERATION_BITS & !defined_word_0;
        if reserved_word_0 != 0 || word_1 != 0 {
            return Err(DecodeError::ReservedBitsSet {
                word_0: reserved_word_0,
                word_1,
            });
        }
        Ok(match operation.0 {
            0 => Request::VersionQuery,
            1 => Request::Dimensions,
            _ => match Rectangle::from_bits(word_0) {
                Ok(rectangle) => Request::Flush { rectangle },
                Err(error) => return Err(DecodeError::Rectangle(error)),
            },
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
        word_0: u64,
        /// The set bits of the second word the operation leaves undefined.
        word_1: u64,
    },
    /// A flush's rectangle is not one the interface carries.
    Rectangle(RectangleError),
}

impl DecodeError {
    /// **The [`Code`] a driver answers a refused request with**: [`Code::UnknownOperation`] for an
    /// operation this interface does not define, and [`Code::InvalidInput`] for every other
    /// refusal.
    #[must_use]
    pub const fn code(self) -> Code {
        match self {
            DecodeError::UnknownOperation { .. } => Code::UnknownOperation,
            DecodeError::ReservedBitsSet { .. } | DecodeError::Rectangle(_) => Code::InvalidInput,
        }
    }
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::UnknownOperation { operation } => write!(
                formatter,
                "operation {} is not an operation of the graphics interface",
                operation.0
            ),
            DecodeError::ReservedBitsSet { word_0, word_1 } => write!(
                formatter,
                "the request sets bits its operation does not define: {word_0:#x} in the \
                 first word and {word_1:#x} in the second"
            ),
            DecodeError::Rectangle(error) => {
                write!(formatter, "the rectangle is refused: {error}")
            }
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

/// **Read the reply to [`Operation::FLUSH`]**, which is both words zero.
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
        word_0: u64,
        /// The set bits of `r1` the reply leaves undefined.
        word_1: u64,
    },
    /// The size answered is not one the interface carries.
    Dimensions(DimensionsError),
}

impl core::fmt::Display for ReplyError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ReplyError::Refused { word } => {
                write!(formatter, "the driver refused the request ({word})")
            }
            ReplyError::ReservedBitsSet { word_0, word_1 } => write!(
                formatter,
                "the reply sets bits it does not define: {word_0:#x} in the first word and \
                 {word_1:#x} in the second"
            ),
            ReplyError::Dimensions(error) => {
                write!(formatter, "the size answered is refused: {error}")
            }
        }
    }
}

impl core::error::Error for ReplyError {}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(kani)]
mod verification;
