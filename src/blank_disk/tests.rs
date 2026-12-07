//! Tests of the blank disk's layout.

use super::*;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`] covers them and the crate's does not. A partitioner
    /// and the host check built a release apart must still agree on every block, so a change to any
    /// of them is a new version of the interface, and it fails here first.
    crate::blank_disk::INTERFACE_ID => 16,
    crate::blank_disk::VERSION => 1,
    crate::blank_disk::DISK_BLOCKS => 131_072,
    crate::blank_disk::LOGICAL_BLOCK_BYTES => 512,
    crate::blank_disk::EFI_SYSTEM_PARTITION => (2048, 10239),
    crate::blank_disk::LINUX => (10240, 30719),
    crate::blank_disk::DATA => (30720, 129_023),
    crate::blank_disk::PARTITIONS => 3,
    crate::blank_disk::MADE_NAME => "made-on-target",
    crate::blank_disk::MADE_BODY => b"CRK57: this filesystem was created on the target\n",
}

/// **The partition names are pinned**, in order: each is written into its entry on the disk.
#[test]
fn the_partition_names_are_pinned() {
    assert_eq!(NAMES, ["boot", "root", "data"]);
}

/// **The partitions lie in order, apart, on 1 MiB boundaries, and inside the part of the disk a
/// partition table leaves usable**: after the primary header and its 32 blocks of entries at the
/// front, and before the 33 blocks the backup copy takes at the end. The data partition holds
/// whole 4,096-byte blocks. A layout that broke one of these would be refused by the partitioner
/// or misread by the filesystem maker on the target, long after the change that broke it.
#[test]
fn the_partitions_fit_the_disk_in_order() {
    let partitions = [EFI_SYSTEM_PARTITION, LINUX, DATA];
    assert_eq!(partitions.len(), PARTITIONS);
    let first_usable = 2 + 32;
    let last_usable = DISK_BLOCKS - 1 - 33;
    let mut previous_last = first_usable - 1;
    for (first, last) in partitions {
        assert!(
            first > previous_last,
            "{first} overlaps the partition before it"
        );
        assert!(first <= last);
        assert_eq!(first % 2048, 0, "{first} is not on a 1 MiB boundary");
        previous_last = last;
    }
    assert!(previous_last <= last_usable);
    let per_filesystem_block = 4096 / LOGICAL_BLOCK_BYTES;
    assert_eq!(DATA.0 % per_filesystem_block, 0);
    assert_eq!((DATA.1 - DATA.0 + 1) % per_filesystem_block, 0);
}
