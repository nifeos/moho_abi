// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, MAP_INTO, virtual_address, mode, frame_slot)` -> 0. Map the frame in `frame_slot` into THIS
/// address space at `virtual_address`, read-only or read/write. Needs `WRITE` on the address-space capability;
/// the frame capability needs `READ` for a read-only mapping, `WRITE` for a writable one, the
/// [`page_frame::MAP`](super::page_frame::MAP) rule verbatim. Page tables and the revocation record are paid from the space's own
/// backing region; a mapping whose record cannot be afforded is refused (`OutOfMemory`), never left
/// invisible to revocation. A `MAP_READ_WRITE` of a page the space already maps as code, or a `MAP_CODE` of
/// one it already maps writable, is refused with `NotPermitted`: no page is writable through one
/// mapping and executable through another in one address space (W^X). The same frame
/// writable in one space and code in another maps.
/// A `DeviceFrame` maps device-typed and never executable, as `mode` says, under the frame rule:
/// `MAP_READ_WRITE` needs `WRITE`, `MAP_READ_ONLY` needs `READ` and maps read-only even when the
/// capability holds `WRITE`, and `MAP_CODE` is `NotPermitted`.
pub const MAP_INTO: u64 = 0x0200;

/// The mode of a map, in word 3 of [`MAP_INTO`], [`page_frame::MAP`](super::page_frame::MAP) and
/// [`memory_region::MAP`](super::memory_region::MAP): how to map the page. Read-only, read/write, or executable
/// code. Code is W^X: mapped read and execute,
/// never writable, and the kernel makes the I-cache coherent with the loader's data writes.
pub const MAP_READ_ONLY: u64 = 0;
/// Map read/write.
pub const MAP_READ_WRITE: u64 = 1;
/// Map executable code: readable and executable, never writable (W^X).
pub const MAP_CODE: u64 = 2;

/// `invoke(capability, LIST, cursor, 0, 0) -> (next_cursor, virtual_address, kind)` : list the pages
/// this space maps, one answer per call, in rising address order, changing none.
///
/// - `cursor` is a user virtual address, and the call looks at `cursor` and above. Start with 0 and
///   feed each `next_cursor` back. Any page-aligned address in the user half, its end included, is a
///   place to resume; a misaligned one or one past the user half is [`crate::Error::InvalidArgument`],
///   and any other negative first word is an [`crate::Error`].
/// - A page: `virtual_address` in x1 (a1 on RISC-V) is the first page mapped at or above `cursor`,
///   `kind` in x2 is [`MAP_READ_ONLY`], [`MAP_READ_WRITE`] or [`MAP_CODE`] as the page's own
///   page-table entry says, and `next_cursor` in x0 is the address after that page. A `DeviceFrame`
///   mapping reads as `MAP_READ_WRITE` or `MAP_READ_ONLY`, as it was mapped.
/// - A gap: one call examines at most a fixed number of page-table entries, which this crate does not
///   publish. When they run out before a mapped page, `kind` is [`UNMAPPED_GAP`], `virtual_address`
///   is `cursor`, and nothing is mapped from `cursor` up to `next_cursor`. Call again with
///   `next_cursor`.
/// - [`survey::DONE`](super::survey::DONE) in x0 means nothing is mapped at or above `cursor`.
///   It is 0, which is never the address after a page, so the typed call answers it as address 0:
///   compare `next_cursor.get()` with it.
/// - Every page the space maps is listed, a program's own image, stack and startup page included. Each
///   answer is true of the space's page tables when that call ran, so a page mapped or unmapped during
///   a listing may or may not appear in it.
/// - Needs [`rights::ENUMERATE`](super::rights::ENUMERATE), not `WRITE`.
pub const LIST: u64 = 0x0201;

/// The `kind` [`LIST`] answers when it ran out of page-table entries to examine before it found a
/// mapped page: nothing is mapped from the cursor it was given up to the `next_cursor` it answered.
/// Never a mode: [`MAP_INTO`] refuses it.
pub const UNMAPPED_GAP: u64 = 3;

/// `invoke(capability, UNMAP, virtual_address, _, _)` -> 0. **This space gives up the one page it maps
/// at `virtual_address`, and no other holder is touched.** Needs `WRITE`, the authority [`MAP_INTO`] takes.
///
/// - One page per call; unmapping one page of a run leaves the rest mapped.
/// - A `virtual_address` misaligned or in the kernel half is [`crate::Error::BadPointer`], and one
///   with nothing mapped is [`crate::Error::InvalidArgument`]; either changes nothing. Not idempotent, deliberately. No capability is consumed or changed.
/// - The page is gone from every core's translation lookaside buffer (TLB) and from the mapping record before this returns.
/// - It reaches a running space: the capability keeps naming a space after a thread runs in it.
pub const UNMAP: u64 = 0x0202;

/// `invoke(capability, ADDRESS_WAIT, virtual_address, flags, expected)` -> `0` woken, `1` the word did not hold `expected`
/// **Address wait: park the calling
/// thread on the word at `virtual_address` in its own space if it still holds `expected`**, checked and parked
/// as one step against [`ADDRESS_WAKE`]. Semantics follow the thread system calls as built.
///
/// - `flags` is [`super::address_wait::PRIVATE`] `|` [`super::address_wait::WIDTH_32_BITS`]; any
///   other value, another width or the shared form included, faults the caller.
/// - The capability must name the caller's own space (`InvalidArgument`) with `READ` (`NotPermitted`).
/// - `virtual_address` must be 4-aligned, in the user half and mapped readable, else `BadPointer`.
/// - `Gone` if ended without a wake. A `0` may be spurious, so a caller re-checks its word. No
///   timeout yet. *(Name provisional; number stable.)*
pub const ADDRESS_WAIT: u64 = 0x0203;

/// `invoke(capability, ADDRESS_WAKE, virtual_address, flags, count)` -> the number of threads woken. **Address wake: release up to `count` threads parked
/// by [`ADDRESS_WAIT`] on the word at `virtual_address` in the caller's own space**, oldest first. `u64::MAX` wakes all.
/// Refuses what [`ADDRESS_WAIT`] refuses, except that the word need not be mapped: a wake reads no memory.
/// *(Name provisional; number stable.)*
pub const ADDRESS_WAKE: u64 = 0x0204;
// End of the part generated from method-table.toml.
