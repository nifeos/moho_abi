//! **The blank test disk**: the layout a disk partitioner writes onto a disk that arrives as zeros
//! with no partition table, the file a filesystem maker then creates on its data partition, and
//! the check that reads both back. The partitioner, the filesystem maker and the host that checks
//! the disk after the run all read these constants, so the three agree on every block and byte.
//!
//! The partitions are given as their first and last logical block, inclusive, in blocks of
//! [`LOGICAL_BLOCK_BYTES`]. Each starts on a 2,048-block (1 MiB) boundary.
//!
//! # Identity
//!
//! The layout is its own interface inside this crate: [`INTERFACE_ID`] 16 and [`VERSION`] 1 name
//! it in a program's `INTERFACES` note. The crate's own [`VERSION`](crate::VERSION) does not cover
//! this module, and a change here moves this module's [`VERSION`] and not the crate's.
//!
//! # Examples
//!
//! ```
//! use moho_abi::blank_disk::{DATA, DISK_BLOCKS, LOGICAL_BLOCK_BYTES, NAMES, PARTITIONS};
//!
//! // Three partitions, named in order, the data partition last and inside the disk.
//! assert_eq!(NAMES.len(), PARTITIONS);
//! assert_eq!(NAMES[PARTITIONS - 1], "data");
//! assert!(DATA.1 < DISK_BLOCKS);
//! // The disk is 64 MiB.
//! assert_eq!(DISK_BLOCKS * LOGICAL_BLOCK_BYTES, 64 << 20);
//! ```
//!
//! **Provisional name**, as are the module's constants.

/// The version of the blank disk's layout, 1. A change an older reader would misread raises it.
pub const VERSION: u32 = 1;

/// This interface's identity in a program's `INTERFACES` note: 16, naming the blank disk's layout.
/// The number is this interface's for good: no other interface takes it, and a layout change is a
/// new version, never a new number. A program declares the pair of this id and [`VERSION`].
pub const INTERFACE_ID: u64 = 16;

/// The disk's size in logical blocks: 64 MiB.
pub const DISK_BLOCKS: u64 = 131_072;

/// The logical block size the partition table counts in, in bytes. It equals the block device
/// protocol's logical block size, which the partitioner reads and writes in.
pub const LOGICAL_BLOCK_BYTES: u64 = 512;

/// The Extensible Firmware Interface system partition: first and last logical block, inclusive.
/// Left unformatted.
pub const EFI_SYSTEM_PARTITION: (u64, u64) = (2048, 10239);

/// The Linux filesystem partition, left unformatted.
pub const LINUX: (u64, u64) = (10240, 30719);

/// The data partition, which the filesystem maker formats. Its start and length are whole
/// 4,096-byte blocks, the block size of the filesystem the maker writes.
pub const DATA: (u64, u64) = (30720, 129_023);

/// How many partitions the table carries.
pub const PARTITIONS: usize = 3;

/// The name written into each partition entry, in order.
pub const NAMES: [&str; PARTITIONS] = ["boot", "root", "data"];

/// The file the filesystem maker creates on the new filesystem, which the host reads back.
pub const MADE_NAME: &str = "made-on-target";

/// What [`MADE_NAME`] holds, checked byte for byte on the host after the run.
pub const MADE_BODY: &[u8] = b"CRK57: this filesystem was created on the target\n";

#[cfg(test)]
pub(crate) mod tests;
