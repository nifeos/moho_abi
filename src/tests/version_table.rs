//! **The table a compiled program depends on moves only with the version pair.**
//!
//! A program carries the interface's numbers in its binary and declares the pair
//! ([`VERSION_BREAKING`](crate::VERSION_BREAKING), [`VERSION_ADDITIONS`](crate::VERSION_ADDITIONS))
//! it was built against, and a starter compares only that pair. So two crates that declare one
//! pair and disagree on a number are a program that passes the start check and then misbehaves.
//! `version-table.txt`, at the crate root, holds the table as it stood at one pair, with its
//! digest; this test fails when the table and the record differ, and names the part of the pair
//! the difference owes.
//!
//! The table is built from what the crate itself compiles to, not from its source text, except
//! where only the source holds it: each pinned line of `src/tests.rs` (which
//! `every_public_number_is_pinned` holds exhaustive and the pinned asserts hold equal to the
//! constants), the per-call word shapes of `method-table.toml`, and the list of modules built only
//! with the `unstable` feature, whose numbers may change without a bump and are left out.

extern crate std;

use std::collections::BTreeMap;
use std::format;
use std::string::{String, ToString};
use std::vec::Vec;

const RECORD: &str = "version-table.txt";

/// The entries of the table: each key to the value a compiled program depends on.
type Table = BTreeMap<String, String>;

fn read(path: &str) -> String {
    let full = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("cannot read {full}: {e}"))
}

fn insert(table: &mut Table, key: String, value: String) {
    if let Some(earlier) = table.insert(key.clone(), value) {
        panic!("{key} appears twice in the table (once as {earlier})");
    }
}

/// The modules `lib.rs` builds only with the `unstable` feature.
fn unstable_modules() -> Vec<String> {
    let lib = read("src/lib.rs");
    let lines: Vec<&str> = lib.lines().map(str::trim).collect();
    lines
        .windows(2)
        .filter(|pair| pair[0] == "#[cfg(feature = \"unstable\")]")
        .filter_map(|pair| pair[1].strip_prefix("pub mod "))
        .map(|module| module.trim_end_matches(';').to_string())
        .collect()
}

/// A pinned number, or the number inside a pinned `VirtualCpuAddress::new(..)`: the address kind
/// is not on the wire, so the table records the number alone.
fn literal(text: &str) -> u64 {
    let text = text
        .strip_prefix("VirtualCpuAddress::new(")
        .and_then(|inner| inner.strip_suffix(')'))
        .unwrap_or(text);
    let digits = text.replace('_', "");
    let parsed = match digits.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => digits.parse(),
    };
    parsed.unwrap_or_else(|_| panic!("a pinned value that is not a literal: {text}"))
}

/// Every `crate::path => literal,` line of `src/tests.rs`.
fn pinned_numbers(table: &mut Table, unstable: &[String]) {
    for line in read("src/tests.rs").lines().map(str::trim) {
        let Some(line) = line.strip_suffix(',') else {
            continue;
        };
        let Some((path, value)) = line.split_once(" => ") else {
            continue;
        };
        let Some(rest) = path.strip_prefix("crate::") else {
            continue;
        };
        let module = rest.split("::").next().unwrap_or_default();
        assert!(
            !super::CONTRACT_MODULES.contains(&module),
            "{path} is a contract module's number: pin it in src/{module}/tests.rs, not here"
        );
        if unstable.iter().any(|u| u == module) {
            continue;
        }
        insert(table, format!("number {rest}"), literal(value).to_string());
    }
}

/// Every word [`crate::Error`] decodes, found by decoding rather than by a list, so a new
/// variant joins the table without an edit here.
fn errors(table: &mut Table) {
    for code in -65_536_i64..0 {
        if let Ok(error) = crate::Error::try_from(code) {
            insert(table, format!("error {error:?}"), code.to_string());
        }
    }
}

/// Every word [`crate::service_error::Code::from_word`] decodes to a code, found by decoding as
/// [`errors`] is, so a new code joins the table without an edit here.
fn service_codes(table: &mut Table) {
    use crate::service_error::{Code, Decoded};
    for word in crate::service_error::LAST_SERVICE_CODE..0 {
        if let Some(Decoded::Code(code)) = Code::from_word(word) {
            insert(table, format!("service code {code:?}"), word.to_string());
        }
    }
}

/// The layout's bands and windows, and the other words a program decodes by a rule rather than
/// by a constant.
fn layout_and_words(table: &mut Table) {
    use crate::layout;
    use crate::uart::RegisterShape;

    for &(name, band) in layout::BANDS {
        let value = format!("{:#x}..{:#x}", band.start().get(), band.end().get());
        insert(table, format!("band {name}"), value);
    }
    for (index, window) in layout::RESERVED_WINDOWS.iter().enumerate() {
        let value = format!("{:#x}..{:#x}", window.start().get(), window.end().get());
        insert(table, format!("reserved window {index}"), value);
    }
    for &(architecture, shift) in layout::LOW_HALF_SPLIT_SHIFTS {
        let key = format!("low half split shift {architecture}");
        insert(table, key, shift.to_string());
    }
    for word in 0..=255 {
        if let Some(meaning) = crate::cycle_counter::CycleMeaning::from_word(word) {
            insert(
                table,
                format!("cycle meaning {meaning:?}"),
                word.to_string(),
            );
        }
    }
    let shapes = [
        ("BYTES", RegisterShape::BYTES),
        ("new(2, 4)", RegisterShape::new(2, 4)),
    ];
    for (name, shape) in shapes {
        let key = format!("uart shape word {name}");
        insert(table, key, shape.to_word().to_string());
    }
}

/// One entry of `method-table.toml` as this test reads it: only the keys that shape a trap.
#[derive(Default)]
struct Call {
    object: String,
    name: String,
    unstable: bool,
    lines: Vec<(String, String)>,
}

fn quoted(value: &str) -> &str {
    value.trim().trim_matches('"')
}

fn finish(table: &mut Table, call: Call) {
    if call.name.is_empty() || call.unstable {
        return;
    }
    let object = if call.object.is_empty() {
        "system_call"
    } else {
        call.object.as_str()
    };
    for (what, value) in call.lines {
        insert(table, format!("call {object}::{} {what}", call.name), value);
    }
}

/// Each argument line, `{ name = "...", bits = "..." }` or `values = "..."`, as its word's shape.
/// A `type` after them names the Rust type the typed call passes the word as, which is not in the
/// word, so it is left out.
fn argument(line: &str, index: usize) -> (String, String) {
    let inner = line
        .strip_prefix("{ name = \"")
        .and_then(|l| l.strip_suffix(" },"))
        .unwrap_or_else(|| panic!("an argument line this test does not read: {line}"));
    let inner = match inner.split_once(", type = \"") {
        Some((shape, _)) => shape,
        None => inner,
    };
    let (_, shape) = inner
        .split_once("\", ")
        .unwrap_or_else(|| panic!("an argument line this test does not read: {line}"));
    let (kind, value) = shape
        .split_once(" = ")
        .unwrap_or_else(|| panic!("an argument line this test does not read: {line}"));
    assert!(
        kind == "bits" || kind == "values",
        "an argument line this test does not read: {line}"
    );
    (format!("word {index}"), format!("{kind} {}", quoted(value)))
}

/// What each call defines in its words, which answer words it fills, whether it returns, and the
/// rights it needs: a word the kernel stops defining faults a program that sets it, and a right
/// it starts needing refuses one that lacks it. A call's documentation, its refusal list and its
/// argument names are left out: none of them is compiled into a program.
fn call_shapes(table: &mut Table) {
    let text = read("method-table.toml");
    let mut call = Call::default();
    let mut in_doc = false;
    let mut in_arguments = false;
    for line in text.lines() {
        if line.matches("'''").count() == 1 {
            in_doc = !in_doc;
            continue;
        }
        if in_doc || line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if in_arguments {
            if line == "]" {
                in_arguments = false;
            } else {
                let index = call
                    .lines
                    .iter()
                    .filter(|(w, _)| w.starts_with("word "))
                    .count();
                call.lines.push(argument(line.trim(), index));
            }
            continue;
        }
        if line.starts_with("[[") {
            finish(table, core::mem::take(&mut call));
            continue;
        }
        let (key, value) = line
            .split_once(" = ")
            .unwrap_or_else(|| panic!("a table line this test does not read: {line}"));
        match key {
            "object" => call.object = quoted(value).to_string(),
            "name" => call.name = quoted(value).to_string(),
            "feature" => call.unstable = quoted(value) == "unstable",
            "arguments" if value == "[" => in_arguments = true,
            "arguments" => assert_eq!(value, "[]", "an argument list this test does not read"),
            "returns" => call
                .lines
                .push(("returns".into(), quoted(value).to_string())),
            "rights" => call.lines.push(("rights".into(), value.to_string())),
            "answers" => {
                // An answer is a name, or an inline table that also gives its Rust type; either
                // way it is one word.
                let words = value.matches('{').count()
                    + value
                        .split('{')
                        .map(|part| part.split_once('}').map_or(part, |(_, rest)| rest))
                        .map(|rest| rest.matches('"').count() / 2)
                        .sum::<usize>();
                call.lines.push(("answer words".into(), words.to_string()));
            }
            _ => {}
        }
    }
    finish(table, call);
}

/// The table as this crate compiles it.
fn current() -> Table {
    let mut table = Table::new();
    pinned_numbers(&mut table, &unstable_modules());
    errors(&mut table);
    service_codes(&mut table);
    layout_and_words(&mut table);
    call_shapes(&mut table);
    table
}

/// The Fowler-Noll-Vo (FNV) hash, variant 1a, over the table's lines: no dependency, and no
/// hasher whose output a toolchain may change.
fn digest(table: &Table) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (key, value) in table {
        for byte in format!("{key} = {value}\n").bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

struct Record {
    version: (u16, u16),
    digest: u64,
    reason: String,
    table: Table,
}

fn parse_record(text: &str) -> Record {
    let mut header: BTreeMap<&str, &str> = BTreeMap::new();
    let mut table = Table::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        if let Some((key, value)) = line.split_once(" = ") {
            insert(&mut table, key.to_string(), value.to_string());
        } else if let Some((key, value)) = line.split_once(": ") {
            header.insert(key, value);
        } else {
            panic!("a line of {RECORD} this test does not read: {line}");
        }
    }
    let field = |key: &str| {
        *header
            .get(key)
            .unwrap_or_else(|| panic!("{RECORD} has no `{key}:` line"))
    };
    let (breaking, additions) = field("version").split_once('.').expect("version is B.A");
    let digest = field("digest").trim_start_matches("0x");
    Record {
        version: (breaking.parse().unwrap(), additions.parse().unwrap()),
        digest: u64::from_str_radix(digest, 16).expect("digest is hexadecimal"),
        reason: field("reason").to_string(),
        table,
    }
}

fn render_record(version: (u16, u16), reason: &str, table: &Table) -> String {
    let mut text = String::from(
        "# The binary interface as a compiled program depends on it, and the version pair it was\n\
         # recorded at. src/tests/version_table.rs builds the table and fails when it and this\n\
         # record differ. Do not edit by hand; `MOHO_ABI_REPIN=1 cargo test --lib version_table`\n\
         # rewrites it, and a re-pin at an unchanged version also needs MOHO_ABI_REPIN_REASON.\n",
    );
    text += &format!("version: {}.{}\n", version.0, version.1);
    text += &format!("digest: {:#018x}\n", digest(table));
    text += &format!("reason: {reason}\n\n");
    for (key, value) in table {
        text += &format!("{key} = {value}\n");
    }
    text
}

/// What a difference owes the version pair.
#[derive(Debug, PartialEq)]
enum Owed {
    Nothing,
    Additions,
    Breaking,
}

/// The difference between the recorded table and the current one: what changed or went (which
/// breaks a program built against the record), and what is new (which breaks none).
struct Difference {
    changed: Vec<String>,
    added: Vec<String>,
}

impl Difference {
    fn between(recorded: &Table, current: &Table) -> Difference {
        let changed = recorded
            .iter()
            .filter(|(key, value)| current.get(*key) != Some(value))
            .map(|(key, value)| match current.get(key) {
                Some(now) => format!("{key}: {value} -> {now}"),
                None => format!("{key}: {value} -> gone"),
            })
            .collect();
        let added = current
            .iter()
            .filter(|(key, _)| !recorded.contains_key(*key))
            .map(|(key, value)| format!("{key}: {value}"))
            .collect();
        Difference { changed, added }
    }

    fn owed(&self) -> Owed {
        if !self.changed.is_empty() {
            Owed::Breaking
        } else if !self.added.is_empty() {
            Owed::Additions
        } else {
            Owed::Nothing
        }
    }
}

/// Whether moving the version from `from` to `to` pays what a difference owes.
fn pays(owed: &Owed, from: (u16, u16), to: (u16, u16)) -> bool {
    match owed {
        Owed::Breaking => to.0 > from.0,
        Owed::Additions => to.0 > from.0 || (to.0 == from.0 && to.1 > from.1),
        Owed::Nothing => to >= from,
    }
}

fn explain(difference: &Difference, from: (u16, u16), to: (u16, u16)) -> String {
    let owed = difference.owed();
    let mut text = format!(
        "the table differs from {RECORD}, recorded at {}.{}; the crate says {}.{}.\n",
        from.0, from.1, to.0, to.1
    );
    if !difference.changed.is_empty() {
        text += &format!("Changed or gone: {:#?}\n", difference.changed);
    }
    if !difference.added.is_empty() {
        text += &format!("Added: {:#?}\n", difference.added);
    }
    if pays(&owed, from, to) {
        text += "The version moved enough for it; re-pin: MOHO_ABI_REPIN=1 cargo test --lib \
                 version_table";
    } else {
        text += match owed {
            Owed::Breaking => {
                "A program built at the recorded version depends on what changed or went: raise \
                 VERSION_BREAKING (and set VERSION_ADDITIONS to 0).\n"
            }
            Owed::Additions => "Only additions: raise VERSION_ADDITIONS.\n",
            Owed::Nothing => "The version moved backward.\n",
        };
        text += "Then re-pin: MOHO_ABI_REPIN=1 cargo test --lib version_table. If the change is \
                 deliberate without that bump, re-pin with a reason a reviewer reads in the \
                 record: MOHO_ABI_REPIN=1 MOHO_ABI_REPIN_REASON='<why>' cargo test --lib \
                 version_table";
    }
    text
}

fn repin(record: &Record, table: &Table, version: (u16, u16)) {
    let difference = Difference::between(&record.table, table);
    let given = std::env::var("MOHO_ABI_REPIN_REASON").ok();
    let reason = match given {
        Some(reason) if !reason.trim().is_empty() => reason,
        _ if version != record.version && pays(&difference.owed(), record.version, version) => {
            format!("the version moved to {}.{}", version.0, version.1)
        }
        _ if difference.owed() == Owed::Nothing && version == record.version => {
            record.reason.clone()
        }
        _ => panic!(
            "{}\n\nThis re-pin does not move the version enough, so it needs \
             MOHO_ABI_REPIN_REASON.",
            explain(&difference, record.version, version)
        ),
    };
    let path = format!("{}/{RECORD}", env!("CARGO_MANIFEST_DIR"));
    std::fs::write(&path, render_record(version, reason.trim(), table)).unwrap();
}

#[test]
#[cfg_attr(
    miri,
    ignore = "reads files of the repository, which Miri isolation refuses"
)]
fn the_table_moves_only_with_the_version() {
    let version = (crate::VERSION_BREAKING, crate::VERSION_ADDITIONS);
    let table = current();
    assert!(
        table.len() >= 200,
        "the table found only {} entries",
        table.len()
    );
    let record = parse_record(&read(RECORD));
    assert_eq!(
        record.digest,
        digest(&record.table),
        "{RECORD}'s digest does not match its own lines: it was edited by hand"
    );
    assert!(!record.reason.trim().is_empty(), "{RECORD} gives no reason");
    if std::env::var_os("MOHO_ABI_REPIN").is_some() {
        repin(&record, &table, version);
        return;
    }
    let difference = Difference::between(&record.table, &table);
    assert!(
        difference.owed() == Owed::Nothing && record.version == version,
        "{}",
        explain(&difference, record.version, version)
    );
}

/// The rule the test applies, on its own: what a difference owes and which moves pay it.
#[test]
fn a_change_owes_the_breaking_part_and_an_addition_the_additions_part() {
    let one = |key: &str, value: &str| Table::from([(key.to_string(), value.to_string())]);
    let mut two = one("number a", "1");
    two.insert("number b".into(), "2".into());

    let added = Difference::between(&one("number a", "1"), &two);
    assert_eq!(added.owed(), Owed::Additions);
    assert!(pays(&added.owed(), (2, 0), (2, 1)));
    assert!(pays(&added.owed(), (2, 0), (3, 0)));
    assert!(!pays(&added.owed(), (2, 0), (2, 0)));

    let changed = Difference::between(&one("number a", "1"), &one("number a", "256"));
    assert_eq!(changed.owed(), Owed::Breaking);
    assert!(!pays(&changed.owed(), (2, 0), (2, 1)));
    assert!(pays(&changed.owed(), (2, 0), (3, 0)));

    let gone = Difference::between(&two, &one("number a", "1"));
    assert_eq!(gone.owed(), Owed::Breaking);

    let same = Difference::between(&two, &two);
    assert_eq!(same.owed(), Owed::Nothing);
    assert!(!pays(&same.owed(), (3, 0), (2, 5)));
}
