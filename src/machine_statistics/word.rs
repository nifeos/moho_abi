//! **Word indices into the page.** The header line and each cpu line have their own namespaces: the
//! header's indices are absolute and live in [`header`], and a cpu line's offsets are relative to
//! the line's first word and live in [`line`]. A cpu word is `cpu(id) + line::OFFSET`. The two
//! submodules keep an absolute index and a relative offset from sharing a type-compatible
//! spelling, so `words[line::ONLINE]` is a visible mistake.

/// Words per 64-byte line.
///
/// Spelled `LINE_WORDS` so the name says what it counts.
pub const LINE_WORDS: usize = 8;

/// The first word of cpu `id`'s line. `id` is a cpu id, a name and not an index into the
/// online set.
#[must_use]
pub const fn cpu(id: usize) -> usize {
    LINE_WORDS * (1 + id)
}

/// **Absolute indices into the header line.**
pub mod header {
    /// [`MAGIC`](super::super::MAGIC), as a little-endian word.
    pub const MAGIC: usize = 0;
    /// Bytes per frame, so a reader can print bytes without assuming a page size.
    pub const FRAME_BYTES: usize = 1;
    /// How many ticks make a second, so a reader can turn tick counts into time without a clock.
    pub const TICK_HERTZ: usize = 2;
    /// Frames the allocator tracks in total.
    pub const TOTAL_FRAMES: usize = 3;
    /// Frames free right now. Words 5 to 7 after it are growth slots.
    pub const FREE_FRAMES: usize = 4;
}

/// **Offsets into one cpu's line**, added to [`cpu`](super::cpu)`(id)`.
pub mod line {
    /// 1 once the cpu has taken a tick. A cpu never seen stays 0.
    pub const ONLINE: usize = 0;
    /// Ticks this cpu spent running something other than its idle thread.
    pub const BUSY_TICKS: usize = 1;
    /// Ticks this cpu spent in its idle thread.
    pub const IDLE_TICKS: usize = 2;
    /// Context switches this cpu has made.
    pub const CONTEXT_SWITCHES: usize = 3;
    /// Interrupts this cpu has taken: timer, cross-cpu and device.
    pub const INTERRUPTS: usize = 4;
    /// Threads runnable on this cpu at its last tick, counting the running one unless it is idle.
    pub const RUNNABLE: usize = 5;
}
