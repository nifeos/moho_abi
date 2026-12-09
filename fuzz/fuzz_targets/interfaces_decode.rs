//! Fuzz the decoder with arbitrary bytes. An accepted descriptor must encode back to the same
//! bytes under its own descriptor format, and every reader of the list must agree with its records.

#![no_main]

use libfuzzer_sys::fuzz_target;
use moho_abi::interfaces_note::{
    DESCRIPTOR_FORMAT_ONE, DeclaredInterface, InterfaceVersion, Interfaces, MAXIMUM_INTERFACES,
    descriptor_size_bytes, encode_interfaces_format,
};

/// `encode_interfaces` takes its length as a constant, so each possible count has its own arm.
macro_rules! encode_any {
    ($version:expr, $list:expr, $($count:literal)*) => {
        match $list.len() {
            $($count => encode_interfaces_format::<{ descriptor_size_bytes($count) }>($version, $list).to_vec(),)*
            _ => unreachable!("the decoder accepted more than MAXIMUM_INTERFACES records"),
        }
    };
}

fn encode(version: u32, list: &[DeclaredInterface]) -> Vec<u8> {
    encode_any!(
        version,
        list,
        0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31
        32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61
        62 63 64
    )
}

fuzz_target!(|bytes: &[u8]| {
    let Ok(interfaces) = Interfaces::decode(bytes) else {
        return;
    };
    assert!(interfaces.len() <= MAXIMUM_INTERFACES);
    assert_eq!(bytes.len(), descriptor_size_bytes(interfaces.len()));
    assert_eq!(interfaces.is_empty(), interfaces.len() == 0);

    let list: Vec<DeclaredInterface> = interfaces.iter().collect();
    assert_eq!(list.len(), interfaces.len());
    assert_eq!(interfaces.iter().len(), interfaces.len());
    assert!(interfaces.iter().rev().eq(list.iter().rev().copied()));
    assert!(list.windows(2).all(|pair| pair[0].id < pair[1].id));
    let descriptor_format = interfaces.descriptor_format();
    assert_eq!(encode(descriptor_format, &list), bytes);

    for declared in &list {
        assert_eq!(interfaces.version_of(declared.id), Some(declared.version));
        assert_eq!(
            interfaces.check_served(declared.id, declared.version),
            Ok(())
        );
        // Whatever the host serves, the verdict follows the descriptor format's rule.
        for served in [
            0,
            u32::MAX,
            declared.version.wrapping_sub(1),
            declared.version.wrapping_add(1),
            declared.version ^ 0x0001_0000,
        ] {
            let expected = if descriptor_format == DESCRIPTOR_FORMAT_ONE {
                declared.version == served
            } else {
                InterfaceVersion::from_word(declared.version)
                    .is_served_by(InterfaceVersion::from_word(served))
            };
            let verdict = interfaces.check_served(declared.id, served);
            if expected {
                assert_eq!(verdict, Ok(()));
            } else {
                // `CheckServedError` is `#[non_exhaustive]`, so a caller reads its fields and
                // never builds one.
                let refusal = verdict.expect_err("a version the host does not serve");
                assert_eq!(refusal.interface, declared.id);
                assert_eq!(refusal.declared, declared.version);
                assert_eq!(refusal.served, served);
            }
        }
    }
    // The table check agrees with one check per entry: a host that serves each entry at its own
    // version passes, and a host one addition behind on every entry is refused at the first one.
    assert_eq!(interfaces.check_served_table(&list), Ok(()));
    let behind: Vec<DeclaredInterface> = list
        .iter()
        .map(|d| DeclaredInterface {
            id: d.id,
            version: d.version.wrapping_sub(1),
        })
        .collect();
    let first_refused = behind
        .iter()
        .find_map(|host| interfaces.check_served(host.id, host.version).err());
    assert_eq!(interfaces.check_served_table(&behind).err(), first_refused);
    // An id between or beyond the declared ones is absent, and an absent entry passes.
    for probe in [0, u64::MAX]
        .into_iter()
        .chain(list.iter().map(|d| d.id.wrapping_add(1)))
    {
        if list.iter().all(|d| d.id != probe) {
            assert_eq!(interfaces.version_of(probe), None);
            assert_eq!(interfaces.check_served(probe, 0), Ok(()));
        }
    }
});
