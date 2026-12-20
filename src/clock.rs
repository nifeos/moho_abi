//! **The wall-clock contract**: the clock page's layout, the propose protocol and the policy the
//! service applies. Reading is a read-only mapping of [`ClockPage`] plus the monotonic counter,
//! setting is a read/write mapping of the same page through [`ClockWriter`], and proposing is an
//! endpoint [`policy::decide`] answers with a word [`request`] builds.
//! Wall-clock time is [`wall_nanoseconds`]: the counter plus an offset, and only the offset is ever
//! written, so a clock step cannot perturb `Instant`. Every time is nanoseconds since the Unix
//! epoch in a `u64`, which runs out in 2554.
//!
//! The identity is frozen: [`MAGIC`] is `CLOCKv01`, [`VERSION`] is 1.0 and [`INTERFACE_ID`] is
//! 8, and the layout is the seven words [`WORDS`] counts, in the order its documentation gives.
//! Every word of the page is an `AtomicU64`, so the module needs a target with 64-bit atomics; on
//! a target without them the crate leaves this module out, and the rest of it still builds.
//! Every page word past the magic is in the machine's own byte order, since no page leaves the
//! machine that writes it.
//!
//! The page's loom models run only in the crate's own test build under `--cfg loom`, where loom is
//! a development dependency, so no other build links it. *(Provisional ruling.)*
//!
//! A request the service cannot decode is answered with a
//! [`service_error`](crate::service_error) code in the reply's first word, never with a [`Status`]:
//! the wire spends no status on a malformed request, and every service's refusals read alike.
//! [`DecodeError::code`] names the code for each refusal.
//!
//! [`Status::from_reply`] and [`State::from_reply`] tell a refusal from an answer, carrying a
//! refusal as a [`Decoded`](crate::service_error::Decoded). *(Provisional ruling.)*
//!
//! A [`STATE`](Operation::STATE) request's second word is reserved, so the service refuses one
//! that is not zero; a [`PROPOSE`](Operation::PROPOSE) request's second word is the proposed time.
//!
//! [`Operation::decode`] refuses an opcode this contract does not define first, as the byte-sink
//! framing's decoder does, then a reserved bit of the first word, then a reserved bit of the
//! second. A refusal's reply carries the code's word first and 0 second. *(Provisional ruling.)*

//! # Examples
//!
//! A writer stamps a frame and publishes to it, and a reader reads the same seven words. Here the
//! frame is an array of seven `AtomicU64`; in a system it is a page both processes map.
//!
//! ```
//! use core::sync::atomic::AtomicU64;
//! use moho_abi::clock::{ClockPage, ClockWriter, NANOSECONDS_PER_SECOND, State, WORDS, offset_for};
//!
//! let frame = [const { AtomicU64::new(0) }; WORDS];
//! // SAFETY: `frame` is aligned and sized for the page by its type, an atomic may change through
//! // a shared reference, and the frame outlives the writer and the reader below.
//! let writer = unsafe { ClockWriter::new(core::ptr::from_ref(&frame).cast_mut()) };
//! let reader = unsafe { ClockPage::new(&frame) };
//!
//! // Before anyone publishes, the reader learns that the clock is unknown, and gets no time.
//! assert_eq!(reader.read().wall_nanoseconds(5), None);
//!
//! // The machine has been up for 5 seconds when the writer learns the wall time.
//! let monotonic = 5 * NANOSECONDS_PER_SECOND;
//! let now = 1_800_000_000 * NANOSECONDS_PER_SECOND;
//! writer.initialize();
//! let generation = writer.publish(State::SET, offset_for(now, monotonic));
//!
//! let reading = reader.read();
//! assert_eq!(reading.state, State::SET);
//! assert_eq!(reading.generation, generation);
//! assert_eq!(reading.wall_nanoseconds(monotonic), Some(now));
//! ```

// The atomics are loom's in the crate's own loom test build (`RUSTFLAGS="--cfg loom" cargo test`)
// and the real ones in every other build, which is what lets the `loom` model checker replay the
// clock page under every interleaving the C11 model permits. The algorithms below are written once
// and are the ones the clock service runs: only where the words live differs, and that is not what
// is being checked. loom is a development dependency, so no build of the crate for a user, with or
// without `--cfg loom`, links it.
#[cfg(not(all(test, loom)))]
use core::sync::atomic::{AtomicU64, Ordering, fence};

#[cfg(all(test, loom))]
use loom::sync::atomic::{AtomicU64, Ordering, fence};

/// Give the model checker a scheduling point inside a spin, and the CPU a hint outside one.
///
/// A writer spins while another writer holds the claim. On real hardware that is a few
/// instructions and `spin_loop` is the right hint. Under loom it is a **liveness hazard**: loom's
/// scheduler is cooperative, and a thread that spins without yielding can starve the writer whose
/// progress the spin is waiting for, so the model never terminates. `yield_now` tells loom this is
/// a point where the other thread must be allowed to run, which is exactly what the hardware does
/// for free. A reader never spins, so it never calls this.
#[inline]
fn spin_hint() {
    #[cfg(all(test, loom))]
    loom::thread::yield_now();
    #[cfg(not(all(test, loom)))]
    core::hint::spin_loop();
}

/// Nanoseconds in a second, the conversion every reader does exactly once.
#[doc(alias = "nanoseconds per second")]
pub const NANOSECONDS_PER_SECOND: u64 = 1_000_000_000;

/// Wall-clock nanoseconds, from the offset the clock page carries and the monotonic nanoseconds
/// the reader measured for itself.
///
/// Saturating rather than wrapping: an implausible offset should read as an implausible time, not
/// as a plausible one on the other side of the wrap.
///
/// # Examples
///
/// Setting the wall clock is writing an offset; the monotonic counter is not in the expression:
///
/// ```
/// use moho_abi::clock::{NANOSECONDS_PER_SECOND, offset_for, wall_nanoseconds};
///
/// // The machine has been up for 5 seconds and the service has just learned the wall time.
/// let monotonic = 5 * NANOSECONDS_PER_SECOND;
/// let now = 1_800_000_000 * NANOSECONDS_PER_SECOND;
/// let offset = offset_for(now, monotonic);
/// assert_eq!(wall_nanoseconds(offset, monotonic), now);
///
/// // Two seconds later, with nobody having touched anything.
/// let monotonic = 7 * NANOSECONDS_PER_SECOND;
/// assert_eq!(wall_nanoseconds(offset, monotonic), now + 2 * NANOSECONDS_PER_SECOND);
///
/// // An operator steps the clock a minute forward. Only the offset changes.
/// let stepped = offset_for(now + 60 * NANOSECONDS_PER_SECOND, monotonic);
/// assert_eq!(wall_nanoseconds(stepped, monotonic), now + 60 * NANOSECONDS_PER_SECOND);
/// assert_eq!(monotonic, 7 * NANOSECONDS_PER_SECOND); // untouched, and there is no way to touch it
/// ```
pub const fn wall_nanoseconds(offset_nanoseconds: u64, monotonic_nanoseconds: u64) -> u64 {
    offset_nanoseconds.saturating_add(monotonic_nanoseconds)
}

/// The offset that makes `monotonic_nanoseconds` read as `unix_nanoseconds`: what the clock service
/// writes when it learns the time. The inverse of [`wall_nanoseconds`].
///
/// A `monotonic_nanoseconds` past `unix_nanoseconds` saturates to an offset of zero, and
/// [`wall_nanoseconds`] then reads as uptime since the epoch, which is the reading this module
/// exists to prevent. [`policy::is_plausible`] makes that unreachable for a proposal or a real-time
/// clock (RTC) reading, since a plausible wall time exceeds any uptime a machine has, but
/// [`ClockWriter::publish`] accepts any offset from a holder of the set authority, so such a caller
/// owns the check.
pub const fn offset_for(unix_nanoseconds: u64, monotonic_nanoseconds: u64) -> u64 {
    unix_nanoseconds.saturating_sub(monotonic_nanoseconds)
}

// ================================================================================================
// What the machine knows about the time, which includes "nothing".
// ================================================================================================

/// **The states the wall clock can be in, and one of them is "I do not know".**
///
/// A clock that does not know the time must say so instead of guessing. A machine with no real-time clock (RTC), or
/// with an RTC reporting something impossible, must say so; confidently reporting 1970 plus uptime
/// is the failure, because the caller cannot tell it from a real answer.
///
/// It is the page's state word as written: a value this module does not name survives a read and
/// reads as known, since only [`State::UNKNOWN`] says the clock does not know.
///
/// The reply to [`Operation::STATE`] carries a state in the word that carries a refusal, so no
/// state ever takes a word that is negative as an `i64`, which
/// [`Code::from_word`](crate::service_error::Code::from_word) reads as a refusal.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct State(u64);

impl State {
    /// **The wall clock is unknown.** No clock page, no clock service, an RTC that is absent, or an
    /// RTC whose reading failed [`policy::is_plausible`]. The offset is meaningless and must
    /// not be used. This is also what a zeroed page reads as, so a page nobody has published to is
    /// honest by default rather than by initialization.
    pub const UNKNOWN: Self = Self(0);
    /// Set once at startup from the hardware real-time clock (RTC). As good as the battery-backed clock on the board,
    /// which on QEMU is the host's clock and on a real board is whatever the coin cell managed.
    #[doc(alias = "RTC")]
    pub const REAL_TIME_CLOCK: Self = Self(1);
    /// Set outright by an authority holding the page read/write: an operator, or the service's own
    /// startup on a machine where that is the only source.
    pub const SET: Self = Self(2);
    /// Set from a **proposal the service accepted**, which is where a network time client's work
    /// lands. Distinguished from [`SET`](Self::SET) because "an external source I bounded" and "a human told
    /// me" are different provenance, and the difference is exactly what a caller deciding whether
    /// to trust a certificate expiry wants.
    pub const SYNCHRONIZED: Self = Self(3);

    /// Whether this state means the machine actually knows the time.
    pub const fn is_known(self) -> bool {
        self.0 != Self::UNKNOWN.0
    }

    /// Read an [`Operation::STATE`] reply's first word: the state, or the refusal it carries
    /// instead. *(Name provisional.)*
    ///
    /// # Errors
    ///
    /// What [`Code::from_word`](crate::service_error::Code::from_word) decodes the word to when it
    /// is negative as an `i64`: the service refused the request.
    ///
    /// ```
    /// use moho_abi::clock::State;
    /// use moho_abi::service_error::{Code, Decoded};
    ///
    /// assert_eq!(State::from_reply(3), Ok(State::SYNCHRONIZED));
    /// let refusal = Code::InvalidInput.word().cast_unsigned();
    /// assert_eq!(State::from_reply(refusal), Err(Decoded::Code(Code::InvalidInput)));
    /// ```
    pub const fn from_reply(word: u64) -> Result<Self, crate::service_error::Decoded> {
        match crate::service_error::Code::from_word(word.cast_signed()) {
            Some(refusal) => Err(refusal),
            None => Ok(Self(word)),
        }
    }
}

impl From<u64> for State {
    fn from(word: u64) -> Self {
        Self(word)
    }
}

impl From<State> for u64 {
    fn from(state: State) -> u64 {
        state.0
    }
}

// ================================================================================================
// The clock page: the read authority, and the set authority, are mappings of these fifty-six bytes.
// ================================================================================================

/// The page's first eight bytes, so a reader can tell a published clock page from a zeroed frame or
/// from somebody else's page. They read `CLOCKv01` in memory on every target, and the two digits
/// are [`VERSION`]'s breaking part.
pub const MAGIC: [u8; 8] = *b"CLOCKv01";

/// [`MAGIC`] as the word the page's first atomic holds: its bytes in this target's order, so the
/// bytes in memory are the magic's.
pub const MAGIC_WORD: u64 = u64::from_ne_bytes(MAGIC);

/// This interface's version, 1.0: the breaking part in bits 31 to 16, the additions part in bits 15
/// to 0, held at zero, so any change a peer can see raises the breaking part. It covers every
/// number a second party compiles in: the page's seven-word layout and [`MAGIC`], the [`State`]
/// values, the [`request`] word and its [`Operation`]s, the [`Status`] values and the [`policy`]
/// bounds. `VERSION` rides in no message and on no page, only
/// in the pair a program declares. A break raises the breaking part and re-mints the magic's
/// digits in one change, which the changelog records.
pub const VERSION: u32 = 1 << 16;

// The magic's two digits are the breaking part.
const _: () = assert!(((MAGIC[6] - b'0') as u32 * 10 + (MAGIC[7] - b'0') as u32) == VERSION >> 16);

/// This interface's identity: 8, naming the clock page and its propose call. The number is this
/// interface's for good: no other interface takes it, and a format change is a new version, never a
/// new number. A program declares the pair of this id and [`VERSION`]; the system that links the
/// programs keeps the table of ids and holds it to that rule.
pub const INTERFACE_ID: u64 = 8;

/// The words the clock page uses: seven, at the indices [`MAGIC_WORD_INDEX`],
/// [`PUBLISH_WORD_INDEX`], [`CLAIM_WORD_INDEX`], [`STATE_WORD_INDEX`] and [`OFFSET_WORD_INDEX`]
/// give. The rest of the frame is reserved and must read as zero: a future field is a new index,
/// and an old reader that never learned about it is unaffected. Every page word past the magic is
/// in the machine's own byte order, since no page leaves the machine that writes it.
pub const WORDS: usize = 7;

// The layout, one list rather than seven scattered offsets. Word 0 is the magic, word 1 the publish
// count, word 2 the writers' claim, then two copies of the state and the offset: copy 0 in words 3
// and 4, copy 1 in words 5 and 6. The publish count's low bit names the copy readers use. A word's
// byte offset in the page is its index times eight.

/// The index of the page's word that holds [`MAGIC`]: word 0.
pub const MAGIC_WORD_INDEX: usize = 0;
/// The index of the publish count: word 1. A reader loads it before and after it reads a copy, and
/// its low bit names the copy readers use.
pub const PUBLISH_WORD_INDEX: usize = 1;
/// The index of the writers' claim: word 2. No reader looks at it.
pub const CLAIM_WORD_INDEX: usize = 2;
/// The indices of the state of copy 0 and of copy 1: words 3 and 5.
pub const STATE_WORD_INDEX: [usize; 2] = [3, 5];
/// The indices of the offset of copy 0 and of copy 1: words 4 and 6.
pub const OFFSET_WORD_INDEX: [usize; 2] = [4, 6];

/// The claim word's two values. A writer moves it from free to held with a compare-exchange before
/// it touches anything else, and back to free once its publish is visible. No reader looks at it.
const CLAIM_FREE: u64 = 0;
const CLAIM_HELD: u64 = 1;

/// The copy that holds the publish numbered `generation`: its low bit.
const fn copy_for(generation: u64) -> usize {
    (generation & 1) as usize
}

/// What a reader gets out of the page in one consistent look.
///
/// `Reading::default()` is the unknown reading, the one a zeroed page gives: [`State::UNKNOWN`],
/// an offset of zero and a generation of zero.
///
/// A new field may join these, so code outside this crate builds a reading from
/// `Reading::default()` and sets the fields it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct Reading {
    /// One of [`State`]'s values.
    pub state: State,
    /// Wall-clock nanoseconds at monotonic zero. Meaningless unless [`State::is_known`].
    #[doc(alias = "offset in nanoseconds")]
    pub offset_nanoseconds: u64,
    /// How many times the page has been published to: the publish count this reading came with. A
    /// reader that cares whether the clock stepped under it (a log, a cache with an expiry)
    /// compares this across two readings instead of comparing timestamps and guessing.
    pub generation: u64,
}

impl Reading {
    /// The wall-clock nanoseconds this reading gives at `monotonic_nanoseconds`, or `None` when the
    /// state says the clock is unknown, so an unknown clock never reads as uptime since 1970. The
    /// sum saturates, as the free [`wall_nanoseconds`] does.
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::clock::{NANOSECONDS_PER_SECOND, Reading, State};
    ///
    /// let mut reading = Reading::default();
    /// reading.offset_nanoseconds = 1_800_000_000 * NANOSECONDS_PER_SECOND;
    /// assert_eq!(reading.wall_nanoseconds(5), None); // the offset of an unknown clock is no time
    /// reading.state = State::SET;
    /// assert_eq!(reading.wall_nanoseconds(5), Some(1_800_000_000 * NANOSECONDS_PER_SECOND + 5));
    /// ```
    #[doc(alias = "wall clock")]
    pub const fn wall_nanoseconds(&self, monotonic_nanoseconds: u64) -> Option<u64> {
        if self.state.is_known() {
            Some(wall_nanoseconds(
                self.offset_nanoseconds,
                monotonic_nanoseconds,
            ))
        } else {
            None
        }
    }

    /// The wall-clock time this reading gives at `monotonic_nanoseconds`, as a [`Duration`] since
    /// the Unix epoch, or `None` when the state says the clock is unknown. The sum saturates, as
    /// [`wall_nanoseconds`] does.
    ///
    /// [`Duration`]: core::time::Duration
    ///
    /// # Examples
    ///
    /// ```
    /// use moho_abi::clock::{NANOSECONDS_PER_SECOND, Reading, State};
    ///
    /// let mut reading = Reading::default();
    /// reading.state = State::SYNCHRONIZED;
    /// reading.offset_nanoseconds = 1_800_000_000 * NANOSECONDS_PER_SECOND;
    /// let now = reading.since_unix_epoch(5 * NANOSECONDS_PER_SECOND);
    /// assert_eq!(now.map(|time| time.as_secs()), Some(1_800_000_005));
    /// assert_eq!(Reading::default().since_unix_epoch(5), None);
    /// ```
    pub const fn since_unix_epoch(
        &self,
        monotonic_nanoseconds: u64,
    ) -> Option<core::time::Duration> {
        if self.state.is_known() {
            Some(core::time::Duration::from_nanos(wall_nanoseconds(
                self.offset_nanoseconds,
                monotonic_nanoseconds,
            )))
        } else {
            None
        }
    }
}

/// **The clock page**, as seen through one process's mapping of it. Readers are many, writers are
/// several (any process holding the page read/write), and no lock can be held across an
/// address-space boundary, so the page keeps two copies of the time and a publish count, and **a
/// reader never waits on a writer**.
///
/// The writer fills the copy the current count does not name, then advances the count, which moves
/// every later reader to the new copy in one store. A reader loads the count, reads the copy it
/// names, and loads the count again: equal means the pair is whole. Unequal means a publish
/// finished during the read, and the reader goes again; a writer that has stopped finishes nothing,
/// so it never makes a reader retry. Writers exclude each other through a separate claim word,
/// which readers never touch, so a writer that stops holding the claim blocks only later writers.
///
/// This is the `timehands` ring of `sys/kern/kern_tc.c` in OpenBSD (revision 1.84) and FreeBSD
/// (`f5f924ebd309`): `tc_windup` writes the record after the current one, readers such as
/// `binuptime` check `th_generation` before and after. Here there are two records and one
/// generation word. The fences sit where FreeBSD's `atomic_thread_fence_rel` and
/// `atomic_thread_fence_acq` (OpenBSD's `membar_producer` and `membar_consumer`) sit. The
/// orderings, and what each pairs with, are at the stores and loads below.
///
/// # BUGS
///
/// - The orderings are checked against C11 by loom, not against Arm's or RISC-V's model.
/// - A writer stopped while it holds the claim blocks every later writer until a restarted writer's
///   [`ClockWriter::initialize`] gives the claim back. Readers keep reading the last
///   publish. Nothing in this module can tell a writer that stopped for good from one that is only
///   paused, so `initialize` trusts its caller to know: a paused writer that resumes after the
///   claim was given back writes beside the restarted one, and the two can fill the same copy or
///   hand out the same generation. The caller's knowledge that the old writer is gone is also what
///   orders that writer's last stores before the restart; nothing on the page does.
/// - The publish count is a `u64` and wraps after 2^64 publishes, at which point a reader that slept
///   across exactly 2^64 of them would accept a torn pair. A publish a nanosecond would take five
///   centuries to get there.
#[derive(Debug, Clone, Copy)]
pub struct ClockPage {
    base: *const AtomicU64,
}

// SAFETY: the whole point of the page is that several address spaces share it; every access below
// goes through atomics, so there is no non-atomic aliasing to protect against.
unsafe impl Send for ClockPage {}
// SAFETY: as for `Send` above: the page is shared by construction and every access goes through atomics, so there is no non-atomic aliasing to protect against.
unsafe impl Sync for ClockPage {}

impl ClockPage {
    /// Name the clock page mapped at `page`. The clock page has no safe reader over its bytes:
    /// writers publish while readers read, so every access is one of the page's atomic loads and
    /// stores, through this pointer.
    ///
    /// # Safety
    ///
    /// `page` must point at a mapped, 8-byte-aligned frame of [`WORDS`] words, and it must stay
    /// mapped for as long as this value is used. A read-only mapping is enough: a `ClockPage`
    /// only loads. A writer names the page with [`ClockWriter::new`] instead.
    pub const unsafe fn new(page: *const [AtomicU64; WORDS]) -> Self {
        ClockPage { base: page.cast() }
    }

    fn word(&self, i: usize) -> &AtomicU64 {
        // SAFETY: `new`'s contract is a mapped frame; `i` is always one of the `*_WORD_INDEX`
        // constants, all of which are below WORDS and therefore inside the frame.
        unsafe { &*self.base.add(i) }
    }

    /// One consistent look at the page. Never blocks a writer, never waits on one, and never
    /// fails: a page without the magic reads as [`State::UNKNOWN`], which is the truth about a
    /// frame nobody has published to.
    ///
    /// It loops only while publishes finish during its own look, which a stopped writer cannot do.
    pub fn read(&self) -> Reading {
        const UNKNOWN: Reading = Reading {
            state: State::UNKNOWN,
            offset_nanoseconds: 0,
            generation: 0,
        };
        // Acquire: pairs with the release store of the magic in `initialize`.
        if self.word(MAGIC_WORD_INDEX).load(Ordering::Acquire) != MAGIC_WORD {
            return UNKNOWN;
        }
        loop {
            if let Some(reading) = self.read_once() {
                return reading;
            }
        }
    }

    /// One attempt at a reading: `None` when a publish finished while it read, so the copy it read
    /// may have been rewritten under it.
    fn read_once(&self) -> Option<Reading> {
        // Acquire: pairs with the release store of the publish count in `flip`, so the copy this
        // count names holds at least the pair that publish wrote.
        let generation = self.word(PUBLISH_WORD_INDEX).load(Ordering::Acquire);
        let copy = copy_for(generation);
        let state = State(self.word(STATE_WORD_INDEX[copy]).load(Ordering::Relaxed));
        let offset_nanoseconds = self.word(OFFSET_WORD_INDEX[copy]).load(Ordering::Relaxed);
        // Keep the two data loads above the second load of the count. Without it the compiler or
        // the machine may move them after it, and the check would validate nothing.
        //
        // PAIR: the writer's `fence(Ordering::Release)` before its data stores in `fill`. If
        // either data load above read a store made after that fence, the two fences synchronize,
        // and the count the writer read before its fence (one below its own publish, and above the
        // `generation` this reader holds) is visible to the load below. So a copy rewritten under
        // this reader always shows as a moved count. Both halves must be here, because a reader is
        // in a different address space and reaches this page with no syscall: no message
        // rendezvous underneath supplies the edge.
        fence(Ordering::Acquire);
        // Equal, not "within one": a count one above ours can belong to a writer that is already
        // filling our copy for the publish after it, and equality is what proves no publish
        // finished. The full 64-bit count, not the copy bit, is what lets a reader that slept
        // across two publishes see that it did.
        (self.word(PUBLISH_WORD_INDEX).load(Ordering::Relaxed) == generation).then_some(Reading {
            state,
            offset_nanoseconds,
            generation,
        })
    }
}

/// **A writer's handle on the clock page**: the set authority. It carries
/// [`initialize`](Self::initialize), [`publish`](Self::publish) and
/// [`try_publish`](Self::try_publish), and [`read`](Self::read) for a writer that also reads.
///
/// A [`ClockPage`] only loads, so a process that maps the page read-only can hold one safely. A
/// `ClockWriter` stores, so its constructor demands a read/write mapping: a value built over a
/// read-only mapping would turn a safe call into a write the mapping does not allow.
#[derive(Debug, Clone, Copy)]
pub struct ClockWriter {
    page: ClockPage,
}

impl ClockWriter {
    /// Name the clock page mapped read/write at `page`, to write it.
    ///
    /// # Safety
    ///
    /// `page` must point at a mapped, 8-byte-aligned frame of [`WORDS`] words that is the clock
    /// page, or a zeroed frame about to become one through [`initialize`](Self::initialize). The
    /// mapping must allow reads and writes over the whole page, and it must stay mapped for as long
    /// as this value is used.
    pub const unsafe fn new(page: *mut [AtomicU64; WORDS]) -> Self {
        ClockWriter {
            page: ClockPage {
                base: page.cast_const().cast(),
            },
        }
    }

    fn word(&self, i: usize) -> &AtomicU64 {
        self.page.word(i)
    }

    /// One consistent look at the page, as [`ClockPage::read`] gives it.
    pub fn read(&self) -> Reading {
        self.page.read()
    }

    /// [`ClockPage`]'s single attempt at a reading, for the tests that race one against a writer.
    #[cfg(test)]
    fn read_once(&self) -> Option<Reading> {
        self.page.read_once()
    }

    /// Stamp a fresh frame as a clock page in the unknown state. The writer does this at start,
    /// before anyone else has a mapping on a fresh frame, so it needs no claim.
    ///
    /// **Calling it again is safe, and changes nothing a reader has seen.** A frame that already
    /// carries the magic is a page a previous run of the writer stamped, and readers may already
    /// map it, so it is left as it is: the publish count and both copies carry on, and a reader
    /// comparing `generation` across a restart never sees it go backward. The one exception is a
    /// claim left held by a writer that stopped inside a publish, which every later `publish` would
    /// wait on forever. The caller is the only writer and the one before it has stopped, so this
    /// gives the claim back. A copy that writer half filled is the spare one, which no reader is
    /// using and the next publish fills whole.
    ///
    /// The caller hands it a zeroed frame: `initialize` writes the seven words and nothing else,
    /// so the rest of the frame, which [`WORDS`] says is reserved and must read as zero, is whatever
    /// the frame held.
    ///
    /// The magic goes down **last**, with a release, so a reader that races the first publish sees
    /// either a page it does not recognize (and reports unknown) or a fully initialized one. Never
    /// a recognized page with garbage in it.
    pub fn initialize(&self) {
        // A compare-exchange of the magic for itself rather than a load: it answers the same
        // question (is the magic already there?) and writes nothing new. A lone load here left the
        // loom model of the first initialize with a single interleaving to check.
        //
        // No loom model fails with both its orderings made relaxed, and none should. Its acquire
        // pairs only with the first initialize's store of the magic, while what a restart relies
        // on, the stopped writer's count, reaches it through the stop, not the magic (BUGS). Its
        // release orders nothing, since this writer has stored nothing before it, and a reader
        // that acquires the magic synchronizes with that first store either way, because a
        // read-modify-write continues its release sequence. AcqRel is kept: it runs once per
        // restart, so the cost is nothing.
        if self
            .word(MAGIC_WORD_INDEX)
            .compare_exchange(MAGIC_WORD, MAGIC_WORD, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            if self.word(CLAIM_WORD_INDEX).load(Ordering::Relaxed) == CLAIM_HELD {
                // Release, as in `release`: the next writer's acquire in `take_claim` must see the
                // publish count as this writer sees it, or it may fill the copy readers are using.
                // That this writer sees the stopped one's last stores at all rests on the stop
                // itself, which the restart is ordered after (BUGS).
                self.word(CLAIM_WORD_INDEX)
                    .store(CLAIM_FREE, Ordering::Release);
            }
            return;
        }
        self.word(PUBLISH_WORD_INDEX).store(0, Ordering::Relaxed);
        self.word(CLAIM_WORD_INDEX)
            .store(CLAIM_FREE, Ordering::Relaxed);
        for copy in 0..2 {
            self.word(STATE_WORD_INDEX[copy])
                .store(State::UNKNOWN.0, Ordering::Relaxed);
            self.word(OFFSET_WORD_INDEX[copy])
                .store(0, Ordering::Relaxed);
        }
        // Release: a reader whose acquire load in `read` sees the magic sees every store above.
        self.word(MAGIC_WORD_INDEX)
            .store(MAGIC_WORD, Ordering::Release);
    }

    /// Write a new state and offset. **This is the set authority**: it needs nothing but a
    /// read/write mapping, because being able to write the offset is what setting the clock means.
    ///
    /// Waits while another writer holds the claim, and never makes a reader wait. Returns the new
    /// generation.
    pub fn publish(&self, new_state: State, offset_nanoseconds: u64) -> u64 {
        self.claim();
        self.publish_claimed(new_state, offset_nanoseconds)
    }

    /// [`publish`](Self::publish), or `None` without waiting when another writer holds the claim.
    /// A writer that must not wait on a stopped one (see the BUGS of [`ClockPage`]) calls this and
    /// decides for itself what to do instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use core::sync::atomic::AtomicU64;
    /// use moho_abi::clock::{ClockWriter, State, WORDS};
    ///
    /// let frame = [const { AtomicU64::new(0) }; WORDS];
    /// // SAFETY: `frame` is aligned and sized for the page by its type, an atomic may change
    /// // through a shared reference, and the frame outlives the writer.
    /// let writer = unsafe { ClockWriter::new(core::ptr::from_ref(&frame).cast_mut()) };
    /// writer.initialize();
    /// let generation = writer.publish(State::SET, 7);
    /// // With no other writer holding the claim, it publishes at once.
    /// assert_eq!(writer.try_publish(State::SET, 8), Some(generation + 1));
    /// ```
    #[doc(alias = "try_lock_write")]
    pub fn try_publish(&self, new_state: State, offset_nanoseconds: u64) -> Option<u64> {
        // A strong compare-exchange, not `take_claim`'s weak one: a weak one may fail with the
        // claim free, and this would then give up on a claim nobody holds. Acquire on success for
        // the reason `take_claim` gives.
        self.word(CLAIM_WORD_INDEX)
            .compare_exchange(CLAIM_FREE, CLAIM_HELD, Ordering::Acquire, Ordering::Relaxed)
            .ok()?;
        Some(self.publish_claimed(new_state, offset_nanoseconds))
    }

    /// Fill, flip and give the claim back, for a writer that holds the claim. Returns the new
    /// generation.
    fn publish_claimed(&self, new_state: State, offset_nanoseconds: u64) -> u64 {
        let generation = self.fill(new_state, offset_nanoseconds);
        self.flip(generation);
        self.release();
        generation
    }

    /// Take the writers' claim, waiting while another writer holds it.
    fn claim(&self) {
        while !self.take_claim() {
            spin_hint();
        }
    }

    /// Take the writers' claim if it is free, and say whether this writer now holds it.
    fn take_claim(&self) -> bool {
        // Acquire on success: pairs with the release store in `release`, so this writer sees the
        // last writer's publish count and its copy's stores, and its own stores to that copy two
        // publishes later are ordered after them.
        self.word(CLAIM_WORD_INDEX)
            .compare_exchange_weak(CLAIM_FREE, CLAIM_HELD, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    }

    /// Write the pair into the copy readers are not using, and return the generation it is for.
    /// The caller holds the claim.
    fn fill(&self, new_state: State, offset_nanoseconds: u64) -> u64 {
        // Relaxed: only a claim holder stores the count, and the claim's acquire already made the
        // last holder's store visible here.
        let generation = self
            .word(PUBLISH_WORD_INDEX)
            .load(Ordering::Relaxed)
            .wrapping_add(1);
        let copy = copy_for(generation);
        // **The count read above must be visible before the data stores below**, to any reader
        // that sees one of them. Those stores rewrite the copy that readers holding the count two
        // below `generation` read, and such a reader detects it only by finding the count moved.
        // This is the fence `tc_windup` in FreeBSD's `kern_tc.c` places after zeroing the
        // record's `th_generation` and before copying into it (`atomic_thread_fence_rel`; OpenBSD
        // has `membar_producer`, which orders stores only). There the earlier access is a store;
        // here the count is not rewritten before the fill, so it is the load above, and a release
        // fence orders earlier loads as well as earlier stores ahead of the stores after it. The
        // claim's acquire does not do this: an acquire orders later accesses after itself, not
        // earlier accesses ahead of later ones.
        //
        // PAIR: the reader's `fence(Ordering::Acquire)` in `read_once`.
        fence(Ordering::Release);
        self.word(STATE_WORD_INDEX[copy])
            .store(new_state.0, Ordering::Relaxed);
        self.word(OFFSET_WORD_INDEX[copy])
            .store(offset_nanoseconds, Ordering::Relaxed);
        generation
    }

    /// Move readers to the copy `fill` wrote.
    fn flip(&self, generation: u64) {
        // Release: pairs with the reader's acquire load of the count in `read_once`, so a reader
        // that sees `generation` sees the pair `fill` stored for it.
        self.word(PUBLISH_WORD_INDEX)
            .store(generation, Ordering::Release);
    }

    /// Give the claim back.
    fn release(&self) {
        // Release: pairs with the next writer's acquire in `take_claim`, carrying this publish's
        // count and copy to it. Without it the next writer may read a count older than this
        // publish's and fill the copy readers are using. Made relaxed, it fails the loom model of
        // two writers: the second reads the count as it was before the first publish, and both
        // are handed the same generation.
        self.word(CLAIM_WORD_INDEX)
            .store(CLAIM_FREE, Ordering::Release);
    }
}

// ================================================================================================
// The propose protocol: two words out, two words back, over one endpoint.
// ================================================================================================

// The opcode sits where every message contract of the crate puts it: bits 63 to 56 of a request's
// first word. The low 56 bits are reserved, sent as zero, and the service refuses a request that
// sets any of them.
use crate::OPERATION_SHIFT;

/// **An operation of the propose protocol** (a proposer to the clock service), spoken over an
/// endpoint `CALL`: the opcode in the top byte of the request's first word.
///
/// Deliberately tiny, and deliberately **not** a way to set the clock. Everything that arrives here
/// is a request the service is free to refuse, which is what makes the endpoint safe to hand to a
/// network time client: a compromised one can lie inside [`policy`]'s bounds and can do nothing
/// else at all. A value this module does not name survives [`operation`], and
/// [`Operation::decode`] refuses it as [`DecodeError::UnknownOperation`], so the service can answer
/// it as unknown.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Operation(u8);

impl Operation {
    /// `CALL(request(Operation::PROPOSE), proposed_unix_nanoseconds)`. Ask the service to move the
    /// wall clock to `proposed_unix_nanoseconds`. Reply `r0` is a [`Status`] and `r1` is the
    /// wall-clock nanoseconds in force afterwards (0 when the state is unknown), so a proposer
    /// learns what happened without needing a read mapping. A request the service cannot decode
    /// gets the refusal's code in `r0` and 0 in `r1`.
    pub const PROPOSE: Self = Self(1);

    /// `CALL(request(Operation::STATE), 0)`. Ask what the clock knows. Reply `r0` is a [`State`]
    /// and `r1` the wall-clock nanoseconds now (0 when unknown). The second word is reserved and
    /// sent as zero, and [`Operation::decode`] refuses a request that sets any of its bits. A
    /// refused request gets the refusal's code in `r0` and 0 in `r1`.
    ///
    /// Redundant for anyone holding the page, and that is fine: a proposer is exactly the process
    /// that may hold the endpoint and no mapping, and it has to know whether the clock is unknown
    /// (in which case its proposal bootstraps) or already running (in which case a step applies).
    pub const STATE: Self = Self(2);

    /// The operation of a request, read from its two words: refusing an opcode this contract does
    /// not define, then a first word that sets any reserved bit, then a [`STATE`](Self::STATE)
    /// request whose second word is not zero. A [`PROPOSE`](Self::PROPOSE) request's second word
    /// is the proposed time, so any value is taken.
    ///
    /// # Errors
    ///
    /// [`DecodeError::UnknownOperation`] when the opcode is neither [`PROPOSE`](Self::PROPOSE) nor
    /// [`STATE`](Self::STATE), whatever the other bits hold; otherwise
    /// [`DecodeError::ReservedBitsSet`] with `word` 0 when any of the first word's low 56 bits is
    /// set, and with `word` 1 when a `STATE` request's second word is not zero.
    pub const fn decode(request_word: u64, argument_word: u64) -> Result<Self, DecodeError> {
        let operation = operation(request_word);
        if operation.0 != Self::PROPOSE.0 && operation.0 != Self::STATE.0 {
            return Err(DecodeError::UnknownOperation { operation });
        }
        if request_word & ((1 << OPERATION_SHIFT) - 1) != 0 {
            return Err(DecodeError::ReservedBitsSet { word: 0 });
        }
        if operation.0 == Self::STATE.0 && argument_word != 0 {
            return Err(DecodeError::ReservedBitsSet { word: 1 });
        }
        Ok(operation)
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

/// Build a request's first word: the opcode in the top byte, and the reserved bits zero.
///
/// # Examples
///
/// A proposer, which holds the endpoint and no mapping, builds the word:
///
/// ```
/// use moho_abi::clock::{NANOSECONDS_PER_SECOND, Operation, operation, request};
///
/// let word = request(Operation::PROPOSE);
/// let proposed_unix_nanoseconds = 1_800_000_000 * NANOSECONDS_PER_SECOND;
/// // The endpoint call carries `word` and `proposed_unix_nanoseconds`; the service reads the word.
/// assert_eq!(Operation::decode(word, proposed_unix_nanoseconds), Ok(Operation::PROPOSE));
/// assert_eq!(operation(word), Operation::PROPOSE);
/// ```
pub const fn request(operation: Operation) -> u64 {
    (operation.0 as u64) << OPERATION_SHIFT
}

/// The opcode of a request word, whatever its reserved bits hold. [`Operation::decode`] is the
/// reader that refuses a set reserved bit.
pub const fn operation(word: u64) -> Operation {
    Operation((word >> OPERATION_SHIFT) as u8)
}

/// Why [`Operation::decode`] refused a request word. Each variant is its own cause, in the order
/// the decoder checks them, the same order as the byte-sink framing's decoder. *(Name
/// provisional.)*
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DecodeError {
    /// The opcode is one this contract does not define. The decoder checks it first, so a word
    /// that also sets a reserved bit is refused for this.
    #[non_exhaustive]
    UnknownOperation {
        /// The opcode the first word carries.
        operation: Operation,
    },
    /// A bit the contract reserves is set: one of the low 56 bits of the request's first word, or
    /// any bit of a [`STATE`](Operation::STATE) request's second word.
    #[non_exhaustive]
    ReservedBitsSet {
        /// Which word holds the bit: 0 for the first, 1 for the second.
        word: u8,
    },
}

impl DecodeError {
    /// The code the service answers this refusal with, in the reply's first word:
    /// [`UnknownOperation`](crate::service_error::Code::UnknownOperation) for an unknown opcode and
    /// [`InvalidInput`](crate::service_error::Code::InvalidInput) for a set reserved bit. *(Name
    /// provisional.)*
    ///
    /// ```
    /// use moho_abi::clock::Operation;
    /// use moho_abi::service_error::Code;
    ///
    /// let refused = Operation::decode(0xab << 56, 0).unwrap_err();
    /// assert_eq!(refused.code(), Code::UnknownOperation);
    /// ```
    pub const fn code(self) -> crate::service_error::Code {
        match self {
            DecodeError::UnknownOperation { .. } => crate::service_error::Code::UnknownOperation,
            DecodeError::ReservedBitsSet { .. } => crate::service_error::Code::InvalidInput,
        }
    }
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::UnknownOperation { operation } => {
                write!(
                    formatter,
                    "the request's opcode {} is not defined",
                    operation.0
                )
            }
            DecodeError::ReservedBitsSet { word } => {
                write!(formatter, "the request sets a reserved bit in word {word}")
            }
        }
    }
}

impl core::error::Error for DecodeError {}

/// The reply's first word for an [`Operation::PROPOSE`] the service judged. Every refusal here is
/// a policy answer rather than a failure. A request the service refuses before its policy, one it
/// cannot decode, takes a [`service_error`](crate::service_error) code in the same word instead
/// (see [`DecodeError::code`]), and [`Status::from_reply`] tells the two apart. A value this module
/// does not name survives a read.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Status(u64);

impl Status {
    /// The proposal was applied. The clock is now [`State::SYNCHRONIZED`].
    pub const ACCEPTED: Self = Self(0);
    /// Outside the sanity window entirely: [`policy::is_plausible`] says no machine running
    /// this code is at that instant. A proposal of 1970, or of 2038, lands here.
    pub const REFUSED_IMPLAUSIBLE: Self = Self(1);
    /// Plausible in the absolute, but more than [`policy::MAXIMUM_STEP_FORWARD_NANOSECONDS`] ahead
    /// of what the clock already believes.
    pub const REFUSED_TOO_FAR_FORWARD: Self = Self(2);
    /// Plausible in the absolute, but more than [`policy::MAXIMUM_STEP_BACKWARD_NANOSECONDS`]
    /// behind what the clock already believes. The asymmetry with forward is deliberate; see
    /// [`policy`].
    pub const REFUSED_TOO_FAR_BACKWARD: Self = Self(3);

    /// Read an [`Operation::PROPOSE`] reply's first word: the status, or the refusal it carries
    /// instead. *(Name provisional.)*
    ///
    /// # Errors
    ///
    /// What [`Code::from_word`](crate::service_error::Code::from_word) decodes the word to when it
    /// is negative as an `i64`: the service refused the request before its policy judged it.
    ///
    /// ```
    /// use moho_abi::clock::Status;
    /// use moho_abi::service_error::{Code, Decoded};
    ///
    /// assert_eq!(Status::from_reply(0), Ok(Status::ACCEPTED));
    /// let refusal = Code::UnknownOperation.word().cast_unsigned();
    /// assert_eq!(Status::from_reply(refusal), Err(Decoded::Code(Code::UnknownOperation)));
    /// ```
    pub const fn from_reply(word: u64) -> Result<Self, crate::service_error::Decoded> {
        match crate::service_error::Code::from_word(word.cast_signed()) {
            Some(refusal) => Err(refusal),
            None => Ok(Self(word)),
        }
    }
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

// ================================================================================================
// The policy: what the service does with a proposal, as a pure function.
// ================================================================================================

/// **The policy a proposal is judged by.**
///
/// It lives in the contract module rather than inside the service for two reasons. It is the part
/// worth testing on the host in milliseconds, and it is the part a proposer needs in order to be a
/// well-behaved one: a network time client that can predict the answer can decline to ask rather
/// than hammering the endpoint with proposals that will be refused. Stating the bounds publicly
/// costs nothing, because the authority was never secrecy about the bounds; it is that the
/// proposer cannot write the page.
pub mod policy {
    use super::{State, Status};

    /// **The build-era floor: 2026-01-01T00:00:00Z.** No machine running this code existed before
    /// it, so any claimed time below this is wrong no matter who said it.
    ///
    /// It is the escape from the network-time chicken-and-egg (Transport Layer Security (TLS) needs
    /// a roughly correct clock, and a correct clock needs TLS), chosen here on purpose. It is a
    /// **floor on plausibility, not a claim of accuracy**: passing it means "not obviously a lie",
    /// never "trustworthy".
    pub const NOT_BEFORE_NANOSECONDS: u64 = 1_767_225_600 * super::NANOSECONDS_PER_SECOND;

    /// The ceiling: 2100-01-01T00:00:00Z. Far enough out to be uncontroversial and near enough to
    /// catch the classic attacks, which push the clock past a certificate's expiry rather than
    /// nudging it.
    pub const NOT_AFTER_NANOSECONDS: u64 = 4_102_444_800 * super::NANOSECONDS_PER_SECOND;

    /// How far forward one accepted proposal may move a clock that already knows the time: an hour.
    /// Enough to absorb a machine that has been asleep, or an RTC an hour out because somebody set
    /// it to local time; not enough to walk the clock past an expiry in one step.
    pub const MAXIMUM_STEP_FORWARD_NANOSECONDS: u64 = 3600 * super::NANOSECONDS_PER_SECOND;

    /// How far **backward** one accepted proposal may move a clock that already knows the time: one
    /// second.
    ///
    /// The asymmetry is the whole point and it is not timidity. Moving forward skips over instants
    /// nobody has observed yet; moving backward makes instants happen twice, which is what breaks
    /// log ordering, cache expiries, build stamps and anything that recorded a timestamp and
    /// assumed it would not be reissued. Unix reaches for `adjtime` slewing largely because of
    /// this, and here the same conservatism is one constant instead of a mechanism, because
    /// `Instant` is never affected by any of it.
    pub const MAXIMUM_STEP_BACKWARD_NANOSECONDS: u64 = super::NANOSECONDS_PER_SECOND;

    // The asymmetry is a decision, not an accident, so it is a build-time fact rather than
    // something a reader has to notice: anyone "tidying" the two constants into one fails to
    // compile rather than quietly making backwards steps as free as forwards ones.
    const _: () = assert!(
        MAXIMUM_STEP_BACKWARD_NANOSECONDS < MAXIMUM_STEP_FORWARD_NANOSECONDS,
        "moving the clock backwards must stay far tighter than moving it forwards",
    );

    /// Whether an absolute instant is one a machine running this code could be at. The sanity
    /// window, applied to an RTC reading as well as to a proposal: an RTC that fails this is an RTC
    /// the service refuses to believe, and the clock stays [`State::UNKNOWN`] rather than becoming
    /// confidently wrong.
    pub const fn is_plausible(unix_nanoseconds: u64) -> bool {
        unix_nanoseconds >= NOT_BEFORE_NANOSECONDS && unix_nanoseconds < NOT_AFTER_NANOSECONDS
    }

    /// **The decision.** `current_state` and `current_unix_nanoseconds` are what the clock believes
    /// now; `proposed_unix_nanoseconds` is what the proposer asked for. The answer is one of [`Status`]'s values.
    ///
    /// The bootstrap case is the interesting one: when the clock is [`State::UNKNOWN`] there is
    /// nothing to step *from*, so a plausible proposal is accepted outright. That is not a hole,
    /// because a machine that does not know the time has no belief for a step limit to protect;
    /// the sanity window is the only guard that means anything, and it is applied.
    ///
    /// # Examples
    ///
    /// A compromised time client can lie inside these bounds and do nothing else:
    ///
    /// ```
    /// use moho_abi::clock::{NANOSECONDS_PER_SECOND, State, Status, policy};
    ///
    /// let now = 1_800_000_000 * NANOSECONDS_PER_SECOND;
    ///
    /// // A small correction, in either direction, is what a time client is for.
    /// assert_eq!(policy::decide(State::SYNCHRONIZED, now, now + NANOSECONDS_PER_SECOND / 2), Status::ACCEPTED);
    ///
    /// // Walking the clock past a certificate expiry in one step is the classic attack.
    /// assert_eq!(
    ///     policy::decide(State::SYNCHRONIZED, now, now + 2 * policy::MAXIMUM_STEP_FORWARD_NANOSECONDS),
    ///     Status::REFUSED_TOO_FAR_FORWARD,
    /// );
    ///
    /// // And the tighter half: a second forward is fine, a second and a half backward is not.
    /// assert_eq!(policy::decide(State::SYNCHRONIZED, now, now + 3 * NANOSECONDS_PER_SECOND / 2), Status::ACCEPTED);
    /// assert_eq!(
    ///     policy::decide(State::SYNCHRONIZED, now, now - 3 * NANOSECONDS_PER_SECOND / 2),
    ///     Status::REFUSED_TOO_FAR_BACKWARD,
    /// );
    ///
    /// // The bootstrap case: a machine that does not know the time has no belief for a step limit to
    /// // protect, so a plausible proposal is accepted outright. The sanity window still applies.
    /// assert_eq!(policy::decide(State::UNKNOWN, 0, now), Status::ACCEPTED);
    /// assert_eq!(policy::decide(State::UNKNOWN, 0, 0), Status::REFUSED_IMPLAUSIBLE);
    /// assert!(!policy::is_plausible(0)); // 1970 plus uptime is not a time this code can be running at
    /// ```
    pub const fn decide(
        current_state: State,
        current_unix_nanoseconds: u64,
        proposed_unix_nanoseconds: u64,
    ) -> Status {
        if !is_plausible(proposed_unix_nanoseconds) {
            return Status::REFUSED_IMPLAUSIBLE;
        }
        if !current_state.is_known() {
            return Status::ACCEPTED;
        }
        // At most one of the two is non-zero, so each limit sees only its own direction.
        let forward = proposed_unix_nanoseconds.saturating_sub(current_unix_nanoseconds);
        let backward = current_unix_nanoseconds.saturating_sub(proposed_unix_nanoseconds);
        if forward > MAXIMUM_STEP_FORWARD_NANOSECONDS {
            return Status::REFUSED_TOO_FAR_FORWARD;
        }
        if backward > MAXIMUM_STEP_BACKWARD_NANOSECONDS {
            return Status::REFUSED_TOO_FAR_BACKWARD;
        }
        Status::ACCEPTED
    }
}

#[cfg(kani)]
mod verification;

#[cfg(test)]
pub(crate) mod tests;

#[cfg(all(test, loom))]
mod interleavings;
