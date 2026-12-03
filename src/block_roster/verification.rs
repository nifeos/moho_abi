//! **Machine-checked proofs (Kani) of the block roster page**: the reader is total on any bytes and
//! on a whole page with any header, `entry_capacity` never claims more room than a page has, the
//! writer is total on any page length up to `PAGE` bytes, another version reads apart from a
//! foreign page, and what the writer lays out reads back in order. Behind `#[cfg(kani)]`, so only
//! `cargo kani` compiles them. The bounds are small on purpose: a page of up to three entries
//! exercises every branch of the header checks and the entry indexing.
//!
//! What is machine-checked:
//!
//! - `Roster::read` is total on any bytes, up to a 40-byte page with any contents and on a whole
//!   4,096-byte page with any header, and every entry it counts can be fetched;
//! - `read` tells a roster of another version from a foreign page;
//! - `entry_capacity` keeps every entry inside the page at every length;
//! - `write` is total on any page length up to 40 bytes, and what it writes, `read` returns, the
//!   same devices in order.

use super::*;

/// The page the harnesses build: the header and room for three entries.
/// A literal, not `HEADER_BYTES + 3 * ENTRY_BYTES`: arithmetic in a constant has no function
/// name, so the mutation census cannot attribute it to this module. The first harness checks it.
const PAGE: usize = 40;

/// Falsification: replayable `falsifications/block_roster.verification.read_is_total_and_every_counted_entry_is_gettable.patch`
/// **`Roster::read` is total on any bytes**: for any page of up to `PAGE` bytes, whatever its
/// contents and length, `read` neither panics nor indexes out of bounds, and when it accepts the
/// page its `len()` is the count the header names, every one of those entries can be fetched,
/// `devices()` yields exactly that many, and the entry after the last cannot be fetched.
#[kani::proof]
#[kani::unwind(9)]
fn read_is_total_and_every_counted_entry_is_gettable() {
    assert_eq!(PAGE, HEADER_BYTES + 3 * ENTRY_BYTES);
    let bytes: [u8; PAGE] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= PAGE);

    if let Ok(roster) = Roster::read(&bytes[..len]) {
        let count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        assert_eq!(
            roster.len(),
            count as usize,
            "the roster is the count the header names"
        );
        assert_eq!(roster.devices().len(), roster.len());
        let mut index = 0;
        while index < roster.len() {
            assert!(roster.get(index).is_some(), "a counted entry is missing");
            index += 1;
        }
        assert!(roster.get(roster.len()).is_none());
    }
}

/// Falsification: replayable `falsifications/block_roster.verification.write_then_read_returns_the_same_devices_in_order.patch`
/// **A written roster reads back as written**: for any list of up to three devices, `write`
/// into a page that fits, whatever bytes it held before, and then `read` returns the same
/// devices in the same order, and no more. Every byte past the last entry is zero.
#[kani::proof]
#[kani::unwind(41)]
fn write_then_read_returns_the_same_devices_in_order() {
    let devices: [Device; 3] = [
        Device::new(Transport::new(kani::any()), kani::any()),
        Device::new(Transport::new(kani::any()), kani::any()),
        Device::new(Transport::new(kani::any()), kani::any()),
    ];
    let count: usize = kani::any();
    kani::assume(count <= devices.len());

    let mut page: [u8; PAGE] = kani::any();
    assert_eq!(write(&mut page, &devices[..count]), Ok(()));

    let roster = Roster::read(&page).expect("a written page reads");
    assert_eq!(roster.len(), count);
    let mut index = 0;
    while index < count {
        assert_eq!(roster.get(index), Some(devices[index]));
        index += 1;
    }
    assert!(roster.get(count).is_none());
    let mut at = HEADER_BYTES + count * ENTRY_BYTES;
    while at < PAGE {
        assert_eq!(page[at], 0, "a byte past the last entry is not zero");
        at += 1;
    }
}

/// Falsification: replayable `falsifications/block_roster.verification.write_is_total_on_any_page_length.patch`
/// **`write` is total on any page length**: for any page of up to `PAGE` bytes and any list of
/// up to three devices, `write` neither panics nor indexes out of bounds. It succeeds exactly
/// when the page holds the header and the devices, and a page it accepted reads back with that
/// many devices.
#[kani::proof]
#[kani::unwind(41)]
fn write_is_total_on_any_page_length() {
    let devices: [Device; 3] = [
        Device::new(Transport::new(kani::any()), kani::any()),
        Device::new(Transport::new(kani::any()), kani::any()),
        Device::new(Transport::new(kani::any()), kani::any()),
    ];
    let count: usize = kani::any();
    kani::assume(count <= devices.len());
    let len: usize = kani::any();
    kani::assume(len <= PAGE);

    let mut page = [0u8; PAGE];
    let fits = len >= HEADER_BYTES && count <= entry_capacity(len);
    let result = write(&mut page[..len], &devices[..count]);
    assert_eq!(result.is_ok(), fits);
    if len < HEADER_BYTES {
        assert_eq!(result, Err(WriteError::PageShorterThanHeader));
    } else if !fits {
        assert_eq!(
            result,
            Err(WriteError::TooManyDevices {
                count,
                capacity: entry_capacity(len) as u32,
            })
        );
    }
    if fits {
        let roster = Roster::read(&page[..len]).expect("a written page reads");
        assert_eq!(roster.len(), count);
    }
}

/// Falsification: replayable `falsifications/block_roster.verification.entry_capacity_fits_the_page_for_every_length.patch`
/// **`entry_capacity` never claims more room than the page has**: for every page length that holds
/// the header, the header and `entry_capacity(len)` entries fit in `len` bytes, and what is left
/// over is too short for one entry more. This is the arithmetic both `write` and `read` bound their
/// indexing by, checked at every length rather than up to `PAGE`.
#[kani::proof]
fn entry_capacity_fits_the_page_for_every_length() {
    let len: usize = kani::any();
    kani::assume(len >= HEADER_BYTES);
    let capacity = entry_capacity(len);
    assert!(HEADER_BYTES + capacity * ENTRY_BYTES <= len);
    assert!(len - HEADER_BYTES - capacity * ENTRY_BYTES < ENTRY_BYTES);
}

/// Falsification: replayable `falsifications/block_roster.verification.read_tells_another_version_from_a_foreign_page.patch`
/// **`read` tells a roster of another version from a page that is no roster**: for any eight
/// bytes at the start of a page, `read` answers [`ReadError::OtherVersion`] exactly when the
/// first seven are `blkrosv` and the eighth is a digit other than `1`, carrying that digit, and
/// [`ReadError::NotARoster`] exactly when the bytes are neither that nor [`MAGIC`].
#[kani::proof]
#[kani::unwind(9)]
fn read_tells_another_version_from_a_foreign_page() {
    let mut page = [0u8; HEADER_BYTES];
    let magic: [u8; 8] = kani::any();
    page[..8].copy_from_slice(&magic);
    let result = Roster::read(&page);
    let roster_name = magic[..7] == MAGIC[..7];
    let other_digit = magic[7].is_ascii_digit() && magic[7] != MAGIC[7];
    assert_eq!(
        result == Err(ReadError::OtherVersion { digit: magic[7] }),
        roster_name && other_digit
    );
    assert_eq!(
        result == Err(ReadError::NotARoster),
        magic != MAGIC && !(roster_name && other_digit)
    );
    assert_eq!(result.is_ok(), magic == MAGIC);
}

/// Falsification: replayable `falsifications/block_roster.verification.read_is_total_on_a_whole_page_with_any_header.patch`
/// **`read` is total on a whole page, whatever its header says**: on a page of 4096 bytes with
/// any header bytes, `read` neither panics nor indexes out of bounds, and when it accepts the
/// page, any counted entry can be fetched, the one after the last cannot, and `devices()`
/// yields `len()` devices. The entries are zeros, since their contents decide no index.
#[kani::proof]
#[kani::unwind(9)]
fn read_is_total_on_a_whole_page_with_any_header() {
    let mut page = [0u8; 4096];
    let header: [u8; HEADER_BYTES] = kani::any();
    page[..HEADER_BYTES].copy_from_slice(&header);

    if let Ok(roster) = Roster::read(&page) {
        assert!(roster.len() <= entry_capacity(page.len()));
        assert_eq!(roster.devices().len(), roster.len());
        let index: usize = kani::any();
        kani::assume(index < roster.len());
        assert!(roster.get(index).is_some(), "a counted entry is missing");
        assert!(roster.get(roster.len()).is_none());
    }
}
