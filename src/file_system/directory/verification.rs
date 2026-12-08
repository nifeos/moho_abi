//! Machine-checked, because "a child can never exceed its parent" is the claim this whole
//! module exists to make and a test can only try the masks somebody thought of.

use super::*;

/// Falsification: replayable `falsifications/file_system.directory.verification.attenuate_never_widens.patch`
/// **Attenuation never widens, for every parent and every request.** `allows` is the only
/// question the server asks a rights set, so the property is stated in its terms: anything
/// the child permits, the parent permitted.
#[kani::proof]
fn attenuate_never_widens() {
    let parent = Rights(kani::any());
    let requested: u64 = kani::any();
    let needed: u64 = kani::any();
    let child = parent.attenuate(requested);
    // Raw bits beside the `allows` phrasing: a claim about subsets reads plainer as
    // `x & !y == 0` than as a double negation over a predicate.
    assert_eq!(
        child.bits() & !parent.bits(),
        0,
        "a child carries a bit the parent did not",
    );
    assert!(!child.allows(needed) || parent.allows(needed));
}

/// Falsification: replayable
/// `falsifications/file_system.directory.verification.a_grandchild_is_bounded_by_the_root.patch` And it never
/// widens **at any depth**, which is the property a tree walk depends on: two descents are
/// still bounded by the root. `attenuate` is idempotent-shaped rather than merely monotone, and
/// a proof is cheaper than trusting that AND is associative in code somebody may later rewrite.
#[kani::proof]
fn a_grandchild_is_bounded_by_the_root() {
    let root = Rights(kani::any());
    let a: u64 = kani::any();
    let b: u64 = kani::any();
    let needed: u64 = kani::any();
    let grandchild = root.attenuate(a).attenuate(b);
    assert_eq!(
        grandchild.bits() & !root.bits(),
        0,
        "a grandchild carries a bit the root did not",
    );
    assert!(!grandchild.allows(needed) || root.allows(needed));
}

/// Falsification: replayable
/// `falsifications/file_system.directory.verification.a_root_carries_nothing_undefined.patch` A root is bounded
/// by [`rights::ALL`], so a caller that invents a mask with unknown bits set cannot smuggle one
/// in and have some later version of this module give it a meaning.
#[kani::proof]
fn a_root_carries_nothing_undefined() {
    let mask: u64 = kani::any();
    assert!(Rights::root(mask).bits() & !rights::ALL == 0);
}
