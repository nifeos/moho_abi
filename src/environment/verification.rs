//! **Machine-checked proofs (Kani) of the inert-configuration page's reader**: it refuses exactly
//! the pages without the magic, it never panics, whatever the page holds, and it answers only a
//! member of a key's list, and only the member the field holds. That every built page reads back as the members it was given is a host test,
//! `every_member_round_trips_through_the_safe_reader`, which tries every member of every finite
//! list. Behind `#[cfg(kani)]`, so only `cargo kani` compiles them.
//!
//! What is machine-checked:
//!
//! - `field_bytes`, which every accessor reads through, never panics for any length byte, and a
//!   length past its field reads as absent;
//! - for any page at all, `ConfigurationView::read` accepts it only when it carries the magic, and an
//!   accessor then answers `None` or a member of its list, and a member only when the field holds
//!   exactly that member;
//! - for any first eight bytes, `read` answers `ForeignMagic` exactly when the first seven differ
//!   from the magic's, `OtherVersion` exactly when only the eighth does, and accepts the page
//!   otherwise.
//!
//! That a built page reads back as the members it was given is the host test
//! `every_member_round_trips_through_the_safe_reader`, which writes and reads every member of every
//! list. No proof covers the caller's promise that the pointer `ConfigurationPage::new` takes names a
//! mapped page.

use super::*;

/// Falsification: replayable `falsifications/environment.verification.field_bytes_never_panics_for_any_length_byte.patch`
/// **`field_bytes`, which every accessor reads through, never panics for any length byte, and a
/// length past the field reads as absent.**
/// The page is the real size, `TERM`'s field is the last on it, and the length byte is free, so the
/// case that once sliced past the end of the page (a length of 255) is among the inputs.
#[kani::proof]
#[kani::unwind(2)]
fn field_bytes_never_panics_for_any_length_byte() {
    let mut page = [0u8; PAGE_CONTENT_BYTES];
    let length: u8 = kani::any();
    page[TERMINAL_TYPE_LENGTH_OFFSET_BYTES] = length;
    let read = field_bytes(
        &page,
        TERMINAL_TYPE_LENGTH_OFFSET_BYTES,
        TERMINAL_TYPE_OFFSET_BYTES,
        MAXIMUM_TERMINAL_TYPE_BYTES,
    );
    if usize::from(length) > MAXIMUM_TERMINAL_TYPE_BYTES {
        assert!(read.is_none());
    }
}

/// Whether the page's field holds exactly `value`'s bytes: its length byte is the value's length,
/// and the bytes after it are the value's.
fn field_holds(
    page: &[u8; PAGE_CONTENT_BYTES],
    length_offset: usize,
    value_offset: usize,
    value: &str,
) -> bool {
    usize::from(page[length_offset]) == value.len()
        && page[value_offset..value_offset + value.len()] == *value.as_bytes()
}

/// Falsification: replayable `falsifications/environment.verification.an_accessor_answers_only_the_member_its_field_holds.patch`
/// **For any page at all, [`ConfigurationView::read`] accepts it only when it carries the magic,
/// and each accessor then answers either `None` or a member of its key's list, and a member only
/// when its field holds exactly that member.** No input makes a reader panic, and no input makes
/// it answer a value the page does not carry.
#[kani::proof]
#[kani::unwind(42)]
fn an_accessor_answers_only_the_member_its_field_holds() {
    let page: [u8; PAGE_CONTENT_BYTES] = kani::any();
    let Ok(read) = ConfigurationView::read(&page) else {
        return;
    };
    let recognized = page[MAGIC_OFFSET_BYTES..MAGIC_OFFSET_BYTES + 8] == MAGIC;
    assert!(recognized);
    if let Some(value) = read.time_zone() {
        assert!(recognized);
        assert!(domain::KNOWN_TIME_ZONES.contains(&value));
        assert!(field_holds(
            &page,
            TIME_ZONE_LENGTH_OFFSET_BYTES,
            TIME_ZONE_OFFSET_BYTES,
            value
        ));
    }
    if let Some(value) = read.locale() {
        assert!(recognized);
        assert!(domain::KNOWN_LOCALES.contains(&value));
        assert!(field_holds(
            &page,
            LOCALE_LENGTH_OFFSET_BYTES,
            LOCALE_OFFSET_BYTES,
            value
        ));
    }
    if let Some(value) = read.terminal_type() {
        assert!(recognized);
        assert!(domain::KNOWN_TERMINAL_TYPES.contains(&value));
        assert!(field_holds(
            &page,
            TERMINAL_TYPE_LENGTH_OFFSET_BYTES,
            TERMINAL_TYPE_OFFSET_BYTES,
            value
        ));
    }
}

/// Falsification: replayable `falsifications/environment.verification.read_refuses_exactly_a_page_without_the_magic.patch`
/// **For any first eight bytes, [`ConfigurationView::read`] answers
/// [`ReadError::ForeignMagic`] exactly when the first seven differ from the magic's, and
/// [`ReadError::OtherVersion`] with the page's digit exactly when only the eighth does.** It
/// accepts the page otherwise, whatever the fields hold.
#[kani::proof]
#[kani::unwind(9)]
fn read_refuses_exactly_a_page_without_the_magic() {
    let head: [u8; 8] = kani::any();
    let mut page = [0u8; PAGE_CONTENT_BYTES];
    page[MAGIC_OFFSET_BYTES..MAGIC_OFFSET_BYTES + 8].copy_from_slice(&head);
    let same_name = head[..7] == MAGIC[..7];
    match ConfigurationView::read(&page) {
        Err(ReadError::ForeignMagic) => assert!(!same_name),
        Err(ReadError::OtherVersion { digit }) => {
            assert!(same_name);
            assert_eq!(digit, head[7]);
            assert_ne!(digit, MAGIC[7]);
        }
        Ok(_) => assert_eq!(head, MAGIC),
        Err(_) => panic!("read refused a whole page as too short"),
    }
}
