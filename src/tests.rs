use super::Error;
use memory_address_kinds::VirtualCpuAddress;

mod version_table;

/// **A firmware's refusal reaches the caller as the reason it is**. No QEMU machine this tree boots can be made to refuse a
/// reset (`virt` always has PSCI and SRST, and `q35` resets or exits), so the mapping is pinned
/// here: each firmware code to its reason, and each reason back through the answer a caller
/// reads.
#[test]
fn a_reset_refusal_maps_to_its_reason_and_survives_the_wire() {
    use crate::reboot::{
        NO_RESET_MECHANISM, RESET_DENIED, RESET_DID_NOT_HAPPEN, RESET_NOT_SUPPORTED, from_psci,
        from_sbi,
    };
    assert_eq!(from_psci(-1), RESET_NOT_SUPPORTED);
    assert_eq!(from_psci(-3), RESET_DENIED);
    assert_eq!(from_psci(-2), RESET_DID_NOT_HAPPEN);
    assert_eq!(from_psci(0), RESET_DID_NOT_HAPPEN);
    assert_eq!(from_sbi(-2), RESET_NOT_SUPPORTED);
    assert_eq!(from_sbi(-4), RESET_DENIED);
    assert_eq!(from_sbi(-1), RESET_DID_NOT_HAPPEN);
    let all = [
        NO_RESET_MECHANISM,
        RESET_NOT_SUPPORTED,
        RESET_DENIED,
        RESET_DID_NOT_HAPPEN,
    ];
    for (i, reason) in all.iter().enumerate() {
        let answer = crate::system_call::reboot::reboot(1).answer([0, *reason, 0, 0, 0, 0]);
        assert_eq!(answer, Ok([0, *reason]), "{reason}");
        assert!(!all[i + 1..].contains(reason), "{reason} is listed twice");
    }
}

/// `usage::is_known` is the kernel's answer to "is this a record I serve": exactly the seven
/// numbered `SIZE_PAGES..=CHILDREN`, and nothing past the last.
#[test]
fn usage_records_known_are_exactly_the_seven() {
    use crate::usage;
    for r in [
        usage::SIZE_PAGES,
        usage::COMMITTED,
        usage::FRAMES,
        usage::RENDEZVOUS,
        usage::ADDRESS_SPACES,
        usage::THREADS,
        usage::CHILDREN,
    ] {
        assert!(usage::is_known(r), "record {r}");
    }
    assert!(!usage::is_known(usage::CHILDREN + 1));
    assert!(!usage::is_known(u64::MAX));
}

/// Every variant round-trips through `TryFrom<i64>`. The enum's `#[repr(i64)]` discriminants and
/// `try_from`'s match arms are two lists that must agree, and this crate is the one place a
/// drift between them would not be a compile error: add a variant, forget the match arm, and
/// userspace decodes a real kernel error as no error at all. (The new variant must be added to `ALL`
/// for this to guard it; that edit is at least in the same file.)
#[test]
fn every_error_round_trips_through_try_from() {
    const ALL: &[Error] = &[
        Error::NoSuchSlot,
        Error::WrongObject,
        Error::NotPermitted,
        Error::BadPointer,
        Error::BadMethod,
        Error::BadSystemCall,
        Error::OutOfMemory,
        Error::DeviceRefused,
        Error::StillAlive,
        Error::NotSupervised,
        Error::Gone,
        Error::InvalidArgument,
        Error::WrongState,
        Error::TableFull,
        Error::SystemTableFull,
        Error::SlotOccupied,
    ];
    for &e in ALL {
        assert_eq!(Error::try_from(e as i64), Ok(e));
    }
}

/// Success values and out-of-range negatives are not errors. `>= 0` is a result by the ABI's
/// own rule, and an unknown negative must surface as "not an error I know", handing the word back
/// unchanged, rather than being silently mapped onto the nearest variant.
#[test]
fn non_errors_hand_the_word_back() {
    for word in [0, 1, 4096, -21, -99, i64::MIN, i64::MAX] {
        assert_eq!(Error::try_from(word), Err(word));
    }
}

/// The rights words are an ABI, not an implementation detail: the kernel tests them with `&`
/// and userspace builds masks with `|`, so each must be a distinct single bit, and the exact
/// values are load-bearing on both sides of the system call boundary. A mutation run
/// showed nothing pinned them (`1 << 1` could become `1 >> 1`, which is zero, and `WRITE` would
/// silently mean nothing). A test that enumerates is a claim about a set, so a new right joins
/// this list in the change that defines it.
#[test]
fn rights_are_distinct_single_bits() {
    use super::rights::{BIND, ENUMERATE, GRANT, READ, WRITE};
    assert_eq!([READ, WRITE, GRANT, ENUMERATE, BIND], [1, 2, 4, 8, 16]);
}

/// **`ALL` is every right and `SPEND_ONLY` is every right but `GRANT`**, as numbers. The kernel's
/// compile-time twin check runs only in a kernel build, so on the host nothing else would see a
/// budget minted with a right missing, or a leaf's budget that could still lend.
#[test]
fn all_is_every_right_and_spend_only_lacks_grant_alone() {
    use super::rights::{ALL, SPEND_ONLY};
    assert_eq!(ALL, 0b1_1111);
    assert_eq!(SPEND_ONLY, 0b1_1011);
}

/// The fault-rendezvous slot is a valid slot index. Its value is `CAPABILITY_TABLE_SLOTS - 1` by
/// definition; what can actually be wrong (and what a mutant made wrong invisibly) is the
/// arithmetic putting it outside the capability table, where `CAPABILITY_INSERT` would refuse it and every
/// supervised spawn would fail.
#[test]
// Asserting on constants is this test's entire purpose: the constant is the thing a mutant
// rewrites, and the assertion is what notices.
#[allow(clippy::assertions_on_constants)]
fn the_fault_slot_is_inside_the_capability_table() {
    assert!(super::fault::FAULT_RENDEZVOUS_SLOT < super::CAPABILITY_TABLE_SLOTS);
    assert_eq!(
        super::fault::FAULT_RENDEZVOUS_SLOT,
        super::CAPABILITY_TABLE_SLOTS - 1
    );
}

/// **The address wait call admits exactly one flags word**: private and 32-bit. Every other size,
/// and the shared form, is refused.
#[test]
fn the_address_wait_admits_only_a_private_32_bit_word() {
    use crate::address_wait::{
        PRIVATE, WIDTH_8_BITS, WIDTH_16_BITS, WIDTH_32_BITS, WIDTH_64_BITS, is_admitted,
    };
    assert!(is_admitted(PRIVATE | WIDTH_32_BITS));
    assert!(!is_admitted(WIDTH_32_BITS));
    for size in [WIDTH_8_BITS, WIDTH_16_BITS, WIDTH_64_BITS] {
        assert!(!is_admitted(PRIVATE | size));
    }
}

/// **The JH7110's line status register is at 0x14, read 32 bits wide**. Every
/// QEMU machine this tree boots has byte registers, so no emulator run can tell a driver that
/// honors the shape from one that assumes QEMU's: radon's console did the second and waited
/// forever on the line status register at 0x05. This pins the board's offsets through the word the kernel sends, and
/// that the zero word aarch64 and `x86_64` send is byte access.
#[test]
fn the_jh7110_shape_survives_the_start_word_and_puts_lsr_at_0x14() {
    use crate::uart::RegisterShape;
    const LSR: u64 = 5;
    let board = RegisterShape::from_word(RegisterShape::new(2, 4).to_word());
    assert_eq!(board, RegisterShape::new(2, 4));
    assert_eq!(board.offset(LSR), 0x14);
    assert!(board.is_word_access());
    let qemu = RegisterShape::from_word(0);
    assert_eq!(qemu, RegisterShape::BYTES);
    assert_eq!(qemu.offset(LSR), 0x05);
    assert!(!qemu.is_word_access());
    // A stated 4-byte width at byte stride stays byte access: a 32-bit load at LSR's 0x05 is
    // unaligned and traps, which is why the kernel's driver has the same guard.
    assert!(!RegisterShape::new(0, 4).is_word_access());
}

/// A retired number stays reserved and is never reused. Each row is a module, a method name and
/// the number that was served; the live numbers of that module must not include the number under
/// another name. Removing a number that no kernel serves is not done, so a row also stays
/// pinned in the list below.
#[test]
fn reserved_numbers_are_never_reused() {
    // (module, retired name, retired number, the live numbers of the same module)
    let reserved: &[(&str, &str, u64, &[u64])] = &[
        // No live method of a console exists; the module holds only the reserved number.
        ("console", "WRITE", crate::console::WRITE, &[]),
    ];
    for (module, name, number, live) in reserved {
        assert_eq!(
            *number, 0,
            "{module}::{name} keeps the number it was served under"
        );
        assert!(
            !live.contains(number),
            "{module}::{name} is reserved, so no live method takes {number}"
        );
    }
}

/// A retired error code is never reused. The codes no kernel answers any more either decode to
/// a variant kept as reserved, which holds its number, or, for a variant that left [`Error`], do
/// not decode at all, so a later code cannot take one.
#[test]
fn reserved_error_codes_are_never_reused() {
    // Kept as reserved variants: an undefined method, value or system call faults instead.
    for (error, code) in [(Error::BadMethod, -5), (Error::BadSystemCall, -6)] {
        assert_eq!(
            error as i64, code,
            "{error:?} keeps the code it was answered under"
        );
    }
    // Left `Error`: the reboot object's four reasons, which its answer carries in word 1.
    for code in -15..=-12 {
        assert_eq!(Error::try_from(code), Err(code), "{code} is reserved");
    }
}

/// **The partition types are pinned as literals, and each is a random version-4 GUID.** Every
/// installed disk carries them, so no version may move them. They are `u128`, which the scan of
/// public numbers does not read and the version table does not hold, because no version covers
/// them: this test is their only pin, and a new constant of `partition_type` joins it in the change
/// that defines it.
#[test]
fn the_partition_types_are_pinned_and_random() {
    use crate::partition_type::{MOHO_BOOT, MOHO_DATA};
    assert_eq!(MOHO_DATA, 0xEC5C_C08B_D749_4434_AC38_A274_C503_85BA);
    assert_eq!(MOHO_BOOT, 0x1163_1EE3_E18F_4AFC_9D7F_1715_7263_5629);
    for guid in [MOHO_DATA, MOHO_BOOT] {
        // The version digit is 4 and the variant's top two bits are 10 (RFC 9562 section 4).
        assert_eq!((guid >> 76) & 0xF, 4);
        assert_eq!((guid >> 62) & 0b11, 0b10);
    }
    assert_ne!(MOHO_DATA, MOHO_BOOT);
}

/// A retired interface id is never reused. Id 2 named the user address-space layout, which
/// [`layout`](crate::layout) now holds under [`INTERFACE_ID`](crate::INTERFACE_ID) 1, so a program
/// that still declares id 2 names an interface no kernel serves.
#[test]
#[allow(clippy::assertions_on_constants)]
fn retired_interface_ids_are_never_reused() {
    const RETIRED: &[u64] = &[2];
    for &(module, id) in INTERFACE_IDS {
        assert!(
            !RETIRED.contains(&id),
            "{module}: a retired interface id is never reused"
        );
    }
}

/// The modules that are contracts folded into this crate: each keeps its own `INTERFACE_ID` and
/// `VERSION`, pins its numbers in its own `tests.rs` and nowhere else, and stays out of the version
/// table, which covers only the system call surface and [`layout`](crate::layout). A module that
/// declares an `INTERFACE_ID` and is missing here fails `every_public_number_is_pinned`.
const CONTRACT_MODULES: &[&str] = &[
    "audio_output",
    "blank_disk",
    "block",
    "block_roster",
    "byte_sink",
    #[cfg(feature = "domain_name_resolution")]
    "capability_manifest_note",
    #[cfg(target_has_atomic = "64")]
    "clock",
    "compositor",
    "counter_frequency",
    #[cfg(target_has_atomic = "64")]
    "current_cpu",
    #[cfg(feature = "domain_name_resolution")]
    "domain_name_resolution",
    "entropy",
    "environment",
    "file_system",
    "grant",
    "graphics",
    "interfaces_note",
    "jh7110_clock_and_reset",
    #[cfg(all(target_has_atomic = "64", target_pointer_width = "64"))]
    "machine_statistics",
    "program_argument",
    "program_start",
    "socket",
    "terminal",
    "universal_serial_bus_transfer",
];

/// The submodules of a contract module that live in files of their own, `src/<module>/<name>.rs`,
/// each declared in the module's file as `pub mod <name>;`. The scan reads each as a module of the
/// contract, `<module>::<name>`, and its pins sit in the contract's own `tests.rs`.
const CONTRACT_SUBMODULES: &[(&str, &[&str])] = &[
    (
        "file_system",
        &[
            "directory",
            "directory_entry",
            "extended_attribute",
            "verb",
            "volume_statistics",
        ],
    ),
    ("machine_statistics", &["word"]),
];

/// Every interface this crate holds, by module, with its id: the system call surface first, then
/// each contract module.
const INTERFACE_IDS: &[(&str, u64)] = &[
    ("", crate::INTERFACE_ID),
    ("audio_output", crate::audio_output::INTERFACE_ID),
    ("blank_disk", crate::blank_disk::INTERFACE_ID),
    ("block", crate::block::INTERFACE_ID),
    ("block_roster", crate::block_roster::INTERFACE_ID),
    ("byte_sink", crate::byte_sink::INTERFACE_ID),
    #[cfg(feature = "domain_name_resolution")]
    (
        "capability_manifest_note",
        crate::capability_manifest_note::INTERFACE_ID,
    ),
    #[cfg(target_has_atomic = "64")]
    ("clock", crate::clock::INTERFACE_ID),
    ("compositor", crate::compositor::INTERFACE_ID),
    ("counter_frequency", crate::counter_frequency::INTERFACE_ID),
    #[cfg(target_has_atomic = "64")]
    ("current_cpu", crate::current_cpu::INTERFACE_ID),
    #[cfg(feature = "domain_name_resolution")]
    (
        "domain_name_resolution",
        crate::domain_name_resolution::INTERFACE_ID,
    ),
    ("entropy", crate::entropy::INTERFACE_ID),
    ("environment", crate::environment::INTERFACE_ID),
    ("file_system", crate::file_system::INTERFACE_ID),
    ("grant", crate::grant::INTERFACE_ID),
    ("graphics", crate::graphics::INTERFACE_ID),
    ("interfaces_note", crate::interfaces_note::INTERFACE_ID),
    (
        "jh7110_clock_and_reset",
        crate::jh7110_clock_and_reset::INTERFACE_ID,
    ),
    #[cfg(all(target_has_atomic = "64", target_pointer_width = "64"))]
    (
        "machine_statistics",
        crate::machine_statistics::INTERFACE_ID,
    ),
    ("program_argument", crate::program_argument::INTERFACE_ID),
    ("program_start", crate::program_start::INTERFACE_ID),
    ("socket", crate::socket::INTERFACE_ID),
    ("terminal", crate::terminal::INTERFACE_ID),
    (
        "universal_serial_bus_transfer",
        crate::universal_serial_bus_transfer::INTERFACE_ID,
    ),
];

/// **Every interface this crate holds has an id of its own**, and every contract module is listed
/// with its id, so a program's `INTERFACES` note never names two interfaces with one number.
#[test]
fn every_interface_id_is_distinct() {
    for (index, &(module, id)) in INTERFACE_IDS.iter().enumerate() {
        for &(other, other_id) in &INTERFACE_IDS[index + 1..] {
            assert_ne!(id, other_id, "{module} and {other} share an interface id");
        }
    }
    for module in CONTRACT_MODULES {
        assert!(
            INTERFACE_IDS.iter().any(|&(listed, _)| listed == *module),
            "{module} is a contract module with no entry in INTERFACE_IDS"
        );
    }
}

macro_rules! pinned {
    ($($path:path => $expected:expr,)*) => {
        $(assert_eq!($path, $expected, stringify!($path));)*
    };
}

/// **Every public number the system call surface spells is pinned as a literal**. A program built against one generation of
/// this crate carries these numbers in its binary, so a renumber is a break that bumps
/// [`VERSION_BREAKING`](crate::VERSION_BREAKING). Changing a line below is the deliberate act a renumber
/// should be: skipping it fails CI, and changing it without bumping the version is what
/// a check that format values move with their constants catches.
///
/// A new public number joins this list in the change that defines it. The list is exhaustive
/// over every `pub const` of type `u64`, `u32` or `u16` in this crate's modules; the enums and
/// the object modules that are types rather than numbers are pinned beside them
/// (`every_error_is_pinned_to_its_number`, `cycle_counter`'s own tests).
#[test]
fn the_system_call_numbers_and_the_first_object_modules_are_pinned() {
    assert_eq!(crate::VERSION, 0x0002_0000);
    assert_eq!(crate::VERSION_BREAKING, 2);
    assert_eq!(crate::VERSION_ADDITIONS, 0);
    pinned! {
        crate::SYSTEM_CALL_EXIT => 0,
        crate::SYSTEM_CALL_YIELD => 1,
        crate::SYSTEM_CALL_INVOKE => 2,
        crate::SYSTEM_CALL_CAPABILITY_DELETE => 3,
        crate::SYSTEM_CALL_EXIT_THREAD => 4,
        crate::CAPABILITY_TABLE_SLOTS => 64,
        crate::INTERFACE_ID => 1,
        crate::address_space::MAP_INTO => 0x0200,
        crate::address_space::MAP_READ_ONLY => 0,
        crate::address_space::MAP_READ_WRITE => 1,
        crate::address_space::MAP_CODE => 2,
        crate::address_space::LIST => 0x0201,
        crate::address_space::UNMAPPED_GAP => 3,
        crate::address_space::UNMAP => 0x0202,
        crate::address_space::ADDRESS_WAIT => 0x0203,
        crate::address_space::ADDRESS_WAKE => 0x0204,
        crate::console::WRITE => 0,
        crate::fault::FAULT_RENDEZVOUS_SLOT => 63,
        crate::fault::EVENT_FAULT => 1,
        crate::fault::EVENT_EXIT => 2,
        crate::fault::EVENT_ARGUMENT => 3,
        crate::fault::ARGUMENT_METHOD_MASK => 0xFFFF,
        crate::fault::ARGUMENT_SYSTEM_CALL_SHIFT => 16,
        crate::fault::ARGUMENT_SYSTEM_CALL_MASK => 0xFF,
        crate::fault::ARGUMENT_WORDS_SHIFT => 24,
        crate::fault::ARGUMENT_WORDS_MASK => 0x3F,
        crate::address_wait::WIDTH_8_BITS => 0,
        crate::address_wait::WIDTH_16_BITS => 1,
        crate::address_wait::WIDTH_32_BITS => 2,
        crate::address_wait::WIDTH_64_BITS => 3,
        crate::address_wait::WIDTH_MASK => 3,
        crate::address_wait::PRIVATE => 128,
        crate::interrupt::WAIT => 0x0A00,
        crate::interrupt::ACKNOWLEDGE => 0x0A01,
        crate::memory_region::MAP => 0x0700,
        crate::memory_region::RETYPE => 0x0701,
        crate::memory_region::RETYPE_OBJECT => 0x0702,
        crate::memory_region::SPLIT => 0x0703,
        crate::memory_region::DESTROY => 0x0704,
        crate::memory_region::USAGE => 0x0705,
        crate::memory_region::DESTROY_SUBTREE => 0x0706,
    }
}

/// The next third of the list above.
#[test]
fn the_middle_object_modules_are_pinned() {
    pinned! {
        crate::notification::SIGNAL => 0x0400,
        crate::notification::WAIT => 0x0401,
        crate::notification::POLL => 0x0402,
        crate::notification::BIND => 0x0403,
        crate::notification::BOUND => 2,
        crate::object_type::RENDEZVOUS => 1,
        crate::object_type::ADDRESS_SPACE => 2,
        crate::object_type::THREAD_CONTROL_BLOCK => 3,
        crate::object_type::NOTIFICATION => 4,
        crate::object_type::TIMER => 5,
        crate::object_type::PROCESS => 6,
        crate::page_frame::MAP => 0x0800,
        crate::page_frame::REVOKE => 0x0801,
        crate::page_frame::SLICE => 0x0802,
        crate::port_range::REVOKE => 0x0C01,
        crate::process::DESTROY => 0x0600,
        crate::process::CAPABILITY_INSERT => 0x0601,
        crate::reboot::REBOOT => 0x0D00,
        crate::reboot::NO_RESET_MECHANISM => 1,
        crate::reboot::RESET_NOT_SUPPORTED => 2,
        crate::reboot::RESET_DENIED => 3,
        crate::reboot::RESET_DID_NOT_HAPPEN => 4,
        crate::rendezvous::SEND => 0x0100,
        crate::rendezvous::RECEIVE => 0x0101,
        crate::rendezvous::SEND_CAPABILITY => 0x0102,
        crate::rendezvous::RECEIVE_CAPABILITY => 0x0103,
        crate::rendezvous::CALL => 0x0104,
        crate::rendezvous::REAP => 0x0105,
        crate::rendezvous::SURVEY => 0x0106,
        crate::rendezvous::BADGE => 0x0107,
        crate::rendezvous::NO_CAPABILITY => 0xFFFF_FFFF_FFFF_FFFF,
        crate::rendezvous::REPLY_DELIVERED => 1,
        crate::reply::REPLY => 0x0900,
        crate::reply::REPLY_CAPABILITY => 0x0901,
        crate::rights::READ => 1,
        crate::rights::WRITE => 2,
        crate::rights::GRANT => 4,
    }
}

/// The next third of the list above.
#[test]
fn the_last_object_modules_are_pinned() {
    pinned! {
        crate::rights::ENUMERATE => 8,
        crate::rights::BIND => 16,
        crate::rights::ALL => 31,
        crate::rights::SPEND_ONLY => 27,
        crate::survey::DONE => 0,
        crate::survey::READY => 1,
        crate::survey::RUNNING => 2,
        crate::survey::BLOCKED => 3,
        crate::survey::DEAD => 4,
        crate::survey::record::STATE => 0,
        crate::survey::record::PLACEMENT => 1,
        crate::survey::record::NO_CPU => 0xFFFF_FFFF_FFFF_FFFF,
        crate::survey::record::CPU_TIME => 2,
        crate::survey::record::PROCESS => 3,
        crate::thread_control_block::CONFIGURE => 0x0300,
        crate::thread_control_block::CAPABILITY_INSERT => 0x0301,
        crate::thread_control_block::START => 0x0302,
        crate::thread_control_block::SET_THREAD_POINTER => 0x0303,
        crate::thread_control_block::SUSPEND => 0x0304,
        crate::thread_control_block::RESUME => 0x0305,
        crate::timer::ARM => 0x0500,
        crate::timer::CANCEL => 0x0501,
        crate::usage::SIZE_PAGES => 0,
        crate::usage::COMMITTED => 1,
        crate::usage::FRAMES => 2,
        crate::usage::RENDEZVOUS => 3,
        crate::usage::ADDRESS_SPACES => 4,
        crate::usage::THREADS => 5,
        crate::usage::CHILDREN => 6,
        crate::virtual_io::READ_REGISTER => 0x0B00,
        crate::virtual_io::WRITE_REGISTER => 0x0B01,
        crate::virtual_io::SETUP_QUEUE => 0x0B02,
        crate::virtual_io::NOTIFY => 0x0B03,
        crate::virtual_io::DIRECT_MEMORY_ACCESS_REGION_BASE_PHYSICAL_ADDRESS_WORD_OFFSET => 4088,
        crate::virtual_io::QUEUE_ENTRIES => 8,
        crate::virtual_io::DESCRIPTOR_TABLE_OFFSET_BYTES => 0x000,
        crate::virtual_io::AVAILABLE_RING_OFFSET_BYTES => 0x080,
        crate::virtual_io::USED_RING_OFFSET_BYTES => 0x100,
        crate::virtual_io::RINGS_END_OFFSET_BYTES => 0x146,
        crate::virtual_io::RING_BLOCK_BYTES => 0x200,
    }
}

/// **The message contracts' operation sits in bits 63 to 56.** Pinned by `assert_eq!` and not in a
/// pinned list, because the version table reads those lists as the kernel interface, and this
/// crate's `VERSION` does not cover the shift. Each contract module that puts its operation there
/// pins it again in its own identity, because its `VERSION` does cover it.
#[test]
fn the_message_contracts_share_one_operation_shift() {
    assert_eq!(crate::OPERATION_SHIFT, 56);
}

/// **Every error code is pinned to its number**, and the decode agrees. A program matches these
/// negative values after every system call, so a renumber is an ABI break.
#[test]
fn every_error_is_pinned_to_its_number() {
    let all = [
        (Error::NoSuchSlot, -1),
        (Error::WrongObject, -2),
        (Error::NotPermitted, -3),
        (Error::BadPointer, -4),
        (Error::BadMethod, -5),
        (Error::BadSystemCall, -6),
        (Error::OutOfMemory, -7),
        (Error::DeviceRefused, -8),
        (Error::StillAlive, -9),
        (Error::NotSupervised, -10),
        (Error::Gone, -11),
        (Error::InvalidArgument, -16),
        (Error::WrongState, -17),
        (Error::TableFull, -18),
        (Error::SystemTableFull, -19),
        (Error::SlotOccupied, -20),
    ];
    for (error, number) in all {
        assert_eq!(error as i64, number, "{error:?}");
        assert_eq!(Error::try_from(number), Ok(error), "{error:?}");
    }
}

/// **Every number of the user address-space layout is pinned as a literal**, and every band by
/// its two ends. A program carries these in its binary, so a band, a page size or a fixed address
/// that moves bumps [`VERSION_BREAKING`](crate::VERSION_BREAKING).
#[test]
fn the_layout_numbers_and_bands_are_pinned() {
    use crate::layout;
    pinned! {
        crate::layout::PAGE_BYTES => 4096,
        crate::layout::CODE_MODEL_CEILING_VIRTUAL_ADDRESS => VirtualCpuAddress::new(0x8000_0000),
        crate::layout::IMAGE_BASE_VIRTUAL_ADDRESS => VirtualCpuAddress::new(0x6000_0000),
        crate::layout::STACK_TOP_VIRTUAL_ADDRESS => VirtualCpuAddress::new(0x7FFF_0000),
        crate::layout::STACK_TOP_PAGE_VIRTUAL_ADDRESS => VirtualCpuAddress::new(0x7FFE_F000),
        crate::layout::MAXIMUM_STACK_PAGES => 4079,
        crate::layout::CURRENT_CPU_PAGE_VIRTUAL_ADDRESS => VirtualCpuAddress::new(0x7FFF_F000),
        crate::layout::STARTUP_PAGE_VIRTUAL_ADDRESS => VirtualCpuAddress::new(0x1800_0000),
        crate::layout::INITIAL_RAMDISK_VIRTUAL_ADDRESS => VirtualCpuAddress::new(0x2000_0000),
        crate::layout::INITIAL_RAMDISK_MAXIMUM_BYTES => 0x1000_0000,
    }
    let bands: [(u64, u64); 8] = [
        (0, 0x20_0000),
        (0x20_0000, 0x1000_0000),
        (0x1000_0000, 0x4000_0000),
        (0x4000_0000, 0x5000_0000),
        (0x5000_0000, 0x6000_0000),
        (0x6000_0000, 0x7F00_0000),
        (0x7F00_0000, 0x7FFF_0000),
        (0x7FFF_0000, 0x8000_0000),
    ];
    assert_eq!(layout::BANDS.len(), bands.len());
    for (&(name, band), (start, end)) in layout::BANDS.iter().zip(bands) {
        assert_eq!(
            (band.start().get(), band.end().get()),
            (start, end),
            "{name}"
        );
    }
    let reserved: [(u64, u64); 3] = [
        (0x1800_0000, 0x1800_1000),
        (0x2000_0000, 0x3000_0000),
        (0x7FFF_F000, 0x8000_0000),
    ];
    assert_eq!(layout::RESERVED_WINDOWS.len(), reserved.len());
    for (window, (start, end)) in layout::RESERVED_WINDOWS.iter().zip(reserved) {
        assert_eq!((window.start().get(), window.end().get()), (start, end));
    }
    assert_eq!(
        layout::LOW_HALF_SPLIT_SHIFTS,
        &[("aarch64", 48), ("x86_64", 47), ("riscv64", 38)]
    );
}

// The scan reads files and builds strings, which the `no_std` crate does not have.
extern crate std;

/// Every source file of the crate by module, `""` for `lib.rs`. `every_public_number_is_pinned`
/// reads them at run time, not with `include_str!`, which the orphan-source lint reads as a module
/// declaration of the same file.
const MODULES: &[&str] = &[
    "",
    "address_space",
    "address_wait",
    "audio_output",
    "blank_disk",
    "block",
    "block_roster",
    "byte_sink",
    #[cfg(feature = "domain_name_resolution")]
    "capability_manifest_note",
    #[cfg(target_has_atomic = "64")]
    "clock",
    "compositor",
    "console",
    "counter_frequency",
    #[cfg(target_has_atomic = "64")]
    "current_cpu",
    "cycle_counter",
    #[cfg(feature = "domain_name_resolution")]
    "domain_name_resolution",
    "entropy",
    "environment",
    "fault",
    "file_system",
    "grant",
    "graphics",
    "interfaces_note",
    "interrupt",
    "jh7110_clock_and_reset",
    "layout",
    #[cfg(all(target_has_atomic = "64", target_pointer_width = "64"))]
    "machine_statistics",
    "memory_region",
    "notification",
    "object_type",
    "page_frame",
    "partition_type",
    "port_range",
    "process",
    "program_argument",
    "program_start",
    "reboot",
    "rendezvous",
    "reply",
    "rights",
    "served_versions",
    "service_error",
    "socket",
    "survey",
    "system_call",
    "terminal",
    "thread_control_block",
    "timer",
    "uart",
    "universal_serial_bus_transfer",
    "usage",
    "virtual_io",
];

/// [`UNBUILT_MODULES`] names only modules this target does not build, under the condition `lib.rs`
/// declares `clock` and `current_cpu` with (64-bit atomics), `machine_statistics` with (64-bit
/// atomics and a 64-bit pointer), and `capability_manifest_note` and `domain_name_resolution`
/// with (the `domain_name_resolution` feature).
#[test]
#[cfg_attr(
    miri,
    ignore = "reads files of the repository, which Miri isolation refuses"
)]
fn an_unbuilt_module_is_not_also_counted_as_built() {
    for module in UNBUILT_MODULES {
        assert!(!MODULES.contains(module), "{module} is in both lists");
    }
    assert!(
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs"))
            .unwrap()
            .contains("#[cfg(target_has_atomic = \"64\")]\npub mod clock;"),
        "lib.rs declares clock under another condition than these lists"
    );
    assert!(
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs"))
            .unwrap()
            .contains("#[cfg(target_has_atomic = \"64\")]\npub mod current_cpu;"),
        "lib.rs declares current_cpu under another condition than these lists"
    );
    assert!(
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs"))
            .unwrap()
            .contains("#[cfg(all(target_has_atomic = \"64\", target_pointer_width = \"64\"))]\npub mod machine_statistics;"),
        "lib.rs declares machine_statistics under another condition than these lists"
    );
    assert!(
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs"))
            .unwrap()
            .contains(
                "#[cfg(feature = \"domain_name_resolution\")]\npub mod domain_name_resolution;"
            ),
        "lib.rs declares domain_name_resolution under another condition than these lists"
    );
    assert!(
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs"))
            .unwrap()
            .contains(
                "#[cfg(feature = \"domain_name_resolution\")]\npub mod capability_manifest_note;"
            ),
        "lib.rs declares capability_manifest_note under another condition than these lists"
    );
}

/// The modules whose source is in `src/` but which this target does not build, each under the
/// same condition its declaration in `lib.rs` carries: `clock` and `current_cpu` need 64-bit
/// atomics, `machine_statistics` needs 64-bit atomics and a 64-bit pointer, and
/// `capability_manifest_note` and `domain_name_resolution` need the `domain_name_resolution`
/// feature. They are left out of [`MODULES`] here, and [`every_source_file_is_counted`] accepts
/// their files instead.
const UNBUILT_MODULES: &[&str] = &[
    #[cfg(not(feature = "domain_name_resolution"))]
    "capability_manifest_note",
    #[cfg(not(target_has_atomic = "64"))]
    "clock",
    #[cfg(not(target_has_atomic = "64"))]
    "current_cpu",
    #[cfg(not(feature = "domain_name_resolution"))]
    "domain_name_resolution",
    #[cfg(not(all(target_has_atomic = "64", target_pointer_width = "64")))]
    "machine_statistics",
];

/// A contract module's public constants that hold no number of the page: a value built from the
/// module's types or from another pinned constant, or a list of the strings a field may hold. The
/// module's own tests state what each holds; `environment`'s `the_lists_hold_exactly_their_members`
/// names every member, `counter_frequency`'s `the_unknown_rate_page_reads_as_unknown` holds the
/// zero page and `a_built_page_has_its_frozen_bytes` the build target's address, `grant`'s
/// `the_bits_and_the_rights_are_pinned` each authority's bits, `blank_disk`'s
/// `the_partition_names_are_pinned` the names written into its entries, and `clock`'s
/// `the_identity_is_the_one_readers_were_built_against` gives `MAGIC_WORD`'s bytes, which differ by the target's byte order and so have no one literal.
const CONTRACT_VALUES: &[&str] = &[
    "blank_disk::NAMES",
    #[cfg(feature = "domain_name_resolution")]
    "capability_manifest_note::OwnerGrants::NONE",
    #[cfg(target_has_atomic = "64")]
    "clock::MAGIC_WORD",
    "counter_frequency::PAGE_VIRTUAL_ADDRESS",
    "counter_frequency::UNKNOWN_RATE_PAGE",
    "environment::domain::KNOWN_LOCALES",
    "environment::domain::KNOWN_TERMINAL_TYPES",
    "environment::domain::KNOWN_TIME_ZONES",
    "grant::ManifestAuthorities::ACTIVATION",
    "grant::ManifestAuthorities::ALL",
    "interfaces_note::NOTE_SECTION",
    "interfaces_note::OWNER",
    "grant::ManifestAuthorities::CATALOG",
    "grant::ManifestAuthorities::CLOCK",
    "grant::ManifestAuthorities::CONFIGURATION",
    "grant::ManifestAuthorities::DOMAIN",
    "grant::ManifestAuthorities::ENTROPY",
    "grant::ManifestAuthorities::INDEXES",
    "grant::ManifestAuthorities::INDEXES_WRITE",
    "grant::ManifestAuthorities::INSTALLER",
    "grant::ManifestAuthorities::MACHINE",
    "grant::ManifestAuthorities::NETWORK",
    "grant::ManifestAuthorities::NONE",
    "grant::NO_SHORT_OPTIONS",
    "program_argument::ArgumentPage::EMPTY",
];

/// The pins a contract module's `the_identity_is_pinned` asserts, as the compiler read them: each
/// path with the literal it holds. A pin counts only if it is here, so a pin that is commented
/// out, quoted in a string or swallowed by a macro does not.
fn contract_pins(module: &str) -> &'static [(&'static str, &'static str)] {
    match module {
        "audio_output" => crate::audio_output::tests::PINS,
        "blank_disk" => crate::blank_disk::tests::PINS,
        "block" => crate::block::tests::PINS,
        "block_roster" => crate::block_roster::tests::PINS,
        "byte_sink" => crate::byte_sink::tests::PINS,
        #[cfg(feature = "domain_name_resolution")]
        "capability_manifest_note" => crate::capability_manifest_note::tests::PINS,
        #[cfg(target_has_atomic = "64")]
        "clock" => crate::clock::tests::PINS,
        "compositor" => crate::compositor::tests::PINS,
        "counter_frequency" => crate::counter_frequency::tests::PINS,
        #[cfg(target_has_atomic = "64")]
        "current_cpu" => crate::current_cpu::tests::PINS,
        #[cfg(feature = "domain_name_resolution")]
        "domain_name_resolution" => crate::domain_name_resolution::tests::PINS,
        "entropy" => crate::entropy::tests::PINS,
        "environment" => crate::environment::tests::PINS,
        "file_system" => crate::file_system::tests::PINS,
        "grant" => crate::grant::tests::PINS,
        "graphics" => crate::graphics::tests::PINS,
        "interfaces_note" => crate::interfaces_note::tests::PINS,
        "jh7110_clock_and_reset" => crate::jh7110_clock_and_reset::tests::PINS,
        #[cfg(all(target_has_atomic = "64", target_pointer_width = "64"))]
        "machine_statistics" => crate::machine_statistics::tests::PINS,
        "program_argument" => crate::program_argument::tests::PINS,
        "program_start" => crate::program_start::tests::PINS,
        "socket" => crate::socket::tests::PINS,
        "terminal" => crate::terminal::tests::PINS,
        "universal_serial_bus_transfer" => crate::universal_serial_bus_transfer::tests::PINS,
        _ => panic!("{module} is in CONTRACT_MODULES but contract_pins does not name its pins"),
    }
}

/// **A public number nobody pinned fails here.** The lists above claim to be exhaustive; this
/// counts. It reads every source file of the crate and finds each `pub const NAME: u64`,
/// `pub const NAME: u32` and `pub const NAME: u16` (the types a number on the wire takes). Each
/// must appear in a pinned list or an `assert_eq!` of this file under its module's path, which the
/// version table reads.
///
/// A contract module pins in its own `tests.rs` instead, and there the rule is stricter. Every
/// `pub` constant or static of the module counts, whatever its type, an associated one of an
/// inherent `impl` by its type's path, unless [`CONTRACT_VALUES`] names it. Each must be among the
/// pins [`contract_pins`] returns, with a literal: a number, which may be negative or suffixed,
/// `true` or `false`, a string, a character or byte, a `*b"..."` magic, an array or a tuple of numbers, or a
/// `Kind::new(<number>)` or `Kind::from(<number>)`; no path is pinned twice. A variant of a public
/// enum opened on its own line after a column-0 integer representation counts too, as
/// `module::Kind::Variant`, and must give its value. A column-0 `pub mod <name> {` is read as a module of its own
/// ([`inline_submodules`]). What the scan cannot place fails rather than going uncounted: any other
/// inline module, a public constant in a trait or a trait's `impl`, however its header is laid out,
/// a declaration behind an attribute or a brace on its line, an `impl` header it cannot read, a name
/// declared twice, an enum variant with an explicit value outside such an enum, a variant of one
/// without its value, an integer representation laid out any other way,
/// a macro invoked or defined where an item goes, `include!` among them, and a `pub use`.
///
/// A module this target does not build, which [`UNBUILT_MODULES`] names, is not read: its pins are
/// not compiled, so there is nothing to check it against.
#[test]
#[cfg_attr(
    miri,
    ignore = "reads files of the repository, which Miri isolation refuses"
)]
fn every_public_number_is_pinned() {
    use std::format;
    use std::string::String;
    use std::vec::Vec;

    let source_directory = concat!(env!("CARGO_MANIFEST_DIR"), "/src/");
    let read = |file: &str| {
        std::fs::read_to_string(format!("{source_directory}{file}"))
            .unwrap_or_else(|e| panic!("cannot read {file}: {e}"))
    };
    let sources: Vec<(&str, String)> = MODULES
        .iter()
        .map(|&m| {
            let file = if m.is_empty() {
                String::from("lib.rs")
            } else {
                format!("{m}.rs")
            };
            (m, read(&file))
        })
        .collect();
    let surface_pins = read("tests.rs");
    every_source_file_is_counted(source_directory);
    // A module with an interface identity of its own is a contract, and pins in its own tests.
    for (module, source) in &sources {
        let contract = CONTRACT_MODULES.contains(module);
        assert!(
            module.is_empty() || contract || !source.contains("pub const INTERFACE_ID:"),
            "{module} declares an INTERFACE_ID but is not in CONTRACT_MODULES"
        );
    }

    let mut unpinned: Vec<String> = Vec::new();
    let mut seen_values: Vec<String> = Vec::new();
    let mut counted = 0;
    for (module, source) in &sources {
        if CONTRACT_MODULES.contains(module) {
            let pins = contract_pins(module);
            for (at, (pin, _)) in pins.iter().enumerate() {
                assert!(
                    pins[..at].iter().all(|(earlier, _)| earlier != pin),
                    "{pin} is pinned twice"
                );
            }
            // An inline submodule's numbers belong to the contract and pin in its tests.
            let (outside, submodules) = inline_submodules(source);
            let mut scanned = std::vec![(String::from(*module), outside)];
            for (submodule, body) in submodules {
                scanned.push((format!("{module}::{submodule}"), body));
            }
            // A submodule in a file of its own is read the same way, under its own path.
            scanned.extend(submodule_scans(module, &read));
            let constants = scanned
                .iter()
                .flat_map(|(path, text)| contract_constants(path, text));
            for path in constants {
                if CONTRACT_VALUES.contains(&path.as_str()) {
                    seen_values.push(path);
                    continue;
                }
                counted += 1;
                let pinned = pins.iter().any(|&(pin, value)| {
                    pin.strip_prefix("crate::") == Some(path.as_str()) && is_literal(value)
                });
                if !pinned {
                    unpinned.push(path);
                }
            }
            continue;
        }
        for name in source.lines().filter_map(surface_number) {
            counted += 1;
            let direct = if module.is_empty() {
                format!("crate::{name} =>")
            } else {
                format!("crate::{module}::{name} =>")
            };
            let nested = format!("crate::{module}::record::{name} =>");
            // A root number outside the kernel interface's table, the crate's own `VERSION` and
            // the contracts' `OPERATION_SHIFT`, is pinned by `assert_eq!(crate::NAME, ..)`.
            let version = module.is_empty() && surface_pins.contains(&format!("crate::{name}, "));
            if !(surface_pins.contains(&direct) || surface_pins.contains(&nested) || version) {
                unpinned.push(format!("{module}::{name}"));
            }
        }
    }
    for value in CONTRACT_VALUES {
        assert!(
            seen_values.iter().any(|seen| seen == value),
            "CONTRACT_VALUES names {value}, which no contract module declares"
        );
    }
    // The clock's 24 numbers, the current-CPU page's 5, the machine statistics page's 19, the
    // name resolution contract's 40 and the manifest note's 23 are read only where those modules
    // are built.
    let mut floor = 276;
    if cfg!(feature = "domain_name_resolution") {
        floor += 40 + 23;
    }
    if cfg!(target_has_atomic = "64") {
        floor += 24 + 5;
    }
    if cfg!(all(target_has_atomic = "64", target_pointer_width = "64")) {
        floor += 19;
    }
    assert!(counted >= floor, "the scan found only {counted} numbers");
    assert!(
        unpinned.is_empty(),
        "public numbers with no pinned line: {unpinned:?}"
    );
}

/// A source file the scan does not read would hide its numbers: every top-level file or directory
/// is a module of [`MODULES`], one of [`UNBUILT_MODULES`] or the crate's tests, and a module's
/// directory holds only its `tests.rs`, `verification.rs` and `interleavings.rs`, each declared
/// under `cfg(test)`, `cfg(kani)` or `cfg(all(test, loom))`, so it is never built into the crate.
fn every_source_file_is_counted(source_directory: &str) {
    for entry in std::fs::read_dir(source_directory).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if entry.file_type().unwrap().is_dir() {
            if name == "tests" {
                continue;
            }
            assert!(
                MODULES.contains(&name.as_str()) || UNBUILT_MODULES.contains(&name.as_str()),
                "{name}/ is not a module of MODULES, so its numbers are not counted"
            );
            let module_source =
                std::fs::read_to_string(std::format!("{source_directory}{name}.rs")).unwrap();
            for inner in std::fs::read_dir(entry.path()).unwrap() {
                let inner = inner.unwrap();
                let is_directory = inner.file_type().unwrap().is_dir();
                let inner = inner.file_name().into_string().unwrap();
                let stem = inner.trim_end_matches(".rs");
                if submodule_files(&name).contains(&stem) {
                    // A submodule of its own: a `pub mod <name>;` of the module's file, whose
                    // directory holds only the three files below.
                    let declared = module_source
                        .lines()
                        .any(|line| line == std::format!("pub mod {stem};"));
                    assert!(
                        declared,
                        "{name}/{inner} is read only if {name}.rs declares `pub mod {stem};`"
                    );
                    if is_directory {
                        every_submodule_file_is_counted(source_directory, &name, stem);
                    }
                    continue;
                }
                let condition = match inner.as_str() {
                    "tests.rs" => "#[cfg(test)]",
                    "verification.rs" => "#[cfg(kani)]",
                    "interleavings.rs" => "#[cfg(all(test, loom))]",
                    _ => panic!("{name}/{inner} is not read, so its numbers are not counted"),
                };
                let stem = inner.trim_end_matches(".rs");
                let declared = module_source
                    .lines()
                    .zip(module_source.lines().skip(1))
                    .any(|(attribute, item)| {
                        attribute == condition && item.ends_with(&std::format!("mod {stem};"))
                    });
                assert!(
                    declared,
                    "{name}/{inner} is read only if {name}.rs declares it under {condition}"
                );
            }
        } else if let Some(stem) = name.strip_suffix(".rs") {
            let known = matches!(stem, "lib" | "tests")
                || MODULES.contains(&stem)
                || UNBUILT_MODULES.contains(&stem);
            assert!(
                known,
                "{name} is not in MODULES, so its numbers are not counted"
            );
        }
    }
}

/// The scan paths and bodies of a contract module's submodules that live in files of their own,
/// with the inline submodules of each split out under their own paths.
fn submodule_scans(
    module: &str,
    read: &dyn Fn(&str) -> std::string::String,
) -> std::vec::Vec<(std::string::String, std::string::String)> {
    use std::format;
    let mut scans = std::vec::Vec::new();
    for &file_name in submodule_files(module) {
        let text = read(&format!("{module}/{file_name}.rs"));
        let (outside, nested) = inline_submodules(&text);
        scans.push((format!("{module}::{file_name}"), outside));
        for (inner, body) in nested {
            scans.push((format!("{module}::{file_name}::{inner}"), body));
        }
    }
    scans
}

/// The submodules of a contract module that [`CONTRACT_SUBMODULES`] puts in files of their own.
fn submodule_files(module: &str) -> &'static [&'static str] {
    CONTRACT_SUBMODULES
        .iter()
        .find(|&&(listed, _)| listed == module)
        .map_or(&[], |&(_, names)| names)
}

/// The directory of a submodule in a file of its own holds only its `tests.rs` and
/// `verification.rs`, each declared under `cfg(test)` or `cfg(kani)` in the submodule's file, so
/// no file of it hides a number.
fn every_submodule_file_is_counted(source_directory: &str, module: &str, submodule: &str) {
    let source =
        std::fs::read_to_string(std::format!("{source_directory}{module}/{submodule}.rs")).unwrap();
    for inner in std::fs::read_dir(std::format!("{source_directory}{module}/{submodule}")).unwrap()
    {
        let inner = inner.unwrap().file_name().into_string().unwrap();
        let condition = match inner.as_str() {
            "tests.rs" => "#[cfg(test)]",
            "verification.rs" => "#[cfg(kani)]",
            _ => panic!("{module}/{submodule}/{inner} is not read, so its numbers are not counted"),
        };
        let stem = inner.trim_end_matches(".rs");
        let declared = source
            .lines()
            .zip(source.lines().skip(1))
            .any(|(attribute, item)| {
                attribute == condition && item.ends_with(&std::format!("mod {stem};"))
            });
        assert!(
            declared,
            "{module}/{submodule}/{inner} is read only if {submodule}.rs declares it under {condition}"
        );
    }
}

/// A contract module's source split into the text outside its inline submodules and, for each
/// column-0 `pub mod <name> {` up to its column-0 `}`, the name and the body moved four spaces left,
/// so [`contract_constants`] reads the body as a module of its own. A module kept inline stays one
/// file, the form a copy of this crate built as one file takes. A submodule nested deeper keeps its
/// `mod` line in the body, where `hides_a_number` refuses it.
fn inline_submodules(
    source: &str,
) -> (
    std::string::String,
    std::vec::Vec<(&str, std::string::String)>,
) {
    use std::string::String;
    let mut outside = String::new();
    let mut submodules = std::vec::Vec::new();
    let mut open: Option<(&str, String)> = None;
    for line in source.lines() {
        if let Some((name, body)) = open.as_mut() {
            if line == "}" {
                submodules.push((*name, core::mem::take(body)));
                open = None;
            } else {
                body.push_str(line.strip_prefix("    ").unwrap_or(line));
                body.push('\n');
            }
            continue;
        }
        let name = line
            .strip_prefix("pub mod ")
            .and_then(|rest| rest.strip_suffix(" {"))
            .filter(|name| is_rust_name(name));
        match name {
            Some(name) => open = Some((name, String::new())),
            None => {
                outside.push_str(line);
                outside.push('\n');
            }
        }
    }
    assert!(
        open.is_none(),
        "an inline module has no column-0 closing brace"
    );
    (outside, submodules)
}

/// The name a line of the system call surface declares, when it is a public `u64`, `u32` or `u16`
/// constant.
fn surface_number(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("pub const ")?;
    let (name, kind) = rest.split_once(": ")?;
    let wire = kind.starts_with("u64") || kind.starts_with("u32") || kind.starts_with("u16");
    (wire && is_rust_name(name)).then_some(name)
}

/// Whether `name` is one plain identifier, and not the start of a `const fn` or a pattern.
fn is_rust_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// What a column-0 item block of a contract module is, for the constants inside it.
#[derive(Clone, Copy)]
enum Block<'s> {
    /// Free code, or a function body: an indented constant there is local.
    Free,
    /// An inherent `impl` of the named type.
    Inherent(&'s str),
    /// A trait, a trait's `impl`, an inline module not split out by [`inline_submodules`], or an
    /// enum: the scan cannot place a constant or an explicit value inside it.
    Unplaced,
    /// A public enum with an integer representation, opened on its own line: each variant is a
    /// number of the interface, read as `module::Kind::Variant`, and must give its value.
    Valued(&'s str),
}

/// Every public constant or static a contract module declares, as `module::NAME`, or
/// `module::Kind::NAME` inside an inherent `impl Kind`, and every variant of a public enum with an
/// integer representation, as `module::Kind::Variant`. A declaration the scan cannot place comes
/// back as `module: cannot place <line>`, which no pin matches, so it fails.
fn contract_constants(module: &str, source: &str) -> std::vec::Vec<std::string::String> {
    use std::format;
    let cannot_place = |code: &str| format!("{module}: cannot place {code}");
    let mut block = Block::Free;
    // A column-0 integer representation, waiting for the enum it must open.
    let mut representation: Option<&str> = None;
    let mut found = std::vec::Vec::new();
    for line in source.lines() {
        let code = line.trim_start();
        if code.starts_with("//") {
            continue;
        }
        let indented = line.starts_with(' ');
        if !indented && is_integer_representation(code) && is_attribute_alone(code) {
            representation = Some(code);
            continue;
        }
        if let Block::Valued(kind) = block
            && (indented || !(code.is_empty() || code.starts_with('}')))
        {
            match valued_variant(line, code) {
                Some(Some(name)) => found.push(format!("{module}::{kind}::{name}")),
                Some(None) => {}
                None => found.push(cannot_place(code)),
            }
            continue;
        }
        if !indented {
            block = column_zero_block(code, block);
            // Only an attribute alone on its line may sit between the representation and its enum.
            if let Some(attribute) = representation.filter(|_| !is_attribute_alone(code)) {
                representation = None;
                match opened_enum(code) {
                    Some(name) => {
                        block = Block::Valued(name);
                        continue;
                    }
                    None => found.push(cannot_place(&format!("{attribute} {code}"))),
                }
            }
        }
        if !indented {
            let header = code.strip_prefix("unsafe ").unwrap_or(code);
            let inherent = header.starts_with("impl") && !code.contains(" for ");
            if inherent && matches!(block, Block::Unplaced) {
                // An inherent `impl` header is read whole, on one line, or it is not placed.
                found.push(cannot_place(code));
            }
        }
        // A line one level into a trait, a trait's `impl` or an enum is where an associated
        // constant or a variant sits; a deeper one that is not public is inside a function body or
        // a variant's fields, where a constant is no number of the interface. An inline module that
        // `inline_submodules` did not split out, whose deeper lines would be items, is refused
        // outright by `hides_a_number`.
        let depth = line.len() - code.len();
        let in_unplaced = matches!(block, Block::Unplaced) && indented;
        if in_unplaced && depth > 4 && !visibility(code).0 {
            continue;
        }
        let item_position = !indented || (depth == 4 && !matches!(block, Block::Free));
        if hides_a_number(code)
            || (item_position && invokes_a_macro(code))
            || (in_unplaced && has_explicit_value(code))
        {
            found.push(cannot_place(code));
            continue;
        }
        let (public, item) = visibility(code);
        let declared = item
            .strip_prefix("const ")
            .or_else(|| item.strip_prefix("static "));
        let Some(rest) = declared else {
            if declares_inside(code) {
                found.push(cannot_place(code));
            }
            continue;
        };
        if rest.starts_with("fn ") || rest.starts_with("unsafe fn ") {
            continue;
        }
        let name = rest.split(':').next().unwrap_or_default().trim();
        let path = match (indented, block) {
            (true, Block::Unplaced) => cannot_place(code),
            (false, _) if public && is_rust_name(name) && name != "_" => {
                format!("{module}::{name}")
            }
            (true, Block::Inherent(kind)) if public && is_rust_name(name) => {
                format!("{module}::{kind}::{name}")
            }
            _ if public => cannot_place(code),
            _ => continue,
        };
        found.push(path);
    }
    if let Some(attribute) = representation {
        found.push(cannot_place(attribute));
    }
    let mut sorted = found.clone();
    sorted.sort();
    for pair in sorted.windows(2).filter(|pair| pair[0] == pair[1]) {
        found.push(format!(
            "{}: declared twice, so one pin covers only one of them",
            pair[0]
        ));
    }
    found
}

/// The name a column-0 `pub enum <Name> {` opens, on a line of its own.
fn opened_enum(code: &str) -> Option<&str> {
    code.strip_prefix("pub enum ")
        .and_then(|rest| rest.strip_suffix(" {"))
        .filter(|name| is_rust_name(name))
}

/// A line inside a [`Block::Valued`] enum: `Some(Some(name))` for a variant at depth four with its
/// value (`Name = 3,`), `Some(None)` for a blank line or an attribute alone on its line, and `None`
/// for anything else, which the scan cannot place.
fn valued_variant<'s>(line: &str, code: &'s str) -> Option<Option<&'s str>> {
    if code.is_empty() || is_attribute_alone(code) {
        return Some(None);
    }
    code.strip_suffix(',')
        .filter(|_| line.len() - code.len() == 4)
        .and_then(|variant| variant.split_once(" = "))
        .map(|(name, _)| name)
        .filter(|name| is_rust_name(name))
        .map(Some)
}

/// Whether a line holds one attribute and nothing else: it opens with `#[`, and the `]` that closes
/// that bracket ends the line, outside any string or trailing comment.
fn is_attribute_alone(code: &str) -> bool {
    let kept = code_only(code);
    let kept = kept.trim_end();
    if !kept.starts_with("#[") {
        return false;
    }
    let mut depth = 0usize;
    for (at, c) in kept.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return at + 1 == kept.len();
                }
            }
            _ => {}
        }
    }
    false
}

/// Whether a line is public and the item after its visibility. `pub(crate)` and the like are taken
/// off the front only, by matching the parenthesis, and are not public.
fn visibility(code: &str) -> (bool, &str) {
    if let Some(rest) = code.strip_prefix("pub ") {
        return (true, rest);
    }
    let Some(restricted) = code.strip_prefix("pub(") else {
        return (false, code);
    };
    match restricted.split_once(')') {
        Some((_, rest)) => (false, rest.trim_start()),
        None => (false, restricted),
    }
}

/// Whether a line of a contract module makes numbers the scan does not read as constants: a
/// macro, which can declare constants the source does not spell, a re-export, an inline module
/// [`inline_submodules`] did not split out (private, nested, or not opened as a column-0
/// `pub mod <name> {`), whose items the scan does not follow, an enum on one line with an explicit
/// value, or an integer representation [`contract_constants`] did not take as opening a public
/// enum, whose variants are numbers on the page.
fn hides_a_number(code: &str) -> bool {
    is_integer_representation(code)
        || code.starts_with("macro_rules!")
        || visibility(code).0 && visibility(code).1.starts_with("use ")
        || visibility(code).1.starts_with("mod ") && !code.ends_with(';')
        || visibility(code).1.starts_with("enum ") && code.ends_with('}') && code.contains(" = ")
}

/// Whether a line is an integer representation attribute (`#[repr(u8)]`), whose enum's variants
/// are numbers. [`contract_constants`] reads one alone on a column-0 line before a public enum it
/// opens, and [`hides_a_number`] refuses any other.
fn is_integer_representation(code: &str) -> bool {
    code.strip_prefix("#[repr(").is_some_and(|kinds| {
        kinds
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|kind| {
                matches!(
                    kind,
                    "u8" | "u16"
                        | "u32"
                        | "u64"
                        | "u128"
                        | "usize"
                        | "i8"
                        | "i16"
                        | "i32"
                        | "i64"
                        | "i128"
                        | "isize"
                )
            })
    })
}

/// Whether a line invokes a macro where an item goes (`name! {`, `path::name!(`, `include!(`),
/// which can declare constants the source does not spell.
fn invokes_a_macro(code: &str) -> bool {
    code.split_once('!').is_some_and(|(name, rest)| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')
            && rest.trim_start().starts_with(['{', '(', '['])
    })
}

/// A line with the contents of its string and character literals, its block comments and its
/// trailing `//` comment taken out, so a word inside any of them is not read as code. A string
/// keeps its quotes and a character literal its two apostrophes; a raw string (`r"…"`, `r#"…"#`,
/// `br"…"`, `cr"…"`) ends only at a quote followed by as many `#` as opened it, and a lifetime such
/// as `'static` is code. A block comment, nested or not, becomes a space, and one still open at the
/// end of the line leaves `/*` in its place. The scan reads one line at a time, so a line that
/// continues a string or a comment from the line before is read as code from its first column.
fn code_only(code: &str) -> std::string::String {
    let characters: std::vec::Vec<char> = code.chars().collect();
    let mut kept = std::string::String::new();
    let mut at = 0;
    while let Some(&c) = characters.get(at) {
        if c == '/' && characters.get(at + 1) == Some(&'/') {
            break;
        }
        if c == '/' && characters.get(at + 1) == Some(&'*') {
            match block_comment_end(&characters, at + 2) {
                Some(end) => {
                    kept.push(' ');
                    at = end;
                    continue;
                }
                None => {
                    kept.push_str("/*");
                    break;
                }
            }
        }
        let starts_a_word = at == 0 || !is_word_character(characters[at - 1]);
        let raw = (c == 'r' && starts_a_word)
            || (c == 'r'
                && at >= 1
                && matches!(characters[at - 1], 'b' | 'c')
                && (at == 1 || !is_word_character(characters[at - 2])));
        let (end, literal) = match c {
            '"' => (string_end(&characters, at + 1), "\"\""),
            'r' if raw => match raw_string_end(&characters, at + 1) {
                Some(end) => (end, "r\"\""),
                None => (at + 1, "r"),
            },
            '\'' => match character_literal_end(&characters, at + 1) {
                Some(end) => (end, "''"),
                None => (at + 1, "'"),
            },
            _ => {
                kept.push(c);
                at += 1;
                continue;
            }
        };
        kept.push_str(literal);
        at = end;
    }
    kept
}

/// Whether a character can continue an identifier, so an `r` after it is not a raw-string prefix.
fn is_word_character(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The index just past the quote that closes an ordinary string whose contents start at `from`, or
/// the end of the line when the string runs on.
fn string_end(characters: &[char], from: usize) -> usize {
    let mut at = from;
    while let Some(&c) = characters.get(at) {
        match c {
            '\\' => at += 2,
            '"' => return at + 1,
            _ => at += 1,
        }
    }
    characters.len()
}

/// After the `/*` that opens a block comment: the index just past the `*/` that closes it, counting
/// nested comments, or `None` when it runs past the end of the line.
fn block_comment_end(characters: &[char], from: usize) -> Option<usize> {
    let (mut depth, mut at) = (1usize, from);
    while at + 1 < characters.len() {
        match (characters[at], characters[at + 1]) {
            ('/', '*') => (depth, at) = (depth + 1, at + 2),
            ('*', '/') => {
                depth -= 1;
                at += 2;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => at += 1,
        }
    }
    None
}

/// After the `r` of a raw string: the index just past its closing quote and hashes, or the end of
/// the line when it runs on. `None` when no quote follows the hashes, so the `r` is a word.
fn raw_string_end(characters: &[char], from: usize) -> Option<usize> {
    let hashes = characters[from..].iter().take_while(|&&c| c == '#').count();
    if characters.get(from + hashes) != Some(&'"') {
        return None;
    }
    let mut at = from + hashes + 1;
    while at < characters.len() {
        let closes = characters[at] == '"'
            && characters.len() >= at + 1 + hashes
            && characters[at + 1..at + 1 + hashes]
                .iter()
                .all(|&c| c == '#');
        if closes {
            return Some(at + 1 + hashes);
        }
        at += 1;
    }
    Some(characters.len())
}

/// After an apostrophe: the index just past a character literal's closing apostrophe (`'x'`,
/// `'\''`, `'\u{1F}'`), or `None` for a lifetime such as `'static`.
fn character_literal_end(characters: &[char], from: usize) -> Option<usize> {
    if characters.get(from) == Some(&'\\') {
        let close = characters.get(from + 2..)?.iter().position(|&c| c == '\'');
        return close.map(|close| from + 2 + close + 1);
    }
    (characters.get(from + 1) == Some(&'\'')).then_some(from + 2)
}

/// Whether `const ` or `static ` starts a word anywhere on a line that does not itself begin with
/// one: a declaration behind an attribute, a macro repetition or an opening brace. A `const fn`,
/// a `*const` pointer, a `'static` lifetime, a const generic and a word in a string or a comment
/// are not declarations.
fn declares_inside(code: &str) -> bool {
    let code = code_only(code);
    let code = code.as_str();
    // A block comment left open hides the rest of its line, so the line is not read as clear.
    if code.contains("/*") {
        return true;
    }
    ["const ", "static "].iter().any(|keyword| {
        code.match_indices(keyword).any(|(at, _)| {
            let before = code[..at].chars().next_back();
            let after = &code[at + keyword.len()..];
            let starts_a_word = before
                .is_none_or(|c| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '\'' | '*')));
            let generic = code[..at].trim_end().ends_with(['<', ',']);
            starts_a_word
                && !generic
                && !after.starts_with("fn ")
                && !after.starts_with("unsafe fn ")
        })
    })
}

/// The block a column-0 line starts. A blank line, an attribute, a `where` and the lone `{` that
/// ends a header written over several lines keep `current`; a closing `}`, an item that ends on
/// its own line and any other item start a free block. A trait, a trait's `impl` and an enum
/// start an unplaced one, as does an inherent `impl` whose header is not on one line.
fn column_zero_block<'s>(code: &'s str, current: Block<'s>) -> Block<'s> {
    if code.is_empty() || code == "{" || code.starts_with('#') || code.starts_with("where") {
        return current;
    }
    if code.starts_with('}') || code.ends_with('}') || code.ends_with(';') {
        return Block::Free;
    }
    let item = visibility(code).1;
    let item = item.strip_prefix("unsafe ").unwrap_or(item);
    if let Some(header) = item.strip_prefix("impl") {
        return inherent_type(header).map_or(Block::Unplaced, Block::Inherent);
    }
    let unplaced = ["trait ", "mod ", "enum "]
        .iter()
        .any(|kind| item.starts_with(kind));
    if unplaced {
        Block::Unplaced
    } else {
        Block::Free
    }
}

/// The type an `impl` header names, when the block is inherent (`impl<'a> Kind<'a> {`) and not a
/// trait's. A generic list is skipped by matching its angle brackets.
fn inherent_type(header: &str) -> Option<&str> {
    if !header.trim_end().ends_with('{') || header.contains(" for ") {
        return None;
    }
    let mut rest = header;
    if rest.starts_with('<') {
        let mut depth = 0usize;
        let close = rest.char_indices().find(|&(_, c)| {
            match c {
                '<' => depth += 1,
                '>' => depth -= 1,
                _ => {}
            }
            depth == 0
        })?;
        rest = &rest[close.0 + 1..];
    }
    let rest = rest.trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// Whether an enum variant line gives its variant an explicit value (`Name = 7,`).
fn has_explicit_value(code: &str) -> bool {
    code.split_once(" = ")
        .is_some_and(|(name, _)| is_rust_name(name))
}

/// Whether a pinned value, as the compiler stringified it, is a literal: a number, which may be
/// negative or carry a type suffix, `true` or `false`, a string, a character or byte, a
/// `*b"..."` magic, an array or a tuple of numbers, or a `Kind::new(<number>)` or `Kind::from(<number>)`. The
/// last two are literals only as far as `new` and `From` keep the number; the module's tests pin
/// that each does.
fn is_literal(value: &str) -> bool {
    let number = |value: &str| {
        let value = value.strip_prefix('-').map_or(value, str::trim_start);
        let value = value
            .find(['u', 'i'])
            .filter(|&at| {
                matches!(
                    &value[at..],
                    "u8" | "u16" | "u32" | "u64" | "usize" | "i8" | "i16" | "i32" | "i64" | "isize"
                )
            })
            .map_or(value, |at| &value[..at]);
        value.starts_with(|c: char| c.is_ascii_digit())
            && value
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == '_' || c == 'x')
    };
    number(value)
        || (value.starts_with("*b\"") && value.ends_with('"'))
        || (value.trim_start_matches('b').starts_with('"') && value.ends_with('"'))
        || (value.trim_start_matches('b').starts_with('\'') && value.ends_with('\''))
        || matches!(value, "true" | "false")
        || [('[', ']'), ('(', ')')].iter().any(|&(open, close)| {
            value
                .strip_prefix(open)
                .and_then(|inner| inner.strip_suffix(close))
                .is_some_and(|inner| inner.split(", ").all(number))
        })
        || ["::new(", "::from("].iter().any(|call| {
            value.split_once(call).is_some_and(|(kind, inner)| {
                is_rust_name(kind) && inner.strip_suffix(')').is_some_and(number)
            })
        })
}

/// The breaking part whose pinned numbers may still change without a new record: the set that
/// makes this breaking part is not whole yet, so its record is not written. The change that makes
/// the set whole writes `pinned-at-version-2.txt` and sets this to `None`.
const OPEN_BREAKING_PART: Option<u16> = Some(2);

/// **A pinned number changes only with [`VERSION_BREAKING`](crate::VERSION_BREAKING).**
/// `pinned-at-version-<N>.txt`, at the crate root, holds every pinned line as it stood when the
/// breaking part became `N`. Each of its lines must still appear in this file, so changing or
/// removing a pinned number fails here until the pull request moves the breaking part and adds the
/// record for the new one. A new number adds a pinned line and owes nothing, since the record only
/// lists what was, so the additions part needs no record of its own. A rename changes no number,
/// and the pull request that renames edits the record's line to the new name. Only the breaking
/// part in [`OPEN_BREAKING_PART`] may lack a record.
#[test]
#[cfg_attr(
    miri,
    ignore = "reads files of the repository, which Miri isolation refuses"
)]
fn no_pinned_number_moves_without_a_version_bump() {
    extern crate std;
    use std::format;
    use std::vec::Vec;

    let directory = env!("CARGO_MANIFEST_DIR");
    let breaking = crate::VERSION_BREAKING;
    let path = format!("{directory}/pinned-at-version-{breaking}.txt");
    let record = match std::fs::read_to_string(&path) {
        Ok(record) => record,
        Err(_) if OPEN_BREAKING_PART == Some(breaking) => return,
        Err(e) => panic!("no record of the pinned numbers at breaking part {breaking}: {e}"),
    };
    assert_ne!(
        OPEN_BREAKING_PART,
        Some(breaking),
        "breaking part {breaking} has a record, so it is no longer open"
    );
    let pinned = std::fs::read_to_string(format!("{directory}/src/tests.rs")).unwrap();
    let lines: Vec<&str> = pinned.lines().map(str::trim).collect();
    let moved: Vec<&str> = record
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter(|line| !lines.contains(line))
        .collect();
    assert!(
        moved.is_empty(),
        "pinned at breaking part {breaking} and now changed or gone: {moved:?}. Move \
         VERSION_BREAKING and add pinned-at-version-<new>.txt"
    );
}

/// No record outlives its breaking part: a record of an older breaking part would hold numbers
/// the crate no longer pins, and only the record of the current breaking part is read.
#[test]
#[cfg_attr(
    miri,
    ignore = "reads files of the repository, which Miri isolation refuses"
)]
fn only_the_current_breaking_part_has_a_record() {
    extern crate std;
    use std::format;
    use std::string::String;

    let current = format!("pinned-at-version-{}.txt", crate::VERSION_BREAKING);
    for entry in std::fs::read_dir(env!("CARGO_MANIFEST_DIR")).unwrap() {
        let name: String = entry.unwrap().file_name().into_string().unwrap();
        if name.starts_with("pinned-at-version-") {
            assert_eq!(
                name, current,
                "{name} is the record of another breaking part"
            );
        }
    }
}

/// **`Error` works behind `?` and in a hash map.** It is `Display`, `core::error::Error` and
/// `Hash`, which a host-side harness reaches for first.
#[test]
fn error_displays_and_is_an_error_and_hashes() {
    extern crate std;
    use std::collections::HashSet;
    use std::string::ToString;
    let error: &dyn core::error::Error = &Error::Gone;
    assert_eq!(
        error.to_string(),
        "the capability names an object that no longer exists"
    );
    let set: HashSet<Error> = [Error::Gone, Error::Gone, Error::NoSuchSlot].into();
    assert_eq!(set.len(), 2);
}

/// Every error prints its own sentence, so a message never stands for two causes.
#[test]
fn every_error_prints_a_distinct_sentence() {
    extern crate std;
    use std::collections::HashSet;
    use std::string::ToString;
    let errors = [
        Error::NoSuchSlot,
        Error::WrongObject,
        Error::NotPermitted,
        Error::BadPointer,
        Error::BadMethod,
        Error::BadSystemCall,
        Error::OutOfMemory,
        Error::DeviceRefused,
        Error::StillAlive,
        Error::NotSupervised,
        Error::Gone,
        Error::InvalidArgument,
        Error::WrongState,
        Error::TableFull,
        Error::SystemTableFull,
        Error::SlotOccupied,
    ];
    let mut seen = HashSet::new();
    for error in errors {
        let text = error.to_string();
        assert!(!text.is_empty());
        assert!(seen.insert(text));
    }
}

/// **A literal cannot hide a declaration from the scan.** Each line holds a quote inside a
/// character literal or a raw string, then a declaration, then a comment whose quote would close a
/// string read the ordinary way, or the same inside a block comment; the scan must still see the
/// declaration, or refuse a block comment left open. A lifetime and a word ending in `r` stay code.
#[test]
fn a_literal_hides_no_declaration() {
    let lines = [
        "#[doc = concat!('\"')] pub const HIDDEN: u8 = 9; // \"",
        "#[doc = concat!('\\\"')] pub const HIDDEN: u8 = 9; // \"",
        "#[doc = concat!('\\'', '\"')] pub const HIDDEN: u8 = 9; // \"",
        "#[doc = r\"\\\"] pub const HIDDEN: u8 = 9; // \"",
        "#[doc = br\"\\\"] pub const HIDDEN: u8 = 9; // \"",
        "#[doc = r#\"a\"b\"#] pub const HIDDEN: u8 = 9; // \"",
        "#[doc = r##\"a\"#b\"##] pub const HIDDEN: u8 = 9; // \"",
        "#[x] { let _ = cr\"\\\"; } pub const HIDDEN: u8 = 9; // \"",
        "#[x] { let _ = cr#\"a\"b\"#; } pub const HIDDEN: u8 = 9; // \"",
        "#[allow(x)] /* \" */ pub const HIDDEN: u8 = 9; // \"",
        "#[allow(x)] /* '\\ */ pub const HIDDEN: u8 = 9; // '",
        "#[allow(x)] /* r#\" */ pub const HIDDEN: u8 = 9; // \"#",
        "#[allow(x)] /* /* \" */ */ pub const HIDDEN: u8 = 9; // \"",
        "#[allow(x)] /* pub const HIDDEN: u8 = 9;",
    ];
    for line in lines {
        let found = contract_constants("m", line);
        assert!(
            found.iter().any(|path| path.contains("HIDDEN")),
            "{line} read as {found:?}"
        );
    }
    assert_eq!(
        code_only("pub const S: &'static str = r\"a\";"),
        "pub const S: &'static str = r\"\";"
    );
    assert_eq!(code_only("a /* b /* c */ d */ e"), "a   e");
    assert_eq!(
        code_only("for<'a> f(r'x', '\\u{1F}') // c"),
        "for<'a> f(r'', '') "
    );
}

/// **The scan refuses every layout of an integer-represented enum that it cannot read whole**, so a
/// variant cannot hide from the pins by sharing a line with an attribute or another item. The
/// well-formed enum beside each layout still reads, so a refusal is the layout's and not the file's.
#[test]
fn the_scan_refuses_an_enum_it_cannot_read_whole() {
    let well_formed = "pub enum Other {\n    X = 1,\n}\n";
    let layouts = [
        "#[repr(u8)]\n#[derive(Debug)] pub enum Hidden { A = 1 }\n",
        "#[repr(u8)] pub enum Hidden { A = 1 } #[repr(u8)]\n",
        "#[repr(u8)]\npub enum K {\n    #[allow(dead_code)] Hidden = 9,\n}\n",
        "#[repr(u8)]\npub enum K {\n    #[a] Hidden = 9, #[cfg(all())]\n}\n",
        "#[repr(u8)]\npub enum K {\n    #[doc = concat!('\"')] Hidden = 9, // \"]\n}\n",
        "#[repr(u8)]\npub enum K {\nHidden = 9,\n}\n",
        "#[repr(u8)]\npub enum K {\n    Hidden,\n}\n",
        "#[repr(u8)]\n",
    ];
    for layout in layouts {
        let source = std::format!("#[repr(u8)]\n{well_formed}{layout}");
        let found = contract_constants("m", &source);
        assert!(found.iter().any(|path| path == "m::Other::X"), "{layout}");
        assert!(
            found.iter().any(|path| path.contains("cannot place")),
            "{layout} read as {found:?}"
        );
    }
}
