//! The counter frequency page's tests: the writer, the reader and its refusals, the band, the
//! tick scale, and the pinned identity.

extern crate std;

use super::*;
use memory_address_kinds::VirtualCpuAddress;
use std::format;
use std::string::ToString;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::counter_frequency::MAGIC => *b"TIMEBAS1",
    crate::counter_frequency::VERSION => 0x0001_0000,
    crate::counter_frequency::INTERFACE_ID => 9,
    crate::counter_frequency::MINIMUM_PLAUSIBLE_HERTZ => 100_000,
    crate::counter_frequency::MAXIMUM_PLAUSIBLE_HERTZ => 100_000_000_000,
    crate::counter_frequency::PAGE_CONTENT_BYTES => 16,
    crate::counter_frequency::PAGE_VIRTUAL_ADDRESS_X86_64 => VirtualCpuAddress::new(0x0000_7000_0000_0000),
    crate::counter_frequency::PAGE_VIRTUAL_ADDRESS_RISCV64 => VirtualCpuAddress::new(0x0000_0038_0000_0000),
}

/// `buffer` read as a mapped [`CounterFrequencyPage`] for the length of `f`, and the one place
/// these tests stand a buffer in for the fixed address. `buffer` is live, sized for the page by
/// its type and borrowed for the whole call, so it outlives every use of the page inside `f`. The
/// page is lent by reference; a test that copied it out would break the argument, and none does.
fn with_page<R>(
    buffer: &[u8; PAGE_CONTENT_BYTES],
    f: impl FnOnce(&CounterFrequencyPage) -> R,
) -> R {
    f(&CounterFrequencyPage { base: buffer })
}

fn rate(hertz: u64) -> Result<NonZeroU64, ReadError> {
    Ok(NonZeroU64::new(hertz).unwrap())
}

/// The round trip: build a page for a real-looking rate, read it back through a pointer the
/// way a mapped frame would be named, and through the safe decoder.
#[test]
fn a_built_page_round_trips_its_rate() {
    let bytes = build_page(2_400_000_000).unwrap();
    assert_eq!(CounterFrequencyPage::read(&bytes), rate(2_400_000_000));
    with_page(&bytes, |page| {
        assert_eq!(page.hertz(), rate(2_400_000_000));
    });
}

/// The page of an unknown rate is a zeroed frame, and it reads as unknown, not as a fabricated
/// 0 hertz or a stale value.
#[test]
fn the_unknown_rate_page_reads_as_unknown() {
    assert_eq!(UNKNOWN_RATE_PAGE, [0; PAGE_CONTENT_BYTES]);
    with_page(&UNKNOWN_RATE_PAGE, |page| {
        assert_eq!(page.hertz(), Err(ReadError::Unknown));
    });
}

/// An unrecognized magic refuses the rate even when the bytes after it look plausible: the
/// magic check runs first. Each of the first seven bytes is checked on its own.
#[test]
fn an_unrecognized_magic_reads_as_unknown() {
    for index in 0..7 {
        let mut bytes = build_page(1_000_000_000).unwrap();
        bytes[MAGIC_OFFSET_BYTES + index] ^= 0x20;
        assert_eq!(
            CounterFrequencyPage::read(&bytes),
            Err(ReadError::Unknown),
            "byte {index}"
        );
    }
}

/// A magic that differs only in its version digit is a page of another layout, and the reader
/// says which digit it found rather than calling it unknown.
#[test]
fn another_version_digit_is_its_own_refusal() {
    let mut bytes = build_page(1_000_000_000).unwrap();
    bytes[7] = b'2';
    assert_eq!(
        CounterFrequencyPage::read(&bytes),
        Err(ReadError::OtherVersion { digit: b'2' })
    );
}

/// The band accepts every rate real machines have and refuses the two shapes of a failed
/// measurement: a register firmware never wrote, and a register firmware wrote nonsense into.
/// The real rates are pinned by value so that a later reader narrowing the band for tidiness
/// fails here rather than on somebody's board.
#[test]
fn the_band_accepts_real_rates_and_refuses_nonsense() {
    for hertz in [
        4_000_000,     // the VisionFive 2's `time` register
        10_000_000,    // QEMU virt, riscv64
        62_500_000,    // QEMU virt, aarch64 under TCG
        24_000_000,    // a common ARM board crystal
        3_000_000_000, // a TSC
    ] {
        assert!(
            is_plausible(hertz),
            "{hertz} hertz is a rate a real machine has"
        );
    }
    for hertz in [0, 1, 1_000, u64::MAX] {
        assert!(
            !is_plausible(hertz),
            "{hertz} hertz is a measurement that failed"
        );
    }
}

/// Both halves apply the band, and both ends of it: the writer refuses to build a page for a
/// rate outside it, and the reader refuses a page that carries one. The band's own edges are
/// inside it.
#[test]
fn neither_half_accepts_a_rate_outside_the_band() {
    for hertz in [
        0,
        1,
        MINIMUM_PLAUSIBLE_HERTZ - 1,
        MAXIMUM_PLAUSIBLE_HERTZ + 1,
        u64::MAX,
    ] {
        assert_eq!(
            build_page(hertz),
            Err(BuildPageError::OutsideBand { hertz })
        );
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&hertz.to_le_bytes());
        let bytes: [u8; PAGE_CONTENT_BYTES] = bytes.try_into().unwrap();
        assert_eq!(
            CounterFrequencyPage::read(&bytes),
            Err(ReadError::OutsideBand { hertz })
        );
    }
    for hertz in [MINIMUM_PLAUSIBLE_HERTZ, MAXIMUM_PLAUSIBLE_HERTZ] {
        let bytes = build_page(hertz).unwrap();
        assert_eq!(CounterFrequencyPage::read(&bytes), rate(hertz));
    }
}

/// Each refusal says what went wrong in words, with the numbers it carries.
#[test]
fn each_refusal_reads_as_a_sentence() {
    assert_eq!(
        BuildPageError::OutsideBand { hertz: 7 }.to_string(),
        "7 hertz is outside the plausible band of 100000 to 100000000000 hertz"
    );
    assert_eq!(
        ReadError::Unknown.to_string(),
        "the page does not carry a counter frequency"
    );
    assert_eq!(
        ReadError::OtherVersion { digit: b'2' }.to_string(),
        "the page is a counter frequency page of version digit 2, not 1"
    );
    assert_eq!(
        ReadError::OutsideBand { hertz: 7 }.to_string(),
        "the page carries 7 hertz, outside the plausible band of 100000 to 100000000000 hertz"
    );
}

/// `Debug` prints what the page answers, not where it is mapped, and two pages are equal
/// exactly when they hold the same bytes, wherever each lives.
#[test]
fn a_page_prints_its_rate_and_compares_by_content() {
    let first = build_page(62_500_000).unwrap();
    let second = first;
    let other = build_page(10_000_000).unwrap();
    with_page(&first, |a| {
        assert_eq!(
            format!("{a:?}"),
            "CounterFrequencyPage { hertz: Ok(62500000) }"
        );
        with_page(&second, |b| assert_eq!(a, b));
        with_page(&other, |c| assert_ne!(a, c));
    });
}

/// The scale's conversion is never above the exact quotient and never more than two
/// nanoseconds below it, across the band and at both ends of the tick range.
#[test]
fn a_tick_scale_converts_within_a_nanosecond_or_two() {
    for hertz in [
        1,
        3,
        MINIMUM_PLAUSIBLE_HERTZ,
        4_000_000,
        10_000_000,
        24_000_000,
        62_500_000,
        1_000_000_000,
        2_400_000_001,
        MAXIMUM_PLAUSIBLE_HERTZ,
        u64::MAX,
    ] {
        let scale = TickScale::for_hertz(hertz).unwrap();
        assert!(
            scale.multiplier() > u64::MAX / 2 || scale.shift() == 63,
            "{hertz} hertz: the shift is the largest that fits"
        );
        for ticks in [0, 1, 7, hertz, hertz.saturating_mul(3600), u64::MAX / 3] {
            let exact = u128::from(ticks) * NANOSECONDS_PER_SECOND / u128::from(hertz);
            let exact = u64::try_from(exact).unwrap_or(u64::MAX);
            let got = scale.nanoseconds(ticks);
            assert!(
                got <= exact,
                "{ticks} ticks at {hertz} hertz: {got} > {exact}"
            );
            assert!(
                exact - got <= 2 || exact == u64::MAX,
                "{ticks} ticks at {hertz} hertz: {got} against {exact}"
            );
        }
    }
    assert_eq!(TickScale::for_hertz(0), None);
}

/// The exact values for two rates, so that a scale that converts correctly by another
/// multiplier and shift pair is still caught, and a result past `u64::MAX` saturates.
#[test]
fn a_tick_scale_keeps_its_exact_values() {
    let gigahertz = TickScale::for_hertz(1_000_000_000).unwrap();
    assert_eq!((gigahertz.multiplier(), gigahertz.shift()), (1 << 63, 63));
    assert_eq!(gigahertz.nanoseconds(u64::MAX), u64::MAX);
    let one = TickScale::for_hertz(1).unwrap();
    assert_eq!(one.shift(), 34);
    assert_eq!(one.multiplier(), 1_000_000_000 << 34);
    assert_eq!(one.nanoseconds(5), 5_000_000_000);
    assert_eq!(one.nanoseconds(u64::MAX), u64::MAX);
    assert_eq!(
        one.nanoseconds(u64::MAX / 1_000_000_000),
        u64::MAX / 1_000_000_000 * 1_000_000_000
    );
}

/// The layout constants do not overlap and the page fits in one frame, pinned so a mutant
/// swapping an offset is caught here rather than by a torn read on real hardware.
#[test]
#[allow(clippy::assertions_on_constants)]
fn the_layout_offsets_do_not_overlap() {
    assert_eq!(HERTZ_OFFSET_BYTES, 8);
    assert_eq!(PAGE_CONTENT_BYTES, 16);
    assert!(PAGE_CONTENT_BYTES < 4096, "the page must fit in one frame");
}

/// The rate's offset and byte order in a built page, and the bare address on the architectures
/// that have one.
#[test]
fn a_built_page_has_its_frozen_bytes() {
    let page = build_page(0x0012_3456_789a).unwrap();
    assert_eq!(&page[..8], b"TIMEBAS1");
    assert_eq!(page[8..], [0x9a, 0x78, 0x56, 0x34, 0x12, 0, 0, 0]);
    #[cfg(target_arch = "x86_64")]
    assert_eq!(PAGE_VIRTUAL_ADDRESS.get(), 0x0000_7000_0000_0000);
    #[cfg(target_arch = "riscv64")]
    assert_eq!(PAGE_VIRTUAL_ADDRESS.get(), 0x0000_0038_0000_0000);
}

/// The constructor names the fixed address and no other. The page is not read: no test process
/// maps one there.
#[cfg(any(target_arch = "x86_64", target_arch = "riscv64"))]
#[test]
fn the_constructor_names_the_fixed_virtual_address() {
    // SAFETY: the value is never read, so nothing need be mapped at the address.
    let page = unsafe { CounterFrequencyPage::new() };
    assert_eq!(page.base.addr() as u64, PAGE_VIRTUAL_ADDRESS.get());
}
