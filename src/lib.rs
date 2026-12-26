//! The system call boundary, as one crate the kernel and every user program depend on, so a change
//! to the application binary interface (ABI) fails to compile on both sides at once.
//!
//! The surface is five calls <!--count:system_calls-->. `exit`, `exit_thread`, `yield` and
//! `capability_delete` act on the caller itself, and `invoke(capability, method, argument_0, argument_1, argument_2)` acts on everything
//! else. The trap moves six words in each direction, and the table below names the register that
//! holds each one. On `invoke`, word 0 is the slot, word 1 the method and words 2 to 4 the
//! arguments (word 5 only where a method says so); on return word 0 is the result, or a negative
//! [`Error`], and a method that answers more says which of words 1 to 5 it fills.
//!
//! | word | aarch64 | riscv64 | `x86_64` |
//! |------|---------|---------|----------|
//! | system call number | `x8` | `a7` | `rax` |
//! | 0 | `x0` | `a0` | `rdi` |
//! | 1 | `x1` | `a1` | `rsi` |
//! | 2 | `x2` | `a2` | `rdx` |
//! | 3 | `x3` | `a3` | `r10` |
//! | 4 | `x4` | `a4` | `r8` |
//! | 5 | `x5` | `a5` | `r9` |
//!
//! A module that writes `x3` or `x4` means word 3 or word 4 of this table on the architecture the
//! reader is on.
//!
//! A method number is the kind of object it acts on in bits 15 to 8 and its index in bits 7 to 0,
//! so no two methods share a number and one invoked on another kind of object answers
//! [`Error::WrongObject`]. An undefined system call number or method number faults the caller,
//! and so does a word that holds a bit its call does not define, or a value outside the list of an
//! enumerated word. [`system_call`] lists the defined bits and values of every word, and the
//! supervisor receives an [`fault::EVENT_ARGUMENT`] message. Every word a call does not use is
//! therefore zero, `yield`'s six included. On a refusal word 0 is the [`Error`] and every word a
//! method would have filled after it is zero.
//!
#![doc = include_str!("../docs/trap.md")]
#![no_std]

// Index exception (2026-11-08): the README's examples compile as doctests from the crate root, where
// the include has to sit; it is not an item a feature could grow from.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

/// Pins a contract module's identity in its tests. It asserts each path equals its literal in the
/// test `the_identity_is_pinned`, which takes the documentation given first, and lists the same
/// pins, as the compiler read them, in `PINS`, which the crate's scan of public numbers reads. A
/// variant of an enum with an integer representation is pinned as `Kind::Variant as i128 => 3`:
/// [`pinned_value!`] takes no other cast, and every integer representation fits `i128` whole, so a
/// pin cannot truncate. One definition serves every contract, and the test takes doc comments only,
/// never an attribute that could skip it, so no module can list a pin it does not assert.
#[cfg(test)]
macro_rules! pinned_contract {
    ($(#[doc = $documentation:literal])* $($path:path $(as $wide:ident)? => $expected:expr,)*) => {
        /// The pins `the_identity_is_pinned` asserts: each path with the literal it holds.
        pub(crate) const PINS: &[(&str, &str)] = &[$((stringify!($path), stringify!($expected)),)*];

        $(#[doc = $documentation])*
        #[test]
        fn the_identity_is_pinned() {
            $(assert_eq!(pinned_value!($path $(, $wide)?), $expected, stringify!($path));)*
        }
    };
}

/// The value [`pinned_contract!`] compares with a pin's literal: the path itself, or, for an enum
/// variant, the variant cast to `i128`. Any other cast does not compile.
#[cfg(test)]
macro_rules! pinned_value {
    ($path:path) => {
        $path
    };
    ($path:path, i128) => {
        $path as i128
    };
}

/// The interface's version, as one word of two parts: the breaking part
/// ([`VERSION_BREAKING`]) in bits 31 to 16 and the additions part ([`VERSION_ADDITIONS`]) in
/// bits 15 to 0, so comparing two words as numbers orders their versions. The parts cover the
/// system call numbers, the method numbers, the error codes and the user address-space layout
/// ([`layout`]), all one surface. A contract module, such as [`program_argument`],
/// [`block_roster`], [`environment`], [`byte_sink`], [`counter_frequency`], [`entropy`], [`grant`],
/// [`graphics`], [`compositor`], [`audio_output`], [`universal_serial_bus_transfer`],
/// [`interfaces_note`], [`blank_disk`], [`terminal`], [`block`], [`file_system`], [`socket`],
/// [`program_start`], [`jh7110_clock_and_reset`], `capability_manifest_note` and
/// `domain_name_resolution` (present only with the `domain_name_resolution` feature), or `clock`,
/// `current_cpu` or `machine_statistics` (present only on a target with 64-bit atomics, and
/// `machine_statistics` also only with a 64-bit pointer), keeps its own `INTERFACE_ID` and
/// `VERSION`, and this word does not cover it.
///
/// A program runs on a kernel whose breaking part equals the one it was built against and whose
/// additions part is at least as large. The kernel hands its own word to the first program as
/// start word 3, and a starter checks each program it spawns against the kernel's word, not
/// against the copy of this crate the starter was built with. The ABI never dual-serves.
///
/// # Examples
/// ```
/// use moho_abi::{VERSION, VERSION_ADDITIONS, VERSION_BREAKING};
///
/// assert_eq!(VERSION >> 16, u32::from(VERSION_BREAKING));
/// assert_eq!(VERSION & 0xFFFF, u32::from(VERSION_ADDITIONS));
///
/// // A program built against this crate runs on a kernel that only adds to it.
/// let (program, kernel) = (VERSION, VERSION + 1);
/// assert!(program >> 16 == kernel >> 16 && program & 0xFFFF <= kernel & 0xFFFF);
/// ```
/// *(Name provisional.)*
pub const VERSION: u32 = (VERSION_BREAKING as u32) << 16 | VERSION_ADDITIONS as u32;

/// The breaking part of [`VERSION`]. It changes when a change can break a program built against
/// the crate before it: a public number that changes its value or its meaning, or is removed.
/// A number that was served and no longer is stays in the crate as reserved and is never reused
/// for another method; `tests::reserved_numbers_are_never_reused` pins it. A change of this part
/// sets [`VERSION_ADDITIONS`] to zero. *(Name provisional.)*
pub const VERSION_BREAKING: u16 = 2;

/// The additions part of [`VERSION`]. It counts changes that only add, such as a new number, so
/// a program built against a smaller additions part keeps running. *(Name provisional.)*
pub const VERSION_ADDITIONS: u16 = 0;

/// This interface's identity in a program's `INTERFACES` note: 1, naming the system call surface. The number
/// is the crate's to keep across a rename and no other interface ever reuses it; the ids of every
/// interface crate must differ. A program declares the pair of this id and [`VERSION`].
///
/// Interface id 2 is retired: it named the user address-space layout, which [`layout`] now holds
/// under this id and [`VERSION`]. It is never reused;
/// `tests::retired_interface_ids_are_never_reused` pins it.
// Index exception (2026-10-31): the identity stays beside `VERSION`, the pair a program declares
// in its `INTERFACES` note; one line, and every consumer reads the two together.
pub const INTERFACE_ID: u64 = 1;

// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `exit(code)`: end the calling thread's process and every thread in it. Needs no capability,
/// because it acts on the caller itself.
pub const SYSTEM_CALL_EXIT: u64 = 0;
/// `yield()`: give up the CPU without blocking. Needs no capability, as `exit` needs none. It
/// defines no word, so a trap that leaves a stale register in one faults the caller.
pub const SYSTEM_CALL_YIELD: u64 = 1;
/// `invoke(capability, method, argument_0, argument_1, argument_2)`: the one system call that acts on anything but the caller.
///
/// # Examples
/// ```
/// use moho_abi::{SYSTEM_CALL_EXIT, SYSTEM_CALL_INVOKE, SYSTEM_CALL_YIELD, rendezvous};
///
/// assert_eq!([SYSTEM_CALL_EXIT, SYSTEM_CALL_YIELD, SYSTEM_CALL_INVOKE], [0, 1, 2]);
///
/// // Sending on a rendezvous is a method number, not a system call number. Adding an operation to the
/// // system is a new method here; adding a *system call* is a design fork.
/// // The high byte names the kind of object, so no other object has a method with this number.
/// assert_eq!(rendezvous::SEND, 0x0100);
/// ```
pub const SYSTEM_CALL_INVOKE: u64 = 2;

/// `capability_delete(slot)`: drop a capability from the caller's own capability table, freeing the slot.
/// Deleting an empty slot is a harmless no-op. A loader that
/// retypes many frames through a finite table recycles slots with it, and it needs no capability
/// because the table is the caller's own.
pub const SYSTEM_CALL_CAPABILITY_DELETE: u64 = 3;

/// `exit_thread(word)`: **end the calling thread, and only it**; when it is the last running
/// thread of its process the process ends too, as [`SYSTEM_CALL_EXIT`] would end it. Needs no capability.
///
/// `word`, if not zero, names a 32-bit word in the caller's own space: once the thread has left
/// user mode for good the kernel stores zero there and wakes every address wait waiter on it, so a joiner
/// may free the thread's stack. An unmapped or misaligned word is skipped, never a reason not to
/// exit. *(Number stable.)*
pub const SYSTEM_CALL_EXIT_THREAD: u64 = 4;
// End of the part generated from method-table.toml.

/// The number of slots in a thread's capability table, mirroring the kernel's
/// the size of the kernel's own table, so userspace can name [`fault::FAULT_RENDEZVOUS_SLOT`] without
/// reaching into the kernel. The kernel asserts its table size equal to this at compile time, so
/// the fault slot cannot sit in different places on the two sides of the boundary.
///
/// **Changing it is an ABI change**: [`fault::FAULT_RENDEZVOUS_SLOT`] is derived from it, so a supervisor
/// built against another size writes the fault rendezvous to a slot the kernel does not read. Every
/// program that names it is built against one copy of this crate.
pub const CAPABILITY_TABLE_SLOTS: u64 = 64;

/// Methods on a `Console` capability. **Reserved: the number is retired.**
///
/// The kernel-served `Console` object was removed (the console became a userspace server
/// reached by a `Rendezvous`), so no object type names a console and no kernel dispatches
/// [`console::WRITE`]. The number stays in the crate as reserved and no other method on a console
/// ever takes it.
pub mod console;

/// Methods on a `Rendezvous` capability. **This is inter-process communication (IPC).**
///
/// A rendezvous names a synchronous meeting point, and the two methods are the two sides of it.
/// Which one you may call is a matter of *rights*, not of the rendezvous: a capability with
/// `WRITE` can `SEND`, one with `READ` can `RECEIVE`. So the same object, handed out with different
/// rights, is a one-way pipe in whichever direction each holder was trusted with. Neither side
/// can do the other's job, and neither had to be told which end it is.
pub mod rendezvous;

/// What [`rendezvous::SURVEY`] reports about a thread in the domain: the cursor sentinel, and the
/// run states a supervised thread can be found in.
///
/// **Only four states can appear, and the two absentees say something.** `Embryo` cannot, because a
/// thread's supervision rendezvous is recorded at `START` and an embryo has not
/// started: a child that is built but not yet running is not in its domain yet. `Finished` cannot
/// either, because that is the state of a thread the reaper collects immediately, which is what
/// *un*supervised death looks like; a supervised thread dies into [`DEAD`](self::survey::DEAD) and
/// waits for its supervisor.
pub mod survey;

/// Methods on a `Reply` capability. **A one-shot answer to a specific caller.**
///
/// The kernel mints one on [`rendezvous::CALL`] and hands it to the server through
/// [`rendezvous::RECEIVE_CAPABILITY`]. It names the exact blocked caller, carries `WRITE` and no `GRANT`
/// (so it cannot be passed on), and is consumed the instant it is used, so a server cannot reply
/// twice, reply to the wrong caller, or hoard it. Those are kernel guarantees, not server
/// discipline.
pub mod reply;

/// Object types for [`memory_region::RETYPE_OBJECT`]: what a page of a memory region becomes.
pub mod object_type;

/// Methods on the **reboot object** (restarting the machine is a kernel object the progenitor
/// hands out).
///
/// The kernel mints exactly one at boot and grants it to the progenitor, which endows it only to a
/// program whose manifest declares `reboot`. Nothing retypes one, so it has no [`object_type`] number.
/// Holding it is the whole authority: no rights bit is asked for.
///
/// It is built only with the `unstable` feature, because its method, its answer and its names may
/// still change.
///
/// *(Provisional, with its method number: the object, the module and `REBOOT` are an
/// architect's to name.)*
#[cfg(feature = "unstable")]
pub mod reboot;

/// Methods on a `Notification` capability: **a doorbell, not a meeting.** Created by [`memory_region::RETYPE_OBJECT`]
/// with [`object_type::NOTIFICATION`]. A signaler sets bits in its word with a bitwise or and never blocks; a waiter
/// takes what has accumulated. [`BIND`](notification::BIND) attaches it to one thread, so a signal
/// can also end that thread's receive on a rendezvous, told apart by [`BOUND`](notification::BOUND).
///
/// Rights: `WRITE` to [`SIGNAL`](notification::SIGNAL) and `BIND`, `READ` to
/// [`WAIT`](notification::WAIT) and [`POLL`](notification::POLL). `BOUND` is delivered in `w4`.
pub mod notification;

/// Methods on a `Timer` capability: **the kernel's comparator, lent one deadline at a time.** Created by
/// [`memory_region::RETYPE_OBJECT`] with [`object_type::TIMER`]. It has no wait of its own: when its
/// deadline passes it signals a [`notification`].
///
/// Deadlines are absolute, in the counter ticks a program reads without a system call, and fire at the
/// first scheduler tick (10 ms) at or after them, never before. Rights: `WRITE` on the timer to
/// [`ARM`](timer::ARM) or [`CANCEL`](timer::CANCEL), and `WRITE` on the notification `ARM` names.
/// The surface has no slack argument.
pub mod timer;

/// Methods on a `ThreadControlBlock` capability: **another thread, under
/// construction.** Created by [`memory_region::RETYPE_OBJECT`] with [`object_type::THREAD_CONTROL_BLOCK`].
///
/// **There is deliberately no method here that grants a thread the cycle counter**: the kernel
/// carries the grant, and the method that would set it waits for a consumer with a requirement in
/// hand.
pub mod thread_control_block;

/// Methods on an `AddressSpace` capability: **another process's memory, under
/// construction.** Created by [`memory_region::RETYPE_OBJECT`] with [`object_type::ADDRESS_SPACE`];
/// a thread joins it through [`thread_control_block::CONFIGURE`], and `ENUMERATE` can look at it
/// without touching. The capability keeps naming the space after a thread is bound to it, until
/// that thread is reaped or the space's region is destroyed.
pub mod address_space;

/// **The `flags` word of [`address_space::ADDRESS_WAIT`] and [`address_space::ADDRESS_WAKE`]**. The bit layout is Linux futex2's (`FUTEX2_SIZE_*` in bits 0 and 1,
/// `FUTEX2_PRIVATE` at bit 7), so a reader who knows that ABI knows this one, and the two forms
/// reserved for later are spellable now and refused rather than undefined. Linux calls the idea a
/// fast user-space mutex ("futex"), and keeps that word for its own system call.
#[doc(alias = "futex")]
pub mod address_wait;

/// Methods on a **process** capability. Created by [`memory_region::RETYPE_OBJECT`] with [`object_type::PROCESS`], whose second
/// word is the address space the process will hold.
///
/// A process is the capability table its threads share, their space, its supervision and its end.
/// A thread joins one through [`thread_control_block::CONFIGURE`] given this capability with
/// [`rights::BIND`], and [`process::CAPABILITY_INSERT`] puts a capability into its table under the
/// same right. A thread configured with an address space gets a process of its own, with no
/// capability. *(Module and method names provisional.)*
pub mod process;

/// The rights bits, so userspace can name the rights to narrow a delegated capability to (the
/// `rights` argument to [`rendezvous::SEND_CAPABILITY`]) without depending on the kernel's own
/// rights type.
///
/// **Five bits <!--count:rights-bits-->, and rights only ever narrow.** The kernel
/// filters every delegation against its own mask of all rights, so a bit defined here and missing
/// there is silently dropped at every delegation; the kernel asserts the two masks equal.
pub mod rights;

/// **The fault rendezvous: thread death becomes a message a supervisor holds**. When a thread faults or exits, the kernel delivers one message to the
/// supervision rendezvous its spawner designated, and the thread's corpse persists (dead until the
/// supervisor reaps it with revocation). Restart policy lives in userspace; the kernel never
/// relaunches anything. This module holds two conventions: a message-format convention and a
/// spawn-slot convention. No new system call and no new method. A thread that passes an
/// undefined number, bit or value dies with [`fault::EVENT_ARGUMENT`].
pub mod fault;

/// **What a granted user-mode cycle-counter read counts**, per architecture.
///
/// The kernel chooses what `PMCCFILTR_EL0` filters and which counter a grant opens, so this is a
/// promise at the boundary rather than a property of the instruction. It is a message-word
/// convention and not a method: no system call carries it.
/// A runtime wrapper returns one beside the count and the kernel's test checks the variant per
/// architecture. The three are **not the same quantity**: compare
/// [`cycle_counter::CycleMeaning`]s before comparing cycle figures across architectures.
pub mod cycle_counter;

/// Methods on an `Interrupt` capability. **How a userspace driver owns an interrupt.**
pub mod interrupt;

/// Methods on a `VirtualIo` capability. **How a driver operates a device it cannot point out of its
/// own direct memory access (DMA) region.** The kernel owns the queue addresses and the notify; the driver builds
/// requests in its DMA region and submits through here.
#[doc(alias = "virtio")]
pub mod virtual_io;

/// Methods on a `MemoryRegion` capability. **How a process spends its own memory.**
pub mod memory_region;

/// **Which figure a [`memory_region::USAGE`] asks for**, in pages (the names and numbers are fixed). [`SIZE_PAGES`](usage::SIZE_PAGES), [`COMMITTED`](usage::COMMITTED) and
/// [`CHILDREN`](usage::CHILDREN) are this region's; [`FRAMES`](usage::FRAMES) and the object kinds
/// count **the whole subtree**, bump-only like a watermark: where the budget went, not what lives.
///
/// # BUGS
///
/// - Notification and timer objects have no record, so the object rows under-count a region that
///   holds either. A record for each is a new wire number, and so a question for an architect.
pub mod usage;

/// Methods on a `PageFrame` capability. **A physical page a process holds, maps, and shares.**
pub mod page_frame;

/// Methods on a `PortRange` capability. **A range
/// of x86 I/O ports a driver holds.**
///
/// A `PortRange` capability is not invoked to *use* the ports: the holder executes `in`/`out`
/// directly, and the kernel enforces the grant through the I/O permission bitmap of the task state segment (TSS) at context
/// switch, with no system call on the data path. The one method is administrative, mirroring
/// [`page_frame::REVOKE`]'s take-back meaning on a `DeviceFrame`.
pub mod port_range;

/// **How far apart the registers of the console's universal asynchronous receiver-transmitter (UART) are**. Not a capability's methods: the start word the kernel passes the progenitor,
/// and the progenitor its console and input drivers.
pub mod uart;

pub mod layout;

/// **Where a message contract puts its operation**: bits 63 to 56, the top byte of a request's
/// first word. Each message contract of this crate ([`audio_output`], [`block`], [`byte_sink`],
/// `clock`, [`compositor`], `domain_name_resolution`, [`entropy`], [`file_system`], [`graphics`],
/// [`jh7110_clock_and_reset`], [`socket`], [`terminal`] and [`universal_serial_bus_transfer`]) puts
/// its `Operation` there, so a receiver finds the operation of any of their requests the same way.
/// Each of those modules' `VERSION` covers this position, as it covers every field of its words.
/// This crate's [`VERSION`] does not, because the kernel carries a message's words without reading
/// them.
///
/// # Examples
/// ```
/// use moho_abi::{OPERATION_SHIFT, entropy};
///
/// let word = entropy::request(entropy::Operation::GET, 8)?;
/// assert_eq!(word >> OPERATION_SHIFT, u64::from(entropy::Operation::GET));
/// # Ok::<(), entropy::RequestError>(())
/// ```
// Index exception (2026-12-04): every message contract module shares this one position.
pub const OPERATION_SHIFT: u32 = 56;

pub mod service_error;

pub mod program_argument;

pub mod block;

pub mod block_roster;

pub mod byte_sink;

pub mod counter_frequency;

pub mod entropy;

pub mod environment;

#[doc(alias = "fs")]
pub mod file_system;

pub mod interfaces_note;

pub mod served_versions;

/// **Declare the minimum interface versions this program needs.** One line at module scope in
/// the program's root. It takes a `&[DeclaredInterface]` in ascending id order, each version read from the
/// interface crate's constant or lowered with
/// [`DeclaredInterface::with_minimum`](interfaces_note::DeclaredInterface::with_minimum), and places one [`InterfacesNote`](interfaces_note::InterfacesNote) in
/// [`NOTE_SECTION`](interfaces_note::NOTE_SECTION):
///
/// ```
/// # // The section name is an ELF one, and a Mach-O host refuses it, so `cargo test` on macOS
/// # // builds the example only where the note can exist.
/// # #[cfg(not(target_vendor = "apple"))]
/// # mod program_root {
/// moho_abi::carry_interfaces!(&[
///     moho_abi::interfaces_note::DeclaredInterface { id: 1, version: 1 },
/// ]);
/// # }
/// ```
///
/// An unsorted list is a compile error, and so is a big-endian target, whose readers expect a note
/// header this crate does not write. A program calls this macro once, in its root, and a library
/// never calls it. The static it declares is named `CARRIED_INTERFACES_NOTE` and exports the
/// provisional symbol `carried_interfaces_note`, so a second call anywhere in a program is a
/// duplicate symbol, refused when the program is built or linked:
///
/// ```compile_fail
/// mod first {
///     moho_abi::carry_interfaces!(&[
///         moho_abi::interfaces_note::DeclaredInterface { id: 1, version: 1 },
///     ]);
/// }
/// mod second {
///     moho_abi::carry_interfaces!(&[
///         moho_abi::interfaces_note::DeclaredInterface { id: 2, version: 1 },
///     ]);
/// }
/// fn main() {}
/// ```
#[macro_export]
macro_rules! carry_interfaces {
    ($list:expr) => {
        #[cfg(target_endian = "big")]
        ::core::compile_error!(
            "interfaces_note writes a little-endian note, which no reader of a big-endian file can walk"
        );
        #[used]
        #[unsafe(export_name = "carried_interfaces_note")] // provisional symbol name
        #[unsafe(link_section = ".note.nife.manifest")] // wire literal
        static CARRIED_INTERFACES_NOTE: $crate::interfaces_note::InterfacesNote<
            { $crate::interfaces_note::note_size_bytes($list.len()) },
        > = $crate::interfaces_note::InterfacesNote::of($list);
    };
}

#[cfg(feature = "domain_name_resolution")]
/// Carry this manifest in the program's own bytes: one line at module scope, any constant
/// `moho_abi::grant::Manifest`, and optionally its resolver zones, sorted, `""` for the root
/// ([`crate::capability_manifest_note::ZonedNote`]). It places one [`crate::capability_manifest_note::Note`] in the program's note section, which the program's
/// linker script must keep in a `PT_NOTE`. Two calls in one module fail to compile because the
/// static item name repeats; two calls in separate modules are not yet refused, and a reader should
/// refuse a file with two manifest notes.
//
/// ```
/// # use moho_abi::grant::*;
/// # const M: Manifest = Manifest {
/// #     program_argument: ProgramArgumentDeclaration::Forbidden,
/// #     memory_grant: MemoryGrantDeclaration::Forbidden,
/// #     file: FileGrantDeclaration::Forbidden,
/// #     directory: DirectoryGrantDeclaration::Forbidden,
/// #     short_options: NO_SHORT_OPTIONS, output: OutputDeclaration::Silent,
/// #     input: InputDeclaration::Forbidden, reports: false, interruptible: false,
/// #     clock: false, domain: false, configuration: false, entropy: false, network: false,
/// #     machine_statistics: false, reboot: false, sync: false, installer: false,
/// #     catalog: false, index_store: IndexStoreDeclaration::Forbidden,
/// #     activation_directory: false, console_input: false, startup: StartupContract::Native,
/// # };
/// # fn main() {
/// # // The section name is an ELF one, and a Mach-O host refuses it, so `cargo test` on macOS
/// # // builds the examples only where the note can exist.
/// # #[cfg(not(target_vendor = "apple"))]
/// # mod plain {
/// moho_abi::carry!(super::M);
/// # }
/// # #[cfg(not(target_vendor = "apple"))]
/// # mod zoned {
/// moho_abi::carry!(super::M, zones = &["example.net"]);
/// # }
/// # #[cfg(not(target_vendor = "apple"))]
/// # mod serviced {
/// moho_abi::carry!(super::M, service = true);
/// # }
/// # #[cfg(not(target_vendor = "apple"))]
/// # mod zoned_serviced {
/// moho_abi::carry!(super::M, zones = &["example.net"], service = true);
/// # }
/// # }
/// ```
//
/// Two calls in one module fail to compile because the static item name repeats:
///
/// ```compile_fail
/// # use moho_abi::grant::*;
/// # const M: Manifest = Manifest {
/// #     program_argument: ProgramArgumentDeclaration::Forbidden,
/// #     memory_grant: MemoryGrantDeclaration::Forbidden,
/// #     file: FileGrantDeclaration::Forbidden,
/// #     directory: DirectoryGrantDeclaration::Forbidden,
/// #     short_options: NO_SHORT_OPTIONS, output: OutputDeclaration::Silent,
/// #     input: InputDeclaration::Forbidden, reports: false, interruptible: false,
/// #     clock: false, domain: false, configuration: false, entropy: false, network: false,
/// #     machine_statistics: false, reboot: false, sync: false, installer: false,
/// #     catalog: false, index_store: IndexStoreDeclaration::Forbidden,
/// #     activation_directory: false, console_input: false, startup: StartupContract::Native,
/// # };
/// moho_abi::carry!(M);
/// moho_abi::carry!(M);
/// ```
///
/// Name: provisional. The static it emits is `MANIFEST_NOTE`, the note's own name with no
/// project word, so the crate can leave nife.
#[macro_export]
macro_rules! carry {
    ($manifest:expr) => {
        #[used]
        #[unsafe(link_section = ".note.nife.manifest")] // wire literal
        static MANIFEST_NOTE: $crate::capability_manifest_note::Note =
            $crate::capability_manifest_note::Note::of(&$manifest);
    };
    ($manifest:expr, zones = $zones:expr) => {
        #[used]
        #[unsafe(link_section = ".note.nife.manifest")] // wire literal
        static MANIFEST_NOTE: $crate::capability_manifest_note::ZonedNote<
            { $crate::capability_manifest_note::zoned_note_size_bytes($zones) },
        > = $crate::capability_manifest_note::ZonedNote::of::<
            { $crate::capability_manifest_note::zoned_descriptor_size_bytes($zones) },
        >(&$manifest, $zones);
    };
    ($manifest:expr, service = true) => {
        #[used]
        #[unsafe(link_section = ".note.nife.manifest")] // wire literal
        static MANIFEST_NOTE: $crate::capability_manifest_note::ServicedNote<
            { $crate::capability_manifest_note::serviced_note_size_bytes(&[]) },
        > = $crate::capability_manifest_note::ServicedNote::of::<
            { $crate::capability_manifest_note::serviced_descriptor_size_bytes(&[]) },
        >(&$manifest, &[], true);
    };
    ($manifest:expr, zones = $zones:expr, service = true) => {
        #[used]
        #[unsafe(link_section = ".note.nife.manifest")] // wire literal
        static MANIFEST_NOTE: $crate::capability_manifest_note::ServicedNote<
            { $crate::capability_manifest_note::serviced_note_size_bytes($zones) },
        > = $crate::capability_manifest_note::ServicedNote::of::<
            { $crate::capability_manifest_note::serviced_descriptor_size_bytes($zones) },
        >(&$manifest, $zones, true);
    };
}

#[cfg(feature = "domain_name_resolution")]
/// **Declare that this file server enforces subtree grants through `scope`.** One line at module
/// scope in the server's root, beside nothing else: a server carries no [`crate::grant::Manifest`]. It places one
/// [`crate::capability_manifest_note::SubtreeGrantsNote`] in the same note section and `PT_NOTE` a manifest uses.
///
/// Carrying it is a claim the loader acts on, so a build should hold it to account: the crate
/// must depend on `subtree_scope`, and its package declaration must say so too.
///
/// Two calls in one module fail to compile because the static item name repeats; two calls in
/// separate modules are not yet refused.
///
/// ```
/// # // A Mach-O host refuses the section, so `cargo test` on macOS builds the example only where
/// # // the note can exist.
/// # #[cfg(not(target_vendor = "apple"))]
/// # mod program_root {
/// moho_abi::carry_subtree_grants!(moho_abi::capability_manifest_note::Scope::SubtreeScope);
/// # }
/// ```
///
/// Name: provisional. The static it emits is `SUBTREE_GRANTS_NOTE`, the note's own name with no
/// project word, so the crate can leave nife.
#[macro_export]
macro_rules! carry_subtree_grants {
    ($scope:expr) => {
        #[used]
        #[unsafe(link_section = ".note.nife.manifest")] // wire literal
        static SUBTREE_GRANTS_NOTE: $crate::capability_manifest_note::SubtreeGrantsNote =
            $crate::capability_manifest_note::SubtreeGrantsNote::of($scope);
    };
}

#[cfg(feature = "domain_name_resolution")]
/// **Declare the owner-granted fields this program asks for**, beside its manifest note. One line
/// at module scope, for a manifest with at least one of `reboot`, `sync`, `installer`, `catalog`,
/// `index_store`, `activation_directory` or `console_input` set. A program that asks for none
/// carries no such note.
///
/// Two calls in one module fail to compile because the static item name repeats; two calls in
/// separate modules are not yet refused.
//
/// ```
/// # use moho_abi::grant::*;
/// # const M: Manifest = Manifest {
/// #     program_argument: ProgramArgumentDeclaration::Forbidden,
/// #     memory_grant: MemoryGrantDeclaration::Forbidden,
/// #     file: FileGrantDeclaration::Forbidden,
/// #     directory: DirectoryGrantDeclaration::Forbidden,
/// #     short_options: NO_SHORT_OPTIONS, output: OutputDeclaration::Silent,
/// #     input: InputDeclaration::Forbidden, reports: false, interruptible: false,
/// #     clock: false, domain: false, configuration: false, entropy: false, network: false,
/// #     machine_statistics: false, reboot: false, sync: false, installer: false,
/// #     catalog: false, index_store: IndexStoreDeclaration::Forbidden,
/// #     activation_directory: false, console_input: false, startup: StartupContract::Native,
/// # };
/// # const OWNER: Manifest = Manifest { reboot: true, ..M };
/// # fn main() {
/// # // A Mach-O host refuses the section, so `cargo test` on macOS builds the example only where
/// # // the note can exist.
/// # #[cfg(not(target_vendor = "apple"))]
/// # mod program_root {
/// moho_abi::carry_owner_grants!(super::OWNER);
/// # }
/// # }
/// ```
//
/// ```compile_fail
/// # use moho_abi::grant::*;
/// # const M: Manifest = Manifest {
/// #     program_argument: ProgramArgumentDeclaration::Forbidden,
/// #     memory_grant: MemoryGrantDeclaration::Forbidden,
/// #     file: FileGrantDeclaration::Forbidden,
/// #     directory: DirectoryGrantDeclaration::Forbidden,
/// #     short_options: NO_SHORT_OPTIONS, output: OutputDeclaration::Silent,
/// #     input: InputDeclaration::Forbidden, reports: false, interruptible: false,
/// #     clock: false, domain: false, configuration: false, entropy: false, network: false,
/// #     machine_statistics: false, reboot: false, sync: false, installer: false,
/// #     catalog: false, index_store: IndexStoreDeclaration::Forbidden,
/// #     activation_directory: false, console_input: false, startup: StartupContract::Native,
/// # };
/// moho_abi::carry_owner_grants!(M);
/// ```
//
/// Name: provisional, minted 2026-12-17 (UTC) by lane/4830-vouched-asks.
#[macro_export]
macro_rules! carry_owner_grants {
    ($manifest:expr) => {
        #[used]
        #[unsafe(link_section = ".note.nife.manifest")] // wire literal
        static OWNER_GRANTS_NOTE: $crate::capability_manifest_note::OwnerGrantsNote =
            $crate::capability_manifest_note::OwnerGrantsNote::of(&$manifest);
    };
}

pub mod grant;

pub mod blank_disk;

pub mod partition_type;

pub mod terminal;

pub mod universal_serial_bus_transfer;

pub mod audio_output;

pub mod graphics;

pub mod compositor;

pub mod jh7110_clock_and_reset;

pub mod socket;

pub mod program_start;

#[cfg(target_has_atomic = "64")]
pub mod clock;

#[cfg(target_has_atomic = "64")]
pub mod current_cpu;

#[cfg(feature = "domain_name_resolution")]
pub mod capability_manifest_note;

#[cfg(feature = "domain_name_resolution")]
pub mod domain_name_resolution;

#[cfg(all(target_has_atomic = "64", target_pointer_width = "64"))]
pub mod machine_statistics;

/// **Every system call and method as a typed call**, and the bits each method defines in its
/// argument words. A call is a [`Call`](system_call::Call): the number and six words to trap with,
/// and how to read the six words the kernel answers. This crate makes no call, so a program keeps
/// its own trap. Written, with the constants of every module above, from `method-table.toml`.
///
/// A method's own refusals leave out the two every method shares: [`Error::NoSuchSlot`] when the
/// slot it is invoked on is empty, and [`Error::NotPermitted`] when that capability lacks a right
/// the method reads.
///
/// *(Module, type, function and mask names provisional.)*
// Generated as one line per item; tests/method_table compares it with the table, not rustfmt.
#[rustfmt::skip]
pub mod system_call;

// Index exception (2026-10-12): the error every child module returns stays at the root, because
// the generator of the standard library's copy inlines only `pub mod` children, and a public `error` module would be a
// new path.
/// What went wrong, returned as a **negative** `x0`; each variant says when it is answered.
///
/// # Examples
/// ```
/// use moho_abi::Error;
///
/// // "There is nothing there" and "there was something there and it is gone" are different facts,
/// // and a writer branches on them in **opposite** directions: a program never granted a stdout
/// // keeps running and prints into the void; a program whose reader has exited must end. Both used
/// // to arrive as NoSuchSlot, so the only available behavior was the wrong one for a pipeline.
/// assert_ne!(Error::NoSuchSlot, Error::Gone);
/// assert_eq!(Error::NoSuchSlot as i64, -1);
/// assert_eq!(Error::Gone as i64, -11);
///
/// // And the one that is deliberately NOT split: "gone" and "not yours" are one error, because
/// // telling them apart would let a supervisor probe the thread id space of children it has no
/// // relationship with. `Gone` can be told apart for the opposite reason: the capability is
/// // already in the caller's own capability table, so its death reveals nothing new.
/// assert_eq!(Error::NotSupervised as i64, -10);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i64)]
pub enum Error {
    /// **The slot is empty.** Not "permission denied": there is nothing there, and there is no
    /// way to name the thing you wanted. This is what no-ambient-authority *feels like*.
    ///
    /// A capability to a thread that has been reaped answers this as well, not [`Error::Gone`]:
    /// once the thread is reaped, nothing is left to name it.
    NoSuchSlot = -1,

    /// The capability is real, but it is not that kind of object: a method of one kind invoked on
    /// another, or an argument word naming a capability of the wrong kind. Method numbers are
    /// unique across the interface, so the kernel knows which kind the caller meant.
    WrongObject = -2,

    /// You hold the capability, but not with those rights. Rights only ever narrow on
    /// delegation, so somebody upstream chose this.
    ///
    /// **Or the object refuses the operation whatever the rights.** Two cases. A
    /// [`rendezvous::SEND`], [`rendezvous::SEND_CAPABILITY`] or [`rendezvous::CALL`] naming a rendezvous
    /// that carries a hardware interrupt, which takes no message from any program. Nothing is delivered, queued or delegated,
    /// and the caller does not block. And a mapping ([`address_space::MAP_INTO`],
    /// [`page_frame::MAP`]) that would leave one page writable through one mapping and executable
    /// through another in the same address space. Nothing is mapped.
    NotPermitted = -3,

    /// The pointer you passed is not memory **you** could have touched yourself.
    ///
    /// The most interesting error here: a kernel that follows a user
    /// pointer using its own authority is the confused deputy, and this is the refusal.
    BadPointer = -4,

    /// **Reserved.** It once answered a method or a value the object did not serve. An undefined
    /// method number and a value outside an enumerated word now fault the caller, so no kernel
    /// answers -5, and the number is never reused.
    BadMethod = -5,

    /// **Reserved.** It once answered a system call number that is not one of the five
    /// <!--count:system_calls-->. An undefined system call number now faults the caller, so no
    /// kernel answers -6, and the number is never reused.
    BadSystemCall = -6,

    /// **The memory region is exhausted.** The process ran out of the memory it was handed. The
    /// kernel is untouched: this is a budget, not a failure of the machine.
    OutOfMemory = -7,

    /// **A device operation was refused.** For virtio `NOTIFY`, this means a descriptor pointed
    /// outside the driver's DMA region and the device was not allowed to touch it.
    DeviceRefused = -8,

    /// **The thread is still running.** [`rendezvous::REAP`] collects a corpse, and this one is not
    /// one yet. Distinct from `NotPermitted` on purpose: "you may not kill" and "no
    /// such child" are different facts, and a restart policy branches on them differently (wait, or
    /// escalate to the owner's `memory_region::DESTROY`, versus give up on that thread id).
    StillAlive = -9,

    /// **This rendezvous does not supervise a thread by that thread id.** Another supervisor's child, one
    /// already collected, or a thread id whose generational name is stale. One error for all three
    /// deliberately: distinguishing "gone" from "not yours" would let a supervisor probe the thread id
    /// space of children it has no relationship with.
    NotSupervised = -10,

    /// **The capability names an object that no longer exists**: the slot is not empty, but the thing it named was destroyed, its region
    /// reclaimed or the rendezvous revoked while a thread was blocked inside an IPC on it. Nothing
    /// happened.
    ///
    /// A thread that has exited or died answers `Gone` only until it is reaped: a supervised corpse
    /// waits for [`rendezvous::REAP`], and an unsupervised thread waits for the reaper to free it.
    /// A thread doomed by its region's `DESTROY` answers `Gone` the same way. Once the thread is
    /// reaped, the same capability answers [`Error::NoSuchSlot`].
    ///
    /// Distinct from [`Error::NoSuchSlot`] because a writer branches on the two in opposite
    /// directions: a program never granted a stdout prints into the void, and one whose reader has
    /// exited must end. It reveals nothing [`Error::NotSupervised`] hides, since the caller already
    /// holds the capability. The byte-sink contract builds on this.
    Gone = -11,

    // -12 to -15 are reserved and never reused: they were the reboot object's four reasons,
    // which its answer now carries in word 1 (`reboot::NO_RESET_MECHANISM` and the three after it).
    /// **An argument word holds a value the method refuses**: a count of zero, a range past the
    /// end, an offset outside a device's registers, a slot index past the table, an address with
    /// nothing mapped, or an address space that is not the caller's own. An empty slot is
    /// [`Error::NoSuchSlot`], and undefined bits and values fault the caller instead.
    /// *(Name provisional.)*
    InvalidArgument = -16,

    /// **The object is not in a state that admits the method**: a thread not yet started or already
    /// started, a badge already set, a notification already bound, a region still in use, an address
    /// space that already has a holder. Building a process has three more:
    /// [`thread_control_block::CONFIGURE`] joining a thread whose own table is not empty,
    /// [`thread_control_block::CAPABILITY_INSERT`] on a thread that has joined a process, and
    /// [`process::CAPABILITY_INSERT`] on a process no thread has joined.
    /// *(Name provisional.)*
    WrongState = -17,

    /// **One process's table is full**: the capability table of the caller or of the process it
    /// builds, or a process's thread limit. Freeing an entry of that process lets the call
    /// succeed. The pair with [`Error::SystemTableFull`] is the Portable Operating System Interface (POSIX) pair `EMFILE` and `ENFILE`.
    /// *(Name provisional.)*
    TableFull = -18,

    /// **A table the kernel keeps for the whole system is full**: the object registry, the region
    /// table or the kernel stacks. Nothing one process frees in its own tables helps directly.
    /// *(Name provisional.)*
    SystemTableFull = -19,

    /// **The slot asked for is already occupied**: an explicit target of
    /// [`thread_control_block::CAPABILITY_INSERT`] or [`process::CAPABILITY_INSERT`] that holds a
    /// capability. Nothing is copied.
    /// *(Name provisional.)*
    SlotOccupied = -20,
}

// Index exception (2026-10-12): the decode of the error above, kept beside it for the same reason.
/// Decode a negative system call return into its `Error`. The refusal is the word itself, handed
/// back for a result or for a negative this crate does not know.
///
/// # Examples
/// ```
/// use moho_abi::Error;
///
/// // A successful `invoke` returning a handle, a count, or nothing.
/// assert_eq!(Error::try_from(0), Err(0));
/// assert_eq!(Error::try_from(4096), Err(4096));
///
/// // A refusal, decoded on the userspace side of the boundary.
/// assert_eq!(Error::try_from(-1), Ok(Error::NoSuchSlot));
/// assert_eq!(Error::try_from(-4), Ok(Error::BadPointer));
///
/// // A number that is not one of the kernel's errors is not decoded as one. That is what lets a
/// // wire contract layered on top tell "no capability" from "no".
/// assert_eq!(Error::try_from(-99), Err(-99));
/// ```
impl TryFrom<i64> for Error {
    type Error = i64;

    fn try_from(word: i64) -> Result<Self, i64> {
        Ok(match word {
            -1 => Error::NoSuchSlot,
            -2 => Error::WrongObject,
            -3 => Error::NotPermitted,
            -4 => Error::BadPointer,
            -5 => Error::BadMethod,
            -6 => Error::BadSystemCall,
            -7 => Error::OutOfMemory,
            -8 => Error::DeviceRefused,
            -9 => Error::StillAlive,
            -10 => Error::NotSupervised,
            -11 => Error::Gone,
            -16 => Error::InvalidArgument,
            -17 => Error::WrongState,
            -18 => Error::TableFull,
            -19 => Error::SystemTableFull,
            -20 => Error::SlotOccupied,
            _ => return Err(word),
        })
    }
}

// Index exception (2026-11-14): the trait impls of the error above stay beside it, because the
// generator of the standard library's copy inlines only `pub mod` children.
impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Error::NoSuchSlot => "the capability slot is empty",
            Error::WrongObject => "the capability is not that kind of object",
            Error::NotPermitted => {
                "the capability lacks the rights, or the object refuses the operation"
            }
            Error::BadPointer => "the pointer is not memory the caller could touch itself",
            Error::BadMethod => "reserved: no such method on that object",
            Error::BadSystemCall => "reserved: no such system call",
            Error::OutOfMemory => "the memory region is exhausted",
            Error::DeviceRefused => "a device operation was refused",
            Error::StillAlive => "the thread is still running",
            Error::NotSupervised => "this rendezvous does not supervise a thread by that id",
            Error::Gone => "the capability names an object that no longer exists",
            Error::InvalidArgument => "an argument holds a value the method refuses",
            Error::WrongState => "the object is not in a state that admits the method",
            Error::TableFull => "a table of one process is full",
            Error::SystemTableFull => "a table the kernel keeps for the whole system is full",
            Error::SlotOccupied => "the slot asked for is already occupied",
        })
    }
}

// Index exception (2026-11-14): the marker impl of the error above, kept beside its `Display`.
impl core::error::Error for Error {}

#[cfg(test)]
mod tests;
