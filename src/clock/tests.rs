//! The clock page's tests: the policy's answers, the request word, the page written and read on
//! one thread and across threads, and the pinned identity. The tests that map a page use the real
//! atomics, so the loom build, which swaps them for loom's, leaves them out and runs the models of
//! `interleavings` in their place.

extern crate std;

use super::*;
use std::string::ToString;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::clock::INTERFACE_ID => 8,
    crate::clock::VERSION => 0x0001_0000,
    crate::clock::MAGIC => *b"CLOCKv01",
    crate::clock::NANOSECONDS_PER_SECOND => 1_000_000_000,
    crate::clock::WORDS => 7,
    crate::clock::MAGIC_WORD_INDEX => 0,
    crate::clock::PUBLISH_WORD_INDEX => 1,
    crate::clock::CLAIM_WORD_INDEX => 2,
    crate::clock::STATE_WORD_INDEX => [3, 5],
    crate::clock::OFFSET_WORD_INDEX => [4, 6],
    crate::clock::State::UNKNOWN => State::from(0u64),
    crate::clock::State::REAL_TIME_CLOCK => State::from(1u64),
    crate::clock::State::SET => State::from(2u64),
    crate::clock::State::SYNCHRONIZED => State::from(3u64),
    crate::OPERATION_SHIFT => 56,
    crate::clock::Operation::PROPOSE => Operation::from(1u8),
    crate::clock::Operation::STATE => Operation::from(2u8),
    crate::clock::Status::ACCEPTED => Status::from(0u64),
    crate::clock::Status::REFUSED_IMPLAUSIBLE => Status::from(1u64),
    crate::clock::Status::REFUSED_TOO_FAR_FORWARD => Status::from(2u64),
    crate::clock::Status::REFUSED_TOO_FAR_BACKWARD => Status::from(3u64),
    crate::clock::policy::NOT_BEFORE_NANOSECONDS => 1_767_225_600_000_000_000,
    crate::clock::policy::NOT_AFTER_NANOSECONDS => 4_102_444_800_000_000_000,
    crate::clock::policy::MAXIMUM_STEP_FORWARD_NANOSECONDS => 3_600_000_000_000,
    crate::clock::policy::MAXIMUM_STEP_BACKWARD_NANOSECONDS => 1_000_000_000,
}

/// A time inside the sanity window, used as "now" by the policy tests.
const NOW: u64 = 1_800_000_000 * NANOSECONDS_PER_SECOND; // 2027-01-15-ish

#[test]
fn the_sanity_window_rejects_the_two_lies_that_matter() {
    // 1970 is what a machine with no clock reports, and it is exactly what this module exists
    // to stop being mistaken for an answer.
    assert!(!policy::is_plausible(0));
    // The far future is where a clock attack aims: past every certificate's expiry.
    assert!(!policy::is_plausible(policy::NOT_AFTER_NANOSECONDS));
    assert!(policy::is_plausible(NOW));
    // 2038, where a 32-bit `time_t` wraps, is deliberately INSIDE the window. It is a real
    // instant this machine may run at, and refusing it would be treating a C bug as a fact
    // about time. Asserted so a future tightening of the ceiling has to mean it.
    assert!(policy::is_plausible(2_147_483_647 * NANOSECONDS_PER_SECOND));
}

#[test]
fn an_unknown_clock_accepts_any_plausible_proposal() {
    // The bootstrap: nothing to step from, so only the window applies.
    assert_eq!(
        policy::decide(State::UNKNOWN, 0, NOW),
        Status::ACCEPTED,
        "a machine that does not know the time has no belief a step limit could protect"
    );
    assert_eq!(
        policy::decide(State::UNKNOWN, 0, 0),
        Status::REFUSED_IMPLAUSIBLE,
        "but the window still applies, so 1970 is still refused"
    );
}

#[test]
fn a_known_clock_is_stepped_only_within_the_bounds() {
    let known = State::REAL_TIME_CLOCK;
    for (delta, want) in [
        (0i64, Status::ACCEPTED),
        (
            policy::MAXIMUM_STEP_FORWARD_NANOSECONDS as i64,
            Status::ACCEPTED, // exactly the limit is inside it
        ),
        (
            policy::MAXIMUM_STEP_FORWARD_NANOSECONDS as i64 + 1,
            Status::REFUSED_TOO_FAR_FORWARD,
        ),
        (
            -(policy::MAXIMUM_STEP_BACKWARD_NANOSECONDS as i64),
            Status::ACCEPTED,
        ),
        (
            -(policy::MAXIMUM_STEP_BACKWARD_NANOSECONDS as i64) - 1,
            Status::REFUSED_TOO_FAR_BACKWARD,
        ),
    ] {
        let proposed = (NOW as i64 + delta) as u64;
        assert_eq!(
            policy::decide(known, NOW, proposed),
            want,
            "a step of {delta} ns from a known clock"
        );
    }
}

#[test]
fn backwards_is_held_far_tighter_than_forwards() {
    let known = State::SYNCHRONIZED;
    let ten_minutes = 600 * NANOSECONDS_PER_SECOND;
    assert_eq!(
        policy::decide(known, NOW, NOW + ten_minutes),
        Status::ACCEPTED
    );
    assert_eq!(
        policy::decide(known, NOW, NOW - ten_minutes),
        Status::REFUSED_TOO_FAR_BACKWARD,
        "the same magnitude backwards makes instants happen twice, and is refused"
    );
}

#[test]
fn the_offset_round_trips_through_the_wall_clock() {
    let monotonic = 42 * NANOSECONDS_PER_SECOND;
    let offset = offset_for(NOW, monotonic);
    assert_eq!(wall_nanoseconds(offset, monotonic), NOW);
    // And the property the whole design is for: the offset changes, the monotonic input does
    // not, and the two are independent by construction.
    let stepped = offset_for(NOW + 5 * NANOSECONDS_PER_SECOND, monotonic);
    assert_eq!(
        wall_nanoseconds(stepped, monotonic) - NOW,
        5 * NANOSECONDS_PER_SECOND
    );
    assert_eq!(monotonic, 42 * NANOSECONDS_PER_SECOND);
}

#[test]
fn a_known_reading_converts_to_a_duration_since_the_epoch() {
    for known in [State::REAL_TIME_CLOCK, State::SET, State::SYNCHRONIZED] {
        let reading = Reading {
            state: known,
            offset_nanoseconds: NOW,
            generation: 3,
        };
        assert_eq!(
            reading.since_unix_epoch(1_500),
            Some(core::time::Duration::from_nanos(NOW + 1_500))
        );
        // The sum saturates rather than wraps.
        let far = Reading {
            offset_nanoseconds: u64::MAX,
            ..reading
        };
        assert_eq!(
            far.since_unix_epoch(1),
            Some(core::time::Duration::from_nanos(u64::MAX))
        );
    }
}

/// The request word is a wire format shared with the clock service at runtime; `request` and
/// `operation` must be inverses AND put the opcode in bits 63:56 exactly, because the service
/// on the other side of the endpoint decodes with its own copy of the constant. The numbers
/// are written out, so a renumbered operation fails here.
#[test]
fn the_request_word_is_the_wire_format_it_claims() {
    assert_eq!(request(Operation::PROPOSE), 1u64 << 56);
    assert_eq!(request(Operation::STATE), 2u64 << 56);
    assert_eq!(operation(request(Operation::STATE)), Operation::STATE);
    assert_eq!(operation(0), Operation::from(0));
    assert_eq!(operation(u64::MAX), Operation::from(0xff));
    assert_eq!(u64::from(Operation::from(0xff)), 0xff);
    assert_eq!(u8::from(Operation::PROPOSE), 1);
    assert_eq!(u8::from(Operation::STATE), 2);
}

/// The decoder takes the two defined operations, refuses an unknown opcode first, whatever the
/// reserved bits hold, and then a word that sets any reserved bit; each refusal names the code the
/// service answers it with.
#[test]
fn an_unknown_opcode_is_refused_before_a_reserved_bit() {
    use crate::service_error::Code;
    for known in [Operation::PROPOSE, Operation::STATE] {
        assert_eq!(Operation::decode(request(known), 0), Ok(known));
        for bit in 0..OPERATION_SHIFT {
            let refused = Operation::decode(request(known) | 1 << bit, 0);
            assert_eq!(refused, Err(DecodeError::ReservedBitsSet { word: 0 }));
        }
    }
    for opcode in [0u8, 3, 0xab, 0xff] {
        let unknown = DecodeError::UnknownOperation {
            operation: Operation::from(opcode),
        };
        let word = request(Operation::from(opcode));
        assert_eq!(Operation::decode(word, 0), Err(unknown));
        assert_eq!(Operation::decode(word | 1, 0), Err(unknown));
        assert_eq!(Operation::decode(word | 1 << 55, 0), Err(unknown));
    }
    let unknown = Operation::decode(0xab << 56 | 0x30, 0).unwrap_err();
    assert_eq!(unknown.code(), Code::UnknownOperation);
    assert_eq!(
        unknown.to_string(),
        "the request's opcode 171 is not defined"
    );
    let reserved = Operation::decode(request(Operation::STATE) | 0x30, 0).unwrap_err();
    assert_eq!(reserved.code(), Code::InvalidInput);
    assert_eq!(
        reserved.to_string(),
        "the request sets a reserved bit in word 0"
    );
}

/// A `STATE` request's second word is reserved, so any bit set there is refused, after the opcode
/// and the first word's reserved bits; a `PROPOSE` request's second word is the proposed time,
/// and any value is taken.
#[test]
fn a_state_request_refuses_a_non_zero_argument_word() {
    use crate::service_error::Code;
    for bit in 0..64 {
        let argument_word = 1u64 << bit;
        let state = request(Operation::STATE);
        let refused = Operation::decode(state, argument_word);
        assert_eq!(refused, Err(DecodeError::ReservedBitsSet { word: 1 }));
        let propose = request(Operation::PROPOSE);
        assert_eq!(
            Operation::decode(propose, argument_word),
            Ok(Operation::PROPOSE)
        );
        let request_word_refusal = Operation::decode(state | 1, argument_word);
        assert_eq!(
            request_word_refusal,
            Err(DecodeError::ReservedBitsSet { word: 0 })
        );
        let unknown = Operation::decode(0xab << 56, argument_word).unwrap_err();
        assert_eq!(unknown.code(), Code::UnknownOperation);
    }
    let refused = Operation::decode(request(Operation::STATE), u64::MAX).unwrap_err();
    assert_eq!(refused.code(), Code::InvalidInput);
    assert_eq!(
        refused.to_string(),
        "the request sets a reserved bit in word 1"
    );
}

/// The numbers each typed word carries on the wire and on the page, written out: a reader
/// built against another value misreads it.
#[test]
fn every_named_word_has_its_frozen_number() {
    let states = [
        State::UNKNOWN,
        State::REAL_TIME_CLOCK,
        State::SET,
        State::SYNCHRONIZED,
    ];
    assert_eq!(states.map(u64::from), [0, 1, 2, 3]);
    assert_eq!(State::from(9), State::from(9));
    assert!(State::from(9).is_known());
    assert_eq!(State::default(), State::UNKNOWN);
    let statuses = [
        Status::ACCEPTED,
        Status::REFUSED_IMPLAUSIBLE,
        Status::REFUSED_TOO_FAR_FORWARD,
        Status::REFUSED_TOO_FAR_BACKWARD,
    ];
    assert_eq!(statuses.map(u64::from), [0, 1, 2, 3]);
    assert_eq!(u64::from(Status::from(7)), 7);
}

/// A reading of an unknown clock gives no wall time, whatever its offset; a known one gives
/// the saturating sum.
#[test]
fn a_reading_gives_a_wall_time_only_when_the_clock_is_known() {
    let mut reading = Reading {
        offset_nanoseconds: NOW,
        ..Reading::default()
    };
    assert_eq!(reading.wall_nanoseconds(5), None);
    for state in [State::REAL_TIME_CLOCK, State::SET, State::SYNCHRONIZED] {
        reading.state = state;
        assert_eq!(reading.wall_nanoseconds(5), Some(NOW + 5));
        assert_eq!(reading.wall_nanoseconds(u64::MAX), Some(u64::MAX));
    }
}

/// A reply's first word carries a state or a status where a refusal carries its code, so no named
/// state or status may be negative as an `i64`: each reads back as itself, not as a refusal.
#[test]
fn no_state_or_status_reads_as_a_refusal() {
    for state in [
        State::UNKNOWN,
        State::REAL_TIME_CLOCK,
        State::SET,
        State::SYNCHRONIZED,
    ] {
        assert_eq!(State::from_reply(u64::from(state)), Ok(state));
    }
    for status in [
        Status::ACCEPTED,
        Status::REFUSED_IMPLAUSIBLE,
        Status::REFUSED_TOO_FAR_FORWARD,
        Status::REFUSED_TOO_FAR_BACKWARD,
    ] {
        assert_eq!(Status::from_reply(u64::from(status)), Ok(status));
    }
}

/// A refusal word reads as the service-error code it carries, never as a state or a status; a
/// word past the services' range is a protocol violation; and a non-negative word this module
/// does not name survives as itself.
#[test]
fn a_reply_word_is_a_state_or_status_or_a_refusal() {
    use crate::service_error::{Code, Decoded};
    for code in [Code::UnknownOperation, Code::InvalidInput] {
        let word = code.word().cast_unsigned();
        assert_eq!(Status::from_reply(word), Err(Decoded::Code(code)));
        assert_eq!(State::from_reply(word), Err(Decoded::Code(code)));
    }
    let past_range = (-4096_i64).cast_unsigned();
    assert_eq!(
        Status::from_reply(past_range),
        Err(Decoded::ProtocolViolation)
    );
    assert_eq!(
        State::from_reply(past_range),
        Err(Decoded::ProtocolViolation)
    );
    assert_eq!(Status::from_reply(u64::MAX), Err(Decoded::Unrecognized(-1)));
    let largest = i64::MAX.cast_unsigned();
    assert_eq!(Status::from_reply(4), Ok(Status::from(4)));
    assert_eq!(Status::from_reply(largest), Ok(Status::from(largest)));
    assert_eq!(State::from_reply(largest), Ok(State::from(largest)));
}

/// The frozen identity, written out as literals. A reader built against another value reads
/// the page as no clock page at all, so a change here is a new version of the interface, never
/// an edit: a layout break bumps [`VERSION`] and the magic's digits together, and this test
/// with them, and the id never changes.
#[test]
fn the_identity_is_the_one_readers_were_built_against() {
    assert_eq!(MAGIC, *b"CLOCKv01");
    assert_eq!(MAGIC_WORD.to_ne_bytes(), *b"CLOCKv01");
    assert_eq!(VERSION, 1 << 16);
    assert_eq!(INTERFACE_ID, 8);
}

/// The plausibility window's endpoints are seconds times a billion, and the multiplication is
/// exactly the kind of arithmetic a mutant can quietly break (a `/` there made the floor
/// microscopic, and every implausible proposal became plausible). Pin the products.
#[test]
// Asserting on constants is this test's entire purpose: the constant is the thing a mutant
// rewrites, and the assertion is what notices.
#[allow(clippy::assertions_on_constants)]
fn the_sanity_window_is_where_it_says() {
    assert_eq!(policy::NOT_BEFORE_NANOSECONDS, 1_767_225_600_000_000_000);
    assert_eq!(policy::NOT_AFTER_NANOSECONDS, 4_102_444_800_000_000_000);
    assert!(policy::NOT_BEFORE_NANOSECONDS < policy::NOT_AFTER_NANOSECONDS);
}

/// The tests that map a page and touch its words, which the loom build leaves out: there the page's
/// atomics are loom's, and a loom atomic lives only inside a model.
#[cfg(not(loom))]
mod page {
    use super::*;

    /// `buffer` written as a mapped [`ClockWriter`] for the length of `f`, and the one place these
    /// tests argue `ClockWriter::new`'s contract. The page is lent to `f` by reference; a test that copied it
    /// out would break the argument, and none does.
    fn with_page<R>(buffer: &[AtomicU64; WORDS], f: impl FnOnce(&ClockWriter) -> R) -> R {
        // SAFETY: `buffer` is live, sized and aligned for the page by its type, and borrowed for
        // the whole call, so it outlives every use of the page inside `f`. Its words are atomics,
        // which may change through a shared reference, so the pointer allows the writes.
        f(&unsafe { ClockWriter::new(core::ptr::from_ref(buffer).cast_mut()) })
    }

    /// A zeroed frame is a frame nobody published to, and it must read as "unknown" rather than as
    /// "1970". This is the default-honest property, and it is the one a reader gets for free when a
    /// clock service failed to start at all.
    #[test]
    fn a_zeroed_page_reads_as_unknown() {
        let frame = [const { AtomicU64::new(0) }; WORDS];
        with_page(&frame, |page| {
            assert_eq!(
                page.read(),
                Reading {
                    state: State::UNKNOWN,
                    offset_nanoseconds: 0,
                    generation: 0,
                }
            );
            assert!(!page.read().state.is_known());
        });
    }

    /// A restarted writer calls `initialize` on a frame readers already map. The page must keep what
    /// it holds: the state, the offset and above all the generation, which a reader compares across
    /// time and which must never go backward.
    #[test]
    fn initializing_a_page_again_keeps_what_was_published() {
        let frame = [const { AtomicU64::new(0) }; WORDS];
        with_page(&frame, |page| {
            page.initialize();
            page.publish(State::REAL_TIME_CLOCK, 7);
            let published_generation = page.publish(State::SYNCHRONIZED, 9);
            let before = page.read();
            assert_eq!(before.generation, published_generation);
            let words: [u64; WORDS] = core::array::from_fn(|i| frame[i].load(Ordering::Relaxed));

            page.initialize();
            // The raw words first: the count, the claim and both copies, every one where it was.
            let after: [u64; WORDS] = core::array::from_fn(|i| frame[i].load(Ordering::Relaxed));
            assert_eq!(
                after, words,
                "a restart leaves every word of the page where it was"
            );
            assert_eq!(page.read(), before, "a restart leaves the page as it was");
            assert_eq!(
                page.publish(State::REAL_TIME_CLOCK, 11),
                published_generation + 1,
                "and the count carries on from where it was"
            );
        });
    }

    /// A writer that stopped between taking the claim and giving it back leaves it held, and no
    /// later writer can publish past it. The restarted writer is the only one, so `initialize`
    /// gives the claim back and touches nothing else: the count and the copy readers use stay as
    /// they were, and the next publish overwrites the spare copy the stopped writer half filled.
    #[test]
    fn initializing_a_page_with_an_abandoned_claim_gives_it_back() {
        let frame = [const { AtomicU64::new(0) }; WORDS];
        with_page(&frame, |page| {
            page.initialize();
            let first = page.publish(State::REAL_TIME_CLOCK, 7);
            let before = page.read();
            // The stopped writer: it took the claim and filled the spare copy, and never flipped.
            take_free_claim(page);
            page.fill(State::SYNCHRONIZED, 9);

            page.initialize();
            assert_eq!(frame[CLAIM_WORD_INDEX].load(Ordering::Relaxed), CLAIM_FREE);
            assert_eq!(frame[PUBLISH_WORD_INDEX].load(Ordering::Relaxed), first);
            assert_eq!(
                page.read(),
                before,
                "the restart showed a reader the half-filled copy"
            );
            assert_eq!(page.publish(State::SYNCHRONIZED, 11), first + 1);
            assert_eq!(
                page.read(),
                Reading {
                    state: State::SYNCHRONIZED,
                    offset_nanoseconds: 11,
                    generation: first + 1,
                }
            );
        });
    }

    #[test]
    fn a_published_page_reads_back_and_counts_generations() {
        let frame = [const { AtomicU64::new(0) }; WORDS];
        with_page(&frame, |page| {
            page.initialize();
            assert_eq!(
                page.read().state,
                State::UNKNOWN,
                "init is honest, not 1970"
            );

            assert_eq!(page.publish(State::REAL_TIME_CLOCK, 7), 1);
            assert_eq!(
                page.read(),
                Reading {
                    state: State::REAL_TIME_CLOCK,
                    offset_nanoseconds: 7,
                    generation: 1,
                }
            );

            assert_eq!(page.publish(State::SYNCHRONIZED, 9), 2);
            assert_eq!(
                page.read().generation,
                2,
                "a reader can see the clock moved"
            );
        });
    }

    /// The page's whole reason for two copies, stated where a refactor will trip over it: a writer
    /// that stops anywhere inside a publish leaves the last publish readable, at once and whole. A
    /// single-threaded test can call `read` here because a reader no longer waits on anything.
    #[test]
    fn a_writer_stopped_inside_a_publish_leaves_the_last_publish_readable() {
        let frame = [const { AtomicU64::new(0) }; WORDS];
        with_page(&frame, |page| {
            page.initialize();
            page.publish(State::REAL_TIME_CLOCK, 7);
            let before = page.read();

            // A writer takes the claim and fills the other copy, then stops for good.
            page.claim();
            assert_eq!(page.fill(State::SYNCHRONIZED, 11), 2);
            assert_eq!(
                page.read_once(),
                Some(before),
                "a stopped writer must not make a reader retry, let alone wait"
            );
            assert!(
                !page.take_claim(),
                "and it still holds the claim against writers"
            );

            // The writer that resumes finishes the publish the way `publish` would.
            page.flip(2);
            page.release();
            assert_eq!(
                page.read(),
                Reading {
                    state: State::SYNCHRONIZED,
                    offset_nanoseconds: 11,
                    generation: 2,
                }
            );
        });
    }

    /// Take the claim, which must be free. One [`ClockWriter::take_claim`] does not show that: its
    /// compare-exchange is the weak one, which may fail on a free claim (Miri makes it), so this
    /// checks the claim word and then takes it as a publish does.
    fn take_free_claim(page: &ClockWriter) {
        assert_eq!(
            page.word(CLAIM_WORD_INDEX).load(Ordering::Relaxed),
            CLAIM_FREE,
            "the claim is not free"
        );
        page.claim();
    }

    /// How long [`finishes_promptly`] waits. A publish or a read takes microseconds; this leaves a
    /// loaded machine room and stays under the mutation tool's own timeout.
    const WATCHDOG: std::time::Duration = std::time::Duration::from_secs(5);

    /// A page on a frame that lives for the rest of the test process, so threads can share it. Each
    /// caller brings a `static` of its own, which Miri, unlike a leaked box, does not report.
    fn static_page(frame: &'static [AtomicU64; WORDS]) -> ClockWriter {
        // SAFETY: the frame is a static, so it is live, sized and aligned for the page for the rest
        // of the process, which outlives every copy of the page. Its words are atomics, which may
        // change through a shared reference, so the pointer allows the writes.
        unsafe { ClockWriter::new(core::ptr::from_ref(frame).cast_mut()) }
    }

    /// Run `f` on its own thread and end the whole test process if it has not returned within
    /// [`WATCHDOG`]. The failure these tests look for is a publish or a read that spins for ever,
    /// and a hung test would only hold the suite open until the mutation tool's timeout, which
    /// reports a hang rather than a failure. Exiting turns the spin into a failing run, and it
    /// ends the other tests that spin with it.
    fn finishes_promptly<T: Send + 'static>(
        what: &str,
        f: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(f());
        });
        match finished.recv_timeout(WATCHDOG) {
            Ok(value) => value,
            Err(_) => {
                std::eprintln!("{what} did not finish within {WATCHDOG:?}; ending the test run");
                std::process::exit(1)
            }
        }
    }

    /// With no other writer, a publish takes and gives back the claim, and a read returns the
    /// last publish on its first look.
    #[test]
    fn a_publish_and_a_read_finish_with_no_other_writer() {
        static FRAME: [AtomicU64; WORDS] = [const { AtomicU64::new(0) }; WORDS];
        let page = static_page(&FRAME);
        let (first, whole) = finishes_promptly("two publishes and a read", move || {
            page.initialize();
            page.publish(State::REAL_TIME_CLOCK, 7);
            page.publish(State::SYNCHRONIZED, 11);
            (page.read_once(), page.read())
        });
        let want = Reading {
            state: State::SYNCHRONIZED,
            offset_nanoseconds: 11,
            generation: 2,
        };
        assert_eq!(first, Some(want), "a look with no publish running is whole");
        assert_eq!(whole, want);
    }

    /// A publish waits while another writer holds the claim, and finishes once it is given back.
    #[test]
    fn a_publish_waits_for_a_claim_another_writer_holds() {
        static FRAME: [AtomicU64; WORDS] = [const { AtomicU64::new(0) }; WORDS];
        let page = static_page(&FRAME);
        finishes_promptly("the first publish", move || {
            page.initialize();
            page.publish(State::REAL_TIME_CLOCK, 7);
        });
        // The first publish gave the claim back.
        take_free_claim(&page);
        let waiting = std::thread::spawn(move || page.publish(State::SYNCHRONIZED, 11));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(
            page.read().generation,
            1,
            "a publish must not run while another writer holds the claim"
        );
        page.release();
        assert_eq!(
            finishes_promptly("the waiting publish", move || waiting.join().unwrap()),
            2
        );
        assert_eq!(page.read().generation, 2);
    }

    /// The frozen layout, word by word, as literals: a publish writes the copy the new count
    /// names and leaves the other copy holding the publish before it.
    #[test]
    fn the_layout_keeps_its_frozen_words() {
        let frame = [const { AtomicU64::new(0) }; WORDS];
        let words = || frame.each_ref().map(|w| w.load(Ordering::Relaxed));
        with_page(&frame, |page| {
            page.initialize();
            assert_eq!(words(), [MAGIC_WORD, 0, 0, 0, 0, 0, 0]);
            page.publish(State::REAL_TIME_CLOCK, 7);
            assert_eq!(words(), [MAGIC_WORD, 1, 0, 0, 0, 1, 7]);
            page.publish(State::SYNCHRONIZED, 9);
            assert_eq!(
                words(),
                [
                    MAGIC_WORD,
                    2,
                    0,
                    u64::from(State::SYNCHRONIZED),
                    9,
                    u64::from(State::REAL_TIME_CLOCK),
                    7
                ]
            );
        });
        assert_eq!(WORDS, 7);
        assert_eq!(MAGIC_WORD_INDEX, 0);
        assert_eq!(PUBLISH_WORD_INDEX, 1);
        assert_eq!(CLAIM_WORD_INDEX, 2);
        assert_eq!(STATE_WORD_INDEX, [3, 5]);
        assert_eq!(OFFSET_WORD_INDEX, [4, 6]);
    }

    #[test]
    fn the_default_reading_is_the_one_a_zeroed_page_gives() {
        let frame = [const { AtomicU64::new(0) }; WORDS];
        with_page(&frame, |page| assert_eq!(page.read(), Reading::default()));
        assert_eq!(Reading::default().since_unix_epoch(NOW), None);
    }

    /// `try_publish` gives up while another writer holds the claim, leaves the page as it was,
    /// and publishes as `publish` does once the claim is free.
    #[test]
    fn try_publish_gives_up_only_while_the_claim_is_held() {
        let buffer = [const { AtomicU64::new(0) }; WORDS];
        with_page(&buffer, |page| {
            page.initialize();
            assert_eq!(page.try_publish(State::SET, 7), Some(1));
            buffer[CLAIM_WORD_INDEX].store(CLAIM_HELD, Ordering::Relaxed);
            assert_eq!(page.try_publish(State::SYNCHRONIZED, 9), None);
            assert_eq!(buffer[CLAIM_WORD_INDEX].load(Ordering::Relaxed), CLAIM_HELD);
            let expected = Reading {
                state: State::SET,
                offset_nanoseconds: 7,
                generation: 1,
            };
            assert_eq!(page.read(), expected);
            buffer[CLAIM_WORD_INDEX].store(CLAIM_FREE, Ordering::Relaxed);
            assert_eq!(page.try_publish(State::SYNCHRONIZED, 9), Some(2));
            assert_eq!(buffer[CLAIM_WORD_INDEX].load(Ordering::Relaxed), CLAIM_FREE);
            assert_eq!(page.read().state, State::SYNCHRONIZED);
        });
    }
}
