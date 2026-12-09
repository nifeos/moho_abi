//! The served-versions set's tests: the reply word's layout, the refusals of a set no server may
//! answer, and which version a set serves a client's minimum at.

extern crate std;

use super::*;

/// The worked example of the module: a server broken to 3.0 that still serves 2.4.
#[test]
fn the_reply_word_puts_the_current_version_low_and_the_previous_high() {
    let served = ServedVersions::with_previous(0x0003_0000, 0x0002_0004);
    assert_eq!(served.word(), 0x0002_0004_0003_0000);
    assert_eq!(
        ServedVersions::current_only(0x0001_0000).word(),
        0x0001_0000
    );
    assert_eq!(ServedVersions::from_word(served.word()), Ok(served));
    assert_eq!(served.current(), InterfaceVersion::new(3, 0));
    assert_eq!(served.previous(), Some(InterfaceVersion::new(2, 4)));
}

/// A client's minimum is served by the version of its generation, when that version's additions
/// part is at least the minimum's, and by no other.
#[test]
fn a_minimum_is_served_by_the_version_of_its_generation() {
    let served = ServedVersions::with_previous(0x0003_0000, 0x0002_0004);
    assert_eq!(served.serving(0x0003_0000), Ok(InterfaceVersion::new(3, 0)));
    assert_eq!(served.serving(0x0002_0000), Ok(InterfaceVersion::new(2, 4)));
    assert_eq!(served.serving(0x0002_0004), Ok(InterfaceVersion::new(2, 4)));
    for refused in [0x0002_0005, 0x0003_0001, 0x0001_0000, 0x0004_0000] {
        assert_eq!(
            served.serving(refused),
            Err(NotServed {
                minimum: refused,
                served: served.word()
            })
        );
    }
    let one = ServedVersions::current_only(0x0002_0004);
    assert_eq!(one.serving(0x0002_0001), Ok(InterfaceVersion::new(2, 4)));
    assert!(one.serving(0x0001_0000).is_err());
}

/// A refusal names both sides, the minimum and every version served.
#[test]
fn a_refusal_names_the_minimum_and_the_served_set() {
    let served = ServedVersions::with_previous(0x0003_0000, 0x0002_0004);
    let refusal = served.serving(0x0001_0000).unwrap_err();
    assert_eq!(
        std::format!("{refusal}"),
        "needs version 0x10000, and the server serves 0x30000 and 0x20004"
    );
    let refusal = ServedVersions::current_only(0x0002_0000)
        .serving(0x0001_0000)
        .unwrap_err();
    assert_eq!(
        std::format!("{refusal}"),
        "needs version 0x10000, and the server serves 0x20000"
    );
}

/// Each refusal of a set says which rule it breaks.
#[test]
fn a_refused_set_says_why() {
    let said = |refusal: DecodeError| std::format!("{refusal}");
    assert_eq!(
        said(DecodeError::NoCurrentVersion),
        "the set names no current version"
    );
    assert_eq!(
        said(DecodeError::BreakingPartTooLarge {
            version: 0x8000_0000
        }),
        "version 0x80000000 has a breaking part of 0x8000 or more"
    );
    assert_eq!(
        said(DecodeError::PreviousNotOlder {
            current: 0x0002_0000,
            previous: 0x0002_0001
        }),
        "previous version 0x20001 is not of a generation before current version 0x20000"
    );
}

/// A set no server may answer is refused, by the constructor and by the reader alike.
#[test]
fn a_set_no_server_may_answer_is_refused() {
    assert_eq!(
        ServedVersions::new(0, None),
        Err(DecodeError::NoCurrentVersion)
    );
    assert_eq!(
        ServedVersions::new(0x8000_0000, None),
        Err(DecodeError::BreakingPartTooLarge {
            version: 0x8000_0000
        })
    );
    assert_eq!(
        ServedVersions::new(0x0003_0000, Some(0x8000_0000)),
        Err(DecodeError::BreakingPartTooLarge {
            version: 0x8000_0000
        })
    );
    for previous in [0x0003_0000, 0x0003_0001, 0x0004_0000] {
        assert_eq!(
            ServedVersions::new(0x0003_0000, Some(previous)),
            Err(DecodeError::PreviousNotOlder {
                current: 0x0003_0000,
                previous
            })
        );
    }
    assert_eq!(
        ServedVersions::from_word(0x0002_0000_0000_0000),
        Err(DecodeError::NoCurrentVersion)
    );
    // A service refusal is a negative word, and no set reads as one.
    let unknown_operation = crate::service_error::Code::UnknownOperation.word() as u64;
    assert!(ServedVersions::from_word(unknown_operation).is_err());
}

/// The most a set can hold still reads as a result, never as a refusal.
#[test]
fn the_largest_set_keeps_bit_63_clear() {
    let largest = ServedVersions::with_previous(0x7fff_ffff, 0x7ffe_ffff);
    assert_eq!(largest.word() >> 63, 0);
    assert_eq!(
        crate::service_error::Code::from_word(largest.word() as i64),
        None
    );
}

/// A plain-number version, the breaking part zero, is a version like any other.
#[test]
fn a_plain_number_version_is_served() {
    let served = ServedVersions::current_only(1);
    assert_eq!(served.word(), 1);
    assert_eq!(served.serving(1), Ok(InterfaceVersion::new(0, 1)));
    assert!(served.serving(2).is_err());
}

/// The panicking constructors refuse what `new` refuses.
#[test]
#[should_panic(expected = "a served version is not zero")]
fn current_only_refuses_zero() {
    let _ = ServedVersions::current_only(0);
}

/// The panicking constructors refuse what `new` refuses.
#[test]
#[should_panic(expected = "an older generation's")]
fn with_previous_refuses_a_newer_previous() {
    let _ = ServedVersions::with_previous(0x0002_0000, 0x0003_0000);
}
