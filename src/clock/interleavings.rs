//! **The clock page is a sharp weak-memory target.** It is a hand-rolled lock-free protocol
//! whose reader and writers run in *different address spaces*, with no lock available between
//! them, and its own documentation says the memory ordering is the point rather than
//! decoration. On x86 a sloppy version passes forever; on aarch64 and riscv64 it does not.
//!
//! The models hold three claims: a reader never returns a torn pair (two harnesses, one of
//! them across two publishes), a stopped writer never makes a reader wait, and two writers
//! never interleave, whether they take the claim through `publish` or `try_publish`.
//!
//! Each acquire and release on the page was made relaxed in turn, and each fence reduced to a
//! compiler fence, since loom refuses a relaxed one, and the run repeated. Every one fails some
//! model except the compare-exchange `initialize` uses to find the magic already there. That one
//! needs no ordering, for the reason its comment gives; it keeps the stronger one because the
//! restart path runs once.
//!
//! Run with `RUSTFLAGS="--cfg loom" cargo test --release clock`.

extern crate std;

use loom::thread;
use std::boxed::Box;

use super::*;

/// What a frame holds before `initialize`: whatever its last owner left there, which is
/// neither the magic nor any state a reader accepts.
const LEFTOVER: u64 = 0xA5A5_A5A5_A5A5_A5A5;

/// A clock page backed by loom atomics rather than by a mapped frame.
///
/// The crate's own `ClockPage` is a raw pointer into a shared page, which is exactly right for
/// something two address spaces map and exactly wrong for a model checker, whose atomics carry
/// per-execution state and cannot be conjured from an address. Leaking a real array of loom
/// atomics and pointing the ordinary `ClockWriter` at it means **the algorithm under test is the
/// algorithm that ships**: `read`, `publish` and `initialize` are not reimplemented here, only
/// the addressing is. The leak is per model execution and is seven words wide.
///
/// Every word starts as [`LEFTOVER`], not zero. A zeroed copy reads as `UNKNOWN` with offset
/// zero, which is also what `initialize` writes, so on a zeroed frame a reader that got past
/// the magic too early would read a plausible page and no harness could tell.
fn page() -> ClockWriter {
    let words: &'static [AtomicU64; WORDS] =
        Box::leak(Box::new(core::array::from_fn(|_| AtomicU64::new(LEFTOVER))));
    // SAFETY: `ClockWriter::new` wants a mapped, 8-byte-aligned frame of at least `WORDS` words
    // that stays mapped for the value's life. A leaked array of exactly `WORDS` atomics is all
    // three: it is aligned by the type, it is never freed, and `word()` indexes it with the
    // same pointer arithmetic it would use on a frame.
    unsafe { ClockWriter::new(core::ptr::from_ref(words).cast_mut()) }
}

/// Runs `read` on a thread of its own, and hands back its handle.
///
/// The reader never stores and never spins, so on the model's main thread it finishes before
/// a spawned writer has a pending operation, and loom's partial-order reduction then sees no
/// race to explore: a harness written that way ran once. A reader on its own thread is
/// pending beside the writer, so every interleaving of the two is explored. Making the flip a
/// relaxed store is caught this way and was missed the other way.
fn spawn_reader<T: 'static>(
    page: ClockWriter,
    read: impl FnOnce(ClockWriter) -> T + 'static,
) -> thread::JoinHandle<T> {
    thread::spawn(move || read(page))
}

/// Non-vacuity, across executions rather than within one. A model checker explores every
/// interleaving, and a harness whose interesting branch no execution reaches passes while
/// checking nothing; each harness marks the branches it expects and asserts, after the model
/// ends, that some execution reached each one.
struct Reached(core::sync::atomic::AtomicBool);
impl Reached {
    const fn new() -> Self {
        Self(core::sync::atomic::AtomicBool::new(false))
    }
    fn mark(&self) {
        self.0.store(true, core::sync::atomic::Ordering::Relaxed);
    }
    fn assert(&self, what: &str) {
        assert!(
            self.0.load(core::sync::atomic::Ordering::Relaxed),
            "vacuous harness: no execution ever reached {what}, so nothing was checked"
        );
    }
}

/// **A restarted writer's `initialize` is invisible to a reader.** The page already holds a
/// publish and readers already map it; the writer starts again and initializes the same frame
/// while a reader reads. Every reading is the publish, whole, and never the unknown state a
/// fresh stamp would show.
#[test]
fn a_restarted_initialize_never_shows_a_reader_a_reset_page() {
    loom::model(|| {
        let page = page();
        page.initialize();
        page.publish(State::REAL_TIME_CLOCK, 1_000);

        let restarted = {
            let p = page;
            thread::spawn(move || p.initialize())
        };

        let r = page.read();
        assert_eq!(
            (r.state, r.offset_nanoseconds, r.generation),
            (State::REAL_TIME_CLOCK, 1_000, 1),
            "a reader saw the page reset by a restart"
        );

        restarted.join().unwrap();
    });
}

/// **A claim a restart gives back carries the stopped writer's publish to the next writer.**
///
/// One thread is the writer and its restart, in program order, which stands for what the
/// caller of `initialize` is trusted to know: the old writer stopped before the restart. It
/// publishes and stops before giving the claim back, then initializes the page again. Another
/// writer publishes meanwhile. Whichever order the two take, they are handed generations 2 and
/// 3, and the page ends at 3. Making `initialize`'s store of the free claim relaxed fails this:
/// the second writer reads the count from before the stopped publish and is handed 2 as well.
#[test]
fn a_claim_a_restart_gives_back_carries_the_last_publish() {
    static RESTART_FIRST: Reached = Reached::new();

    loom::model(|| {
        let page = page();
        page.initialize();
        page.publish(State::REAL_TIME_CLOCK, 1_000);

        let restarted = {
            let p = page;
            thread::spawn(move || {
                p.claim();
                let generation = p.fill(State::SYNCHRONIZED, 2_000);
                p.flip(generation);
                // Stopped here, holding the claim; the restart gives it back.
                p.initialize();
                generation
            })
        };
        let other = {
            let p = page;
            thread::spawn(move || p.publish(State::REAL_TIME_CLOCK, 3_000))
        };

        let stopped = restarted.join().unwrap();
        let later = other.join().unwrap();
        assert_ne!(
            stopped, later,
            "two publishes were handed the same generation"
        );
        if later > stopped {
            RESTART_FIRST.mark();
        }
        assert_eq!(page.read().generation, 3, "the page did not advance twice");
    });

    RESTART_FIRST.assert("the other writer publishing after the restart");
}

/// **A reader never sees half a publish.**
///
/// The state and the offset are a matched pair (a state of `SYNCHRONIZED` with the offset from
/// before the sync is a wrong wall clock, not a crash, which is the worst kind of bug to leave
/// possible). A reader that races a publish gets the publish before it or the publish itself,
/// never a blend.
#[test]
fn a_reader_never_sees_half_a_publish() {
    static SAW_THE_OLD: Reached = Reached::new();
    static SAW_THE_NEW: Reached = Reached::new();

    loom::model(|| {
        let page = page();
        page.initialize();
        page.publish(State::REAL_TIME_CLOCK, 1_000);

        let writer = {
            let p = page;
            thread::spawn(move || p.publish(State::SYNCHRONIZED, 2_000))
        };

        let r = spawn_reader(page, |p| p.read()).join().unwrap();
        match (r.state, r.offset_nanoseconds) {
            (State::REAL_TIME_CLOCK, 1_000) => SAW_THE_OLD.mark(),
            (State::SYNCHRONIZED, 2_000) => SAW_THE_NEW.mark(),
            other => panic!("a torn reading: {other:?} is neither publish"),
        }

        writer.join().unwrap();
    });

    SAW_THE_OLD.assert("an execution where the reader gets in before the publish");
    SAW_THE_NEW.assert("an execution where the reader gets in after the publish");
}

/// **A reader that sleeps across two publishes never returns a torn pair.**
///
/// The second of two publishes rewrites the copy a slow reader is reading, so this is the case
/// the two copies alone cannot protect: only the full publish count can. The reader here is
/// `read`'s own loop over `read_once`, unrolled so the harness can mark that a retry happened.
/// Removing the writer's release fence in `fill`, or the reader's acquire fence in
/// `read_once`, fails this harness.
#[test]
fn a_reader_across_two_publishes_never_returns_a_torn_pair() {
    static RETRIED: Reached = Reached::new();
    static SAW_THE_LAST: Reached = Reached::new();

    loom::model(|| {
        let page = page();
        page.initialize();
        page.publish(State::REAL_TIME_CLOCK, 1_000);

        let writer = {
            let p = page;
            thread::spawn(move || {
                p.publish(State::SYNCHRONIZED, 2_000);
                p.publish(State::SET, 3_000);
            })
        };

        let r = spawn_reader(page, |p| {
            loop {
                match p.read_once() {
                    Some(r) => break r,
                    None => RETRIED.mark(),
                }
            }
        })
        .join()
        .unwrap();
        match (r.state, r.offset_nanoseconds, r.generation) {
            (State::REAL_TIME_CLOCK, 1_000, 1) | (State::SYNCHRONIZED, 2_000, 2) => {}
            (State::SET, 3_000, 3) => SAW_THE_LAST.mark(),
            other => panic!("a torn reading across two publishes: {other:?}"),
        }

        writer.join().unwrap();
    });

    RETRIED.assert("an execution where a publish finished during a read");
    SAW_THE_LAST.assert("an execution where the reader gets in after both publishes");
}

/// **The generation is what a reader compares, so it must count publishes and not retries.**
///
/// `Reading::generation` exists so a log or an expiring cache can ask "did the clock step under
/// me" without comparing timestamps and guessing. That makes it a value the reader depends on,
/// not a diagnostic, and it is the same publish count that names the copy and checks the read.
#[test]
fn the_generation_a_reader_sees_matches_the_pair_it_read() {
    loom::model(|| {
        let page = page();
        page.initialize();

        let writer = {
            let p = page;
            thread::spawn(move || p.publish(State::REAL_TIME_CLOCK, 1_000))
        };

        let r = spawn_reader(page, |p| p.read()).join().unwrap();
        // Generation 0 is the initialized page nobody has published to; 1 is the one publish.
        let expected = if r.state == State::UNKNOWN { 0 } else { 1 };
        assert_eq!(
            r.generation, expected,
            "the generation disagrees with the reading it came with: {r:?}"
        );

        writer.join().unwrap();
    });
}

/// **Two writers serialize rather than corrupt.**
///
/// Several processes may hold a read/write mapping, so writers take a claim word with a
/// compare-exchange before they touch the count or a copy. Two writers that both read the same
/// count would fill the same copy and publish the same generation; "would corrupt silently" is
/// a claim about interleavings, which only a model checker can check.
#[test]
fn two_writers_serialize_rather_than_corrupt_the_page() {
    static BOTH_LANDED: Reached = Reached::new();

    loom::model(|| {
        let page = page();
        page.initialize();

        let first = {
            let p = page;
            thread::spawn(move || p.publish(State::REAL_TIME_CLOCK, 1_000))
        };
        let other_writer = {
            let p = page;
            thread::spawn(move || p.publish(State::SYNCHRONIZED, 2_000))
        };

        let g1 = first.join().unwrap();
        let g2 = other_writer.join().unwrap();
        assert_ne!(g1, g2, "two publishes were handed the same generation");

        let r = page.read();
        assert_eq!(
            r.generation, 2,
            "two publishes did not advance the page twice"
        );
        let last = if g1 == 2 {
            (State::REAL_TIME_CLOCK, 1_000)
        } else {
            (State::SYNCHRONIZED, 2_000)
        };
        assert_eq!(
            (r.state, r.offset_nanoseconds),
            last,
            "the page does not hold the pair of the writer that published last: {r:?}"
        );
        assert!(
            page.take_claim(),
            "the claim was left held after both writers finished"
        );
        BOTH_LANDED.mark();
    });

    BOTH_LANDED.assert("any execution at all");
}

/// **A writer that does not wait serializes with one that does.**
///
/// `try_publish` takes the claim with its own compare-exchange rather than through `claim`, so
/// its acquire is a separate ordering to check. When it takes the claim after the other writer
/// gives it back, it must read that writer's count, or both are handed the same generation and
/// fill the same copy. Making that acquire relaxed fails this model.
#[test]
fn a_writer_that_does_not_wait_serializes_with_one_that_does() {
    static TRIED_AFTER: Reached = Reached::new();

    loom::model(|| {
        let page = page();
        page.initialize();

        let waiting = {
            let p = page;
            thread::spawn(move || p.publish(State::REAL_TIME_CLOCK, 1_000))
        };
        let trying = {
            let p = page;
            thread::spawn(move || p.try_publish(State::SYNCHRONIZED, 2_000))
        };

        let waited = waiting.join().unwrap();
        let tried = trying.join().unwrap();
        let r = page.read();
        match tried {
            Some(generation) => {
                assert_ne!(
                    waited, generation,
                    "two publishes were handed the same generation"
                );
                assert_eq!(
                    r.generation, 2,
                    "two publishes did not advance the page twice"
                );
                if generation > waited {
                    TRIED_AFTER.mark();
                }
            }
            None => assert_eq!(r.generation, 1, "a refused try_publish moved the page"),
        }
    });

    TRIED_AFTER.assert("try_publish taking the claim after the other writer gave it back");
}

/// **A stopped writer never makes a reader wait.**
///
/// The writer stops for good at each point inside a publish: holding the claim, after filling
/// the spare copy, and after the flip but before it gives the claim back. While it holds the
/// claim and has not flipped, a reader's very first attempt succeeds and returns the last
/// publish. Once it has flipped, the reader may retry once, because a publish finished, and
/// then reads one publish or the other whole. In every case the claim stays held, so the
/// stopped writer blocks later writers and nobody else.
#[test]
fn a_stopped_writer_never_makes_a_reader_wait() {
    #[derive(Clone, Copy, PartialEq)]
    enum StopsAfter {
        Claiming,
        Filling,
        Flipping,
    }
    static SAW_THE_NEW: Reached = Reached::new();

    for stops_after in [
        StopsAfter::Claiming,
        StopsAfter::Filling,
        StopsAfter::Flipping,
    ] {
        loom::model(move || {
            let page = page();
            page.initialize();
            page.publish(State::REAL_TIME_CLOCK, 1_000);
            let before = page.read();

            let writer = {
                let p = page;
                thread::spawn(move || {
                    p.claim();
                    if stops_after == StopsAfter::Claiming {
                        return;
                    }
                    let generation = p.fill(State::SYNCHRONIZED, 2_000);
                    if stops_after == StopsAfter::Filling {
                        return;
                    }
                    p.flip(generation);
                    // And the writer stops here, the claim never given back.
                })
            };

            if stops_after == StopsAfter::Flipping {
                let r = spawn_reader(page, |p| p.read()).join().unwrap();
                match (r.state, r.offset_nanoseconds, r.generation) {
                    (State::REAL_TIME_CLOCK, 1_000, 1) => {}
                    (State::SYNCHRONIZED, 2_000, 2) => SAW_THE_NEW.mark(),
                    other => panic!("a torn reading beside a stopped writer: {other:?}"),
                }
            } else {
                assert_eq!(
                    spawn_reader(page, |p| p.read_once()).join().unwrap(),
                    Some(before),
                    "a writer that never flipped made a reader retry"
                );
            }

            writer.join().unwrap();
            assert!(
                !page.take_claim(),
                "a later writer took the claim a stopped writer still holds"
            );
        });
    }

    SAW_THE_NEW.assert("an execution where the reader gets in after the stopped writer's flip");
}

/// **A page is recognizable only once it is whole.**
///
/// `initialize` writes the magic last, with a release, precisely so a reader racing the first
/// publish sees either a page it does not recognize (and reports `UNKNOWN`, which is the truth
/// about a frame nobody has published to) or a fully initialized one. Never a recognized page
/// with garbage in it. The release is the whole mechanism, and this harness checks it.
#[test]
fn a_racing_reader_sees_an_unrecognized_page_or_a_whole_one() {
    static SAW_UNRECOGNIZED: Reached = Reached::new();
    static SAW_INITIALIZED: Reached = Reached::new();

    loom::model(|| {
        let page = page();

        let writer = {
            let p = page;
            thread::spawn(move || {
                p.initialize();
                p.publish(State::REAL_TIME_CLOCK, 1_000);
            })
        };

        let r = spawn_reader(page, |p| p.read()).join().unwrap();
        match (r.state, r.offset_nanoseconds) {
            (State::UNKNOWN, 0) => SAW_UNRECOGNIZED.mark(),
            (State::REAL_TIME_CLOCK, 1_000) => SAW_INITIALIZED.mark(),
            other => panic!("a reader saw a recognized page with garbage in it: {other:?}"),
        }

        writer.join().unwrap();
    });

    SAW_UNRECOGNIZED.assert("an execution where the reader arrives before the magic lands");
    SAW_INITIALIZED.assert("an execution where the reader arrives after the publish");
}
