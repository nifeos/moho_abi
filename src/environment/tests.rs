//! The environment page's tests: every member's round trip, every refusal of the writer and the
//! reader, the mapped page, and the pinned identity.

extern crate std;

use super::*;
use std::boxed::Box;
use std::format;
use std::string::{String, ToString};

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::environment::INTERFACE_ID => 13,
    crate::environment::VERSION => 0x0001_0000,
    crate::environment::MAGIC => *b"ENVCONF1",
    crate::environment::MAXIMUM_TIME_ZONE_BYTES => 40,
    crate::environment::MAXIMUM_LOCALE_BYTES => 24,
    crate::environment::MAXIMUM_TERMINAL_TYPE_BYTES => 32,
    crate::environment::MAGIC_OFFSET_BYTES => 0,
    crate::environment::TIME_ZONE_LENGTH_OFFSET_BYTES => 8,
    crate::environment::TIME_ZONE_OFFSET_BYTES => 9,
    crate::environment::LOCALE_LENGTH_OFFSET_BYTES => 49,
    crate::environment::LOCALE_OFFSET_BYTES => 50,
    crate::environment::TERMINAL_TYPE_LENGTH_OFFSET_BYTES => 74,
    crate::environment::TERMINAL_TYPE_OFFSET_BYTES => 75,
    crate::environment::PAGE_CONTENT_BYTES => 107,
}

/// Each list holds exactly these members, in this order. The lists are part of [`VERSION`]: a
/// reader built before a new member reads that key as absent, so a member added or removed here
/// also raises the breaking part and the magic's digit.
#[test]
fn the_lists_hold_exactly_their_members() {
    assert_eq!(
        domain::KNOWN_TIME_ZONES,
        [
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
        ]
    );
    assert_eq!(
        domain::KNOWN_LOCALES,
        [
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
        ]
    );
    assert_eq!(
        domain::KNOWN_TERMINAL_TYPES,
        [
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
        ]
    );
}

/// The magic's last digit is the breaking part of [`VERSION`], so a reader that checks the magic
/// checks the breaking part.
#[test]
fn the_magic_digit_is_the_breaking_part() {
    assert_eq!(u32::from(MAGIC[7] - b'0'), VERSION >> 16);
}

/// `buffer` read through a mapped [`ConfigurationPage`] while `f` runs, and the one place
/// these tests argue `ConfigurationPage::new`'s contract. `f` borrows the view by reference; a
/// test that copied it out would break the argument, and none does. Every test that reads a
/// page through this also checks that [`ConfigurationView::read`] reads the same bytes the
/// same way, and that the page carries the magic.
fn with_page<R>(
    buffer: &[u8; PAGE_CONTENT_BYTES],
    f: impl FnOnce(&ConfigurationView<'_>) -> R,
) -> R {
    // SAFETY: `buffer` is live and sized for the page by its type, and borrowed for the whole
    // call, so it outlives every use of the page inside `f`.
    let page = unsafe { ConfigurationPage::new(buffer) };
    let mapped = page.view().unwrap();
    assert_eq!(mapped, ConfigurationView::read(buffer).unwrap());
    f(&mapped)
}

/// Every member of every list round-trips through a built page, read by the safe reader, and
/// the answer is the list's own string.
#[test]
fn every_member_round_trips_through_the_safe_reader() {
    for &time_zone in domain::KNOWN_TIME_ZONES {
        let page = PageBuilder::new().time_zone(time_zone).unwrap().build();
        let read = ConfigurationView::read(&page).unwrap().time_zone().unwrap();
        assert_eq!(read, time_zone);
    }
    for &locale in domain::KNOWN_LOCALES {
        let page = PageBuilder::new().locale(locale).unwrap().build();
        assert_eq!(
            ConfigurationView::read(&page).unwrap().locale(),
            Some(locale)
        );
    }
    for &terminal_type in domain::KNOWN_TERMINAL_TYPES {
        let page = PageBuilder::new()
            .terminal_type(terminal_type)
            .unwrap()
            .build();
        assert_eq!(
            ConfigurationView::read(&page).unwrap().terminal_type(),
            Some(terminal_type)
        );
    }
}

/// The reader answers the list's own string, not bytes borrowed from the page, so the answer
/// outlives the page it was read from.
#[test]
fn an_answer_outlives_its_page() {
    let read = {
        let page = PageBuilder::new().locale("POSIX").unwrap().build();
        ConfigurationView::read(&page).unwrap().locale()
    };
    assert_eq!(read, Some("POSIX"));
}

/// Every curated domain member fits under its field's maximum. The `const` assertion above
/// already fails the build for a list grown past it; this names the offender at run time.
#[test]
fn every_domain_member_fits_its_field() {
    for tz in domain::KNOWN_TIME_ZONES {
        assert!(
            tz.len() <= MAXIMUM_TIME_ZONE_BYTES,
            "{tz:?} is {} bytes, over MAXIMUM_TIME_ZONE_BYTES",
            tz.len()
        );
    }
    for lang in domain::KNOWN_LOCALES {
        assert!(
            lang.len() <= MAXIMUM_LOCALE_BYTES,
            "{lang:?} is {} bytes, over MAXIMUM_LOCALE_BYTES",
            lang.len()
        );
    }
    for term in domain::KNOWN_TERMINAL_TYPES {
        assert!(
            term.len() <= MAXIMUM_TERMINAL_TYPE_BYTES,
            "{term:?} is {} bytes, over MAXIMUM_TERMINAL_TYPE_BYTES",
            term.len()
        );
    }
}

/// The domains are real (not synthesized) and this is what makes them worth closing:
/// every UTC-adjacent name a reader would type is one of the recognized ones, and one that
/// looks plausible but is not (a made-up city, a common typo) fails.
#[test]
fn domain_checks_accept_real_values_and_refuse_invented_ones() {
    assert!(domain::is_known_time_zone("UTC"));
    assert!(domain::is_known_time_zone("America/Los_Angeles"));
    assert!(!domain::is_known_time_zone("Mars/Olympus_Mons"));
    assert!(!domain::is_known_time_zone("america/los_angeles")); // case matters, like the real db
    assert!(!domain::is_known_time_zone("UTX")); // a member's length, other bytes
    assert!(!domain::is_known_time_zone("UT"));
    assert!(!domain::is_known_time_zone("UTCX"));
    assert!(!domain::is_known_locale(""));

    assert!(domain::is_known_locale("en_US.UTF-8"));
    assert!(!domain::is_known_locale("klingon"));

    assert!(domain::is_known_terminal_type("xterm-256color"));
    assert!(!domain::is_known_terminal_type("my-cool-terminal"));
}

/// [`PageBuilder`]'s setters refuse before they ever touch a page, and the refusal names
/// which key.
#[test]
fn the_builder_refuses_a_value_outside_its_domain() {
    assert_eq!(
        PageBuilder::new().time_zone("not-a-real-zone"),
        Err(Error::UnknownTimeZone)
    );
    assert_eq!(
        PageBuilder::new().locale("not-a-real-locale"),
        Err(Error::UnknownLocale)
    );
    assert_eq!(
        PageBuilder::new().terminal_type("not-a-real-terminal"),
        Err(Error::UnknownTerminalType)
    );
}

/// The full round trip: build with all three keys, read every one back through a page built
/// from a raw pointer the way a real mapped frame would name it.
#[test]
fn a_fully_declared_page_round_trips() {
    let bytes = PageBuilder::new()
        .time_zone("Europe/Berlin")
        .unwrap()
        .locale("de_DE.UTF-8")
        .unwrap()
        .terminal_type("screen-256color")
        .unwrap()
        .build();
    with_page(&bytes, |page| {
        assert_eq!(page.time_zone(), Some("Europe/Berlin"));
        assert_eq!(page.locale(), Some("de_DE.UTF-8"));
        assert_eq!(page.terminal_type(), Some("screen-256color"));
    });
}

/// A key never declared reads back absent, distinct from an empty string: this is the
/// property that makes a page carrying only `TZ` legible as "no `LANG` was granted" rather
/// than "`LANG` was granted the empty string".
#[test]
fn an_undeclared_key_reads_as_absent_not_empty() {
    let bytes = PageBuilder::new().time_zone("UTC").unwrap().build();
    with_page(&bytes, |page| {
        assert_eq!(page.time_zone(), Some("UTC"));
        assert_eq!(page.locale(), None);
        assert_eq!(page.terminal_type(), None);
    });
}

/// A page nobody has ever built into (a zeroed frame, the state a fresh page starts in
/// before `init` maps something over it) is refused as a foreign page, through both readers,
/// never read as a fabricated default.
#[test]
fn a_zeroed_frame_is_refused() {
    let zeroed = [0u8; PAGE_CONTENT_BYTES];
    assert_eq!(
        ConfigurationView::read(&zeroed),
        Err(ReadError::ForeignMagic)
    );
    // SAFETY: `zeroed` is live and sized for the page by its type, and outlives `page`.
    let page = unsafe { ConfigurationPage::new(&zeroed) };
    assert_eq!(page.view(), Err(ReadError::ForeignMagic));
}

/// A page with a recognized magic but a length byte past its field reads that field as
/// absent, for every field and every oversized length, without a panic. `TERM` is the last
/// field, so a length of 255 there runs off the end of the page, and a length one past a
/// field's maximum in the time zone or locale field would otherwise read into the next field.
#[test]
fn a_length_past_its_field_reads_that_field_as_absent() {
    let fields = [
        (TIME_ZONE_LENGTH_OFFSET_BYTES, MAXIMUM_TIME_ZONE_BYTES),
        (LOCALE_LENGTH_OFFSET_BYTES, MAXIMUM_LOCALE_BYTES),
        (
            TERMINAL_TYPE_LENGTH_OFFSET_BYTES,
            MAXIMUM_TERMINAL_TYPE_BYTES,
        ),
    ];
    for (corrupted, (length_offset, maximum_bytes)) in fields.into_iter().enumerate() {
        for length in (maximum_bytes + 1)..=usize::from(u8::MAX) {
            let mut bytes = PageBuilder::new()
                .time_zone("UTC")
                .unwrap()
                .locale("C")
                .unwrap()
                .terminal_type("xterm")
                .unwrap()
                .build();
            bytes[length_offset] = length as u8;
            with_page(&bytes, |page| {
                let read = [page.time_zone(), page.locale(), page.terminal_type()];
                for (i, value) in read.iter().enumerate() {
                    assert_eq!(
                        value.is_none(),
                        i == corrupted,
                        "field {i}, length {length}"
                    );
                }
            });
        }
    }
}

/// No domain member holds a zero byte, so a length that runs past a member into the zeroes after
/// it never spells another member. The Kani harness that bounds its length byte relies on this.
#[test]
fn no_domain_member_holds_a_zero_byte() {
    for list in [
        domain::KNOWN_TIME_ZONES,
        domain::KNOWN_LOCALES,
        domain::KNOWN_TERMINAL_TYPES,
    ] {
        assert!(list.iter().all(|value| !value.as_bytes().contains(&0)));
    }
}

/// A recognized page whose field carries bytes that are not a member of the key's domain
/// (a writer other than [`PageBuilder`], or a zone name with trailing zero bytes) reads that
/// key as absent, and leaves the other keys alone.
#[test]
fn a_recognized_page_carrying_a_non_member_reads_that_key_as_absent() {
    let mut bytes = PageBuilder::new()
        .time_zone("UTC")
        .unwrap()
        .locale("C")
        .unwrap()
        .terminal_type("xterm")
        .unwrap()
        .build();
    // `UTC` followed by a NUL, one byte longer than the member.
    bytes[TIME_ZONE_LENGTH_OFFSET_BYTES] = 4;
    with_page(&bytes, |page| {
        assert_eq!(page.time_zone(), None);
        assert_eq!(page.locale(), Some("C"));
        assert_eq!(page.terminal_type(), Some("xterm"));
    });
    // A well-formed UTF-8 value the lists do not hold.
    let mut bytes = PageBuilder::new().locale("C").unwrap().build();
    bytes[LOCALE_OFFSET_BYTES] = b'X';
    with_page(&bytes, |page| assert_eq!(page.locale(), None));
    let mut bytes = PageBuilder::new().terminal_type("xterm").unwrap().build();
    bytes[TERMINAL_TYPE_OFFSET_BYTES] = b'X';
    with_page(&bytes, |page| assert_eq!(page.terminal_type(), None));
}

/// A refusal prints and converts into a boxed error, naming the domain constant.
#[test]
fn a_refusal_displays_and_is_an_error() {
    let all = [
        Error::UnknownTimeZone,
        Error::UnknownLocale,
        Error::UnknownTerminalType,
    ];
    let names = ["KNOWN_TIME_ZONES", "KNOWN_LOCALES", "KNOWN_TERMINAL_TYPES"];
    for (refused, name) in all.into_iter().zip(names) {
        assert!(refused.to_string().contains(name));
        let boxed: Box<dyn core::error::Error> = Box::new(refused);
        assert!(boxed.to_string().contains(name));
    }
}

/// A length exactly equal to a field's maximum is the longest legal value and reads back whole, in
/// every field, so the check against the maximum refuses only what lies past it.
#[test]
fn a_length_equal_to_its_maximum_reads_the_whole_field() {
    let fields = [
        (
            TIME_ZONE_LENGTH_OFFSET_BYTES,
            TIME_ZONE_OFFSET_BYTES,
            MAXIMUM_TIME_ZONE_BYTES,
        ),
        (
            LOCALE_LENGTH_OFFSET_BYTES,
            LOCALE_OFFSET_BYTES,
            MAXIMUM_LOCALE_BYTES,
        ),
        (
            TERMINAL_TYPE_LENGTH_OFFSET_BYTES,
            TERMINAL_TYPE_OFFSET_BYTES,
            MAXIMUM_TERMINAL_TYPE_BYTES,
        ),
    ];
    for (length_offset, value_offset, maximum_bytes) in fields {
        let mut bytes = PageBuilder::new().build();
        bytes[length_offset] = maximum_bytes as u8;
        bytes[value_offset..value_offset + maximum_bytes].fill(b'a');
        let read = field_bytes(&bytes, length_offset, value_offset, maximum_bytes).unwrap();
        assert_eq!(read.len(), maximum_bytes);
        assert!(read.iter().all(|&b| b == b'a'));
    }
}

/// `every_member_fits` is only evaluated at compile time on the real lists, where it passes, so
/// a mutant that always passes survives unless a test hands it a list that must fail.
#[test]
fn every_member_fits_accepts_a_member_at_the_maximum_and_refuses_one_past_it() {
    assert!(every_member_fits(&[], 3));
    assert!(every_member_fits(&["abc", "a"], 3));
    assert!(!every_member_fits(&["abcd"], 3));
    assert!(!every_member_fits(&["a", "abcd"], 3));
    assert!(!every_member_fits(&["abcd", "a"], 3));
}

/// `field_bytes` answers `None` for a zero length and for one past the maximum, each on its
/// own, and `Some` for every length between. The readers above also check membership in the
/// domain, which would hide a wrong answer here.
#[test]
fn field_bytes_refuses_a_zero_length_and_a_length_past_its_maximum_each_alone() {
    let mut page = [b'a'; PAGE_CONTENT_BYTES];
    let (length_offset, value_offset, maximum_bytes) = (
        TIME_ZONE_LENGTH_OFFSET_BYTES,
        TIME_ZONE_OFFSET_BYTES,
        MAXIMUM_TIME_ZONE_BYTES,
    );
    page[length_offset] = 0;
    assert_eq!(
        field_bytes(&page, length_offset, value_offset, maximum_bytes),
        None
    );
    page[length_offset] = (maximum_bytes + 1) as u8;
    assert_eq!(
        field_bytes(&page, length_offset, value_offset, maximum_bytes),
        None
    );
    page[length_offset] = 1;
    assert_eq!(
        field_bytes(&page, length_offset, value_offset, maximum_bytes),
        Some(&b"a"[..])
    );
}

/// A zero length byte after the magic reads as absent: an assembler that wrote the magic but
/// never declared the time zone.
#[test]
fn a_page_with_a_zero_length_after_the_magic_reads_that_field_as_absent() {
    let mut bytes = PageBuilder::new().time_zone("UTC").unwrap().build();
    // Corrupt the length byte to zero after building, simulating an assembler that wrote
    // the magic but never declared the time zone.
    bytes[TIME_ZONE_LENGTH_OFFSET_BYTES] = 0;
    with_page(&bytes, |page| {
        assert_eq!(page.time_zone(), None);
    });
}

/// A change to any of the magic's first seven bytes is a foreign page, and a change to its
/// eighth, the version digit, is another version, carrying that digit. Both refuse the whole
/// page, however plausible its fields, before any field is read.
#[test]
fn a_foreign_magic_and_another_version_are_refused() {
    let built = PageBuilder::new()
        .time_zone("UTC")
        .unwrap()
        .locale("C")
        .unwrap()
        .terminal_type("dumb")
        .unwrap()
        .build();
    for index in 0..7 {
        let mut bytes = built;
        bytes[MAGIC_OFFSET_BYTES + index] ^= 0xff;
        assert_eq!(
            ConfigurationView::read(&bytes),
            Err(ReadError::ForeignMagic),
            "byte {index}"
        );
    }
    let mut bytes = built;
    bytes[MAGIC_OFFSET_BYTES + 7] = b'2';
    assert_eq!(
        ConfigurationView::read(&bytes),
        Err(ReadError::OtherVersion { digit: b'2' })
    );
    // A foreign start wins over the digit.
    bytes[MAGIC_OFFSET_BYTES] = b'X';
    assert_eq!(
        ConfigurationView::read(&bytes),
        Err(ReadError::ForeignMagic)
    );
}

/// `TryFrom` reads the first `PAGE_CONTENT_BYTES` of a slice of that length or longer, and
/// refuses a shorter one with its length.
#[test]
fn a_slice_reads_as_its_first_page_and_a_short_one_is_refused() {
    let page = PageBuilder::new().locale("C").unwrap().build();
    let mut frame = [0xffu8; 4096];
    frame[..PAGE_CONTENT_BYTES].copy_from_slice(&page);
    for length in [PAGE_CONTENT_BYTES, PAGE_CONTENT_BYTES + 1, 4096] {
        let read = ConfigurationView::try_from(&frame[..length]).unwrap();
        assert_eq!(read, ConfigurationView::read(&page).unwrap());
        assert_eq!(read.locale(), Some("C"));
    }
    for length in [0, 8, PAGE_CONTENT_BYTES - 1] {
        assert_eq!(
            ConfigurationView::try_from(&frame[..length]),
            Err(ReadError::TooShort {
                length_bytes: length
            })
        );
    }
    assert_eq!(
        ConfigurationView::try_from(&[0u8; PAGE_CONTENT_BYTES][..]),
        Err(ReadError::ForeignMagic)
    );
}

/// A setter keeps the list's own member, not the caller's string, so a builder outlives the
/// string it was given.
#[test]
fn a_builder_outlives_the_string_it_was_given() {
    let builder = {
        let owned = String::from("Asia/Tokyo");
        PageBuilder::new().time_zone(&owned).unwrap()
    };
    let page = builder.build();
    assert_eq!(
        ConfigurationView::read(&page).unwrap().time_zone(),
        Some("Asia/Tokyo")
    );
}

/// A read refusal prints what it refused and converts into a boxed error.
#[test]
fn a_read_refusal_displays_and_is_an_error() {
    assert_eq!(
        ReadError::ForeignMagic.to_string(),
        "the page does not start with the magic ENVCONF1"
    );
    assert_eq!(
        ReadError::OtherVersion { digit: b'2' }.to_string(),
        "the page is version 2 of the configuration page, not 1"
    );
    assert_eq!(
        ReadError::OtherVersion { digit: 0 }.to_string(),
        "the page is version \\u{0} of the configuration page, not 1"
    );
    assert_eq!(
        ReadError::TooShort { length_bytes: 8 }.to_string(),
        "the slice holds 8 bytes, fewer than the page's 107"
    );
    let boxed: Box<dyn core::error::Error> = Box::new(ReadError::ForeignMagic);
    assert!(boxed.to_string().contains("ENVCONF1"));
}

/// The layout constants are self-consistent (no overlap, no gap that would misalign a field
/// against what `write_field`/`field_bytes` compute), pinned so a mutant swapping an offset
/// fails a test here rather than costing a torn read on real hardware. Asserting on constants is
/// this test's entire purpose, so the lint that flags a constant assertion as pointless is
/// switched off on purpose here.
#[test]
#[allow(clippy::assertions_on_constants)]
fn the_layout_offsets_do_not_overlap() {
    assert_eq!(TIME_ZONE_LENGTH_OFFSET_BYTES, 8);
    assert_eq!(TIME_ZONE_OFFSET_BYTES, 9);
    assert_eq!(LOCALE_LENGTH_OFFSET_BYTES, 9 + MAXIMUM_TIME_ZONE_BYTES);
    assert_eq!(LOCALE_OFFSET_BYTES, LOCALE_LENGTH_OFFSET_BYTES + 1);
    assert_eq!(
        TERMINAL_TYPE_LENGTH_OFFSET_BYTES,
        LOCALE_OFFSET_BYTES + MAXIMUM_LOCALE_BYTES
    );
    assert_eq!(
        TERMINAL_TYPE_OFFSET_BYTES,
        TERMINAL_TYPE_LENGTH_OFFSET_BYTES + 1
    );
    assert_eq!(
        PAGE_CONTENT_BYTES,
        TERMINAL_TYPE_OFFSET_BYTES + MAXIMUM_TERMINAL_TYPE_BYTES
    );
    assert!(PAGE_CONTENT_BYTES < 4096, "the page must fit in one frame");
}

/// The debug form names the three answers, not the page's bytes.
#[test]
fn a_view_debugs_as_its_answers() {
    let page = PageBuilder::new().time_zone("UTC").unwrap().build();
    let printed = format!("{:?}", ConfigurationView::read(&page).unwrap());
    assert_eq!(
        printed,
        r#"ConfigurationView { time_zone: Some("UTC"), locale: None, terminal_type: None }"#
    );
}

/// A page builds in a `const`, and `build_into` overwrites every byte of a used frame.
#[test]
fn a_page_builds_in_a_const_and_into_a_used_frame() {
    const PAGE: [u8; PAGE_CONTENT_BYTES] = match PageBuilder::new().terminal_type("vt100") {
        Ok(builder) => builder.build(),
        Err(_) => [0u8; PAGE_CONTENT_BYTES],
    };
    assert_eq!(
        ConfigurationView::read(&PAGE).unwrap().terminal_type(),
        Some("vt100")
    );
    let mut frame = [0xffu8; PAGE_CONTENT_BYTES];
    PageBuilder::new()
        .terminal_type("vt100")
        .unwrap()
        .build_into(&mut frame);
    assert_eq!(frame, PAGE);
}

/// The three keys of one page, read through [`ConfigurationView::read`] with no pointer.
#[test]
fn the_safe_reader_answers_three_keys_of_one_page() {
    let page = PageBuilder::new()
        .time_zone("America/Los_Angeles")
        .unwrap()
        .locale("en_US.UTF-8")
        .unwrap()
        .terminal_type("xterm-256color")
        .unwrap()
        .build();
    let read = ConfigurationView::read(&page).unwrap();
    assert_eq!(read.time_zone(), Some("America/Los_Angeles"));
    assert_eq!(read.locale(), Some("en_US.UTF-8"));
    assert_eq!(read.terminal_type(), Some("xterm-256color"));
}
