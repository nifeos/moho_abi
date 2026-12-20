//! Tests of the grant declarations.

extern crate std;

use memory_address_kinds::VirtualCpuAddress;
use std::string::ToString;

use super::*;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A change to
    /// any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::grant::INTERFACE_ID => 17,
    crate::grant::VERSION => 0x0002_0000,
    crate::grant::DOMAIN_SLOT => 7,
    crate::grant::DIAGNOSTICS_SLOT => 8,
    crate::grant::ENTROPY_SLOT => 9,
    crate::grant::NETWORK_SLOT => 10,
    crate::grant::MACHINE_SLOT => 11,
    crate::grant::REBOOT_SLOT => 13,
    crate::grant::SYNC_SLOT => 14,
    crate::grant::INSTALLER_SLOT => 15,
    crate::grant::INSTALLER_REPLY_SLOT => 16,
    crate::grant::CATALOG_SLOT => 17,
    crate::grant::INDEX_SOURCES_SLOT => 18,
    crate::grant::SHELL_CONFIGURATION_SLOT => 21,
    crate::grant::POWER_MANAGEMENT_CHIP_ROUTE_SLOT => 23,
    crate::grant::SHELL_CONFIGURATION_VIRTUAL_ADDRESS => VirtualCpuAddress::new(0x00d0_1000),
    crate::grant::MAXIMUM_VERB_BYTES => 16,
    crate::grant::MAXIMUM_DECLARED_SHORT_OPTIONS => 16,
    crate::grant::rm_options::RECURSIVE => 1,
    crate::grant::rm_options::FORCE => 2,
    crate::grant::rm_options::VERBOSE => 4,
    crate::grant::rm_report::VERDICT_SLOT => 2,
    crate::grant::rm_report::OK => 0,
}

/// **`rm`'s options are three distinct bits, in the order of its manifest's letters**, and a
/// failed run's status is the errno of its first failure while a clean run's is 0.
#[test]
fn rm_options_are_distinct_bits_and_a_status_is_the_errno() {
    use rm_options::{FORCE, RECURSIVE, VERBOSE};
    assert_eq!(RECURSIVE & FORCE, 0);
    assert_eq!((RECURSIVE | FORCE) & VERBOSE, 0);
    for bit in [RECURSIVE, FORCE, VERBOSE] {
        assert_eq!(bit.count_ones(), 1);
        assert!(bit.trailing_zeros() < MAXIMUM_DECLARED_SHORT_OPTIONS as u32);
    }
    assert_eq!(rm_report::status(2), 2);
    assert_eq!(rm_report::status(30), 30);
}

/// **Every other number [`VERSION`] covers**, as literals: the authorities' bits, the rights, the
/// key two words join into, and the order of an option set's letters. A line that changes raises
/// the breaking part in the same change.
#[test]
fn the_bits_and_the_rights_are_pinned() {
    let mut key = [0; MAXIMUM_VERB_BYTES];
    assert_eq!(
        verb_key(b"index", Some(b"update"), &mut key),
        Some(&b"index update"[..])
    );

    assert_eq!(ManifestAuthorities::NONE.bits(), 0);
    assert_eq!(ManifestAuthorities::CLOCK.bits(), 0x001);
    assert_eq!(ManifestAuthorities::CONFIGURATION.bits(), 0x002);
    assert_eq!(ManifestAuthorities::ENTROPY.bits(), 0x004);
    assert_eq!(ManifestAuthorities::NETWORK.bits(), 0x008);
    assert_eq!(ManifestAuthorities::DOMAIN.bits(), 0x010);
    assert_eq!(ManifestAuthorities::MACHINE.bits(), 0x020);
    assert_eq!(ManifestAuthorities::INSTALLER.bits(), 0x080);
    assert_eq!(ManifestAuthorities::CATALOG.bits(), 0x100);
    assert_eq!(ManifestAuthorities::INDEXES.bits(), 0x200);
    assert_eq!(ManifestAuthorities::INDEXES_WRITE.bits(), 0x400);
    assert_eq!(ManifestAuthorities::ACTIVATION.bits(), 0x800);
    assert_eq!(ManifestAuthorities::ALL.bits(), 0xfbf);

    assert_eq!(WordGrant::ReadOnly.rights(), 35);
    assert_eq!(WordGrant::ReadWrite.rights(), 39);
    assert_eq!(WordGrant::Create.rights(), 47);
    assert_eq!(IndexStoreDeclaration::Forbidden.rights(), None);
    assert_eq!(IndexStoreDeclaration::ReadOnly.rights(), Some(35));
    assert_eq!(IndexStoreDeclaration::ReadWrite.rights(), Some(47));

    // The letters keep their order, which numbers their bits.
    assert_eq!(ShortOptions::new(b"rf").letters(), b"rf");
    assert_eq!(ShortOptions::new(b"fr").letters(), b"fr");
}

/// **Each refusal says which rule, in lower case with no closing period**, and names the offset
/// or the letter it is about.
#[test]
fn each_refusal_says_which_rule_it_breaks() {
    assert_eq!(
        ShortOptionsError::TooManyLetters.to_string(),
        "an option set holds more than 16 letters"
    );
    assert_eq!(
        ShortOptionsError::NotALetterOrDigit { offset: 2 }.to_string(),
        "the byte at offset 2 is not an ASCII letter or digit"
    );
    assert_eq!(
        ShortOptionsError::RepeatedLetter { offset: 3 }.to_string(),
        "the letter at offset 3 repeats an earlier letter"
    );
    assert_eq!(
        ManifestError::UndeclaredSubtreeOption { letter: b'r' }.to_string(),
        "the directory grant widens on option 'r', which the manifest does not declare"
    );
    assert_eq!(
        ManifestError::MemoryMinimumAboveMaximum.to_string(),
        "the memory grant's minimum exceeds its maximum"
    );
    assert_eq!(
        ManifestError::RepeatedVerb { index: 1 }.to_string(),
        "verb table entry 1 repeats an earlier verb"
    );
    assert_eq!(
        ManifestError::UndeclaredAuthority {
            index: 2,
            undeclared: ManifestAuthorities::NETWORK,
        }
        .to_string(),
        "verb table entry 2 names NETWORK, which the manifest does not declare"
    );
    assert_eq!(
        ManifestError::UndeclaredAuthority {
            index: 0,
            undeclared: ManifestAuthorities::CLOCK | ManifestAuthorities::INDEXES_WRITE,
        }
        .to_string(),
        "verb table entry 0 names CLOCK | INDEXES_WRITE, which the manifest does not declare"
    );
    assert_eq!(
        ManifestError::IndexWriteWithoutRead { index: 3 }.to_string(),
        "verb table entry 3 writes the index store without reading it"
    );
    assert_eq!(VerbError::Empty.to_string(), "a verb is empty");
    assert_eq!(
        VerbError::TooLong.to_string(),
        "a verb is longer than 16 bytes"
    );
    assert_eq!(
        VerbError::MisplacedSpace { offset: 4 }.to_string(),
        "the space at offset 4 does not stand alone between two words"
    );
    assert_eq!(
        UnknownAuthorityBitsError { unknown: 1 << 12 }.to_string(),
        "bits 0x1000 name no authority"
    );
}

/// **Each type is an error a caller can box or chain**, with no source beneath it.
#[test]
fn each_error_type_is_an_error_with_no_source() {
    let errors: [&dyn core::error::Error; 4] = [
        &ShortOptionsError::TooManyLetters,
        &ManifestError::MemoryMinimumAboveMaximum,
        &VerbError::Empty,
        &UnknownAuthorityBitsError { unknown: 1 << 15 },
    ];
    for error in errors {
        assert!(error.source().is_none());
    }
}

/// An option set is at most sixteen distinct letters or digits, and sixteen is allowed. Each
/// refusal names the rule, and the offset of the letter it is about.
#[test]
fn an_option_set_may_hold_exactly_its_maximum_and_no_repeat() {
    let sixteen = b"abcdefghijklmnop";
    assert_eq!(sixteen.len(), MAXIMUM_DECLARED_SHORT_OPTIONS);
    assert!(ShortOptions::try_new(sixteen).is_ok());
    assert_eq!(
        ShortOptions::try_new(b"abcdefghijklmnopq"),
        Err(ShortOptionsError::TooManyLetters)
    );
    assert_eq!(
        ShortOptions::try_new(b"aa"),
        Err(ShortOptionsError::RepeatedLetter { offset: 1 })
    );
    assert_eq!(
        ShortOptions::try_new(b"aba"),
        Err(ShortOptionsError::RepeatedLetter { offset: 2 })
    );
    assert!(ShortOptions::try_new(b"ab").is_ok());
    assert_eq!(
        ShortOptions::try_new(b"a-"),
        Err(ShortOptionsError::NotALetterOrDigit { offset: 1 })
    );
    // A byte that is no letter is reported before any repeat that follows it.
    assert_eq!(
        ShortOptions::try_new(b"a a"),
        Err(ShortOptionsError::NotALetterOrDigit { offset: 1 })
    );
    assert_eq!(
        ShortOptions::try_from(&b"rf"[..]),
        ShortOptions::try_new(b"rf")
    );
    assert_eq!(
        ShortOptions::try_from(&b"rr"[..]),
        Err(ShortOptionsError::RepeatedLetter { offset: 1 })
    );
}

fn a_manifest_with(directory: DirectoryGrantDeclaration, options: &[u8]) -> Manifest {
    Manifest {
        program_argument: ProgramArgumentDeclaration::Forbidden,
        memory_grant: MemoryGrantDeclaration::Forbidden,
        file: FileGrantDeclaration::Forbidden,
        directory,
        short_options: ShortOptions::new(options),
        output: OutputDeclaration::Silent,
        input: InputDeclaration::Forbidden,
        reports: false,
        interruptible: false,
        clock: false,
        domain: false,
        configuration: false,
        entropy: false,
        network: false,
        machine_statistics: false,
        reboot: false,
        sync: false,
        installer: false,
        catalog: false,
        index_store: IndexStoreDeclaration::Forbidden,
        activation_directory: false,
        console_input: false,
        startup: StartupContract::Native,
    }
}

/// **A manifest is well formed when its widening option is one it declares, wherever in the list
/// that letter sits.** The first, a middle and the last letter are all found; a letter that is
/// not declared, in a list of any length including none, is refused (and never reads past the
/// end of the list).
#[test]
fn a_widening_option_must_be_one_the_manifest_declares() {
    let widening = |letter| DirectoryGrantDeclaration::Required {
        subtree_option: Some(letter),
    };
    for letter in *b"rfi" {
        assert!(a_manifest_with(widening(letter), b"rfi").is_well_formed(&[]));
    }
    assert!(!a_manifest_with(widening(b'x'), b"rfi").is_well_formed(&[]));
    assert_eq!(
        a_manifest_with(widening(b'x'), b"rfi").check(&[]),
        Err(ManifestError::UndeclaredSubtreeOption { letter: b'x' })
    );
    assert!(!a_manifest_with(widening(b'r'), b"").is_well_formed(&[]));
    assert!(a_manifest_with(widening(b'r'), b"r").is_well_formed(&[]));
    let no_widening = DirectoryGrantDeclaration::Required {
        subtree_option: None,
    };
    assert!(a_manifest_with(no_widening, b"").is_well_formed(&[]));
    assert!(a_manifest_with(DirectoryGrantDeclaration::Forbidden, b"").is_well_formed(&[]));
}

/// **A memory grant's range must hold a budget**: equal ends are one budget and allowed, and a
/// minimum above the maximum is refused. A broken widening option is reported first.
#[test]
fn a_memory_range_must_hold_a_budget() {
    let with_memory = |minimum_pages, maximum_pages, directory| Manifest {
        memory_grant: MemoryGrantDeclaration::Required {
            minimum_pages,
            maximum_pages,
        },
        ..a_manifest_with(directory, b"")
    };
    let forbidden = DirectoryGrantDeclaration::Forbidden;
    assert_eq!(with_memory(4, 4, forbidden).check(&[]), Ok(()));
    assert_eq!(with_memory(1, 9, forbidden).check(&[]), Ok(()));
    assert_eq!(
        with_memory(5, 4, forbidden).check(&[]),
        Err(ManifestError::MemoryMinimumAboveMaximum)
    );
    assert!(!with_memory(5, 4, forbidden).is_well_formed(&[]));
    let undeclared = DirectoryGrantDeclaration::Required {
        subtree_option: Some(b'r'),
    };
    assert_eq!(
        with_memory(5, 4, undeclared).check(&[]),
        Err(ManifestError::UndeclaredSubtreeOption { letter: b'r' })
    );
}

/// **A manifest hashes, so a caller can key a table by one**: two equal manifests hash alike,
/// and so do their equal parts.
#[test]
fn equal_manifests_hash_alike() {
    use core::hash::BuildHasher;
    let state = std::hash::RandomState::new();
    let rm = a_manifest_with(DirectoryGrantDeclaration::Forbidden, b"rf");
    let copy = rm;
    assert_eq!(state.hash_one(rm), state.hash_one(copy));
    assert_eq!(
        state.hash_one(rm.short_options),
        state.hash_one(ShortOptions::new(b"rf"))
    );
}

/// **Only a stream of bytes has anything for `>` and `|` to substitute, and only a declared second
/// stream has a slot for `2>`.**
#[test]
fn an_output_declaration_answers_for_its_operators() {
    let diagnostics = OutputDeclaration::BytesAndDiagnostics;
    assert!(OutputDeclaration::Bytes.is_byte_stream());
    assert!(diagnostics.is_byte_stream());
    assert!(!OutputDeclaration::Silent.is_byte_stream());
    assert_eq!(diagnostics.diagnostics_slot(), Some(DIAGNOSTICS_SLOT));
    assert_eq!(OutputDeclaration::Bytes.diagnostics_slot(), None);
    assert_eq!(OutputDeclaration::Silent.diagnostics_slot(), None);
}

/// **Only a program that declares `Words` hears the line as its argv.**
#[test]
fn only_a_words_declaration_hears_words() {
    assert!(ProgramArgumentDeclaration::Words(WordGrant::ReadOnly).hears_words());
    assert!(!ProgramArgumentDeclaration::Required.hears_words());
    assert!(!ProgramArgumentDeclaration::Forbidden.hears_words());
}

/// **Each word grant asks for exactly its rights**, as the file service's bits: enumerate (0),
/// read (1), write (2), create (3) and descend (5). Each grant adds to the one before it.
#[test]
fn each_word_grant_asks_for_exactly_its_rights() {
    let read = 1 | 1 << 1 | 1 << 5;
    assert_eq!(WordGrant::ReadOnly.rights(), read);
    assert_eq!(WordGrant::ReadWrite.rights(), read | 1 << 2);
    assert_eq!(WordGrant::Create.rights(), read | 1 << 2 | 1 << 3);
}

/// **The index store opens with a reader's rights to read and a creator's to write**, and a
/// program that declares no store opens nothing.
#[test]
fn the_index_store_opens_with_the_rights_it_declares() {
    assert_eq!(IndexStoreDeclaration::Forbidden.rights(), None);
    assert_eq!(
        IndexStoreDeclaration::ReadOnly.rights(),
        Some(WordGrant::ReadOnly.rights())
    );
    assert_eq!(
        IndexStoreDeclaration::ReadWrite.rights(),
        Some(WordGrant::Create.rights())
    );
}

/// **An option set written in source that repeats a letter is refused**, by a panic at run time
/// and a compile error in a `const`.
#[test]
#[should_panic(expected = "an option set is at most 16 distinct ASCII letters or digits")]
fn a_repeated_letter_in_source_is_refused() {
    let letters: &[u8] = core::hint::black_box(b"aa");
    let _ = ShortOptions::new(letters);
}

/// **A verb table is checked against its manifest**: an entry may name only what the manifest
/// declares, the index store's write only with its read and only for a store declared read and
/// written, and no verb twice. The first entry that breaks a rule is named, with its first rule.
#[test]
fn a_verb_table_names_only_what_its_manifest_declares() {
    let m = Manifest {
        catalog: true,
        network: true,
        index_store: IndexStoreDeclaration::ReadOnly,
        ..a_manifest_with(DirectoryGrantDeclaration::Forbidden, b"")
    };
    let entry = |verb: &[u8], authorities| VerbGrant {
        verb: Verb::new(verb),
        authorities,
    };
    let list = entry(
        b"list",
        ManifestAuthorities::CATALOG | ManifestAuthorities::INDEXES,
    );
    let install = entry(b"install", ManifestAuthorities::NETWORK);
    assert_eq!(m.check(&[list, install]), Ok(()));
    assert!(m.is_well_formed(&[list, install]));
    assert_eq!(
        m.check(&[list, install, list]),
        Err(ManifestError::RepeatedVerb { index: 2 })
    );
    // A verb of the full sixteen bytes compares to its last byte and no further.
    let longest = entry(b"sixteen-byte-ver", ManifestAuthorities::CATALOG);
    assert_eq!(
        m.check(&[longest, longest]),
        Err(ManifestError::RepeatedVerb { index: 1 })
    );
    let update = entry(
        b"update",
        ManifestAuthorities::INDEXES | ManifestAuthorities::INDEXES_WRITE,
    );
    assert_eq!(
        m.check(&[list, update]),
        Err(ManifestError::UndeclaredAuthority {
            index: 1,
            undeclared: ManifestAuthorities::INDEXES_WRITE,
        })
    );
    let read_write = Manifest {
        index_store: IndexStoreDeclaration::ReadWrite,
        ..m
    };
    assert_eq!(read_write.check(&[list, update]), Ok(()));
    let write_alone = entry(b"update", ManifestAuthorities::INDEXES_WRITE);
    assert_eq!(
        read_write.check(&[write_alone]),
        Err(ManifestError::IndexWriteWithoutRead { index: 0 })
    );
    let clock = entry(
        b"time",
        ManifestAuthorities::CLOCK | ManifestAuthorities::NETWORK,
    );
    assert_eq!(
        m.check(&[clock]),
        Err(ManifestError::UndeclaredAuthority {
            index: 0,
            undeclared: ManifestAuthorities::CLOCK,
        })
    );
    assert!(!m.is_well_formed(&[clock]));
    // Two verbs that share a first word are two verbs; the same bytes twice are one.
    let list_upgrades = entry(b"list -u", ManifestAuthorities::CATALOG);
    assert_eq!(m.check(&[list, list_upgrades]), Ok(()));
    let lisp = entry(b"lisp", ManifestAuthorities::CATALOG);
    assert_eq!(m.check(&[list, lisp]), Ok(()));
}

/// A manifest that declares nothing, for a test to set the fields it is about.
const NOTHING: Manifest = Manifest {
    program_argument: ProgramArgumentDeclaration::Forbidden,
    memory_grant: MemoryGrantDeclaration::Forbidden,
    file: FileGrantDeclaration::Forbidden,
    directory: DirectoryGrantDeclaration::Forbidden,
    short_options: NO_SHORT_OPTIONS,
    output: OutputDeclaration::Bytes,
    input: InputDeclaration::Forbidden,
    reports: true,
    interruptible: false,
    clock: false,
    domain: false,
    configuration: false,
    entropy: false,
    network: false,
    machine_statistics: false,
    reboot: false,
    sync: false,
    installer: false,
    catalog: false,
    index_store: IndexStoreDeclaration::Forbidden,
    activation_directory: false,
    console_input: false,
    startup: StartupContract::Std,
};

/// An argument page carrying `words`, as a spawner receives one.
fn page(words: &[&[u8]]) -> [u8; program_argument::PAGE_BYTES] {
    let mut page = [0u8; program_argument::PAGE_BYTES];
    let mut builder = program_argument::PageBuilder::new(&mut page);
    for word in words {
        builder.push(word).unwrap();
    }
    builder.finish().unwrap();
    page
}

/// **A page's verb fits the key buffer, and an empty word is no verb.** A shell's reading
/// caps a word at [`MAXIMUM_VERB_BYTES`] before it reaches [`verb_key`], but a spawner reads the
/// page, where an argument may be any length: one byte too long would overrun `out`.
#[test]
fn a_page_verb_is_bounded_and_never_empty() {
    let read = |words: &[&[u8]]| {
        let page = page(words);
        let mut out = [0u8; MAXIMUM_VERB_BYTES];
        page_verb(&page, &mut out).map(<[u8]>::to_vec)
    };
    assert_eq!(
        read(&[b"packages", b"sixteen-bytes-ab"]),
        Some(b"sixteen-bytes-ab".to_vec())
    );
    assert_eq!(read(&[b"packages", b"seventeen-bytes-a"]), None);
    assert_eq!(read(&[b"packages", b"", b"-u"]), None);
}

/// **Each authority a verb can choose is narrowed on its own.** A manifest declaring every one,
/// and a table with one verb per authority: each verb keeps its one, and only that one.
#[test]
fn each_field_is_narrowed_by_its_own_bit() {
    let all = Manifest {
        clock: true,
        configuration: true,
        entropy: true,
        network: true,
        domain: true,
        machine_statistics: true,
        installer: true,
        catalog: true,
        index_store: IndexStoreDeclaration::ReadWrite,
        activation_directory: true,
        console_input: true,
        ..NOTHING
    };
    let one = |verb: &[u8], authorities| VerbGrant {
        verb: Verb::new(verb),
        authorities,
    };
    let table = [
        one(b"a", ManifestAuthorities::CLOCK),
        one(b"b", ManifestAuthorities::CONFIGURATION),
        one(b"c", ManifestAuthorities::ENTROPY),
        one(b"d", ManifestAuthorities::NETWORK),
        one(b"e", ManifestAuthorities::DOMAIN),
        one(b"f", ManifestAuthorities::MACHINE),
        one(b"h", ManifestAuthorities::INSTALLER),
        one(b"i", ManifestAuthorities::CATALOG),
        one(b"j", ManifestAuthorities::INDEXES),
        one(
            b"k",
            ManifestAuthorities::INDEXES.union(ManifestAuthorities::INDEXES_WRITE),
        ),
        one(b"l", ManifestAuthorities::ACTIVATION),
    ];
    for v in &table {
        let n = narrow_by_verb(&all, &table, Some(v.verb.as_bytes()));
        let held = [
            (n.clock, ManifestAuthorities::CLOCK),
            (n.configuration, ManifestAuthorities::CONFIGURATION),
            (n.entropy, ManifestAuthorities::ENTROPY),
            (n.network, ManifestAuthorities::NETWORK),
            (n.domain, ManifestAuthorities::DOMAIN),
            (n.machine_statistics, ManifestAuthorities::MACHINE),
            (n.installer, ManifestAuthorities::INSTALLER),
            (n.catalog, ManifestAuthorities::CATALOG),
            (
                n.index_store != IndexStoreDeclaration::Forbidden,
                ManifestAuthorities::INDEXES,
            ),
            (
                n.index_store == IndexStoreDeclaration::ReadWrite,
                ManifestAuthorities::INDEXES_WRITE,
            ),
            (n.activation_directory, ManifestAuthorities::ACTIVATION),
        ];
        let bits = held
            .iter()
            .filter(|(h, _)| *h)
            .fold(0u16, |b, (_, a)| b | a.bits());
        assert_eq!(bits, v.authorities.bits(), "verb {:?}", v.verb);
        assert_eq!(
            n.console_input, n.installer,
            "stdin rides with the installer"
        );
    }
}

/// The set of every authority is bits 0 to 11 except bit 6, and no other, and a union keeps a bit both
/// sides hold.
#[test]
fn all_is_every_authority_bit_and_a_union_keeps_shared_bits() {
    assert_eq!(ManifestAuthorities::ALL.bits(), 0xfbf);
    assert_eq!(ManifestAuthorities::from_bits(1 << 12), None);
    assert_eq!(ManifestAuthorities::from_bits(1 << 6), None);
    assert_eq!(
        ManifestAuthorities::CLOCK.union(ManifestAuthorities::CLOCK),
        ManifestAuthorities::CLOCK
    );
    assert_eq!(
        ManifestAuthorities::CLOCK
            .union(ManifestAuthorities::CLOCK.union(ManifestAuthorities::MACHINE))
            .bits(),
        ManifestAuthorities::CLOCK.bits() | ManifestAuthorities::MACHINE.bits()
    );
}

#[test]
fn verb_key_joins_verb_and_option_with_one_space() {
    let mut out = [0u8; MAXIMUM_VERB_BYTES];
    assert_eq!(verb_key(b"list", None, &mut out), Some(&b"list"[..]));
    let mut out = [0u8; MAXIMUM_VERB_BYTES];
    assert_eq!(
        verb_key(b"list", Some(b"-u"), &mut out),
        Some(&b"list -u"[..])
    );
    let mut out = [0u8; MAXIMUM_VERB_BYTES];
    assert_eq!(verb_key(b"list", Some(b""), &mut out), Some(&b"list"[..]));
}

#[test]
fn verb_key_refuses_an_empty_long_or_spaced_verb() {
    let mut out = [0u8; MAXIMUM_VERB_BYTES];
    assert_eq!(verb_key(b"", None, &mut out), None);
    assert_eq!(verb_key(b"a b", None, &mut out), None);
    let long = [b'x'; MAXIMUM_VERB_BYTES + 1];
    assert_eq!(verb_key(&long, None, &mut out), None);
    let exact = [b'x'; MAXIMUM_VERB_BYTES];
    assert_eq!(verb_key(&exact, None, &mut out), Some(&exact[..]));
}

#[test]
fn verb_key_drops_an_option_that_does_not_fit() {
    // 10 + 1 + 5 = 16 fits exactly; one more byte does not.
    let verb = [b'v'; 10];
    let mut out = [0u8; MAXIMUM_VERB_BYTES];
    let key = verb_key(&verb, Some(b"-aaaa"), &mut out).unwrap();
    assert_eq!(key.len(), 16);
    assert_eq!(key[10], b' ');
    assert_eq!(&key[11..], b"-aaaa");
    let mut out = [0u8; MAXIMUM_VERB_BYTES];
    assert_eq!(verb_key(&verb, Some(b"-aaaaa"), &mut out), Some(&verb[..]));
}

/// **A bit set reads back only when every bit names an authority.** Every one of the eleven
/// does, alone and all together; bit 6 or a bit above them, alone or beside a known one, is refused.
#[test]
fn from_bits_refuses_a_bit_that_names_no_authority() {
    for bit in (0..12).filter(|&bit| bit != 6) {
        let one = ManifestAuthorities::from_bits(1 << bit);
        assert_eq!(one.map(ManifestAuthorities::bits), Some(1 << bit));
    }
    assert_eq!(
        ManifestAuthorities::from_bits(ManifestAuthorities::ALL.bits()),
        Some(ManifestAuthorities::ALL)
    );
    assert_eq!(
        ManifestAuthorities::from_bits(0),
        Some(ManifestAuthorities::NONE)
    );
    assert_eq!(ManifestAuthorities::from_bits(1 << 12), None);
    assert_eq!(ManifestAuthorities::from_bits(1 << 12 | 1), None);
    assert_eq!(ManifestAuthorities::from_bits(1 << 6), None);
    assert_eq!(ManifestAuthorities::from_bits(1 << 6 | 1), None);
    assert_eq!(
        ManifestAuthorities::try_from(1u16 << 6 | 1),
        Err(UnknownAuthorityBitsError { unknown: 1 << 6 })
    );
    assert_eq!(ManifestAuthorities::from_bits(u16::MAX), None);
}

/// **`TryFrom<u16>` answers what `from_bits` answers, and names the bits it refused.**
#[test]
fn try_from_names_the_bits_that_name_no_authority() {
    for bits in [
        0,
        1,
        0x0040,
        0x0041,
        0x0fbf,
        0x0fff,
        0x1000,
        0x1001,
        0x8000,
        u16::MAX,
    ] {
        let tried = ManifestAuthorities::try_from(bits);
        assert_eq!(
            tried.ok(),
            ManifestAuthorities::from_bits(bits),
            "bits {bits:#x}"
        );
        if let Err(refused) = tried {
            assert_eq!(refused.unknown_bits(), bits & 0xf040);
        }
    }
}

/// **The set operations agree with the bit operations on every pair of known sets**, and the
/// operators are the methods.
#[test]
fn the_set_operations_are_the_bit_operations() {
    let sets = [0u16, 1, 0x0003, 0x0a50, 0x0fbf, 0x0800];
    for a in sets {
        for b in sets {
            let (x, y) = (ManifestAuthorities(a), ManifestAuthorities(b));
            assert_eq!(x.intersection(y).bits(), a & b);
            assert_eq!(x.difference(y).bits(), a & !b);
            assert_eq!(x | y, x.union(y));
            assert_eq!(x & y, x.intersection(y));
        }
        assert_eq!(ManifestAuthorities(a).is_empty(), a == 0);
    }
    assert_eq!(ManifestAuthorities::default(), ManifestAuthorities::NONE);
}

/// **Each authority has its constant's name, in bit order**, a name reads
/// back as its one authority, and the set names of `NONE` and `ALL` read as nothing.
#[test]
fn each_authority_reads_back_by_its_name() {
    const BITS: [u32; 11] = [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11];
    assert_eq!(ManifestAuthorities::ALL.iter_names().count(), BITS.len());
    for ((name, one), bit) in ManifestAuthorities::ALL.iter_names().zip(BITS) {
        assert_eq!(one.bits(), 1 << bit, "{name}");
        assert_eq!(ManifestAuthorities::from_name(name), Some(one));
    }
    assert_eq!(ManifestAuthorities::NONE.iter_names().count(), 0);
    let some = ManifestAuthorities::CLOCK | ManifestAuthorities::ACTIVATION;
    assert!(
        some.iter_names()
            .map(|(name, _)| name)
            .eq(["CLOCK", "ACTIVATION"])
    );
    assert_eq!(
        ManifestAuthorities::from_name("INDEXES_WRITE"),
        Some(ManifestAuthorities::INDEXES_WRITE)
    );
    for not_one in ["NONE", "ALL", "clock", "", "CLOCK "] {
        assert_eq!(ManifestAuthorities::from_name(not_one), None, "{not_one:?}");
    }
}

/// **A two-word line that is no verb falls back to its command word.** `list -u` is in the
/// table, `list -x` is not, so `list -x` holds what `list` holds, and a command word that is no
/// verb holds nothing.
#[test]
fn a_two_word_line_falls_back_to_its_command_word() {
    let all = Manifest {
        clock: true,
        network: true,
        ..NOTHING
    };
    let table = [
        VerbGrant {
            verb: Verb::new(b"list"),
            authorities: ManifestAuthorities::CLOCK,
        },
        VerbGrant {
            verb: Verb::new(b"list -u"),
            authorities: ManifestAuthorities::NETWORK,
        },
    ];
    let narrowed = |line: &[u8]| narrow_by_verb(&all, &table, Some(line));
    assert!(narrowed(b"list -u").network && !narrowed(b"list -u").clock);
    assert!(narrowed(b"list -x").clock && !narrowed(b"list -x").network);
    assert!(narrowed(b"list").clock);
    let stranger = narrowed(b"show -u");
    assert!(!stranger.clock && !stranger.network);
}

/// **An empty table grants nothing a verb chooses**, under any word and under none, as a
/// table without the line's verb does; what no verb chooses stays as declared.
#[test]
fn an_empty_table_grants_nothing_a_verb_chooses() {
    let all = Manifest {
        clock: true,
        network: true,
        index_store: IndexStoreDeclaration::ReadWrite,
        reboot: true,
        ..NOTHING
    };
    for line in [None, Some(&b"list"[..]), Some(b"")] {
        let n = narrow_by_verb(&all, &[], line);
        assert_eq!(
            n,
            Manifest {
                reboot: true,
                ..NOTHING
            },
            "{line:?}"
        );
    }
}

/// **A verb is one or two words of at most sixteen bytes, one space between**, and each
/// refusal names its rule; a space names its offset.
#[test]
fn a_verb_is_one_or_two_words_of_at_most_sixteen_bytes() {
    for accepted in [
        &b"a"[..],
        b"list",
        b"list -u",
        b"sixteen-bytes-ab",
        b"fifteen-byte -u",
    ] {
        assert_eq!(
            Verb::try_new(accepted).map(|v| v.as_bytes().to_vec()),
            Ok(accepted.to_vec())
        );
    }
    assert_eq!(Verb::try_new(b""), Err(VerbError::Empty));
    assert_eq!(Verb::try_new(b"seventeen-bytes-a"), Err(VerbError::TooLong));
    assert_eq!(Verb::try_new(&[b' '; 17]), Err(VerbError::TooLong));
    for (refused, offset) in [
        (&b" "[..], 0),
        (b" list", 0),
        (b"list ", 4),
        (b"list  -u", 5),
        (b"list -u -a", 7),
    ] {
        assert_eq!(
            Verb::try_new(refused),
            Err(VerbError::MisplacedSpace { offset }),
            "{refused:?}"
        );
        assert_eq!(Verb::try_from(refused), Verb::try_new(refused));
    }
}
