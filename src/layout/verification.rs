//! **Machine-checked proofs (Kani) of the user address-space layout**: every address below the
//! code-model ceiling lies in exactly one band, whole pages and in address order; a band builds
//! exactly the windows it holds, and refuses every other with its reason; [`Window::overlaps`] is
//! true exactly when two windows share an address, and [`assert_disjoint`] stops exactly on an
//! overlap; and [`check_image`] places exactly the images the image band holds. Behind
//! `#[cfg(kani)]`, so only `cargo kani` compiles them.
//!
//! The constant facts (the bands tile `[0, CODE_MODEL_CEILING_VIRTUAL_ADDRESS)`, the ceiling a
//! low-half address on every architecture, the reserved windows disjoint) are also `const`
//! asserts in `layout.rs`, where every consumer's build checks them. These harnesses state the
//! same layout per address, through [`Band::contains`]. So a falsification of a band constant has
//! to delete the matching `const` assert too, or the build stops before Kani runs.

use super::*;

/// The address numbered `virtual_address`. A harness draws the number, so every address is reached.
const fn at(virtual_address: u64) -> VirtualCpuAddress {
    VirtualCpuAddress::new(virtual_address)
}

/// **Marks the point a `#[kani::should_panic]` harness must never reach.** Kani counts every
/// assertion as a panic, `kani::assert` included, so a should-panic harness that ended in one would
/// pass even when the code under test returned. An unwinding failure is not a panic, so under any
/// `#[kani::unwind]` bound reaching this loop fails the harness: the call above it returned for an
/// input that had to be refused.
#[allow(clippy::empty_loop)]
fn refused_inputs_never_reach_here() -> ! {
    loop {}
}

/// How many bands contain `virtual_address`.
fn bands_containing(virtual_address: u64) -> usize {
    let mut n = 0;
    for (_, band) in BANDS {
        if band.contains(at(virtual_address)) {
            n += 1;
        }
    }
    n
}

/// The index in [`BANDS`] of the band containing `virtual_address`, or [`BANDS`]'s length when none does.
fn band_index(virtual_address: u64) -> usize {
    let mut i = 0;
    while i < BANDS.len() && !BANDS[i].1.contains(at(virtual_address)) {
        i += 1;
    }
    i
}

/// Any one band of the layout.
fn any_band() -> Band {
    let i: usize = kani::any();
    kani::assume(i < BANDS.len());
    BANDS[i].1
}

/// The window contract, stated without the code under proof: what [`Band::try_window`] must
/// answer for `bytes` at `start` in `band`, in the order its doc lists the refusals.
fn expected_window(band: Band, start: u64, bytes: u64) -> Result<(u64, u64), Error> {
    if u64::MAX - start < bytes {
        return Err(Error::Wraps {
            start_virtual_address: at(start),
            bytes,
        });
    }
    let end = start + bytes;
    if bytes == 0 {
        Err(Error::Empty {
            start_virtual_address: at(start),
            end_virtual_address: at(end),
        })
    } else if !start.is_multiple_of(PAGE_BYTES) || !bytes.is_multiple_of(PAGE_BYTES) {
        Err(Error::NotOnAPage {
            start_virtual_address: at(start),
            end_virtual_address: at(end),
        })
    } else if start < band.start.get() || end > band.end.get() {
        Err(Error::OutsideBand {
            start_virtual_address: at(start),
            end_virtual_address: at(end),
            band,
        })
    } else {
        Ok((start, end))
    }
}

/// Any window a band could build: whole pages, non-empty, below the code-model ceiling.
fn any_window() -> Window {
    let start: u64 = kani::any();
    let end: u64 = kani::any();
    kani::assume(start < end && end <= CODE_MODEL_CEILING_VIRTUAL_ADDRESS.get());
    kani::assume(start.is_multiple_of(PAGE_BYTES) && end.is_multiple_of(PAGE_BYTES));
    Window {
        start: at(start),
        end: at(end),
    }
}

/// Whether `a` and `b` share a byte, stated as a witness: the higher of the two starts lies in
/// both.
fn is_any_byte_in_both(a: Window, b: Window) -> bool {
    let witness = if a.start > b.start { a.start } else { b.start };
    witness < a.end && witness < b.end
}

/// Falsification: replayable `falsifications/layout.verification.every_virtual_address_below_the_ceiling_lies_in_exactly_one_band.patch`
/// **Every address below the ceiling lies in exactly one band, and no address above it in any.**
/// The page around it lies wholly in the same band, which is what page aligned at both ends means
/// for a band at least a page wide, and its top bits are clear on all three architectures:
/// aarch64 splits the halves at bit 48, `x86_64` at bit 47, `riscv64` (Sv39) at bit 38, as
/// [`LOW_HALF_SPLIT_SHIFTS`] records.
#[kani::proof]
#[kani::unwind(9)]
fn every_virtual_address_below_the_ceiling_lies_in_exactly_one_band() {
    let virtual_address: u64 = kani::any();
    if virtual_address >= CODE_MODEL_CEILING_VIRTUAL_ADDRESS.get() {
        assert_eq!(bands_containing(virtual_address), 0);
        return;
    }
    assert_eq!(bands_containing(virtual_address), 1);
    let band = BANDS[band_index(virtual_address)].1;
    let page = virtual_address - virtual_address % PAGE_BYTES;
    assert!(band.contains(at(page)) && band.contains(at(page + PAGE_BYTES - 1)));
    for (_, shift) in LOW_HALF_SPLIT_SHIFTS {
        assert_eq!(virtual_address >> shift, 0);
    }
}

/// Falsification: replayable `falsifications/layout.verification.the_bands_are_listed_in_virtual_address_order.patch`
/// **[`BANDS`] is in address order**: of two addresses in the layout, the lower one is never in a
/// later band. The names a message prints come from this order, and a reader takes the table as a
/// picture of the address space.
#[kani::proof]
#[kani::unwind(10)]
fn the_bands_are_listed_in_virtual_address_order() {
    let low: u64 = kani::any();
    let high: u64 = kani::any();
    kani::assume(low < high && high < CODE_MODEL_CEILING_VIRTUAL_ADDRESS.get());
    assert!(band_index(low) <= band_index(high));
}

/// Falsification: replayable `falsifications/layout.verification.try_window_answers_exactly_what_its_documentation_states.patch`
/// **[`Band::try_window`] builds exactly the windows its band holds and refuses every other with
/// the reason its doc gives**, for every band, start and length: a window that wraps, an empty
/// one, one off a page and one outside the band, checked in that order. A window it builds has
/// the ends it was asked for, and so lies wholly inside the band.
#[kani::proof]
#[kani::unwind(1)]
fn try_window_answers_exactly_what_its_documentation_states() {
    let band = any_band();
    let start: u64 = kani::any();
    let bytes: u64 = kani::any();
    let answer = band
        .try_window(at(start), bytes)
        .map(|w| (w.start().get(), w.end().get()));
    assert_eq!(answer, expected_window(band, start, bytes));
}

/// Falsification: replayable `falsifications/layout.verification.a_page_of_a_band_lies_in_no_other_band.patch`
/// **[`Band::try_page`] accepts exactly the page-aligned addresses of its band**, and the page it
/// builds lies wholly in that band and in no other.
#[kani::proof]
#[kani::unwind(9)]
fn a_page_of_a_band_lies_in_no_other_band() {
    let band = any_band();
    let start: u64 = kani::any();
    let allowed =
        start.is_multiple_of(PAGE_BYTES) && start >= band.start.get() && start < band.end.get();
    match band.try_page(at(start)) {
        Ok(page) => {
            assert!(allowed);
            let (first, end) = (page.start().get(), page.end().get());
            assert_eq!((first, end), (start, start + PAGE_BYTES));
            assert_eq!(bands_containing(first), 1);
            assert_eq!(bands_containing(end - 1), 1);
            assert!(band.contains(at(first)) && band.contains(at(end - 1)));
        }
        Err(_) => assert!(!allowed),
    }
}

/// Falsification: replayable `falsifications/layout.verification.window_builds_what_try_window_builds.patch`
/// **[`Band::window`] returns the window [`Band::try_window`] builds**, for every window it holds.
#[kani::proof]
#[kani::unwind(1)]
fn window_builds_what_try_window_builds() {
    let band = any_band();
    let start: u64 = kani::any();
    let bytes: u64 = kani::any();
    let Ok(built) = band.try_window(at(start), bytes) else {
        return;
    };
    assert_eq!(band.window(at(start), bytes), built);
}

/// Falsification: replayable `falsifications/layout.verification.window_stops_on_every_window_try_window_refuses.patch`
/// **[`Band::window`] panics on every window [`Band::try_window`] refuses**, so in a `const` the
/// build stops, and for at least one.
#[kani::proof]
#[kani::should_panic]
#[kani::unwind(1)]
fn window_stops_on_every_window_try_window_refuses() {
    let band = any_band();
    let start: u64 = kani::any();
    let bytes: u64 = kani::any();
    kani::assume(band.try_window(at(start), bytes).is_err());
    band.window(at(start), bytes);
    refused_inputs_never_reach_here();
}

/// Falsification: replayable `falsifications/layout.verification.overlaps_is_true_exactly_when_two_windows_share_a_byte.patch`
/// **[`Window::overlaps`] is true exactly when some address lies in both windows.** Any address
/// in both makes it true, and when it is true the higher of the two starts lies in both. It is
/// symmetric, and two windows that only touch do not overlap.
#[kani::proof]
#[kani::unwind(1)]
fn overlaps_is_true_exactly_when_two_windows_share_a_byte() {
    let a = any_window();
    let b = any_window();
    let virtual_address: u64 = kani::any();
    let virtual_address = at(virtual_address);
    if virtual_address >= a.start
        && virtual_address < a.end
        && virtual_address >= b.start
        && virtual_address < b.end
    {
        assert!(a.overlaps(b));
    }
    assert_eq!(a.overlaps(b), is_any_byte_in_both(a, b));
    assert_eq!(a.overlaps(b), b.overlaps(a));
}

/// Falsification: replayable `falsifications/layout.verification.assert_disjoint_passes_windows_that_share_no_byte.patch`
/// **[`assert_disjoint`] passes any three windows of which no two share an address**, whatever
/// their order.
#[kani::proof]
#[kani::unwind(4)]
fn assert_disjoint_passes_windows_that_share_no_byte() {
    let windows = [any_window(), any_window(), any_window()];
    kani::assume(!is_any_byte_in_both(windows[0], windows[1]));
    kani::assume(!is_any_byte_in_both(windows[0], windows[2]));
    kani::assume(!is_any_byte_in_both(windows[1], windows[2]));
    assert_disjoint(&windows);
}

/// Falsification: replayable `falsifications/layout.verification.assert_disjoint_stops_on_every_overlap.patch`
/// **[`assert_disjoint`] stops on any three windows of which some two share an address**, whichever
/// two they are, so in a `const` the build stops.
#[kani::proof]
#[kani::should_panic]
#[kani::unwind(4)]
fn assert_disjoint_stops_on_every_overlap() {
    let windows = [any_window(), any_window(), any_window()];
    kani::assume(
        is_any_byte_in_both(windows[0], windows[1])
            || is_any_byte_in_both(windows[0], windows[2])
            || is_any_byte_in_both(windows[1], windows[2]),
    );
    assert_disjoint(&windows);
    refused_inputs_never_reach_here();
}

/// Falsification: replayable `falsifications/layout.verification.check_image_places_exactly_what_the_image_band_holds.patch`
/// **[`check_image`] places exactly the images the image band holds, for every pair of bounds.**
/// An empty or inverted range is empty; one with a bound off a page is not on a page. A remaining
/// `[start, end)` inside [`IMAGE`] is placed. One that starts inside and runs past the end is too
/// large, naming its own end and the stack's base, which is the image band's end. Anything else
/// is outside the band and names its own bounds. It never panics.
#[kani::proof]
fn check_image_places_exactly_what_the_image_band_holds() {
    let start: u64 = kani::any();
    let end: u64 = kani::any();
    let starts_inside = (IMAGE.start.get()..IMAGE.end.get()).contains(&start);
    let expected = if end <= start {
        Err(Error::Empty {
            start_virtual_address: at(start),
            end_virtual_address: at(end),
        })
    } else if !start.is_multiple_of(PAGE_BYTES) || !end.is_multiple_of(PAGE_BYTES) {
        Err(Error::NotOnAPage {
            start_virtual_address: at(start),
            end_virtual_address: at(end),
        })
    } else if starts_inside && end <= IMAGE.end.get() {
        Ok(())
    } else if starts_inside {
        Err(Error::TooLarge {
            image_end_virtual_address: at(end),
            stack_base_virtual_address: IMAGE.end,
        })
    } else {
        Err(Error::OutsideBand {
            start_virtual_address: at(start),
            end_virtual_address: at(end),
            band: IMAGE,
        })
    };
    assert_eq!(check_image(at(start), at(end)), expected);
}
