//! The interfaces note's tests: the codec's round trips and refusals, both descriptor formats, the
//! pair comparison, the whole note, and the pinned identity.

extern crate std;

use super::*;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::interfaces_note::INTERFACE_ID => 21,
    crate::interfaces_note::VERSION => 0x0002_0000,
    crate::interfaces_note::INTERFACES => 4,
    crate::interfaces_note::DESCRIPTOR_FORMAT => 2,
    crate::interfaces_note::DESCRIPTOR_FORMAT_ONE => 1,
    crate::interfaces_note::MAXIMUM_INTERFACES => 64,
    crate::interfaces_note::INTERFACE_RECORD_BYTES => 12,
}

/// **The interface's version is a pair of its own, apart from the descriptor's format word.** The
/// breaking part is 2 and the additions part 0, while the descriptor's format stays a plain 2.
#[test]
fn the_version_is_a_pair_and_the_format_is_a_plain_word() {
    assert_eq!(
        InterfaceVersion::from_word(VERSION),
        InterfaceVersion::new(2, 0)
    );
    assert_eq!(DESCRIPTOR_FORMAT, 2);
    assert_ne!(VERSION, DESCRIPTOR_FORMAT);
}

const LIST: [DeclaredInterface; 3] = [
    DeclaredInterface { id: 1, version: 1 },
    DeclaredInterface { id: 4, version: 7 },
    DeclaredInterface {
        id: 0x0102_0304_0506_0708,
        version: 0x0a0b_0c0d,
    },
];

/// **A list round-trips, and the wire bytes are where the table says.** An id whose eight bytes
/// all differ and a version whose four differ, so a swapped or shifted byte shows.
#[test]
fn a_list_round_trips_at_the_documented_offsets() {
    let bytes: [u8; descriptor_size_bytes(3)] = encode_interfaces(&LIST);
    assert_eq!(&bytes[..8], &[2, 0, 0, 0, 3, 0, 0, 0]);
    assert_eq!(
        &bytes[8 + 24..],
        &[8, 7, 6, 5, 4, 3, 2, 1, 0x0d, 0x0c, 0x0b, 0x0a]
    );
    let list = Interfaces::decode(&bytes).unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(list.descriptor_format(), DESCRIPTOR_FORMAT);
    assert!(list.iter().eq(LIST.iter().copied()));
    assert_eq!(list.version_of(4), Some(7));
    assert_eq!(list.version_of(0x0102_0304_0506_0708), Some(0x0a0b_0c0d));
    assert_eq!(list.version_of(2), None);
    assert_eq!(list.version_of(u64::MAX), None);
}

/// **An empty list is a list**: a program may declare nothing and still carry the note.
#[test]
fn an_empty_list_round_trips() {
    let bytes: [u8; descriptor_size_bytes(0)] = encode_interfaces(&[]);
    let list = Interfaces::decode(&bytes).unwrap();
    assert!(list.is_empty());
    assert_eq!(list.version_of(1), None);
    let one: [u8; descriptor_size_bytes(1)] =
        encode_interfaces(&[DeclaredInterface { id: 9, version: 2 }]);
    assert!(!Interfaces::decode(&one).unwrap().is_empty());
}

/// **The largest list decodes and is searched whole**, and one more record is refused: the
/// bound is on the count, `MAXIMUM_INTERFACES` itself being allowed.
#[test]
fn a_list_of_exactly_the_maximum_round_trips() {
    let mut list = [DeclaredInterface { id: 0, version: 0 }; MAXIMUM_INTERFACES];
    for (i, entry) in list.iter_mut().enumerate() {
        *entry = DeclaredInterface {
            id: i as u64 + 1,
            version: i as u32 + 100,
        };
    }
    let bytes: [u8; descriptor_size_bytes(MAXIMUM_INTERFACES)] = encode_interfaces(&list);
    let decoded = Interfaces::decode(&bytes).unwrap();
    assert_eq!(decoded.len(), MAXIMUM_INTERFACES);
    assert_eq!(decoded.version_of(1), Some(100));
    assert_eq!(decoded.version_of(64), Some(163));
    assert_eq!(decoded.version_of(65), None);
    let mut over = [0u8; descriptor_size_bytes(MAXIMUM_INTERFACES + 1)];
    over[..bytes.len()].copy_from_slice(&bytes);
    over[0..4].copy_from_slice(&DESCRIPTOR_FORMAT.to_le_bytes());
    over[4..8].copy_from_slice(&(MAXIMUM_INTERFACES as u32 + 1).to_le_bytes());
    assert_eq!(
        Interfaces::decode(&over),
        Err(Error::TooManyInterfaces { offset: 4 })
    );
    // The same count past the maximum is refused under descriptor format 1 as well.
    let mut over_one = over;
    over_one[0..4].copy_from_slice(&DESCRIPTOR_FORMAT_ONE.to_le_bytes());
    assert_eq!(
        Interfaces::decode(&over_one),
        Err(Error::TooManyInterfaces { offset: 4 })
    );
}

/// **One list, one encoding**: each byte the layout fixes is checked, and so is the order.
#[test]
fn a_respelled_list_is_refused() {
    let good: [u8; descriptor_size_bytes(3)] = encode_interfaces(&LIST);
    let refused = |at: usize, b: u8| {
        let mut d = good;
        d[at] = b;
        Interfaces::decode(&d).err()
    };
    assert_eq!(refused(0, 3), Some(Error::UnknownFormat));
    assert_eq!(refused(0, 0), Some(Error::UnknownFormat));
    assert_eq!(refused(1, 1), Some(Error::UnknownFormat));
    assert_eq!(refused(4, 2), Some(Error::WrongLength));
    assert_eq!(
        refused(5, 1),
        Some(Error::TooManyInterfaces { offset: 4 }),
        "a count past the maximum"
    );
    // The first two records swapped, and the first one repeated: every byte valid, the order not.
    let mut swapped = good;
    swapped.copy_within(8 + 12..8 + 24, 8);
    swapped[8 + 12..8 + 24].copy_from_slice(&good[8..8 + 12]);
    assert_eq!(
        Interfaces::decode(&swapped),
        Err(Error::IdsNotAscending { offset: 8 + 12 })
    );
    let mut twice = good;
    twice.copy_within(8..8 + 12, 8 + 12);
    assert_eq!(
        Interfaces::decode(&twice),
        Err(Error::IdsNotAscending { offset: 8 + 12 })
    );
    assert_eq!(Interfaces::decode(&good[..3]), Err(Error::NoFormat));
    assert_eq!(Interfaces::decode(&good[..6]), Err(Error::WrongLength));
    assert_eq!(
        Interfaces::decode(&good[..good.len() - 1]),
        Err(Error::WrongLength)
    );
}

/// **Both refusals print one lower-case line with no closing period**, and each is a
/// `core::error::Error` with no source.
#[test]
fn the_refusals_print_themselves() {
    use std::string::ToString;
    let errors = [
        (
            Error::NoFormat,
            "interfaces descriptor too short to hold a format word",
        ),
        (Error::UnknownFormat, "unknown interfaces descriptor format"),
        (
            Error::WrongLength,
            "interfaces descriptor length disagrees with its count",
        ),
        (
            Error::TooManyInterfaces { offset: 4 },
            "interfaces count at byte 4 exceeds 64",
        ),
        (
            Error::IdsNotAscending { offset: 20 },
            "interface id at byte 20 does not ascend from the one before",
        ),
    ];
    for (error, message) in errors {
        assert_eq!(error.to_string(), message);
        assert!(core::error::Error::source(&error).is_none());
    }
    let refusal = CheckServedError {
        interface: 4,
        declared: 7,
        served: 0x0001_0007,
    };
    assert_eq!(
        refusal.to_string(),
        "interface 4 declared at version 0x7, which a host at version 0x10007 does not serve"
    );
    assert!(core::error::Error::source(&refusal).is_none());
}

/// **The encoder refuses an unsorted or repeated list**, which in a constant is a compile error.
#[test]
#[should_panic(expected = "ascend")]
fn a_list_out_of_order_is_not_encoded() {
    let _: [u8; descriptor_size_bytes(2)] = encode_interfaces(&[
        DeclaredInterface { id: 2, version: 1 },
        DeclaredInterface { id: 1, version: 1 },
    ]);
}

/// **A whole note has the header, the owner, the type and the descriptor** that a loader
/// finds, and nothing after.
#[test]
fn a_whole_note_carries_its_header_and_descriptor() {
    const N: usize = note_size_bytes(3);
    let note = InterfacesNote::<N>::of(&LIST);
    let b = *note.as_bytes();
    assert_eq!(&b[..4], &5u32.to_le_bytes());
    assert_eq!(&b[4..8], &(descriptor_size_bytes(3) as u32).to_le_bytes());
    assert_eq!(&b[8..12], &INTERFACES.to_le_bytes());
    assert_eq!(&b[12..16], b"nife"); // wire literal
    assert_eq!(&b[12..16], OWNER);
    assert_eq!(&b[16..20], &[0, 0, 0, 0]);
    assert_eq!(b.len(), 20 + descriptor_size_bytes(3));
    assert_eq!(Interfaces::decode(&b[20..]).unwrap().version_of(4), Some(7));
}

/// **The version pair is two halves of one word**, breaking part high, and the word orders
/// versions as numbers do.
#[test]
fn a_pair_is_two_halves_of_one_word() {
    let pair = InterfaceVersion::new(0x0102, 0x0304);
    assert_eq!(pair.word(), 0x0102_0304);
    assert_eq!(InterfaceVersion::from_word(0x0102_0304), pair);
    assert_eq!(InterfaceVersion::from_word(0), InterfaceVersion::new(0, 0));
    assert_eq!(
        InterfaceVersion::from_word(u32::MAX),
        InterfaceVersion::new(u16::MAX, u16::MAX)
    );
    assert_eq!(InterfaceVersion::new(u16::MAX, 0).word(), 0xffff_0000);
    assert_eq!(InterfaceVersion::new(0, u16::MAX).word(), 0x0000_ffff);
    assert!(InterfaceVersion::new(1, 0).word() > InterfaceVersion::new(0, u16::MAX).word());
}

/// **The comparison edges**: the breaking part must be equal, and the additions part must be
/// at most the provider's. Each edge is tried one step either side.
#[test]
fn a_pair_is_served_when_breaking_matches_and_additions_do_not_exceed() {
    let served = |program: (u16, u16), host: (u16, u16)| {
        InterfaceVersion::new(program.0, program.1)
            .is_served_by(InterfaceVersion::new(host.0, host.1))
    };
    assert!(served((2, 5), (2, 5)), "equal");
    assert!(served((2, 4), (2, 5)), "fewer additions");
    assert!(served((2, 0), (2, 0)), "zero additions");
    assert!(!served((2, 6), (2, 5)), "more additions than the provider");
    assert!(!served((1, 5), (2, 5)), "an older breaking part");
    assert!(!served((3, 5), (2, 5)), "a newer breaking part");
    assert!(
        !served((1, 0), (2, 9)),
        "fewer additions never excuse an older breaking part"
    );
    assert!(
        !served((3, 0), (2, 9)),
        "fewer additions never excuse a newer breaking part"
    );
    assert!(
        served((u16::MAX, u16::MAX), (u16::MAX, u16::MAX)),
        "the largest pair"
    );
    assert!(served((0, 0), (0, u16::MAX)));
    assert!(!served((0, u16::MAX), (0, u16::MAX - 1)));
    assert!(!served((u16::MAX, 0), (0, 0)));
}

/// **A descriptor format 2 list checks by the pair**: a host at a later additions part serves
/// the program, a host at an earlier one or another breaking part refuses it with both words.
#[test]
fn a_version_two_entry_checks_by_the_pair() {
    let program = InterfaceVersion::new(2, 5).word();
    let bytes: [u8; descriptor_size_bytes(1)] = encode_interfaces(&[DeclaredInterface {
        id: 4,
        version: program,
    }]);
    let list = Interfaces::decode(&bytes).unwrap();
    assert_eq!(list.descriptor_format(), DESCRIPTOR_FORMAT);
    let check =
        |host: (u16, u16)| list.check_served(4, InterfaceVersion::new(host.0, host.1).word());
    assert_eq!(check((2, 5)), Ok(()));
    assert_eq!(check((2, 6)), Ok(()));
    assert_eq!(check((2, u16::MAX)), Ok(()));
    let refusal = |host: (u16, u16)| {
        Err(CheckServedError {
            interface: 4,
            declared: program,
            served: InterfaceVersion::new(host.0, host.1).word(),
        })
    };
    assert_eq!(check((2, 4)), refusal((2, 4)));
    assert_eq!(check((1, 9)), refusal((1, 9)));
    assert_eq!(check((3, 0)), refusal((3, 0)));
    assert_eq!(
        list.check_served(5, 0),
        Ok(()),
        "no entry, nothing to refuse"
    );
}

/// **A descriptor format 1 list is still read, and still checks by equality**: either side of
/// the served word refuses, even where the pair rule would accept. The same words under
/// version 2 are served.
#[test]
fn a_version_one_entry_checks_by_equality() {
    let entries = [DeclaredInterface { id: 4, version: 7 }];
    let one: [u8; descriptor_size_bytes(1)] =
        encode_interfaces_format(DESCRIPTOR_FORMAT_ONE, &entries);
    assert_eq!(&one[..4], &[1, 0, 0, 0]);
    let list = Interfaces::decode(&one).unwrap();
    assert_eq!(list.descriptor_format(), DESCRIPTOR_FORMAT_ONE);
    assert_eq!(list.version_of(4), Some(7));
    assert_eq!(list.check_served(4, 7), Ok(()));
    let refusal = |served| {
        Err(CheckServedError {
            interface: 4,
            declared: 7,
            served,
        })
    };
    assert_eq!(
        list.check_served(4, 8),
        refusal(8),
        "a larger word is not served"
    );
    assert_eq!(list.check_served(4, 6), refusal(6));
    assert_eq!(list.check_served(4, 0x0001_0007), refusal(0x0001_0007));
    assert_eq!(
        list.check_served(5, 99),
        Ok(()),
        "no entry, nothing to refuse"
    );

    let two: [u8; descriptor_size_bytes(1)] = encode_interfaces(&entries);
    assert_eq!(
        Interfaces::decode(&two).unwrap().check_served(4, 8),
        Ok(()),
        "the pair rule serves what equality refuses"
    );
    // The two descriptors differ in the first word and nowhere else.
    assert_eq!(&one[4..], &two[4..]);
    assert_eq!(&two[..4], &[2, 0, 0, 0]);
}

/// **A whole version 1 list and its empty form both decode**, and the encoder refuses a
/// descriptor format it does not write.
#[test]
fn the_reader_keeps_descriptor_format_one() {
    let empty_one = [1, 0, 0, 0, 0, 0, 0, 0];
    let empty_two = [2, 0, 0, 0, 0, 0, 0, 0];
    assert!(Interfaces::decode(&empty_one).unwrap().is_empty());
    assert!(Interfaces::decode(&empty_two).unwrap().is_empty());
    assert_eq!(
        Interfaces::decode(&empty_one).unwrap().descriptor_format(),
        1
    );
    assert_eq!(
        Interfaces::decode(&empty_two).unwrap().descriptor_format(),
        2
    );
    assert_eq!(
        Interfaces::decode(&[3, 0, 0, 0, 0, 0, 0, 0]),
        Err(Error::UnknownFormat)
    );
}

/// **The encoder refuses a descriptor format it does not write.**
#[test]
#[should_panic(expected = "descriptor format")]
fn an_unknown_descriptor_format_is_not_encoded() {
    let _: [u8; descriptor_size_bytes(0)] = encode_interfaces_format(3, &[]);
}

/// **An absent entry passes under both descriptor formats**, and an empty list passes.
#[test]
fn an_absent_entry_passes_under_both_versions() {
    for version in [DESCRIPTOR_FORMAT_ONE, DESCRIPTOR_FORMAT] {
        let empty: [u8; descriptor_size_bytes(0)] = encode_interfaces_format(version, &[]);
        let list = Interfaces::decode(&empty).unwrap();
        assert_eq!(list.check_served(1, 1), Ok(()));
    }
}

/// **The section constant is the literal the macros write.** An attribute takes only a literal,
/// so each macro spells the section out, and this test reads their source to tie the two. Every
/// `link_section` in the crate root carries `NOTE_SECTION`, so no macro can place a note where no
/// reader looks, and the interfaces note's own macro is there.
#[test]
fn the_macros_place_their_notes_in_the_section_constant() {
    let source = include_str!("../lib.rs");
    let attribute = std::format!("link_section = \"{NOTE_SECTION}\"");
    assert!(source.matches(attribute.as_str()).count() >= 1);
    assert_eq!(
        source.matches("link_section = \"").count(),
        source.matches(attribute.as_str()).count(),
        "every macro writes the interfaces note's section"
    );
    assert!(source.contains("macro_rules! carry_interfaces"));
}

/// **The iterator is named, knows its length and walks from either end**, and a list walks
/// with `for` by value and by reference.
#[test]
fn the_iterator_knows_its_length_and_walks_both_ways() {
    let bytes: [u8; descriptor_size_bytes(3)] = encode_interfaces(&LIST);
    let list = Interfaces::decode(&bytes).unwrap();
    let mut walk: Iter<'_> = list.iter();
    assert_eq!(walk.len(), 3);
    assert_eq!(walk.size_hint(), (3, Some(3)));
    assert_eq!(walk.next(), Some(LIST[0]));
    assert_eq!(walk.len(), 2);
    let mut again = walk.clone();
    assert_eq!(walk.next_back(), Some(LIST[2]));
    assert_eq!(walk.len(), 1);
    assert_eq!(walk.next_back(), Some(LIST[1]));
    assert_eq!(walk.next_back(), None);
    assert_eq!(walk.next(), None);
    assert_eq!(again.next(), Some(LIST[1]), "a clone walks on its own");
    assert!(list.iter().rev().eq(LIST.iter().rev().copied()));
    let mut by_value = std::vec::Vec::new();
    for entry in list {
        by_value.push(entry);
    }
    let mut by_reference = std::vec::Vec::new();
    for entry in &list {
        by_reference.push(entry);
    }
    assert_eq!(by_value, LIST);
    assert_eq!(by_reference, LIST);
}

/// **The decoder and the check run in a constant**, so a program can assert at compile time
/// what its descriptor declares.
#[test]
fn the_decoder_runs_at_compile_time() {
    const BYTES: [u8; descriptor_size_bytes(3)] = encode_interfaces(&LIST);
    const DECLARED: usize = match Interfaces::decode(&BYTES) {
        Ok(list) => list.len(),
        Err(_) => panic!("the list decodes"),
    };
    const SEVEN: Option<u32> = match Interfaces::decode(&BYTES) {
        Ok(list) => list.version_of(4),
        Err(_) => None,
    };
    const SERVED: bool = match Interfaces::decode(&BYTES) {
        Ok(list) => list.check_served(4, 8).is_ok() && list.check_served(4, 6).is_err(),
        Err(_) => false,
    };
    const TABLE: bool = match Interfaces::decode(&BYTES) {
        Ok(list) => {
            let behind = [DeclaredInterface { id: 4, version: 6 }];
            let ahead = [
                DeclaredInterface { id: 0, version: 0 },
                DeclaredInterface { id: 4, version: 8 },
                DeclaredInterface { id: 5, version: 0 },
            ];
            list.check_served_table(&ahead).is_ok() && list.check_served_table(&behind).is_err()
        }
        Err(_) => false,
    };
    const REFUSED: Result<Interfaces<'static>, Error> = Interfaces::decode(&[2, 0, 0, 0, 1]);
    assert_eq!(DECLARED, 3);
    assert_eq!(SEVEN, Some(7));
    const { assert!(SERVED) };
    const { assert!(TABLE) };
    assert_eq!(REFUSED, Err(Error::WrongLength));
}

/// **The order of declared interfaces is the descriptor's**: by id, then by version.
#[test]
fn declared_interfaces_order_by_id_then_version() {
    let mut shuffled = [LIST[2], LIST[0], LIST[1]];
    shuffled.sort();
    assert_eq!(shuffled, LIST);
    assert!(DeclaredInterface { id: 1, version: 9 } < DeclaredInterface { id: 2, version: 0 });
    assert!(DeclaredInterface { id: 1, version: 1 } < DeclaredInterface { id: 1, version: 2 });
    let note = InterfacesNote::<{ note_size_bytes(3) }>::of(&LIST);
    assert_eq!(note.clone(), note);
    assert!(std::format!("{note:?}").starts_with("InterfacesNote(["));
}

/// **The table check merges the two lists**: an entry the host serves passes, an interface on
/// one side only passes, and the first entry the host does not serve is the error.
#[test]
fn the_table_check_finds_the_first_entry_not_served() {
    let bytes: [u8; descriptor_size_bytes(3)] = encode_interfaces(&LIST);
    let list = Interfaces::decode(&bytes).unwrap();
    let host = |entries: &[(u64, u32)]| -> std::vec::Vec<DeclaredInterface> {
        entries
            .iter()
            .map(|&(id, version)| DeclaredInterface { id, version })
            .collect()
    };
    let big = 0x0102_0304_0506_0708;
    assert_eq!(list.check_served_table(&[]), Ok(()));
    assert_eq!(
        list.check_served_table(&host(&[(1, 1), (4, 7), (big, 0x0a0b_0c0d)])),
        Ok(())
    );
    assert_eq!(
        list.check_served_table(&host(&[(0, 0), (2, 0), (4, 9), (5, 0), (u64::MAX, 0)])),
        Ok(()),
        "interfaces on one side only, and a host with more additions"
    );
    let error = |interface, declared, served| {
        Err(CheckServedError {
            interface,
            declared,
            served,
        })
    };
    assert_eq!(
        list.check_served_table(&host(&[(1, 1), (4, 6), (big, 0)])),
        error(4, 7, 6),
        "the lowest entry not served"
    );
    assert_eq!(
        list.check_served_table(&host(&[(1, 0x0001_0001)])),
        error(1, 1, 0x0001_0001),
        "the first record"
    );
    assert_eq!(
        list.check_served_table(&host(&[(3, 1), (big, 0x0a0b_0c0c)])),
        error(big, 0x0a0b_0c0d, 0x0a0b_0c0c),
        "the last record, after a host entry the list lacks"
    );
    // Each entry checks as `check_served` checks it, under both descriptor formats.
    let one: [u8; descriptor_size_bytes(3)] =
        encode_interfaces_format(DESCRIPTOR_FORMAT_ONE, &LIST);
    let one = Interfaces::decode(&one).unwrap();
    assert_eq!(one.check_served_table(&host(&[(4, 8)])), error(4, 7, 8));
    assert_eq!(list.check_served_table(&host(&[(4, 8)])), Ok(()));
}

/// **A served table out of order is the caller's error**, and panics rather than answering.
#[test]
#[should_panic(expected = "served interface ids strictly ascend")]
fn a_served_table_out_of_order_panics() {
    let bytes: [u8; descriptor_size_bytes(0)] = encode_interfaces(&[]);
    let list = Interfaces::decode(&bytes).unwrap();
    let _ = list.check_served_table(&[
        DeclaredInterface { id: 2, version: 1 },
        DeclaredInterface { id: 2, version: 1 },
    ]);
}

/// **A declared minimum is of the build's generation and no newer than the build**, and a struct
/// literal declares the build itself.
#[test]
fn a_declared_minimum_stays_inside_the_build_generation() {
    let needs = DeclaredInterface::with_minimum(4, 0x0002_0004, 0x0002_0001);
    assert_eq!(
        needs,
        DeclaredInterface {
            id: 4,
            version: 0x0002_0001
        }
    );
    assert_eq!(
        DeclaredInterface::with_minimum(4, 0x0002_0004, 0x0002_0004).version,
        0x0002_0004
    );
    for (built, minimum) in [
        (0x0002_0001, 0x0002_0004),
        (0x0002_0004, 0x0001_0000),
        (0x0002_0004, 0x0003_0000),
    ] {
        let refused =
            std::panic::catch_unwind(|| DeclaredInterface::with_minimum(4, built, minimum));
        assert!(
            refused.is_err(),
            "{built:#x} declared a minimum of {minimum:#x}"
        );
    }
}
