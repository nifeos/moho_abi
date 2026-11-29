// Generated from method-table.toml by tests/method_table: edit the table, then run
// `MOHO_ABI_REGENERATE=1 cargo test --test method_table`.
/// `invoke(capability, REBOOT, _, _, _)`. **On success it does not return**: the kernel asks the firmware
/// for a cold reset (PSCI `SYSTEM_RESET` on aarch64, the SBI's system reset (SRST) extension,
/// type 1, on riscv64, and on `x86_64` the reset register that the firmware's Advanced
/// Configuration and Power Interface (ACPI) tables describe, then port `0xCF9`, then the 8042).
///
/// **When every route was refused it returns an answer, not a refusal**: word 0 is 0 (the machine
/// did not reset) and word 1 the reason, one of [`NO_RESET_MECHANISM`], [`RESET_NOT_SUPPORTED`],
/// [`RESET_DENIED`] and [`RESET_DID_NOT_HAPPEN`]. The firmware's raw code is on the kernel console
/// just before. A refusal of the call itself, such as `WrongObject`, is a negative word 0 with zeros
/// after it.
///
/// **It syncs nothing**: a caller with a writable filesystem asks it to sync
/// and waits for the reply first. A firmware that accepts the call and hangs looks the same as a
/// slow reset from inside the machine. It is built only with the `unstable` feature.
pub const REBOOT: u64 = 0x0D00;

/// [`REBOOT`]'s word 1: **no route exists to ask for a reset**, such as an aarch64 device tree with
/// no usable `/psci`. *(Name provisional.)*
pub const NO_RESET_MECHANISM: u64 = 1;
/// **The firmware does not offer a reset**: `NOT_SUPPORTED` from the Power State Coordination
/// Interface (PSCI) or the Supervisor Binary Interface (SBI). *(Name provisional.)*
pub const RESET_NOT_SUPPORTED: u64 = 2;
/// **The firmware refused this caller** (PSCI or SBI `DENIED`). *(Name provisional.)*
pub const RESET_DENIED: u64 = 3;
/// **The reset was asked for and the machine is still running** (every `x86_64` route tried, or
/// any other PSCI or SBI code). *(Name provisional.)*
pub const RESET_DID_NOT_HAPPEN: u64 = 4;
// End of the part generated from method-table.toml.

/// **Why the machine did not restart, from PSCI**:
/// `SYSTEM_RESET`'s return (Arm document `DEN0022`) as the reason `REBOOT` answers in word 1.
/// `NOT_SUPPORTED` (-1) is [`RESET_NOT_SUPPORTED`], `DENIED` (-3) is [`RESET_DENIED`], and any
/// other code means the reset was asked for and the machine is still running. The raw code is
/// on the kernel console. *(Name provisional.)*
pub const fn from_psci(code: i64) -> u64 {
    match code {
        -1 => RESET_NOT_SUPPORTED,
        -3 => RESET_DENIED,
        _ => RESET_DID_NOT_HAPPEN,
    }
}

/// **The same, from SBI SRST** `system_reset`'s `sbiret.error`: `SBI_ERR_NOT_SUPPORTED` (-2) and
/// `SBI_ERR_DENIED` (-4). *(Name provisional.)*
pub const fn from_sbi(code: i64) -> u64 {
    match code {
        -2 => RESET_NOT_SUPPORTED,
        -4 => RESET_DENIED,
        _ => RESET_DID_NOT_HAPPEN,
    }
}
