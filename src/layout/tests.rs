extern crate std;

use super::*;
use std::format;
use std::string::ToString;

/// The address a test names by its number.
const fn at(virtual_address: u64) -> VirtualCpuAddress {
    VirtualCpuAddress::new(virtual_address)
}

/// `bytes` above `virtual_address`, which no test takes past the top of the address space.
fn plus(virtual_address: VirtualCpuAddress, bytes: u64) -> VirtualCpuAddress {
    virtual_address.checked_add(bytes).unwrap()
}

/// `bytes` below `virtual_address`, which no test takes below zero.
fn minus(virtual_address: VirtualCpuAddress, bytes: u64) -> VirtualCpuAddress {
    virtual_address.checked_sub(bytes).unwrap()
}

#[test]
#[allow(clippy::assertions_on_constants)]
fn an_image_the_size_of_a_large_program_fits_with_room_to_spare() {
    // A measured large static program image spans 0x29_c000 bytes.
    let large_program = 0x29_c000;
    assert!(
        check_image(
            IMAGE_BASE_VIRTUAL_ADDRESS,
            plus(IMAGE_BASE_VIRTUAL_ADDRESS, large_program)
        )
        .is_ok()
    );
    assert!(
        IMAGE.size_bytes() / large_program >= 100,
        "less than 100x headroom over a large program"
    );
}

#[test]
fn an_image_past_the_band_is_too_large_and_names_the_stack_base() {
    let end = plus(IMAGE.end(), PAGE_BYTES);
    assert_eq!(
        check_image(IMAGE_BASE_VIRTUAL_ADDRESS, end),
        Err(Error::TooLarge {
            image_end_virtual_address: end,
            stack_base_virtual_address: STACK.start()
        })
    );
    let text = check_image(IMAGE_BASE_VIRTUAL_ADDRESS, end)
        .unwrap_err()
        .to_string();
    assert!(text.contains("too large"), "{text}");
    assert!(text.contains(&format!("{:#x}", end.get())), "{text}");
    assert!(
        text.contains(&format!("{:#x}", STACK.start().get())),
        "{text}"
    );
    // Exactly full is not too large.
    assert!(check_image(IMAGE_BASE_VIRTUAL_ADDRESS, IMAGE.end()).is_ok());
}

#[test]
fn an_image_linked_below_the_band_is_outside_it_and_told_where_to_relink() {
    let refusal = check_image(at(0x40_0000), at(0x4e_0000));
    assert_eq!(
        refusal,
        Err(Error::OutsideBand {
            start_virtual_address: at(0x40_0000),
            end_virtual_address: at(0x4e_0000),
            band: IMAGE
        })
    );
    let text = refusal.unwrap_err().to_string();
    assert!(
        text.contains(&format!(
            "relink the program at {:#x}",
            IMAGE_BASE_VIRTUAL_ADDRESS.get()
        )),
        "{text}"
    );
    // So is one that starts below the band and reaches into it, or past it: only an image that
    // starts inside the band and overruns the far edge is too large.
    for end in [
        plus(IMAGE_BASE_VIRTUAL_ADDRESS, PAGE_BYTES),
        plus(IMAGE.end(), PAGE_BYTES),
    ] {
        assert!(matches!(
            check_image(minus(IMAGE_BASE_VIRTUAL_ADDRESS, PAGE_BYTES), end),
            Err(Error::OutsideBand { .. })
        ));
    }
}

#[test]
fn an_image_that_is_empty_or_off_a_page_is_refused_as_such() {
    let base = IMAGE_BASE_VIRTUAL_ADDRESS;
    assert_eq!(
        check_image(base, base),
        Err(Error::Empty {
            start_virtual_address: base,
            end_virtual_address: base
        })
    );
    assert!(matches!(
        check_image(plus(base, PAGE_BYTES), base),
        Err(Error::Empty { .. })
    ));
    // A bound off a page is refused even when the page-rounded image would fit.
    assert_eq!(
        check_image(base, plus(base, PAGE_BYTES + 1)),
        Err(Error::NotOnAPage {
            start_virtual_address: base,
            end_virtual_address: plus(base, PAGE_BYTES + 1)
        })
    );
    assert!(matches!(
        check_image(plus(base, 1), plus(base, PAGE_BYTES)),
        Err(Error::NotOnAPage { .. })
    ));
}

#[test]
#[allow(clippy::assertions_on_constants)]
fn the_stack_keeps_a_guard_page_between_it_and_a_full_image() {
    let lowest = minus(
        STACK_TOP_PAGE_VIRTUAL_ADDRESS,
        (MAXIMUM_STACK_PAGES - 1) * PAGE_BYTES,
    );
    assert_eq!(lowest, plus(STACK.start(), PAGE_BYTES));
    assert!(IMAGE.end() < lowest);
    // An 8 MiB main-thread stack, a common default, fits.
    assert!(MAXIMUM_STACK_PAGES * PAGE_BYTES >= 8 << 20);
}

#[test]
fn a_band_contains_its_start_and_not_its_end() {
    assert!(IMAGE.contains(IMAGE.start()) && IMAGE.contains(minus(IMAGE.end(), 1)));
    assert!(!IMAGE.contains(minus(IMAGE.start(), 1)) && !IMAGE.contains(IMAGE.end()));
    assert!(IMAGE.contains_range(IMAGE.start(), IMAGE.end()));
    assert!(!IMAGE.contains_range(minus(IMAGE.start(), 1), IMAGE.end()));
    assert!(!IMAGE.contains_range(IMAGE.end(), IMAGE.start()));
}

#[test]
fn a_band_built_with_new_is_the_band_its_ends_name() {
    const BUILT: Band = Band::new(at(0x6000_0000), at(0x7F00_0000));
    assert_eq!(BUILT, IMAGE);
    // One page is the smallest band.
    assert_eq!(Band::new(at(0), at(PAGE_BYTES)).size_bytes(), PAGE_BYTES);
    for &(name, band) in BANDS {
        assert_eq!(Band::new(band.start(), band.end()), band, "{name}");
    }
}

#[test]
fn a_band_that_is_empty_inverted_or_off_a_page_is_refused() {
    let refused =
        |start: u64, end: u64| std::panic::catch_unwind(|| Band::new(at(start), at(end))).is_err();
    assert!(!refused(PAGE_BYTES, 2 * PAGE_BYTES));
    // Empty, inverted, off a page at the start, off a page at the end.
    assert!(refused(PAGE_BYTES, PAGE_BYTES));
    assert!(refused(2 * PAGE_BYTES, PAGE_BYTES));
    assert!(refused(1, 2 * PAGE_BYTES));
    assert!(refused(PAGE_BYTES, 2 * PAGE_BYTES - 1));
}

#[test]
fn a_window_is_checked_whole_and_carries_its_ends() {
    const BLOCK_CHANNEL: Window = SERVICE_WINDOWS.window(at(0x5000_0000), 8 << 20);
    assert_eq!(
        (BLOCK_CHANNEL.start(), BLOCK_CHANNEL.end()),
        (at(0x5000_0000), at(0x5080_0000))
    );
    // The whole band, and the last page of it, are windows.
    let whole = SERVICE_WINDOWS.window(SERVICE_WINDOWS.start(), SERVICE_WINDOWS.size_bytes());
    assert_eq!(
        (whole.start(), whole.end()),
        (SERVICE_WINDOWS.start(), SERVICE_WINDOWS.end())
    );
    let last = SERVICE_WINDOWS.page(minus(SERVICE_WINDOWS.end(), PAGE_BYTES));
    assert_eq!(last.end(), SERVICE_WINDOWS.end());
}

#[test]
fn a_window_that_runs_past_its_band_or_is_malformed_is_refused_with_its_reason() {
    let band = SERVICE_WINDOWS;
    let last = minus(band.end(), PAGE_BYTES);
    assert!(band.try_window(last, PAGE_BYTES).is_ok());
    // A first page inside the band is not enough: this window ends in IMAGE.
    assert_eq!(
        band.try_window(last, 2 * PAGE_BYTES),
        Err(Error::OutsideBand {
            start_virtual_address: last,
            end_virtual_address: plus(band.end(), PAGE_BYTES),
            band
        })
    );
    assert!(matches!(
        band.try_window(minus(band.start(), PAGE_BYTES), 2 * PAGE_BYTES),
        Err(Error::OutsideBand { .. })
    ));
    assert!(matches!(
        band.try_window(plus(band.start(), 1), PAGE_BYTES),
        Err(Error::NotOnAPage { .. })
    ));
    assert!(matches!(
        band.try_window(band.start(), PAGE_BYTES + 1),
        Err(Error::NotOnAPage { .. })
    ));
    assert!(matches!(
        band.try_window(band.start(), 0),
        Err(Error::Empty { .. })
    ));
    assert_eq!(
        band.try_window(band.start(), u64::MAX - PAGE_BYTES + 1),
        Err(Error::Wraps {
            start_virtual_address: band.start(),
            bytes: u64::MAX - PAGE_BYTES + 1
        })
    );
    // The panicking form refuses exactly what the fallible form refuses.
    for (start, bytes) in [
        (last, PAGE_BYTES),
        (last, 2 * PAGE_BYTES),
        (plus(band.start(), 1), PAGE_BYTES),
        (band.start(), 0),
        (band.start(), u64::MAX),
    ] {
        let panicked = std::panic::catch_unwind(|| band.window(start, bytes)).is_err();
        assert_eq!(
            panicked,
            band.try_window(start, bytes).is_err(),
            "{:#x} {bytes:#x}",
            start.get()
        );
    }
}

#[test]
fn a_page_is_accepted_in_its_own_band_and_nowhere_else() {
    for &(name, band) in BANDS {
        for &(other_name, other) in BANDS {
            assert_eq!(
                other.try_page(band.start()).is_ok(),
                band == other,
                "the first page of {name} in {other_name}"
            );
        }
    }
    assert!(std::panic::catch_unwind(|| PAIR_PAGES.page(at(0x60_0001))).is_err());
}

#[test]
fn windows_overlap_exactly_when_they_share_a_byte() {
    let two = PAIR_PAGES.window(at(0x60_0000), 2 * PAGE_BYTES);
    let below = PAIR_PAGES.page(at(0x60_0000 - PAGE_BYTES));
    let inside = PAIR_PAGES.page(at(0x60_1000));
    let above = PAIR_PAGES.page(at(0x60_2000));
    assert!(two.overlaps(two) && two.overlaps(inside) && inside.overlaps(two));
    assert!(!two.overlaps(below) && !below.overlaps(two));
    assert!(!two.overlaps(above) && !above.overlaps(two));
}

#[test]
fn assert_disjoint_passes_disjoint_windows_and_stops_on_an_overlap() {
    let a = PAIR_PAGES.page(at(0x60_0000));
    let b = PAIR_PAGES.page(at(0x60_1000));
    let c = PAIR_PAGES.window(at(0x60_1000), 2 * PAGE_BYTES);
    assert_disjoint(&[]);
    assert_disjoint(&[a]);
    assert_disjoint(&[a, b]);
    assert_disjoint(RESERVED_WINDOWS);
    assert!(std::panic::catch_unwind(|| assert_disjoint(&[a, b, c])).is_err());
    assert!(std::panic::catch_unwind(|| assert_disjoint(&[c, a, b])).is_err());
}

#[test]
fn the_reserved_windows_are_the_fixed_windows_and_lie_in_their_bands() {
    assert_eq!(RESERVED_WINDOWS[0].start(), STARTUP_PAGE_VIRTUAL_ADDRESS);
    assert_eq!(RESERVED_WINDOWS[1].start(), INITIAL_RAMDISK_VIRTUAL_ADDRESS);
    assert_eq!(
        RESERVED_WINDOWS[1].end().get() - RESERVED_WINDOWS[1].start().get(),
        INITIAL_RAMDISK_MAXIMUM_BYTES
    );
    assert_eq!(
        RESERVED_WINDOWS[2].start(),
        CURRENT_CPU_PAGE_VIRTUAL_ADDRESS
    );
    assert!(RUNTIME_WINDOWS.contains_range(RESERVED_WINDOWS[0].start(), RESERVED_WINDOWS[0].end()));
    assert!(RUNTIME_WINDOWS.contains_range(RESERVED_WINDOWS[1].start(), RESERVED_WINDOWS[1].end()));
    assert!(PROCESS_PAGES.contains_range(RESERVED_WINDOWS[2].start(), RESERVED_WINDOWS[2].end()));
    // Listed in address order.
    for pair in RESERVED_WINDOWS.windows(2) {
        assert!(pair[0].end() <= pair[1].start());
    }
}

#[test]
fn bands_and_windows_print_their_bounds_in_hexadecimal() {
    assert_eq!(
        format!("{IMAGE:?}"),
        "Band { start: 0x60000000, end: 0x7f000000 }"
    );
    assert_eq!(
        format!("{:?}", PAIR_PAGES.page(at(0x60_0000))),
        "Window { start: 0x600000, end: 0x601000 }"
    );
}

#[test]
fn every_refusal_prints_a_lower_case_message_with_no_closing_period() {
    let refusals = [
        check_image(IMAGE.start(), plus(IMAGE.end(), PAGE_BYTES)),
        check_image(at(0x40_0000), at(0x4e_0000)),
        check_image(IMAGE.start(), IMAGE.start()),
        check_image(plus(IMAGE.start(), 1), IMAGE.end()),
        HEAP.try_window(HEAP.start(), u64::MAX).map(|_| ()),
        HEAP.try_window(SERVICE_WINDOWS.start(), PAGE_BYTES)
            .map(|_| ()),
    ];
    for refusal in refusals {
        let text = refusal.unwrap_err().to_string();
        assert!(text.starts_with(|c: char| c.is_ascii_lowercase()), "{text}");
        assert!(!text.ends_with('.'), "{text}");
    }
    // A window outside a band other than the image is not told to relink.
    let text = HEAP
        .try_page(SERVICE_WINDOWS.start())
        .unwrap_err()
        .to_string();
    assert!(!text.contains("relink"), "{text}");
}

#[test]
fn the_split_shifts_name_each_architecture_once() {
    let names: std::vec::Vec<&str> = LOW_HALF_SPLIT_SHIFTS
        .iter()
        .map(|&(name, _)| name)
        .collect();
    assert_eq!(names, ["aarch64", "x86_64", "riscv64"]);
}
