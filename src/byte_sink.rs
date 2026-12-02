//! **The byte-sink contract**: one framing for *write these bytes there*, so a writer cannot tell
//! what is underneath its output. A terminal, a file and a pipe become substitutable in one
//! capability slot.
//!
//! A sink is a rendezvous capability ([`RENDEZVOUS`](crate::object_type::RENDEZVOUS): an endpoint
//! where a sender waits until a receiver takes its message) that grants the write right
//! ([`rights::WRITE`](crate::rights::WRITE)) and nothing else. A writer sends with a one-way send
//! ([`rendezvous::SEND`](crate::rendezvous::SEND)), whose rendezvous is the flow control, and gets
//! no reply. Up
//! to [`MAXIMUM_INLINE_BYTES`] bytes ride in the three message registers with the opcode and the
//! length in the first word, so a write costs one message and touches no memory.
//!
//! | word | holds |
//! |---|---|
//! | first | opcode in bits 63:56 ([`OPERATION_SHIFT`]), reserved bits 55:48, body kind in bits 47:40 ([`KIND_SHIFT`]), severity in bits 39:32 ([`SEVERITY_SHIFT`]), byte count in bits 31:0 |
//! | second | bytes 0 to 7, little-endian |
//! | third | bytes 8 to 15, little-endian |
//!
//! The bytes past the count in the second and third words are reserved, as bits 55:48 are: a
//! writer sends zero in them, and [`Message::decode`] refuses a message with any of them set. They
//! are not a growth slot.

//! # Why this shape
//!
//! - **Registers, not a shared page.** A shared page would give every sink a mapping and a lifetime
//!   rule; sixteen bytes ride free in the registers a `SEND` already has, and a caller chunks longer
//!   writes ([`pack`] says how many it took).
//! - **`SEND`, not [`CALL`](crate::rendezvous::CALL)** (a send that waits for a reply). A writer has no reply to wait for, so a slow sink slows the writer by
//!   the rendezvous alone, and a sink needs no reply capability.
//! - **No per-write error.** A write either reaches the sink or it does not, and the one failure a
//!   writer must tell apart is returned by `SEND` itself: [`SendError::NoSink`] means the slot is
//!   empty and writing into the void is correct; [`SendError::Gone`] means the sink was destroyed
//!   and **the writer must end**, `SIGPIPE` as a return code. A standard library maps them to
//!   `ErrorKind::Unsupported` and `ErrorKind::BrokenPipe`.
//!
//! # What it does not carry
//!
//! No types, no seeking, no reply, no flow-control credit beyond the rendezvous, no version
//! operation (a program declares the pair [`INTERFACE_ID`] and [`VERSION`] where it is spawned), and
//! no meaning for the second and third words of an end-of-stream message: they are reserved, a
//! writer sends zero in both, and [`Message::decode`] refuses a message with either non-zero. A
//! program with a result to report after its stream ends sends it on a channel of its own.
//!

//! # Why `decode` fills a buffer
//!
//! [`Message::decode`] writes a message's bytes into the caller's `[u8; 16]` and returns the
//! count, where a decoder would usually return its result. A sink already holds a buffer to copy
//! into, and a decoder that returns the sixteen bytes by value measured about two thirds slower per
//! message.
//!
//! # Examples
//!
//! A writer splits its bytes into messages, and a sink decodes each one into its buffer.
//!
//! ```
//! use moho_abi::byte_sink::{MAXIMUM_INLINE_BYTES, Message, MessageWords, end_of_stream, pack_chunks};
//!
//! # fn main() -> Result<(), moho_abi::byte_sink::DecodeError> {
//! let mut received = [0u8; 64];
//! let mut got = 0;
//! for words in pack_chunks(b"hello, sink\n") {
//!     let mut buffer = [0u8; MAXIMUM_INLINE_BYTES];
//!     if let Message::Bytes(count) = Message::decode(words, &mut buffer)? {
//!         received[got..got + count].copy_from_slice(&buffer[..count]);
//!         got += count;
//!     }
//! }
//! let end = MessageWords::new(end_of_stream(), 0, 0);
//! assert_eq!(Message::decode(end, &mut [0u8; MAXIMUM_INLINE_BYTES])?, Message::EndOfStream);
//! assert_eq!(&received[..got], b"hello, sink\n");
//! # Ok(())
//! # }
//! ```

/// The opcode's position in the first word: bits 63:56, the same place `file_system_contract` and
/// `terminal_contract` put theirs. One spelling for "the wire contract" across the tree.
pub const OPERATION_SHIFT: u32 = 56;

/// The framing's version: the breaking part in the high 16 bits and the additions part in the low
/// 16, so 1.0 here. It covers the three words and the place of every field in them, the two
/// opcodes, the one body kind, the severity encoding, the reserved bits and bytes, and what
/// [`Message::decode`] refuses.
///
/// A sink refuses every opcode, kind and reserved bit it does not know, and a writer gets no reply
/// to learn that its bytes were refused. So a new opcode, a new kind or a meaning for a reserved
/// bit raises the breaking part, not the additions part. A program's note (the list of interfaces
/// its binary declares) declares the pair ([`INTERFACE_ID`], this number), and whoever spawns and
/// wires it compares them. The contract has no wire operation for versions: a sink is one-way, so
/// there is nothing a writer could `CALL`, and opcode 0 is [`Operation::BYTES`]. A sink that serves
/// two versions does so by accepting both framings.
pub const VERSION: u32 = 1 << 16;

/// This interface's identity in a program's `INTERFACES` note, the list of interfaces its binary
/// declares: 6, naming the byte-sink write
/// framing. The number is this interface's for good: no other interface takes it, and a format
/// change is a new version, never a new number. A program declares the pair of this id and
/// [`VERSION`].
pub const INTERFACE_ID: u64 = 6;

/// A message's opcode, bits 63:56 of its first word. The opcodes are associated constants; a
/// number this contract does not define is still an `Operation`, which [`Message::decode`]
/// refuses.
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::{Operation, end_of_stream, operation};
///
/// assert_eq!(operation(end_of_stream()), Operation::END_OF_STREAM);
/// assert_eq!(u8::from(Operation::BYTES), 0);
/// assert_eq!(Operation::from(1), Operation::END_OF_STREAM);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Operation(u8);

impl Operation {
    /// **Bytes.** The low 32 bits are the count (0 to [`MAXIMUM_INLINE_BYTES`]); the bytes
    /// themselves are in the second and third words, little-endian, low word first. A zero count is
    /// legal and a sink treats it as nothing, as `write(2)` treats a zero-byte write.
    ///
    /// It is **zero on purpose.** With the opcode at zero, and no kind or severity set, the first
    /// word of a bytes message equals its byte count, so a writer that sends plain text puts the
    /// count in the first word and nothing else.
    #[doc(alias = "OPERATION_BYTES")]
    pub const BYTES: Operation = Operation(0);

    /// **End of stream.** The writer is finished; no more bytes will come. The message is exactly
    /// `(`[`end_of_stream`]`(), 0, 0)`: every bit of the first word below the opcode is zero, and
    /// the second and third words are reserved. A writer sends zero in them, and
    /// [`Message::decode`] refuses anything else, so no writer can make them carry a meaning a sink
    /// would then have to know. A program with a result to report after its stream sends it on a
    /// channel of its own.
    ///
    /// A sink acts on this rather than merely noticing it: a file sink closes its handle, a terminal
    /// sink may draw a prompt, and the reader of a pipe stops reading instead of blocking forever on
    /// a writer that has exited. Without it "the producer is done" would have to be inferred from a
    /// death notification the reader may not be the supervisor for, which is a fact about process
    /// supervision standing in for a fact about a stream.
    #[doc(alias = "eof")]
    #[doc(alias = "OPERATION_END_OF_STREAM")]
    pub const END_OF_STREAM: Operation = Operation(1);
}

impl From<u8> for Operation {
    fn from(number: u8) -> Operation {
        Operation(number)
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

/// The most bytes one message carries: two 64-bit words. Not a tuning parameter. It is what fits in
/// the registers a `SEND` already has, and enlarging it means giving a sink a shared page, which is
/// the thing this contract exists to avoid.
pub const MAXIMUM_INLINE_BYTES: usize = 16;

/// The return a send gets when the object its capability named no longer exists: the kernel's
/// [`Error::Gone`](crate::Error::Gone), as the signed number a send returns.
pub const GONE: i64 = -11;

// The number is the kernel's own, so the two cannot drift apart.
const _: () = assert!(GONE == crate::Error::Gone as i64);

/// The bits of the first word that are reserved: 55:48, between the opcode and the body kind.
const RESERVED_FIRST_WORD_BITS: u64 = 0xff << 48;

/// Pack an opcode and a length into a message's first word: the opcode in bits 63:56 and the length
/// in bits 31:0.
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::{Operation, first_word, len, operation};
///
/// let word_zero = first_word(Operation::BYTES, 5);
/// assert_eq!(word_zero, 5);
/// assert_eq!((operation(word_zero), len(word_zero)), (Operation::BYTES, 5));
/// ```
pub const fn first_word(operation: Operation, len: u32) -> u64 {
    ((operation.0 as u64) << OPERATION_SHIFT) | len as u64
}

/// The opcode of a message's first word.
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::{Operation, end_of_stream, operation};
///
/// assert_eq!(operation(end_of_stream()), Operation::END_OF_STREAM);
/// ```
pub const fn operation(word_zero: u64) -> Operation {
    Operation((word_zero >> OPERATION_SHIFT) as u8)
}

/// The byte count of a message's first word.
///
/// # Examples
///
/// ```
/// let (words, _) = moho_abi::byte_sink::pack(b"abc");
/// assert_eq!(moho_abi::byte_sink::len(words.word_zero), 3);
/// ```
pub const fn len(word_zero: u64) -> usize {
    (word_zero & 0xffff_ffff) as usize
}

/// The first word of an end-of-stream message.
///
/// An end of stream is the one exact message `(end_of_stream(), 0, 0)`. Its two reserved words
/// carry nothing, and [`Message::decode`] refuses a message that puts something in them.
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::{DecodeError, MAXIMUM_INLINE_BYTES, Message, MessageWords, end_of_stream};
///
/// let mut buf = [0u8; MAXIMUM_INLINE_BYTES];
/// let end = MessageWords::new(end_of_stream(), 0, 0);
/// assert_eq!(Message::decode(end, &mut buf), Ok(Message::EndOfStream));
/// // A status in a reserved word:
/// assert!(matches!(
///     Message::decode(MessageWords::new(end_of_stream(), 0, 2), &mut buf),
///     Err(DecodeError::ReservedBitsSet { .. }),
/// ));
/// ```
#[doc(alias = "eof")]
pub const fn end_of_stream() -> u64 {
    first_word(Operation::END_OF_STREAM, 0)
}

/// The three words of one message, in the order a `SEND` carries them: the first word (opcode, body
/// kind, severity and count), then the second and third, which hold the bytes of a bytes message
/// and are reserved in an end of stream. They ride in the three message registers of a `SEND`;
/// this struct names them without tying the contract to a register assignment.
///
/// It converts to and from `[u64; 3]`, in the same order.
///
/// ```
/// use moho_abi::byte_sink::{MessageWords, end_of_stream};
///
/// let words = MessageWords::from([end_of_stream(), 0, 0]);
/// assert_eq!(<[u64; 3]>::from(words), [end_of_stream(), 0, 0]);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MessageWords {
    /// The first word. See [`first_word`].
    pub word_zero: u64,
    /// The second word: bytes 0 to 7, little-endian, in a bytes message.
    pub word_one: u64,
    /// The third word: bytes 8 to 15, little-endian, in a bytes message.
    pub word_two: u64,
}

impl MessageWords {
    /// The three words of a message, in order.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::byte_sink::{MessageWords, end_of_stream};
    ///
    /// let end = MessageWords::new(end_of_stream(), 0, 0);
    /// assert_eq!(end.word_zero, end_of_stream());
    /// ```
    pub const fn new(word_zero: u64, word_one: u64, word_two: u64) -> Self {
        Self {
            word_zero,
            word_one,
            word_two,
        }
    }
}

impl From<[u64; 3]> for MessageWords {
    fn from([word_zero, word_one, word_two]: [u64; 3]) -> MessageWords {
        MessageWords::new(word_zero, word_one, word_two)
    }
}

impl From<MessageWords> for [u64; 3] {
    fn from(words: MessageWords) -> [u64; 3] {
        [words.word_zero, words.word_one, words.word_two]
    }
}

/// Pack up to [`MAXIMUM_INLINE_BYTES`] bytes into the three words of a `SEND`. Bytes past the
/// sixteenth are **not** silently dropped: the caller chunks, and the returned count says how many
/// were taken, so a caller that ignores it writes a short message, not a silently lost tail. The
/// bytes past the count are zero, as the contract reserves them.
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::{MAXIMUM_INLINE_BYTES, Message, MessageWords, end_of_stream, pack};
///
/// # fn main() -> Result<(), moho_abi::byte_sink::DecodeError> {
/// let line = b"the quick brown fox\n"; // 20 bytes, so two messages and an end of stream
/// let mut messages = 0;
/// let mut received = [0u8; 32];
/// let mut got = 0;
///
/// let mut rest = &line[..];
/// while !rest.is_empty() {
///     let (words, taken) = pack(rest);
///     messages += 1;
///     rest = &rest[taken..]; // `pack` never drops a tail silently; the count says what it took
///
///     // The other end of the SEND.
///     let mut buf = [0u8; MAXIMUM_INLINE_BYTES];
///     if let Message::Bytes(n) = Message::decode(words, &mut buf)? {
///         received[got..got + n].copy_from_slice(&buf[..n]);
///         got += n;
///     }
/// }
/// let end = MessageWords::new(end_of_stream(), 0, 0);
/// assert_eq!(Message::decode(end, &mut [0u8; MAXIMUM_INLINE_BYTES])?, Message::EndOfStream);
/// assert_eq!(messages, 2); // 16 + 4
/// assert_eq!(&received[..got], line);
/// # Ok(())
/// # }
/// ```
///
/// `pack` is a `const fn`, so a build can pack a fixed message, such as a prompt.
pub const fn pack(bytes: &[u8]) -> (MessageWords, usize) {
    let n = if bytes.len() < MAXIMUM_INLINE_BYTES {
        bytes.len()
    } else {
        MAXIMUM_INLINE_BYTES
    };
    let mut buffer = [0u8; MAXIMUM_INLINE_BYTES];
    let mut index = 0;
    while index < n {
        buffer[index] = bytes[index];
        index += 1;
    }
    // Bytes 0 to 7 are the low half of the little-endian value, bytes 8 to 15 the high half.
    let value = u128::from_le_bytes(buffer);
    (
        MessageWords::new(
            first_word(Operation::BYTES, n as u32),
            value as u64,
            (value >> 64) as u64,
        ),
        n,
    )
}

/// Split `bytes` into the messages that carry them, in order: each full message holds
/// [`MAXIMUM_INLINE_BYTES`] bytes and the last holds the rest. Each item is what [`pack`] returns
/// for the bytes not yet taken. An empty slice gives no message, since a zero-byte write has
/// nothing to say; the end of stream is a message of its own, which the caller sends after the
/// last.
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::{len, pack_chunks};
///
/// let messages = pack_chunks(b"the quick brown fox\n");
/// assert_eq!(messages.len(), 2);
/// let counts: [usize; 2] = core::array::from_fn({
///     let mut messages = messages.clone();
///     move |_| messages.next().map_or(0, |words| len(words.word_zero))
/// });
/// assert_eq!(counts, [16, 4]);
/// assert_eq!(pack_chunks(b"").next(), None);
/// ```
pub const fn pack_chunks(bytes: &[u8]) -> PackChunks<'_> {
    PackChunks { rest: bytes }
}

/// The messages that carry a run of bytes, in order: the iterator [`pack_chunks`] returns.
#[derive(Debug, Clone)]
pub struct PackChunks<'a> {
    rest: &'a [u8],
}

impl Iterator for PackChunks<'_> {
    type Item = MessageWords;

    fn next(&mut self) -> Option<MessageWords> {
        if self.rest.is_empty() {
            return None;
        }
        let (words, taken) = pack(self.rest);
        self.rest = &self.rest[taken..];
        Some(words)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let count = self.rest.len().div_ceil(MAXIMUM_INLINE_BYTES);
        (count, Some(count))
    }
}

impl ExactSizeIterator for PackChunks<'_> {}

impl core::iter::FusedIterator for PackChunks<'_> {}

/// **Where a bytes message's severity rides**: bits 39:32 of the first word. A log writer shares
/// this framing rather than having its own: a terminal, a pipe and a file read the count through
/// [`len`] and never see these bits. The field is eight bits and holds a [`Severity`]'s wire value,
/// its level plus one: 1 emergency to 8 debug. 0 means not set, and a sink that cares
/// then infers a level from the stream. [`Message::decode`] refuses a field above 8. A consumer
/// reads these bits only on a bytes message.
pub const SEVERITY_SHIFT: u32 = 32;

/// How alarming a bytes message is: the eight levels of the syslog protocol (Request for Comments
/// 5424) in its order, most alarming first.
/// Each discriminant is the level; the field in the first word holds the level plus one (see
/// [`SEVERITY_SHIFT`]).
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::Severity;
///
/// assert_eq!(Severity::Error as u8, 3);
/// assert!(Severity::Emergency < Severity::Debug);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Severity {
    /// The system is unusable. Level 0, wire value 1.
    Emergency = 0,
    /// Action must be taken at once. Level 1, wire value 2.
    Alert = 1,
    /// A critical condition. Level 2, wire value 3.
    Critical = 2,
    /// An error condition. Level 3, wire value 4.
    Error = 3,
    /// A warning condition. Level 4, wire value 5.
    Warning = 4,
    /// A normal but significant condition. Level 5, wire value 6.
    Notice = 5,
    /// An informational message. Level 6, wire value 7.
    Informational = 6,
    /// A debug-level message. Level 7, wire value 8.
    Debug = 7,
}

impl Severity {
    /// Every level, most alarming first.
    const ALL: [Severity; 8] = [
        Severity::Emergency,
        Severity::Alert,
        Severity::Critical,
        Severity::Error,
        Severity::Warning,
        Severity::Notice,
        Severity::Informational,
        Severity::Debug,
    ];
}

/// **Where a bytes message's body kind rides**: bits 47:40 of the first word. A later structured
/// body arrives as a new kind rather than a new framing; [`Kind::TEXT`] is the only kind today, and
/// [`Message::decode`] refuses a bytes message of any other kind. Bits 55:48 are reserved.
pub const KIND_SHIFT: u32 = 40;

/// A bytes message's body kind, bits 47:40 of its first word. The kinds are associated constants; a
/// number this contract does not define is still a `Kind`, which [`Message::decode`] refuses.
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::{Kind, kind, pack};
///
/// let (words, _) = pack(b"text");
/// assert_eq!(kind(words.word_zero), Kind::TEXT);
/// assert_eq!(u8::from(Kind::TEXT), 0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Kind(u8);

impl Kind {
    /// The one body kind that exists: UTF-8 text, which is what every writer already sends, and 0
    /// for the reason [`Operation::BYTES`] is 0: a plain-text message's first word stays its count.
    ///
    /// A message boundary may split a character: [`pack`] cuts at sixteen bytes, so a character of
    /// two to four bytes can straddle two messages. A sink that checks the text checks it across
    /// messages, or not at all.
    #[doc(alias = "KIND_TEXT")]
    pub const TEXT: Kind = Kind(0);
}

impl From<u8> for Kind {
    fn from(number: u8) -> Kind {
        Kind(number)
    }
}

impl From<Kind> for u8 {
    fn from(kind: Kind) -> u8 {
        kind.0
    }
}

impl From<Kind> for u64 {
    fn from(kind: Kind) -> u64 {
        kind.0 as u64
    }
}

/// The severity a bytes message's first word carries, or `None` when the writer did not set one
/// (see [`SEVERITY_SHIFT`]). A field above 8 also reads as `None`; [`Message::decode`] refuses
/// such a message, so a sink that decoded it first meets `None` only for an unset level.
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::{Severity, pack, severity, with_severity};
///
/// let (words, _) = pack(b"disk full\n");
/// assert_eq!(severity(words.word_zero), None);
/// assert_eq!(severity(with_severity(words.word_zero, Severity::Error)), Some(Severity::Error));
/// ```
pub const fn severity(word_zero: u64) -> Option<Severity> {
    let field = ((word_zero >> SEVERITY_SHIFT) & 0xff) as usize;
    if field == 0 || field > Severity::ALL.len() {
        None
    } else {
        Some(Severity::ALL[field - 1])
    }
}

/// `word_zero` with its severity set to `level`. A severity belongs on a bytes message only: set on
/// an end of stream's first word, it makes a message that [`Message::decode`] refuses.
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::{Severity, len, pack, severity, with_severity};
///
/// let (words, _) = pack(b"debug line\n");
/// let marked = with_severity(words.word_zero, Severity::Debug);
/// assert_eq!(marked >> 32, 8); // debug is 8 on the wire
/// assert_eq!(severity(marked), Some(Severity::Debug));
/// assert_eq!(len(marked), 11); // the count is untouched
/// ```
pub const fn with_severity(word_zero: u64, level: Severity) -> u64 {
    (word_zero & !(0xff << SEVERITY_SHIFT)) | (((level as u64) + 1) << SEVERITY_SHIFT)
}

/// The body kind a bytes message's first word carries (see [`KIND_SHIFT`]).
///
/// # Examples
///
/// ```
/// let (words, _) = moho_abi::byte_sink::pack(b"text");
/// assert_eq!(moho_abi::byte_sink::kind(words.word_zero), moho_abi::byte_sink::Kind::TEXT);
/// ```
pub const fn kind(word_zero: u64) -> Kind {
    Kind(((word_zero >> KIND_SHIFT) & 0xff) as u8)
}

/// What one received message was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Message {
    /// [`Operation::BYTES`]: this many bytes were written into the caller's buffer, 0 to
    /// [`MAXIMUM_INLINE_BYTES`].
    Bytes(usize),
    /// [`Operation::END_OF_STREAM`]: the writer is finished. Only the exact message
    /// `(end_of_stream(), 0, 0)` decodes as this.
    #[doc(alias = "eof")]
    EndOfStream,
}

impl Message {
    /// Decode a received message, writing a bytes message's bytes into `out`, or say why the
    /// message is refused.
    ///
    /// A sink refuses rather than guessing, and refusing loudly is the point: a length larger than
    /// the message can hold is the shape of a confused or hostile writer, and the read it would
    /// authorize is a read past the end of a buffer. A kind this decoder does not know would print
    /// as text if it were not refused, and a reserved bit a sink accepted could never carry a
    /// meaning later.
    ///
    /// # Errors
    ///
    /// The first check the message fails, in this order: [`DecodeError::UnknownOperation`] for an
    /// opcode this contract does not define. For a bytes message, [`DecodeError::CountPastMessage`]
    /// for a count past [`MAXIMUM_INLINE_BYTES`], [`DecodeError::ReservedBitsSet`] for a bit set
    /// in bits 55:48, [`DecodeError::UnknownKind`] for a kind other than [`Kind::TEXT`],
    /// [`DecodeError::SeverityPastDebug`] for a severity field above 8, and
    /// [`DecodeError::BytesPastCount`] for a non-zero byte past the count. For an end of stream,
    /// [`DecodeError::ReservedBitsSet`] for any bit set below the opcode or in either reserved word.
    /// `out` is left untouched by a refusal.
    ///
    /// With [`Operation::BYTES`] the first word is the byte count, and a length the message cannot
    /// hold is refused rather than obeyed:
    ///
    /// ```
    /// use moho_abi::byte_sink::{
    ///     DecodeError, MAXIMUM_INLINE_BYTES, Message, MessageWords, Operation, first_word, len, operation, pack,
    /// };
    ///
    /// let (words, _) = pack(b"hi");
    /// assert_eq!(words.word_zero, 2); // the whole word, not just its low bits
    /// assert_eq!(operation(words.word_zero), Operation::BYTES);
    /// assert_eq!(len(words.word_zero), 2);
    ///
    /// // A writer claiming more bytes than three words can carry is refused, not obeyed.
    /// let lying = first_word(Operation::BYTES, MAXIMUM_INLINE_BYTES as u32 + 1);
    /// assert!(matches!(
    ///     Message::decode(MessageWords::new(lying, 0, 0), &mut [0u8; MAXIMUM_INLINE_BYTES]),
    ///     Err(DecodeError::CountPastMessage { count: 17, .. }),
    /// ));
    /// ```
    pub const fn decode(
        words: MessageWords,
        out: &mut [u8; MAXIMUM_INLINE_BYTES],
    ) -> Result<Message, DecodeError> {
        let MessageWords {
            word_zero,
            word_one,
            word_two,
        } = words;
        let operation = operation(word_zero);
        if operation.0 == Operation::BYTES.0 {
            // Compared as `u64`, so a target whose `usize` is narrower cannot truncate the count.
            let count = word_zero & 0xffff_ffff;
            if count > MAXIMUM_INLINE_BYTES as u64 {
                return Err(DecodeError::CountPastMessage {
                    count: count as u32,
                });
            }
            if word_zero & RESERVED_FIRST_WORD_BITS != 0 {
                return Err(DecodeError::ReservedBitsSet { word: 0 });
            }
            let kind = kind(word_zero);
            if kind.0 != Kind::TEXT.0 {
                return Err(DecodeError::UnknownKind { kind });
            }
            let field = ((word_zero >> SEVERITY_SHIFT) & 0xff) as u8;
            if field as usize > Severity::ALL.len() {
                return Err(DecodeError::SeverityPastDebug { field });
            }
            // The second word is bytes 0 to 7 and the third bytes 8 to 15, little-endian.
            let value = (word_one as u128) | ((word_two as u128) << 64);
            if count < MAXIMUM_INLINE_BYTES as u64 && value >> (count * 8) != 0 {
                return Err(DecodeError::BytesPastCount {
                    count: count as u32,
                });
            }
            let (low, high) = out.split_at_mut(8);
            low.copy_from_slice(&word_one.to_le_bytes());
            high.copy_from_slice(&word_two.to_le_bytes());
            Ok(Message::Bytes(count as usize))
        } else if operation.0 == Operation::END_OF_STREAM.0 {
            if word_zero != end_of_stream() {
                return Err(DecodeError::ReservedBitsSet { word: 0 });
            }
            if word_one != 0 {
                return Err(DecodeError::ReservedBitsSet { word: 1 });
            }
            if word_two != 0 {
                return Err(DecodeError::ReservedBitsSet { word: 2 });
            }
            Ok(Message::EndOfStream)
        } else {
            Err(DecodeError::UnknownOperation { operation })
        }
    }
}

/// Why [`Message::decode`] refused a message. Each variant is its own cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DecodeError {
    /// The opcode is one this contract does not define.
    #[non_exhaustive]
    UnknownOperation {
        /// The opcode the first word carries.
        operation: Operation,
    },
    /// A bytes message counts more bytes than a message holds, [`MAXIMUM_INLINE_BYTES`].
    #[non_exhaustive]
    CountPastMessage {
        /// The count the first word carries.
        count: u32,
    },
    /// A bit the contract reserves is set: bits 55:48 of a bytes message's first word, or, in an
    /// end of stream, any bit of the first word below the opcode or of either reserved word.
    #[non_exhaustive]
    ReservedBitsSet {
        /// Which word holds the bit: 0 for the first, 1 for the second, 2 for the third.
        word: u8,
    },
    /// A bytes message's body kind is not [`Kind::TEXT`].
    #[non_exhaustive]
    UnknownKind {
        /// The kind the first word carries.
        kind: Kind,
    },
    /// A bytes message's severity field is above 8, the wire value of [`Severity::Debug`].
    #[non_exhaustive]
    SeverityPastDebug {
        /// The field the first word carries.
        field: u8,
    },
    /// A bytes message has a non-zero byte past its count. The contract reserves those bytes.
    #[non_exhaustive]
    BytesPastCount {
        /// The count the first word carries.
        count: u32,
    },
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::UnknownOperation { operation } => {
                write!(f, "the message's opcode {} is not defined", operation.0)
            }
            DecodeError::CountPastMessage { count } => write!(
                f,
                "the message counts {count} bytes, more than the {MAXIMUM_INLINE_BYTES} it holds"
            ),
            DecodeError::ReservedBitsSet { word } => {
                write!(f, "the message sets a reserved bit in word {word}")
            }
            DecodeError::UnknownKind { kind } => {
                write!(f, "the message's body kind {} is not defined", kind.0)
            }
            DecodeError::SeverityPastDebug { field } => {
                write!(f, "the message's severity field {field} is above 8")
            }
            DecodeError::BytesPastCount { count } => write!(
                f,
                "the message has a non-zero byte past its count of {count}"
            ),
        }
    }
}

impl core::error::Error for DecodeError {}

/// Why a `SEND` to a sink failed. See the module note: this is the one thing the contract must
/// tell a writer, and the two failures are not the same fact.
///
/// **A writer ignores [`SendError::NoSink`] and keeps running**: the bytes go nowhere, and that is
/// correct. A writer that passes every error up with `?` ends on a missing sink, which the contract
/// rules out; it matches `NoSink` first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SendError {
    /// **There was a sink and it is destroyed.** Stop writing; end the program.
    Gone,
    /// **There is no sink and there never was one.** Keep running; the bytes go nowhere.
    NoSink,
}

impl core::fmt::Display for SendError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            SendError::Gone => "the sink is destroyed",
            SendError::NoSink => "the program has no sink",
        })
    }
}

impl core::error::Error for SendError {}

/// Classify a `SEND`'s return value: `Ok` when the bytes are at the sink.
///
/// Every refusal other than [`GONE`] is [`SendError::NoSink`], and that is deliberate rather than
/// lazy. An empty slot, a slot holding a capability to a memory page (`PageFrame`) instead of a
/// rendezvous, and an endpoint held without the write right are all the same fact from the writer's side: *this program was not given a working
/// output destination*, which is a wiring error its parent made and which the program has no
/// channel to report on, its only channel being the broken one. The conservative reading keeps it
/// running; the alternative kills a program because its spawner was careless.
///
/// # Errors
///
/// [`SendError::Gone`] for [`GONE`], and [`SendError::NoSink`] for every other negative return.
/// A writer ignores `NoSink` (see [`SendError`]).
///
/// # Examples
///
/// ```
/// use moho_abi::byte_sink::{GONE, SendError, classify};
///
/// assert_eq!(classify(0), Ok(()));
/// assert_eq!(classify(GONE), Err(SendError::Gone)); // end the program
/// assert_eq!(classify(-2), Err(SendError::NoSink)); // keep running; the bytes go nowhere
/// ```
pub const fn classify(returned: i64) -> Result<(), SendError> {
    if returned >= 0 {
        Ok(())
    } else if returned == GONE {
        Err(SendError::Gone)
    } else {
        Err(SendError::NoSink)
    }
}

#[cfg(kani)]
mod verification;

#[cfg(test)]
pub(crate) mod tests;
