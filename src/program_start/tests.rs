//! The program start interface's pinned identity.

extern crate std;

pinned_contract! {
    /// **This interface's numbers are pinned as literals**, here and not in the crate's own pinned
    /// lists, because this module's [`VERSION`](super::VERSION) covers them and the crate's does
    /// not. A change to any of them is a new version of the interface, so it fails here first.
    /// `every_public_number_is_pinned` reads this module's public constants against the `PINS`
    /// this list makes, so one added to this module without its pin fails there.
    crate::program_start::INTERFACE_ID => 20,
    crate::program_start::VERSION => 1,
}
