//! The block roster page's tests: the round trip, every refusal of the reader and the writer,
//! and the pinned identity.

use super::*;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, and each needs a pin with a literal, so one added to this module without
    /// its pin fails there. The magic is a fixed byte string on the page, not whatever
    /// `u64::from_le_bytes` happens to produce, so a page written by one build reads on another
    /// built on a different endianness.
    crate::block_roster::INTERFACE_ID => 5,
    crate::block_roster::VERSION => 0x0001_0000,
    crate::block_roster::MAGIC => *b"blkrosv1",
    crate::block_roster::ENTRY_BYTES => 8,
    crate::block_roster::HEADER_BYTES => 16,
    crate::block_roster::Transport::VIRTUAL_IO_MEMORY_MAPPED_IO => Transport::new(0),
    crate::block_roster::Transport::VIRTUAL_IO_PCI => Transport::new(1),
    crate::block_roster::Transport::NON_VOLATILE_MEMORY_EXPRESS => Transport::new(2),
}

fn sample() -> [Device; 4] {
    [
        Device::new(Transport::VIRTUAL_IO_MEMORY_MAPPED_IO, 0),
        Device::new(Transport::VIRTUAL_IO_MEMORY_MAPPED_IO, 1),
        Device::new(Transport::VIRTUAL_IO_MEMORY_MAPPED_IO, 2),
        Device::new(Transport::VIRTUAL_IO_PCI, 0),
    ]
}

#[test]
fn a_roster_survives_the_round_trip() {
    let mut page = [0u8; 4096];
    write(&mut page, &sample()).unwrap();
    let roster = Roster::read(&page).unwrap();
    assert_eq!(roster.len(), 4);
    assert!(!roster.is_empty());
    for (index, want) in sample().iter().enumerate() {
        assert_eq!(roster.get(index).unwrap(), *want);
    }
    assert_eq!(
        roster.get(4),
        None,
        "past the end is None, not the next entry"
    );
    assert_eq!(
        roster.count_by_transport(Transport::VIRTUAL_IO_MEMORY_MAPPED_IO),
        3
    );
    assert_eq!(roster.count_by_transport(Transport::VIRTUAL_IO_PCI), 1);
    assert_eq!(
        roster.count_by_transport(Transport::NON_VOLATILE_MEMORY_EXPRESS),
        0
    );
    assert_eq!(roster.devices().len(), 4);
    assert!(roster.devices().eq(sample()));
}

/// The refusal that costs nothing and buys the most: a frame nobody wrote is not a machine
/// with no disks. Reading it as "zero devices" would be a lie that looks like a fact, and it
/// is exactly what a wrongly wired mapping produces.
#[test]
fn a_zeroed_page_is_not_an_empty_roster() {
    let page = [0u8; 4096];
    assert_eq!(Roster::read(&page).err(), Some(ReadError::NotARoster));

    // Whereas a roster the writer deliberately wrote empty reads as empty.
    let mut page = [0u8; 4096];
    write(&mut page, &[]).unwrap();
    let roster = Roster::read(&page).unwrap();
    assert!(roster.is_empty());
    assert_eq!(roster.get(0), None);
}

/// A count larger than the page can hold is refused rather than trusted. The reader is a
/// `no_std` program indexing a mapping; believing this number is how it walks off the end.
#[test]
fn a_lying_count_is_refused() {
    let mut page = [0u8; 64]; // room for six entries
    write(&mut page, &sample()).unwrap();
    assert!(Roster::read(&page).is_ok());
    page[8..12].copy_from_slice(&7u32.to_le_bytes());
    assert_eq!(Roster::read(&page).err(), Some(ReadError::CountBeyondPage));
    // And exactly at capacity is fine, because the boundary is the interesting one.
    page[8..12].copy_from_slice(&6u32.to_le_bytes());
    assert!(Roster::read(&page).is_ok());
}

/// A capacity word larger than the page has room for means the reader holds less of the page
/// than the writer laid out, even when the count still fits.
#[test]
fn a_capacity_word_past_the_page_is_refused() {
    let mut page = [0u8; 64]; // room for six entries
    write(&mut page, &sample()).unwrap();
    page[12..16].copy_from_slice(&7u32.to_le_bytes());
    assert_eq!(
        Roster::read(&page).err(),
        Some(ReadError::CapacityBeyondPage)
    );
    // The writer's own page, read through a mapping one entry short of it.
    write(&mut page, &sample()).unwrap();
    assert_eq!(
        Roster::read(&page[..56]).err(),
        Some(ReadError::CapacityBeyondPage)
    );
    page[12..16].copy_from_slice(&6u32.to_le_bytes());
    assert!(Roster::read(&page).is_ok());
}

/// A count larger than the page's own capacity word came from a broken writer, even when the
/// page has room for the entries.
#[test]
fn a_count_past_the_capacity_word_is_refused() {
    let mut page = [0u8; 64]; // room for six entries
    write(&mut page, &sample()).unwrap();
    page[12..16].copy_from_slice(&3u32.to_le_bytes());
    assert_eq!(
        Roster::read(&page).err(),
        Some(ReadError::CountBeyondCapacity)
    );
    page[12..16].copy_from_slice(&4u32.to_le_bytes());
    assert_eq!(Roster::read(&page).map(|roster| roster.len()), Ok(4));
}

/// A reader may map more than the writer laid out: a capacity word smaller than the room the
/// page has is accepted, and the entries past the count are not read.
#[test]
fn a_page_longer_than_its_capacity_word_reads() {
    let mut page = [0xA5u8; 64];
    write(&mut page[..HEADER_BYTES + 4 * ENTRY_BYTES], &sample()).unwrap();
    let roster = Roster::read(&page).unwrap();
    assert_eq!(roster.len(), 4);
    assert_eq!(roster.get(4), None);
    assert!(roster.devices().eq(sample()));
}

/// Each refusal says something different, so a log line names the fault.
#[test]
fn every_refusal_has_its_own_message() {
    let errors = [
        ReadError::TooShort,
        ReadError::NotARoster,
        ReadError::OtherVersion { digit: b'2' },
        ReadError::CountBeyondPage,
        ReadError::CapacityBeyondPage,
        ReadError::CountBeyondCapacity,
    ];
    let mut messages = [[0u8; 128]; 6];
    let mut lengths = [0usize; 6];
    for (index, error) in errors.iter().enumerate() {
        lengths[index] = render(error, &mut messages[index]);
        assert!(lengths[index] > 0);
    }
    for first in 0..errors.len() {
        for second in first + 1..errors.len() {
            assert_ne!(
                messages[first][..lengths[first]],
                messages[second][..lengths[second]]
            );
        }
    }
    let mut message = [0u8; 128];
    let length = render(&WriteError::PageShorterThanHeader, &mut message);
    assert_eq!(
        &message[..length],
        b"the page is shorter than the roster header"
    );
    let too_many = WriteError::TooManyDevices {
        count: 4,
        capacity: 1,
    };
    let length = render(&too_many, &mut message);
    assert_eq!(
        &message[..length],
        b"the page has room for 1 of the 4 devices"
    );
    fn is_error<E: core::error::Error>(_: &E) {}
    is_error(&too_many);
    is_error(&ReadError::TooShort);
}

/// Writes `value`'s `Display` text into `buffer` and returns its length, with no allocator.
fn render(value: &dyn core::fmt::Display, buffer: &mut [u8]) -> usize {
    struct Cursor<'b> {
        buffer: &'b mut [u8],
        used_length_bytes: usize,
    }
    impl core::fmt::Write for Cursor<'_> {
        fn write_str(&mut self, text: &str) -> core::fmt::Result {
            let end = self.used_length_bytes + text.len();
            self.buffer
                .get_mut(self.used_length_bytes..end)
                .ok_or(core::fmt::Error)?
                .copy_from_slice(text.as_bytes());
            self.used_length_bytes = end;
            Ok(())
        }
    }
    let mut cursor = Cursor {
        buffer,
        used_length_bytes: 0,
    };
    core::fmt::write(&mut cursor, format_args!("{value}")).unwrap();
    cursor.used_length_bytes
}

/// The derived order is published behavior: by transport first, then by ordinal, so a sorted
/// listing groups the devices by bus. Moving a field of `Device` fails this test.
#[test]
fn devices_sort_by_transport_then_ordinal() {
    let mut devices = [
        Device::new(Transport::VIRTUAL_IO_PCI, 0),
        Device::new(Transport::VIRTUAL_IO_MEMORY_MAPPED_IO, 1),
        Device::new(Transport::NON_VOLATILE_MEMORY_EXPRESS, 0),
        Device::new(Transport::VIRTUAL_IO_MEMORY_MAPPED_IO, 0),
    ];
    devices.sort();
    let order = devices.map(|device| (device.transport().get(), device.ordinal()));
    assert_eq!(order, [(0, 0), (0, 1), (1, 0), (2, 0)]);
}

/// Each half of an entry lands in its own field, read from the bytes the layout names.
#[test]
fn an_entry_reads_its_ordinal_then_its_transport() {
    let mut page = [0u8; HEADER_BYTES + ENTRY_BYTES];
    write(&mut page, &[Device::new(Transport::new(0), 0)]).unwrap();
    page[HEADER_BYTES..].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    let device = Roster::read(&page).unwrap().get(0).unwrap();
    assert_eq!(device.ordinal(), 0x0403_0201);
    assert_eq!(device.transport(), Transport::new(0x0807_0605));
    assert_eq!(
        device,
        Device::new(Transport::new(0x0807_0605), 0x0403_0201)
    );
}

#[test]
fn a_page_too_small_for_its_devices_is_refused_at_write() {
    let mut page = [0u8; HEADER_BYTES + ENTRY_BYTES]; // room for one
    assert_eq!(
        write(&mut page, &sample()),
        Err(WriteError::TooManyDevices {
            count: 4,
            capacity: 1
        })
    );
    assert_eq!(write(&mut page, &sample()[..1]), Ok(()));
    assert_eq!(entry_capacity(0), 0, "a page with no header holds nothing");
    assert_eq!(entry_capacity(HEADER_BYTES), 0);
}

/// A page shorter than the header holds no roster, not even an empty one, so `write` refuses it
/// rather than slicing past its end. Every length from zero to two entries past the header,
/// with zero to two devices, either fits or is refused, and a refused page is left as it was.
#[test]
fn write_refuses_a_page_too_short_for_its_header_and_never_panics() {
    let devices = sample();
    for len in 0..=HEADER_BYTES + 2 * ENTRY_BYTES {
        for count in 0..=2 {
            let mut page = [0xA5u8; HEADER_BYTES + 2 * ENTRY_BYTES];
            let fits = len >= HEADER_BYTES && count <= entry_capacity(len);
            let result = write(&mut page[..len], &devices[..count]);
            assert_eq!(result.is_ok(), fits, "length {len}, {count} devices");
            if fits {
                assert_eq!(
                    Roster::read(&page[..len]).map(|roster| roster.len()),
                    Ok(count)
                );
            } else {
                assert!(
                    page.iter().all(|&byte| byte == 0xA5),
                    "a refused page is untouched"
                );
            }
        }
    }
    assert_eq!(write(&mut [], &[]), Err(WriteError::PageShorterThanHeader));
    assert_eq!(
        write(&mut [0u8; HEADER_BYTES - 1], &[]),
        Err(WriteError::PageShorterThanHeader)
    );
    assert_eq!(
        write(&mut [0u8; HEADER_BYTES], &devices[..1]),
        Err(WriteError::TooManyDevices {
            count: 1,
            capacity: 0
        })
    );
}

/// A frame reused for a shorter list keeps none of the longer one: `write` clears every byte
/// past its last entry, so the old entries are gone from the page and not merely uncounted.
#[test]
fn a_shorter_list_written_over_a_longer_one_leaves_only_zeros_after_it() {
    let mut page = [0xA5u8; HEADER_BYTES + 6 * ENTRY_BYTES];
    assert_eq!(write(&mut page, &sample()), Ok(()));
    assert_eq!(write(&mut page, &sample()[..1]), Ok(()));
    let end = HEADER_BYTES + ENTRY_BYTES;
    assert!(
        page[end..].iter().all(|&byte| byte == 0),
        "every byte past the last entry is zero"
    );
    let roster = Roster::read(&page).unwrap();
    assert_eq!(roster.len(), 1);
    assert_eq!(roster.get(0), Some(sample()[0]));
}

#[test]
fn transports_are_named_and_an_unknown_one_is_not_guessed() {
    assert_eq!(
        Device::new(Transport::VIRTUAL_IO_MEMORY_MAPPED_IO, 0).transport_name(),
        Some("virtio-mmio"),
    );
    assert_eq!(
        Device::new(Transport::VIRTUAL_IO_PCI, 0).transport_name(),
        Some("virtio-pci"),
    );
    assert_eq!(
        Device::new(Transport::NON_VOLATILE_MEMORY_EXPRESS, 0).transport_name(),
        Some("nvme"),
    );
    assert_eq!(Device::new(Transport::new(99), 0).transport_name(), None,);
}

/// The kinds are wire values a `no_std` reader built from another commit compares against, so
/// an identifier may move and its number may not. Pinned as literals because a test written
/// against the constants would follow a renumbering instead of catching it.
#[test]
fn the_transport_kinds_keep_their_wire_values() {
    assert_eq!(Transport::VIRTUAL_IO_MEMORY_MAPPED_IO.get(), 0);
    assert_eq!(Transport::VIRTUAL_IO_PCI.get(), 1);
    assert_eq!(Transport::NON_VOLATILE_MEMORY_EXPRESS.get(), 2);
    assert_eq!(u32::from(Transport::NON_VOLATILE_MEMORY_EXPRESS), 2);
    assert_eq!(Transport::from(1), Transport::VIRTUAL_IO_PCI);
    assert_eq!(Transport::new(7).get(), 7);
}

/// A transport prints its name, and one this build does not know prints its number.
#[test]
fn a_transport_prints_its_name_or_its_number() {
    let mut message = [0u8; 32];
    let length = render(&Transport::VIRTUAL_IO_MEMORY_MAPPED_IO, &mut message);
    assert_eq!(&message[..length], b"virtio-mmio");
    let length = render(&Transport::NON_VOLATILE_MEMORY_EXPRESS, &mut message);
    assert_eq!(&message[..length], b"nvme");
    let length = render(&Transport::new(99), &mut message);
    assert_eq!(&message[..length], b"transport 99");
}

/// A roster magic that differs only in its version digit is a roster of another layout, told
/// apart from a page that is no roster at all.
#[test]
fn a_roster_of_another_version_is_its_own_refusal() {
    let mut page = [0u8; 64];
    write(&mut page, &sample()[..1]).unwrap();
    page[7] = b'2';
    assert_eq!(
        Roster::read(&page),
        Err(ReadError::OtherVersion { digit: b'2' })
    );
    let mut message = [0u8; 64];
    let length = render(&ReadError::OtherVersion { digit: b'2' }, &mut message);
    assert_eq!(
        &message[..length],
        b"the page is a roster of version digit 2, not 1"
    );
    page[7] = b'x';
    assert_eq!(Roster::read(&page), Err(ReadError::NotARoster));
    page[7] = b'1';
    page[6] = b'w';
    assert_eq!(Roster::read(&page), Err(ReadError::NotARoster));
    page[6] = b'v';
    page[0] = b'c';
    assert_eq!(Roster::read(&page), Err(ReadError::NotARoster));
    page[0] = b'b';
    assert!(Roster::read(&page).is_ok());
}

#[test]
fn the_magic_is_the_bytes_it_says_it_is() {
    let mut page = [0u8; 4096];
    write(&mut page, &[]).unwrap();
    assert_eq!(&page[..8], b"blkrosv1");
}

/// The iterator has a name, runs from both ends, knows its length and stays done once done.
/// It borrows the page, so it outlives the `Roster` it came from, and a `for` loop takes a
/// roster or a reference to one.
#[test]
fn devices_is_a_named_iterator_over_the_page() {
    let mut page = [0u8; 64];
    write(&mut page, &sample()).unwrap();
    let mut devices: Devices<'_> = Roster::read(&page).unwrap().devices();
    assert_eq!(devices.len(), 4);
    assert_eq!(devices.size_hint(), (4, Some(4)));
    assert_eq!(devices.next_back(), Some(sample()[3]));
    assert_eq!(devices.next(), Some(sample()[0]));
    assert_eq!(devices.len(), 2);
    let rest = devices.clone();
    assert!(rest.eq(sample()[1..3].iter().copied()));
    assert_eq!(devices.by_ref().count(), 2);
    assert_eq!(devices.next(), None);
    assert_eq!(devices.next_back(), None);

    let roster = Roster::read(&page).unwrap();
    let mut seen = 0;
    for device in &roster {
        assert_eq!(device, sample()[seen]);
        seen += 1;
    }
    for (index, device) in roster.into_iter().rev().enumerate() {
        assert_eq!(device, sample()[3 - index]);
    }
    assert_eq!(seen, 4);
}

/// `Debug` prints the capacity and the devices, not the page's bytes.
#[test]
fn a_roster_prints_its_devices() {
    let mut page = [0u8; HEADER_BYTES + 2 * ENTRY_BYTES];
    write(&mut page, &[Device::new(Transport::VIRTUAL_IO_PCI, 3)]).unwrap();
    let roster = Roster::read(&page).unwrap();
    let mut text = [0u8; 128];
    let length = render(&Shown(&roster), &mut text);
    assert_eq!(
        core::str::from_utf8(&text[..length]).unwrap(),
        "Roster { capacity: 2, devices: [Device { transport: Transport(1), ordinal: 3 }] }"
    );
    let length = render(&Shown(&roster.devices()), &mut text);
    assert_eq!(
        core::str::from_utf8(&text[..length]).unwrap(),
        "[Device { transport: Transport(1), ordinal: 3 }]"
    );
}

/// Shows a value's `Debug` form through `Display`, for `render`.
struct Shown<'v, T: core::fmt::Debug>(&'v T);

impl<T: core::fmt::Debug> core::fmt::Display for Shown<'_, T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

/// Two rosters are equal when their devices and capacity words are, wherever the bytes live.
#[test]
fn rosters_compare_by_devices_and_capacity() {
    let mut first = [0u8; 64];
    let mut second = [0xA5u8; 64];
    write(&mut first, &sample()).unwrap();
    write(&mut second, &sample()).unwrap();
    assert_eq!(Roster::read(&first), Roster::read(&second));
    write(&mut second, &sample()[..3]).unwrap();
    assert_ne!(Roster::read(&first), Roster::read(&second));
    let mut shorter = [0u8; 56];
    write(&mut shorter, &sample()).unwrap();
    assert_ne!(Roster::read(&first), Roster::read(&shorter));
    assert_eq!(Roster::read(&shorter).unwrap().capacity(), 5);
}

/// The capacity word reads back as the writer laid it, and a page with room for exactly the
/// count is accepted at both checks.
#[test]
fn the_capacity_word_reads_back() {
    let mut page = [0u8; HEADER_BYTES + 4 * ENTRY_BYTES];
    write(&mut page, &sample()).unwrap();
    let roster = Roster::read(&page).unwrap();
    assert_eq!(roster.capacity(), 4);
    assert_eq!(roster.len(), roster.capacity());
    assert_eq!(&page[12..16], &4u32.to_le_bytes());
    assert!(fits(4, 4));
    assert!(!fits(5, 4));
    assert!(fits_count(4, 4));
    assert!(!fits_count(5, 4));
    assert!(fits(u32::MAX, usize::MAX));
}

/// `read`, `get` and `write` run at compile time, so a build can lay out and check a page it
/// embeds.
#[test]
fn a_page_is_laid_out_and_checked_at_compile_time() {
    const PAGE: [u8; HEADER_BYTES + 2 * ENTRY_BYTES] = {
        let mut page = [0xA5u8; HEADER_BYTES + 2 * ENTRY_BYTES];
        let devices = [Device::new(Transport::NON_VOLATILE_MEMORY_EXPRESS, 7)];
        assert!(write(&mut page, &devices).is_ok());
        page
    };
    const FIRST: Option<Device> = match Roster::read(&PAGE) {
        Ok(roster) => roster.get(0),
        Err(_) => None,
    };
    assert_eq!(
        FIRST,
        Some(Device::new(Transport::NON_VOLATILE_MEMORY_EXPRESS, 7))
    );
    assert!(
        PAGE[HEADER_BYTES + ENTRY_BYTES..]
            .iter()
            .all(|&byte| byte == 0)
    );
}

/// A page of exactly `HEADER_BYTES` is the smallest roster there is: room for the header,
/// zero devices, and it must read back as that rather than being refused as short. A mutation run
/// showed `read`'s length guard could rot from `<` to `<=` unnoticed because every test used a
/// whole 4096-byte page.
#[test]
fn a_header_only_page_is_an_empty_roster_not_a_short_one() {
    let mut page = [0u8; HEADER_BYTES];
    write(&mut page, &[]).unwrap();
    let roster = Roster::read(&page).expect("header-only is a valid roster");
    assert_eq!(roster.devices().count(), 0);
    assert_eq!(entry_capacity(HEADER_BYTES), 0);
    // One byte shorter really is short.
    assert_eq!(
        Roster::read(&page[..HEADER_BYTES - 1]).err(),
        Some(ReadError::TooShort)
    );
}

/// A `for` loop over a roster reaches each device and its transport's name, as a reader that lists
/// the devices uses it.
#[test]
fn a_reader_names_the_transport_of_each_device_it_walks() {
    let mut page = [0u8; 4096];
    write(&mut page, &[Device::new(Transport::VIRTUAL_IO_PCI, 0)]).unwrap();
    let roster = Roster::read(&page).unwrap();
    assert_eq!(roster.len(), 1);
    let mut seen = 0;
    for device in &roster {
        assert_eq!(device.transport().name(), Some("virtio-pci"));
        seen += 1;
    }
    assert_eq!(seen, 1);
    assert_eq!(roster.count_by_transport(Transport::VIRTUAL_IO_PCI), 1);
}
