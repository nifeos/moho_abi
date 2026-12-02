extern crate std;

use super::*;
use std::format;
use std::string::ToString;
use std::vec;
use std::vec::Vec;

fn build(arguments: &[&[u8]]) -> [u8; PAGE_BYTES] {
    let mut page = [0xa5; PAGE_BYTES];
    let mut b = PageBuilder::new(&mut page);
    for argument in arguments {
        b.push(argument).unwrap();
    }
    b.finish().unwrap();
    page
}

fn read(page: &[u8; PAGE_BYTES]) -> Vec<Vec<u8>> {
    ArgumentPage::parse(page)
        .unwrap()
        .iter()
        .map(<[u8]>::to_vec)
        .collect()
}

/// The builder prints its counts and not the page, so the output is short and names both.
#[test]
fn builder_debug_shows_counts_only() {
    let mut page = [0u8; PAGE_BYTES];
    let mut b = PageBuilder::new(&mut page);
    b.push(b"rg").unwrap();
    let text = format!("{b:?}");
    assert!(text.starts_with("PageBuilder"));
    assert!(text.contains("count: 1"));
    assert!(text.contains("used: "));
}

/// Any byte survives, which is the reason the layout is length-prefixed: a zero byte and a
/// `0xff` in the middle of an argument, and an argument that is empty.
#[test]
fn every_byte_round_trips() {
    let all: Vec<u8> = (0..=255).collect();
    let page = build(&[b"rg", b"a\0b\xffc", b"", &all]);
    assert_eq!(read(&page), [&b"rg"[..], b"a\0b\xffc", b"", &all]);
}

/// **The pointer reader gives what the safe reader gives**, and refuses a zeroed frame as it
/// does. This is the one path through [`ArgumentPage::from_pointer`], so the test argues its
/// contract: the page is a live, 4 KiB array, borrowed for the whole of the reads.
#[test]
fn a_page_read_through_its_pointer_matches_the_safe_reader() {
    let page = build(&[b"rg", b"a\0b", b""]);
    // SAFETY: `page` is a live array of `PAGE_BYTES`, readable and unwritten while `parsed` is used.
    let parsed = unsafe { ArgumentPage::from_pointer(&raw const page) }.unwrap();
    assert_eq!(
        parsed.iter().map(<[u8]>::to_vec).collect::<Vec<_>>(),
        read(&page)
    );
    assert_eq!(parsed.len(), 3);

    let zeroed = [0u8; PAGE_BYTES];
    // SAFETY: as above, for `zeroed`.
    let none = unsafe { ArgumentPage::from_pointer(&raw const zeroed) };
    assert_eq!(none, Err(ParseError::ForeignMagic));
}

/// **Two header fields damaged together can read as a shorter argv**, which the module's BUGS
/// records: `count` and `total` that both describe the first record of two parse as that one.
#[test]
fn a_consistently_shortened_header_reads_as_the_shorter_arguments() {
    let mut page = build(&[b"rg", b"src"]);
    page[8..12].copy_from_slice(&1u32.to_le_bytes());
    page[12..16].copy_from_slice(&6u32.to_le_bytes());
    assert_eq!(read(&page), [&b"rg"[..]]);
}

/// **The cost of a record and the room left agree with what the page holds.** An argument
/// costs its bytes and a four-byte prefix, `remaining_bytes` falls by that cost per push, and an
/// argument whose cost equals what is left fits.
#[test]
fn record_cost_and_remaining_room_track_the_pushes() {
    assert_eq!(record_bytes(0), 4);
    assert_eq!(record_bytes(10), 14);
    let mut page = [0; PAGE_BYTES];
    let mut b = PageBuilder::new(&mut page);
    assert_eq!(b.remaining_bytes(), MAXIMUM_RECORDS_BYTES);
    b.push(b"abc").unwrap();
    assert_eq!(b.remaining_bytes(), MAXIMUM_RECORDS_BYTES - 7);
    let rest = b.remaining_bytes();
    b.push(&vec![b'x'; rest - 4]).unwrap();
    assert_eq!(b.remaining_bytes(), 0);
    assert_eq!(
        b.push(b""),
        Err(BuildPageError::TooLong {
            record_bytes: 4,
            remaining_bytes: 0
        })
    );
}

/// Iterating a borrowed page with `for` gives the same arguments as `iter`, and an iterator that
/// has ended stays ended.
#[test]
fn a_borrowed_page_iterates_and_a_finished_iterator_stays_finished() {
    let page = build(&[b"a", b"bb"]);
    let parsed = ArgumentPage::parse(&page).unwrap();
    let mut seen = Vec::new();
    for argument in parsed.iter() {
        seen.push(argument.to_vec());
    }
    assert_eq!(seen, [b"a".to_vec(), b"bb".to_vec()]);
    let mut it = parsed.iter();
    it.next();
    it.next();
    assert_eq!(it.next(), None);
    assert_eq!(it.next(), None);
}

/// A frame nobody assembled a page into is refused, not read as a garbage argv, and so is a
/// slice too short for a header.
#[test]
fn a_zeroed_page_is_refused() {
    assert_eq!(
        ArgumentPage::parse(&[0; PAGE_BYTES]),
        Err(ParseError::ForeignMagic)
    );
    assert_eq!(ArgumentPage::check(&MAGIC), Err(ParseError::ForeignMagic));
}

/// **A page of this contract's name and another version's digit is its own refusal**, apart
/// from a foreign page, and names the digit it carries.
#[test]
fn another_version_is_refused_apart_from_a_foreign_page() {
    let mut page = build(&[b"rg"]);
    page[7] = b'1';
    assert_eq!(
        ArgumentPage::parse(&page),
        Err(ParseError::OtherVersion { digit: b'1' })
    );
    for at in 0..7 {
        let mut page = build(&[b"rg"]);
        page[at] ^= 0x20;
        assert_eq!(ArgumentPage::parse(&page), Err(ParseError::ForeignMagic));
    }
}

/// The breaking part of the version is the digit that ends the magic, and the additions part
/// is zero.
#[test]
fn the_version_is_two_and_its_digit_ends_the_magic() {
    assert_eq!(VERSION, 0x0002_0000);
    assert_eq!(MAGIC, *b"PROGARG2");
}

/// Asserts each pin in `the_identity_is_pinned` and lists the same pins, as the compiler read
/// them, in [`PINS`].
macro_rules! pinned {
    ($($path:path => $expected:expr,)*) => {
        /// The pins `the_identity_is_pinned` asserts: each path with the literal it holds.
        pub(crate) const PINS: &[(&str, &str)] = &[$((stringify!($path), stringify!($expected)),)*];

        /// **This interface's numbers are pinned as literals**, here and not in the crate's own
        /// pinned lists, because this module's [`VERSION`] covers them and the crate's does not.
        /// `every_public_number_is_pinned` reads this module's public constants against [`PINS`]
        /// only, and each needs a pin with a literal unless `CONTRACT_VALUES` in the crate's
        /// tests names it, so one added to this module without its pin fails there.
        #[test]
        fn the_identity_is_pinned() {
            $(assert_eq!($path, $expected, stringify!($path));)*
        }
    };
}

pinned! {
    crate::program_argument::INTERFACE_ID => 18,
    crate::program_argument::VERSION => 0x0002_0000,
    crate::program_argument::MAGIC => *b"PROGARG2",
    crate::program_argument::PAGE_BYTES => 4096,
    crate::program_argument::HEADER_BYTES => 16,
    crate::program_argument::MAXIMUM_RECORDS_BYTES => 4080,
}

/// The page holds exactly `MAXIMUM_RECORDS_BYTES` bytes of records, and one more is refused whole rather
/// than truncated. The refusal leaves the bytes as they were and fails the page.
#[test]
fn the_page_fills_to_capacity_and_refuses_one_byte_more() {
    let mut page = [0; PAGE_BYTES];
    let mut b = PageBuilder::new(&mut page);
    let big = vec![b'x'; MAXIMUM_RECORDS_BYTES - 4];
    b.push(&big).unwrap();
    assert_eq!(
        b.push(b""),
        Err(BuildPageError::TooLong {
            record_bytes: 4,
            remaining_bytes: 0
        })
    );
    assert!(b.finish().is_err());
    assert_eq!(ArgumentPage::parse(&page), Err(ParseError::ForeignMagic));
    assert_eq!(page[HEADER_BYTES + 4..PAGE_BYTES], big[..]);

    let mut b = PageBuilder::new(&mut page);
    b.push(&big).unwrap();
    assert_eq!(b.finish(), Ok(1));
    assert_eq!(read(&page), [big]);

    let mut b = PageBuilder::new(&mut page);
    assert_eq!(
        b.push(&[b'x'; MAXIMUM_RECORDS_BYTES - 3]),
        Err(BuildPageError::TooLong {
            record_bytes: MAXIMUM_RECORDS_BYTES + 1,
            remaining_bytes: MAXIMUM_RECORDS_BYTES
        })
    );
    assert!(b.finish().is_err());
    assert!(ArgumentPage::parse(&page).is_err());
}

/// **A line with one refused argument is refused whole**, the defect of a builder that kept
/// going: `rm`, an argument too long to fit, and `--force` must never read as `rm --force`.
/// The push after the refusal answers the same refusal and writes nothing.
#[test]
fn a_refused_argument_refuses_the_whole_line() {
    let mut page = [0xa5; PAGE_BYTES];
    let mut b = PageBuilder::new(&mut page);
    b.push(b"rm").unwrap();
    let refusal = b.push(&[b'x'; 4080]).unwrap_err();
    assert_eq!(
        refusal,
        BuildPageError::TooLong {
            record_bytes: 4084,
            remaining_bytes: MAXIMUM_RECORDS_BYTES - 6
        }
    );
    assert_eq!(b.push(b"--force"), Err(refusal));
    assert_eq!(b.remaining_bytes(), MAXIMUM_RECORDS_BYTES - 6);
    assert!(format!("{b:?}").contains("refused: Some(TooLong"));
    assert_eq!(b.finish(), Err(refusal));
    assert_eq!(page[..HEADER_BYTES], [0; HEADER_BYTES]);
    assert_eq!(page[HEADER_BYTES + 6..HEADER_BYTES + 10], [0xa5; 4]);
    assert_eq!(ArgumentPage::parse(&page), Err(ParseError::ForeignMagic));
}

/// **The one-call writer writes a line whole or refuses it whole**, and `line_fits` agrees
/// with it at the boundary, where a line fills the page exactly.
#[test]
fn the_one_call_writer_and_line_fits_agree_at_the_boundary() {
    let mut page = [0xa5; PAGE_BYTES];
    assert_eq!(write_page(&mut page, ["rg", "pattern", "src"]), Ok(3));
    assert_eq!(read(&page), [&b"rg"[..], b"pattern", b"src"]);
    assert_eq!(write_page(&mut page, [[0u8; 0]; 0]), Ok(0));
    assert!(ArgumentPage::parse(&page).unwrap().is_empty());

    let exact = [vec![b'x'; 2], vec![b'y'; MAXIMUM_RECORDS_BYTES - 10]];
    assert!(line_fits(&exact));
    assert_eq!(write_page(&mut page, &exact), Ok(2));
    assert_eq!(read(&page), exact);

    let over = [vec![b'x'; 2], vec![b'y'; MAXIMUM_RECORDS_BYTES - 9]];
    assert!(!line_fits(&over));
    assert_eq!(
        write_page(&mut page, &over),
        Err(BuildPageError::TooLong {
            record_bytes: MAXIMUM_RECORDS_BYTES - 5,
            remaining_bytes: MAXIMUM_RECORDS_BYTES - 6
        })
    );
    assert_eq!(ArgumentPage::parse(&page), Err(ParseError::ForeignMagic));
    assert!(line_fits([[0u8; 0]; 0]));
}

/// **A page reused for a second line is not the first line's argv until it is finished.** The
/// shell writes each line's words over a frame, so a builder abandoned partway (a word refused
/// as too long) must not leave the previous header describing the new bytes.
#[test]
fn an_unfinished_page_is_no_arguments() {
    let mut page = build(&[b"rg", b"old"]);
    {
        let mut b = PageBuilder::new(&mut page);
        b.push(b"new").unwrap();
    }
    assert_eq!(ArgumentPage::parse(&page), Err(ParseError::ForeignMagic));
}

/// **A page reused for a shorter line holds nothing of the longer one.** Every byte from the end
/// of the short line's last record to the end of the page is zero after `finish`.
#[test]
fn a_reused_page_is_zero_past_the_last_record() {
    let mut page = [0xa5; PAGE_BYTES];
    let mut b = PageBuilder::new(&mut page);
    for argument in [&b"ripgrep"[..], b"a-long-pattern", &[b'x'; 1000]] {
        b.push(argument).unwrap();
    }
    b.finish().unwrap();
    let mut b = PageBuilder::new(&mut page);
    b.push(b"rg").unwrap();
    b.push(b"").unwrap();
    b.finish().unwrap();
    assert_eq!(read(&page), [&b"rg"[..], b""]);
    let end = HEADER_BYTES + record_bytes(2) + record_bytes(0);
    assert!(page[end..].iter().all(|&byte| byte == 0));
}

/// **No corruption yields a partial argv.** Every single-byte change to the header or to a
/// length prefix, and every truncation of the page, either parses to the original argv or is
/// refused. A program that saw its first two arguments and not its third would run a
/// line nobody typed. (A change inside an argument's own bytes is a different argv, validly.)
#[test]
fn a_damaged_page_is_all_or_nothing() {
    let want: Vec<Vec<u8>> = vec![b"rg".to_vec(), b"pattern".to_vec(), b"src".to_vec()];
    let page = build(&[b"rg", b"pattern", b"src"]);
    // The header, and the three prefixes: `rg` at 16, `pattern` at 22, `src` at 33.
    let framing = (0..HEADER_BYTES).chain(16..20).chain(22..26).chain(33..37);
    for at in framing {
        for v in [0u8, 1, 0x7f, 0xff] {
            let mut p = page;
            p[at] ^= v;
            if let Ok(got) = ArgumentPage::parse(&p) {
                let got: Vec<Vec<u8>> = got.iter().map(<[u8]>::to_vec).collect();
                assert_eq!(got, want, "byte {at} ^ {v:#x}");
            }
        }
    }
    for n in 0..=PAGE_BYTES {
        if let Ok(got) = ArgumentPage::check(&page[..n]) {
            let got: Vec<Vec<u8>> = got.iter().map(<[u8]>::to_vec).collect();
            assert_eq!(got, want, "truncated to {n}");
        }
    }
}

/// **Each damaged field names its own refusal**: a record whose length overruns the total
/// names where the record starts, and a count that disagrees names both numbers.
#[test]
fn each_damaged_field_names_its_refusal() {
    let page = build(&[b"rg", b"pattern", b"src"]);
    let mut p = page;
    p[22] = 0xff;
    assert_eq!(
        ArgumentPage::parse(&p),
        Err(ParseError::RecordOverruns { offset: 22 })
    );
    let mut p = page;
    p[16] = 0x40;
    assert_eq!(
        ArgumentPage::parse(&p),
        Err(ParseError::RecordOverruns { offset: 16 })
    );
    let mut p = page;
    p[8] = 4;
    assert_eq!(
        ArgumentPage::parse(&p),
        Err(ParseError::CountDisagrees {
            count: 4,
            records: 3
        })
    );
}

/// A header that claims more records than the page holds is refused before any record is read.
#[test]
fn a_total_past_the_page_is_refused() {
    let mut p = build(&[b"rg"]);
    let past = u32::try_from(MAXIMUM_RECORDS_BYTES).unwrap() + 1;
    p[12..16].copy_from_slice(&past.to_le_bytes());
    assert_eq!(
        ArgumentPage::parse(&p),
        Err(ParseError::TotalPastPage { total: past })
    );
}

/// **The counts are numbers, not flags.** `finish`, `len`, `is_empty` and `size_hint` each have a
/// two-value wrong answer (0 or 1) that a one-argument fixture cannot tell from the right one,
/// so this uses three arguments and checks the hint shrinks as the iterator is drained.
#[test]
fn counts_track_three_arguments_and_the_hint_shrinks() {
    let all = [&b"a"[..], b"bb", b"ccc"];
    // A page built from the first `n` arguments reads back with exactly `n`, for each `n`.
    for n in 0..=all.len() {
        let mut page = [0; PAGE_BYTES];
        let mut b = PageBuilder::new(&mut page);
        for argument in &all[..n] {
            b.push(argument).unwrap();
        }
        assert_eq!(b.finish(), Ok(n));
        let arguments = ArgumentPage::parse(&page).unwrap();
        assert_eq!(arguments.len(), n);
        assert_eq!(arguments.iter().count(), n);
    }

    let mut page = [0; PAGE_BYTES];
    let mut b = PageBuilder::new(&mut page);
    for argument in all {
        b.push(argument).unwrap();
    }
    assert_eq!(b.finish(), Ok(3));

    let arguments = ArgumentPage::parse(&page).unwrap();
    assert_eq!(arguments.len(), 3);
    assert!(!arguments.is_empty());
    let mut it = arguments.iter();
    assert_eq!(it.size_hint(), (3, Some(3)));
    it.next();
    assert_eq!(it.size_hint(), (2, Some(2)));
    assert_eq!(it.len(), 2);
    it.next();
    it.next();
    assert_eq!(it.size_hint(), (0, Some(0)));
    assert_eq!(it.next(), None);
}

/// **Each refusal prints its own cause**, in lower case with no closing period, and serves as
/// a `core::error::Error` with no source.
#[test]
fn each_refusal_prints_its_cause_and_is_an_error() {
    let too_long = BuildPageError::TooLong {
        record_bytes: 9,
        remaining_bytes: 5,
    };
    assert_eq!(
        too_long.to_string(),
        "an argument record of 9 bytes does not fit the 5 bytes left on the argument page"
    );
    let refusals = [
        (ParseError::ForeignMagic, "the page is not an argument page"),
        (
            ParseError::OtherVersion { digit: b'3' },
            "the argument page is of version digit 3, not 2",
        ),
        (
            ParseError::TotalPastPage { total: 5000 },
            "the argument page states 5000 bytes of records, more than it has room for",
        ),
        (
            ParseError::RecordOverruns { offset: 22 },
            "the argument record at byte 22 runs past the stated total",
        ),
        (
            ParseError::CountDisagrees {
                count: 4,
                records: 3,
            },
            "the argument page states 4 arguments and holds 3",
        ),
    ];
    for (refusal, text) in refusals {
        assert_eq!(refusal.to_string(), text);
        let error: &dyn core::error::Error = &refusal;
        assert!(error.source().is_none());
    }
    let errors: [&dyn core::error::Error; 1] = [&too_long];
    for error in errors {
        assert!(error.source().is_none());
    }
}

/// **A refusal names the bytes the record needed and the bytes left**, after earlier pushes
/// have used some of the page.
#[test]
fn a_refusal_counts_the_bytes_needed_and_left() {
    let mut page = [0; PAGE_BYTES];
    let mut b = PageBuilder::new(&mut page);
    b.push(&[b'x'; 4000]).unwrap();
    assert_eq!(
        b.push(&[b'y'; 100]),
        Err(BuildPageError::TooLong {
            record_bytes: 104,
            remaining_bytes: MAXIMUM_RECORDS_BYTES - 4004
        })
    );
}

/// **Two pages are equal when their arguments are**, hash alike then, and the default is the
/// empty page.
#[test]
fn pages_compare_and_hash_by_their_arguments() {
    use std::hash::BuildHasher;
    let hasher = std::collections::hash_map::RandomState::new();
    let one = build(&[b"rg", b"src"]);
    let two = build(&[b"rg", b"src"]);
    let other = build(&[b"rg", b"sr"]);
    let (one, two, other) = (
        ArgumentPage::parse(&one).unwrap(),
        ArgumentPage::parse(&two).unwrap(),
        ArgumentPage::parse(&other).unwrap(),
    );
    assert_eq!(one, two);
    assert_eq!(hasher.hash_one(one), hasher.hash_one(two));
    assert_ne!(one, other);
    assert_eq!(ArgumentPage::default(), ArgumentPage::EMPTY);
    assert!(ArgumentPage::default().is_empty());
    assert_eq!(
        hasher.hash_one(BuildPageError::TooLong {
            record_bytes: 1,
            remaining_bytes: 0
        }),
        hasher.hash_one(BuildPageError::TooLong {
            record_bytes: 1,
            remaining_bytes: 0
        })
    );
    assert_eq!(
        hasher.hash_one(ParseError::OtherVersion { digit: b'3' }),
        hasher.hash_one(ParseError::OtherVersion { digit: b'3' })
    );
}

/// **A page prints its arguments, not its bytes**: each one a quoted byte string, with a byte
/// outside printable ASCII escaped.
#[test]
fn a_page_debug_lists_its_arguments() {
    let page = build(&[b"rg", b"a\xff\"b", b""]);
    assert_eq!(
        format!("{:?}", ArgumentPage::parse(&page).unwrap()),
        r#"ArgumentPage ["rg", "a\xff\"b", ""]"#
    );
    assert_eq!(format!("{:?}", ArgumentPage::EMPTY), "ArgumentPage []");
}

/// **A page iterates with `for`, by value and by reference**, giving what `iter` gives.
#[test]
fn a_page_iterates_by_value_and_by_reference() {
    let page = build(&[b"a", b"bb", b"ccc"]);
    let parsed = ArgumentPage::parse(&page).unwrap();
    let mut by_reference = Vec::new();
    for argument in &parsed {
        by_reference.push(argument);
    }
    let mut by_value = Vec::new();
    for argument in parsed {
        by_value.push(argument);
    }
    let want: Vec<&[u8]> = parsed.iter().collect();
    assert_eq!(by_reference, want);
    assert_eq!(by_value, want);
}

/// **`first` and `get` reach one argument**, and answer `None` past the last one or on a page
/// of no arguments.
#[test]
fn first_and_get_reach_one_argument() {
    let page = build(&[b"rg", b"pattern", b"src"]);
    let parsed = ArgumentPage::parse(&page).unwrap();
    assert_eq!(parsed.first(), Some(&b"rg"[..]));
    assert_eq!(parsed.get(0), Some(&b"rg"[..]));
    assert_eq!(parsed.get(1), Some(&b"pattern"[..]));
    assert_eq!(parsed.get(2), Some(&b"src"[..]));
    assert_eq!(parsed.get(3), None);
    assert_eq!(ArgumentPage::EMPTY.first(), None);
    assert_eq!(ArgumentPage::EMPTY.get(0), None);
}

/// **A page of no arguments is a valid page**, not a refused one: it carries the magic and
/// parses to an empty argv with no `argv[0]`.
#[test]
fn a_page_of_no_arguments_is_valid() {
    let page = build(&[]);
    assert_eq!(page[..8], MAGIC);
    let parsed = ArgumentPage::parse(&page).unwrap();
    assert!(parsed.is_empty());
    assert_eq!(parsed.first(), None);
}
