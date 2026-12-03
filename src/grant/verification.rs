//! **Machine-checked proofs (Kani) of the grant declarations**: an option set and a verb are checked,
//! a manifest and its verb table are refused for exactly the first rule they break, and narrowing a
//! manifest by its verb never widens it. Behind `#[cfg(kani)]`, so only `cargo kani` compiles them.
//!
//! What is machine-checked:
//!
//! - An option set holds exactly the letters it receives, at most sixteen ASCII letters or digits
//!   with none twice. `ShortOptions::try_new` refuses any other input, with the rule its first bad
//!   letter breaks when the length is in bounds.
//! - `Manifest::check` refuses a manifest exactly when the option that widens its directory grant is
//!   one it does not declare, or its memory grant's minimum exceeds its maximum, and names the first.
//! - `Verb::try_new` accepts exactly one or two words of at most sixteen bytes in all, one space
//!   between, and an accepted verb spells its input.
//! - `Manifest::check` refuses a verb table exactly when an entry repeats a verb, writes the index
//!   store without reading it, or names an authority the manifest does not declare, and names the
//!   first entry and rule.
//! - Narrowing a manifest by its verb never widens it. An authority survives only when the manifest
//!   declares it and the verb's entry grants it, and an empty table keeps none. The index store
//!   never rises, and nothing a verb cannot choose changes.
//! - `verb_key` refuses exactly an empty verb, a verb longer than sixteen bytes and a verb holding a
//!   space. Any key it answers is at most sixteen bytes, spells the verb and the option it was
//!   given, and leaves the rest of its array as it was.

use super::*;

/// Falsification: replayable `falsifications/grant.verification.an_option_set_is_its_letters_or_nothing.patch`
/// For any letters up to one more than [`MAXIMUM_DECLARED_SHORT_OPTIONS`], [`ShortOptions::try_new`]
/// answers a set exactly when there are at most that many, each an ASCII letter or digit and none
/// twice, and the set it answers holds those letters in the order given. Otherwise it answers the
/// first rule broken: too many letters, else the first offset that holds a byte that is no letter
/// or a letter an earlier offset holds.
#[kani::proof]
#[kani::unwind(18)]
fn an_option_set_is_its_letters_or_nothing() {
    const MOST: usize = MAXIMUM_DECLARED_SHORT_OPTIONS + 1;
    let bytes: [u8; MOST] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= MOST);
    let letters = &bytes[..length];
    let mut expected = Ok(());
    if length > MAXIMUM_DECLARED_SHORT_OPTIONS {
        expected = Err(ShortOptionsError::TooManyLetters);
    } else {
        for (i, l) in letters.iter().enumerate().rev() {
            if !l.is_ascii_alphanumeric() {
                expected = Err(ShortOptionsError::NotALetterOrDigit { offset: i });
            } else if letters[..i].contains(l) {
                expected = Err(ShortOptionsError::RepeatedLetter { offset: i });
            }
        }
    }
    let lawful = expected.is_ok();
    match ShortOptions::try_new(letters) {
        Ok(options) => {
            assert!(lawful);
            assert_eq!(options.letters(), letters);
        }
        Err(refused) => assert_eq!(Err(refused), expected),
    }
    kani::cover!(
        lawful && length == MAXIMUM_DECLARED_SHORT_OPTIONS,
        "the longest set"
    );
}

/// Falsification: replayable `falsifications/grant.verification.a_manifest_is_refused_for_exactly_the_first_rule_it_breaks.patch`
/// For any directory declaration, any memory declaration and any set of up to three option
/// letters, [`Manifest::check`] refuses the manifest exactly when the directory grant names a
/// widening option the manifest does not declare, wherever in the set that letter sits, or the
/// memory grant's minimum exceeds its maximum; it names the first of the two, and
/// [`Manifest::is_well_formed`] answers whether it refused nothing.
#[kani::proof]
#[kani::unwind(5)]
fn a_manifest_is_refused_for_exactly_the_first_rule_it_breaks() {
    let bytes: [u8; 3] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= 3);
    let Ok(short_options) = ShortOptions::try_new(&bytes[..length]) else {
        return;
    };
    let memory_grant = if kani::any() {
        MemoryGrantDeclaration::Required {
            minimum_pages: kani::any(),
            maximum_pages: kani::any(),
        }
    } else {
        MemoryGrantDeclaration::Forbidden
    };
    let option: Option<u8> = kani::any();
    let directory = if kani::any() {
        DirectoryGrantDeclaration::Required {
            subtree_option: option,
        }
    } else {
        DirectoryGrantDeclaration::Forbidden
    };
    let m = Manifest {
        program_argument: ProgramArgumentDeclaration::Forbidden,
        memory_grant,
        file: FileGrantDeclaration::Forbidden,
        directory,
        short_options,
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
        job_budget: false,
        reboot: false,
        sync: false,
        installer: false,
        catalog: false,
        index_store: IndexStoreDeclaration::Forbidden,
        activation_directory: false,
        console_input: false,
        startup: StartupContract::Native,
    };
    let undeclared = match directory {
        DirectoryGrantDeclaration::Required {
            subtree_option: Some(letter),
        } if !short_options.letters().contains(&letter) => Some(letter),
        _ => None,
    };
    let empty_range = matches!(
        memory_grant,
        MemoryGrantDeclaration::Required { minimum_pages, maximum_pages } if minimum_pages > maximum_pages
    );
    let expected = match (undeclared, empty_range) {
        (Some(letter), _) => Err(ManifestError::UndeclaredSubtreeOption { letter }),
        (None, true) => Err(ManifestError::MemoryMinimumAboveMaximum),
        (None, false) => Ok(()),
    };
    assert_eq!(m.check(&[]), expected);
    assert_eq!(m.is_well_formed(&[]), expected.is_ok());
    kani::cover!(
        expected.is_ok() && length == 3 && option == Some(bytes[2]),
        "the widening option is the last letter"
    );
    kani::cover!(
        undeclared.is_some() && empty_range,
        "both rules broken, the widening option reported"
    );
}

/// Any index store declaration.
fn any_index_store() -> IndexStoreDeclaration {
    match kani::any::<u8>() % 3 {
        0 => IndexStoreDeclaration::Forbidden,
        1 => IndexStoreDeclaration::ReadOnly,
        _ => IndexStoreDeclaration::ReadWrite,
    }
}

/// How much of the index store a declaration holds: none, reading, reading and writing.
fn index_rank(d: IndexStoreDeclaration) -> u8 {
    match d {
        IndexStoreDeclaration::Forbidden => 0,
        IndexStoreDeclaration::ReadOnly => 1,
        IndexStoreDeclaration::ReadWrite => 2,
    }
}

/// Any set of authorities a verb table may hand out.
fn any_authorities() -> ManifestAuthorities {
    let bits: u16 = kani::any();
    kani::assume(bits & !ManifestAuthorities::ALL.bits() == 0);
    ManifestAuthorities(bits)
}

/// [`narrow_by_verb`] over the first `entries` of `table` and the first `length` bytes of `bytes`.
/// Each call is made with slices of a fixed length and a single origin, so the model checker
/// unrolls every loop inside it to a known bound.
fn narrowed(
    m: &Manifest,
    table: &[VerbGrant; 2],
    entries: u8,
    bytes: &[u8; 7],
    length: Option<usize>,
) -> Manifest {
    match entries {
        0 => narrow_by_verb(m, &[], length.map(|_| &bytes[..0])),
        1 => narrowed_by(m, &table[..1], bytes, length),
        _ => narrowed_by(m, &table[..], bytes, length),
    }
}

/// [`narrow_by_verb`] over `verbs` and the first `length` bytes of `bytes`, one fixed length per
/// call.
fn narrowed_by(
    m: &Manifest,
    verbs: &[VerbGrant],
    bytes: &[u8; 7],
    length: Option<usize>,
) -> Manifest {
    match length {
        None => narrow_by_verb(m, verbs, None),
        Some(0) => narrow_by_verb(m, verbs, Some(&bytes[..0])),
        Some(1) => narrow_by_verb(m, verbs, Some(&bytes[..1])),
        Some(2) => narrow_by_verb(m, verbs, Some(&bytes[..2])),
        Some(3) => narrow_by_verb(m, verbs, Some(&bytes[..3])),
        Some(4) => narrow_by_verb(m, verbs, Some(&bytes[..4])),
        Some(5) => narrow_by_verb(m, verbs, Some(&bytes[..5])),
        Some(6) => narrow_by_verb(m, verbs, Some(&bytes[..6])),
        Some(_) => narrow_by_verb(m, verbs, Some(&bytes[..7])),
    }
}

/// A manifest that holds any of the authorities and the index store, with its grants, options,
/// streams and startup fixed.
fn any_manifest() -> Manifest {
    Manifest {
        program_argument: ProgramArgumentDeclaration::Forbidden,
        memory_grant: MemoryGrantDeclaration::Forbidden,
        file: FileGrantDeclaration::Forbidden,
        directory: DirectoryGrantDeclaration::Forbidden,
        short_options: ShortOptions::new(b"u"),
        output: OutputDeclaration::Bytes,
        input: InputDeclaration::Forbidden,
        reports: kani::any(),
        interruptible: kani::any(),
        clock: kani::any(),
        domain: kani::any(),
        configuration: kani::any(),
        entropy: kani::any(),
        network: kani::any(),
        machine_statistics: kani::any(),
        job_budget: kani::any(),
        reboot: kani::any(),
        sync: kani::any(),
        installer: kani::any(),
        catalog: kani::any(),
        index_store: any_index_store(),
        activation_directory: kani::any(),
        console_input: kani::any(),
        startup: StartupContract::Std,
    }
}

/// Falsification: replayable `falsifications/grant.verification.a_verb_never_widens_a_manifest.patch`
/// For any manifest, a verb table of up to two entries (one verb and the same verb with an
/// option) granting anything, and any line verb of up to seven bytes or none,
/// [`narrow_by_verb`] keeps each authority only when the manifest declares it and the verb's
/// entry names it, never holds more of the index store than the manifest declares, and changes no
/// field a verb cannot choose. An empty table keeps no authority, as a table without the verb does.
#[kani::proof]
#[kani::unwind(18)]
fn a_verb_never_widens_a_manifest() {
    let m = any_manifest();
    let table = [
        VerbGrant {
            verb: Verb::new(b"list"),
            authorities: any_authorities(),
        },
        VerbGrant {
            verb: Verb::new(b"list -u"),
            authorities: any_authorities(),
        },
    ];
    let entries: u8 = kani::any();
    kani::assume(entries <= 2);
    let bytes: [u8; 7] = kani::any();
    // How many bytes of `bytes` the line's verb is, or `None` for a line with no verb.
    let length: Option<usize> = kani::any();
    kani::assume(length.is_none_or(|l| l <= bytes.len()));

    let n = narrowed(&m, &table, entries, &bytes, length);
    // What the verb's entry grants: the whole verb first, then its first word alone.
    let is = |want: &[u8]| length == Some(want.len()) && bytes[..want.len()] == *want;
    let first_word_is_list =
        length.is_some_and(|l| l >= 4 && bytes[..4] == *b"list" && (l == 4 || bytes[4] == b' '));
    let g = if entries == 2 && is(b"list -u") {
        table[1].authorities
    } else if entries >= 1 && first_word_is_list {
        table[0].authorities
    } else {
        ManifestAuthorities::NONE
    };
    for (kept, declared, bit) in [
        (n.clock, m.clock, ManifestAuthorities::CLOCK),
        (
            n.configuration,
            m.configuration,
            ManifestAuthorities::CONFIGURATION,
        ),
        (n.entropy, m.entropy, ManifestAuthorities::ENTROPY),
        (n.network, m.network, ManifestAuthorities::NETWORK),
        (n.domain, m.domain, ManifestAuthorities::DOMAIN),
        (
            n.machine_statistics,
            m.machine_statistics,
            ManifestAuthorities::MACHINE,
        ),
        (n.job_budget, m.job_budget, ManifestAuthorities::SHARE),
        (n.installer, m.installer, ManifestAuthorities::INSTALLER),
        (n.catalog, m.catalog, ManifestAuthorities::CATALOG),
        (
            n.activation_directory,
            m.activation_directory,
            ManifestAuthorities::ACTIVATION,
        ),
        (
            n.console_input,
            m.console_input,
            ManifestAuthorities::INSTALLER,
        ),
    ] {
        assert_eq!(kept, declared && g.contains(bit));
    }
    assert!(index_rank(n.index_store) <= index_rank(m.index_store));
    if n.index_store != IndexStoreDeclaration::Forbidden {
        assert!(g.contains(ManifestAuthorities::INDEXES));
    }
    if n.index_store == IndexStoreDeclaration::ReadWrite {
        assert!(g.contains(ManifestAuthorities::INDEXES_WRITE));
    }
    assert_eq!(
        (n.reports, n.interruptible, n.reboot, n.sync),
        (m.reports, m.interruptible, m.reboot, m.sync)
    );
    assert_eq!(
        (n.program_argument, n.memory_grant, n.file, n.directory),
        (m.program_argument, m.memory_grant, m.file, m.directory)
    );
    assert_eq!(
        (n.short_options, n.output, n.input, n.startup),
        (m.short_options, m.output, m.input, m.startup)
    );
    kani::cover!(
        entries == 2 && is(b"list -u") && n.index_store == IndexStoreDeclaration::ReadWrite,
        "the two-word verb holds the index store to write"
    );
}

/// Falsification: replayable `falsifications/grant.verification.a_verb_key_fits_its_array_and_spells_its_words.patch`
/// For any verb and any option of up to one more than [`MAXIMUM_VERB_BYTES`] bytes, or no option,
/// [`verb_key`] refuses exactly an empty verb, one longer than [`MAXIMUM_VERB_BYTES`] and one that
/// holds a space. Otherwise it answers the verb, then a space and the option when the option is
/// not empty and the three fit, and that key is at most [`MAXIMUM_VERB_BYTES`] bytes, sits at the
/// start of `out`, and leaves every byte of `out` past it as it was.
#[kani::proof]
#[kani::unwind(19)]
fn a_verb_key_fits_its_array_and_spells_its_words() {
    const MOST: usize = MAXIMUM_VERB_BYTES + 1;
    let verb_bytes: [u8; MOST] = kani::any();
    let verb_length: usize = kani::any();
    kani::assume(verb_length <= MOST);
    let verb = &verb_bytes[..verb_length];
    let option_bytes: [u8; MOST] = kani::any();
    let option_length: Option<usize> = kani::any();
    kani::assume(option_length.is_none_or(|l| l <= MOST));
    let option = option_length.map(|l| &option_bytes[..l]);
    let before: [u8; MAXIMUM_VERB_BYTES] = kani::any();
    let mut out = before;

    let key = verb_key(verb, option, &mut out).map(<[u8]>::len);

    let refused = verb.is_empty() || verb.len() > MAXIMUM_VERB_BYTES || verb.contains(&b' ');
    let Some(length) = key else {
        assert!(refused);
        return;
    };
    assert!(!refused);
    assert!(length <= MAXIMUM_VERB_BYTES);
    assert_eq!(out[..verb.len()], *verb);
    match option.filter(|o| !o.is_empty() && verb.len() + 1 + o.len() <= MAXIMUM_VERB_BYTES) {
        Some(o) => {
            assert_eq!(length, verb.len() + 1 + o.len());
            assert_eq!(out[verb.len()], b' ');
            assert_eq!(out[verb.len() + 1..length], *o);
        }
        None => assert_eq!(length, verb.len()),
    }
    assert_eq!(out[length..], before[length..]);
    kani::cover!(length == MAXIMUM_VERB_BYTES, "a key that fills the array");
}

/// Falsification: replayable `falsifications/grant.verification.a_verb_is_its_bytes_or_refused.patch`
/// For any input of up to one more than [`MAXIMUM_VERB_BYTES`] bytes, [`Verb::try_new`] accepts
/// exactly one or two non-empty words, one space between, of at most [`MAXIMUM_VERB_BYTES`] bytes
/// in all, and an accepted verb spells its input. A refusal names the first rule broken, and for a
/// misplaced space, the first space that is not alone between two words.
#[kani::proof]
#[kani::unwind(19)]
fn a_verb_is_its_bytes_or_refused() {
    const MOST: usize = MAXIMUM_VERB_BYTES + 1;
    let bytes: [u8; MOST] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= MOST);
    let input = &bytes[..length];

    let mut misplaced = None;
    let mut spaces = 0;
    for (i, &b) in input.iter().enumerate() {
        if b == b' ' {
            spaces += 1;
            if misplaced.is_none() && (i == 0 || i + 1 == length || spaces > 1) {
                misplaced = Some(i);
            }
        }
    }
    let expected = if length == 0 {
        Err(VerbError::Empty)
    } else if length > MAXIMUM_VERB_BYTES {
        Err(VerbError::TooLong)
    } else if let Some(offset) = misplaced {
        Err(VerbError::MisplacedSpace { offset })
    } else {
        Ok(())
    };
    let verb = Verb::try_new(input);
    assert_eq!(verb.map(|_| ()), expected);
    if let Ok(verb) = verb {
        assert_eq!(verb.as_bytes(), input);
    }
    kani::cover!(
        verb.is_ok() && spaces == 1 && length == MAXIMUM_VERB_BYTES,
        "a two-word verb that fills the bound"
    );
}

/// Falsification: replayable `falsifications/grant.verification.a_verb_table_is_refused_for_exactly_the_first_rule_it_breaks.patch`
/// For any manifest that keeps its own rules and any table of up to two entries, each `list` or
/// `list -u` and each granting anything, [`Manifest::check`] refuses the table exactly when an
/// entry repeats an earlier verb, writes the index store without reading it, or names an
/// authority the manifest does not declare, and names the first entry and rule broken, in that
/// order within an entry.
#[kani::proof]
#[kani::unwind(18)]
fn a_verb_table_is_refused_for_exactly_the_first_rule_it_breaks() {
    let m = any_manifest();
    let words = [Verb::new(b"list"), Verb::new(b"list -u")];
    let first = usize::from(kani::any::<bool>());
    let second = usize::from(kani::any::<bool>());
    let table = [
        VerbGrant {
            verb: words[first],
            authorities: any_authorities(),
        },
        VerbGrant {
            verb: words[second],
            authorities: any_authorities(),
        },
    ];
    let entries: usize = kani::any();
    kani::assume(entries <= 2);

    let declared = |bit: ManifestAuthorities| match bit {
        ManifestAuthorities::CLOCK => m.clock,
        ManifestAuthorities::CONFIGURATION => m.configuration,
        ManifestAuthorities::ENTROPY => m.entropy,
        ManifestAuthorities::NETWORK => m.network,
        ManifestAuthorities::DOMAIN => m.domain,
        ManifestAuthorities::MACHINE => m.machine_statistics,
        ManifestAuthorities::SHARE => m.job_budget,
        ManifestAuthorities::INSTALLER => m.installer,
        ManifestAuthorities::CATALOG => m.catalog,
        ManifestAuthorities::INDEXES => m.index_store != IndexStoreDeclaration::Forbidden,
        ManifestAuthorities::INDEXES_WRITE => m.index_store == IndexStoreDeclaration::ReadWrite,
        _ => m.activation_directory,
    };
    let mut expected = Ok(());
    for (index, entry) in table.iter().enumerate().take(entries) {
        let a = entry.authorities;
        let mut undeclared = 0u16;
        for shift in 0..12 {
            let bit = ManifestAuthorities(1 << shift);
            if a.contains(bit) && !declared(bit) {
                undeclared |= 1 << shift;
            }
        }
        expected = if index == 1 && first == second {
            Err(ManifestError::RepeatedVerb { index })
        } else if a.contains(ManifestAuthorities::INDEXES_WRITE)
            && !a.contains(ManifestAuthorities::INDEXES)
        {
            Err(ManifestError::IndexWriteWithoutRead { index })
        } else if undeclared != 0 {
            Err(ManifestError::UndeclaredAuthority {
                index,
                undeclared: ManifestAuthorities(undeclared),
            })
        } else {
            Ok(())
        };
        if expected.is_err() {
            break;
        }
    }
    let checked = match entries {
        0 => m.check(&[]),
        1 => m.check(&table[..1]),
        _ => m.check(&table),
    };
    assert_eq!(checked, expected);
    kani::cover!(
        entries == 2 && first != second && checked.is_ok(),
        "a two-entry table that keeps every rule"
    );
    kani::cover!(
        matches!(checked, Err(ManifestError::RepeatedVerb { .. })),
        "a repeated verb"
    );
}
