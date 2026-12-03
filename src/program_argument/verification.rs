//! **Machine-checked proofs (Kani) of the argument page**: the parser never panics and reads
//! exactly the records its header states, the builder and the parser round-trip, `finish` zeros
//! what follows the last record, and one refused argument refuses the whole line. Behind
//! `#[cfg(kani)]`, so only `cargo kani` compiles them.
//!
//! What is machine-checked:
//!
//! - `ArgumentPage::parse` never panics, its iterator yields exactly `len()` arguments, and a page
//!   that parses holds exactly the records its header states, on a symbolic 48-byte page that
//!   carries the magic;
//! - what `PageBuilder` writes over a page of stale bytes, `ArgumentPage` reads back, and `finish`
//!   zeros every byte past the last record;
//! - once the builder refuses one argument, every later push and `finish` answer that refusal and
//!   the page carries no magic.
//!
//! No proof covers the caller's promise that the pointer `ArgumentPage::from_pointer` takes names a
//! mapped page, because Kani cannot see a mapping.

use super::*;

/// A symbolic page of 48 bytes whose magic matches, so the proofs reach the records. A page
/// whose magic differs is refused by one comparison before anything else is read.
fn any_page() -> [u8; 48] {
    let mut page: [u8; 48] = kani::any();
    page[..8].copy_from_slice(&MAGIC);
    page
}

/// Falsification: replayable `falsifications/program_argument.verification.parse_never_panics_and_iterates_len_items.patch`
/// **`parse` never panics, and its iterator yields exactly `len()` items**, with `is_empty`
/// agreeing, for any page that carries the magic.
#[kani::proof]
#[kani::unwind(14)]
fn parse_never_panics_and_iterates_len_items() {
    let page = any_page();
    let Ok(parsed) = ArgumentPage::check(&page) else {
        return;
    };
    assert_eq!(parsed.iter().count(), parsed.len());
    assert_eq!(parsed.is_empty(), parsed.iter().next().is_none());
}

/// Falsification: replayable `falsifications/program_argument.verification.a_parsed_page_holds_exactly_what_its_header_states.patch`
/// **A page that parses holds exactly the records its header states**: the arguments number
/// `count`, and their four-byte prefixes and bytes add up to `total` with nothing left over.
/// Anything else is refused.
#[kani::proof]
#[kani::unwind(14)]
fn a_parsed_page_holds_exactly_what_its_header_states() {
    let page = any_page();
    let count = u32::from_le_bytes([page[8], page[9], page[10], page[11]]);
    let total = u32::from_le_bytes([page[12], page[13], page[14], page[15]]) as usize;
    let Ok(parsed) = ArgumentPage::check(&page) else {
        return;
    };
    assert_eq!(parsed.len() as u32, count);
    let mut sum = 0;
    for argument in parsed.iter() {
        sum += 4 + argument.len();
    }
    assert_eq!(sum, total);
}

/// Falsification: replayable `falsifications/program_argument.verification.the_builder_and_the_parser_round_trip_two_arguments.patch`
/// **What the builder writes, the parser reads back**: two arguments of three and two bytes,
/// every byte symbolic, written over a page of stale bytes, as the shell writes each line over
/// one frame. The lengths are concrete, so every write lands at a known offset; with
/// symbolic lengths the 4,096-byte page ran the solver out of memory.
#[kani::proof]
#[kani::unwind(17)]
fn the_builder_and_the_parser_round_trip_two_arguments() {
    let first: [u8; 3] = kani::any();
    let second: [u8; 2] = kani::any();
    let mut page = [0xa5u8; PAGE_BYTES];
    let mut builder = PageBuilder::new(&mut page);
    builder.push(&first).unwrap();
    builder.push(&second).unwrap();
    assert_eq!(builder.finish(), Ok(2));
    let parsed = ArgumentPage::parse(&page).unwrap();
    assert_eq!(parsed.len(), 2);
    let mut read = parsed.iter();
    assert_eq!(read.next(), Some(&first[..]));
    assert_eq!(read.next(), Some(&second[..]));
    assert_eq!(read.next(), None);
}

/// Falsification: replayable `falsifications/program_argument.verification.finish_zeros_every_byte_past_the_last_record.patch`
/// **After `finish`, every byte past the last record is zero**, on a page of stale bytes: one
/// argument of three symbolic bytes, and then any offset from the end of its record to the end
/// of the page. The offset is symbolic, so one check covers every byte without a loop.
#[kani::proof]
#[kani::unwind(17)]
fn finish_zeros_every_byte_past_the_last_record() {
    let argument: [u8; 3] = kani::any();
    let mut page = [0xa5u8; PAGE_BYTES];
    let mut builder = PageBuilder::new(&mut page);
    builder.push(&argument).unwrap();
    builder.finish().unwrap();
    let at: usize = kani::any();
    kani::assume((HEADER_BYTES + record_bytes(argument.len())..PAGE_BYTES).contains(&at));
    assert_eq!(page[at], 0);
}

/// Falsification: replayable `falsifications/program_argument.verification.a_refused_push_fails_the_whole_page.patch`
/// **Once one argument is refused, the line is refused whole**: an argument of three symbolic
/// bytes, then one a byte too long for what is left, then another of three symbolic bytes. The
/// third push and `finish` both answer the first refusal, and the page, which held stale
/// bytes, carries no magic, so no reader takes it for an argv.
#[kani::proof]
#[kani::unwind(17)]
fn a_refused_push_fails_the_whole_page() {
    let first: [u8; 3] = kani::any();
    let third: [u8; 3] = kani::any();
    let too_long = [0u8; MAXIMUM_RECORDS_BYTES - 6];
    let mut page = [0xa5u8; PAGE_BYTES];
    let mut builder = PageBuilder::new(&mut page);
    builder.push(&first).unwrap();
    let refusal = BuildPageError::TooLong {
        record_bytes: MAXIMUM_RECORDS_BYTES - 2,
        remaining_bytes: MAXIMUM_RECORDS_BYTES - 7,
    };
    assert_eq!(builder.push(&too_long), Err(refusal));
    assert_eq!(builder.push(&third), Err(refusal));
    assert_eq!(builder.finish(), Err(refusal));
    assert!(page[..8] != MAGIC);
}
