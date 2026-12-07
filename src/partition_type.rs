//! **The partition types a Moho system writes to a disk.**
//!
//! An entry in a disk's partition table names the kind of partition with a type Globally Unique
//! Identifier (GUID). These two belong to the Moho system, not to any one kernel:
//! the data partition and the boot slot. Any kernel that speaks this binary interface may use the
//! store or sit in a slot. Every installed disk carries them, so their values never change, and no
//! version covers them. The well-known types (the Extensible Firmware Interface (EFI) system
//! partition, Linux filesystem and the rest) belong to a partition table crate, not here.
//!
//! Each GUID is a `u128` whose hexadecimal digits read as its printed form, most significant
//! first, so `0xEC5C_C08B_D749_4434_AC38_A274_C503_85BA` is `EC5CC08B-D749-4434-AC38-A274C50385BA`.
//! The `uuid` crate's `Uuid::from_u128` builds its type from one, in a `const`. The order of the
//! bytes on the disk is the partition table's business, not this module's.
//!
//! # Examples
//!
//! ```
//! use moho_abi::partition_type::{MOHO_BOOT, MOHO_DATA};
//!
//! assert_ne!(MOHO_DATA, MOHO_BOOT);
//! // Each is a random version-4 GUID: the version digit is 4.
//! assert_eq!((MOHO_DATA >> 76) & 0xF, 4);
//! ```
//!
//! **Provisional module name.** The constants' names are ratified.

/// **A Moho data partition**, holding the system's store.
///
/// A random version-4 GUID, generated once on 2026-07-30 and fixed forever. It has to be random:
/// a type GUID's whole job is to not collide with anybody else's, and there is no registry to
/// ask. **Never change this value.** A disk written by one release and read by another has only
/// this number to agree on, and recovering the data from a dead board depends on `sgdisk -p` five
/// years from now still showing it.
pub const MOHO_DATA: u128 = 0xEC5C_C08B_D749_4434_AC38_A274_C503_85BA;

/// **A Moho boot slot**, holding one copy of the image the firmware's chooser starts (one slot of
/// an A/B install).
///
/// A random version-4 GUID generated on 2026-09-21 and fixed. **Never change this value**, for
/// [`MOHO_DATA`]'s reason. Unified Extensible Firmware Interface (UEFI) 2.11 5.3.3 reserves
/// attribute bits 48 to 63 for "GUID specific use": *"Only the owner of the `PartitionTypeGUID` is
/// allowed to modify these bits"*. They carry a boot slot's priority, tries and confirmed flag, and
/// are this system's because this GUID is, which is why a boot slot is a partition and not a file.
pub const MOHO_BOOT: u128 = 0x1163_1EE3_E18F_4AFC_9D7F_1715_7263_5629;
