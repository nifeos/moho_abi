use super::{Code, Decoded, FIRST_SERVICE_CODE, LAST_SERVICE_CODE};

/// Every code in table order, with its ruled number.
const TABLE: [(Code, i64); 22] = [
    (Code::PermissionDenied, -256),
    (Code::NotFound, -257),
    (Code::InputOutputError, -258),
    (Code::ValueTooLarge, -259),
    (Code::BadHandle, -260),
    (Code::AlreadyExists, -261),
    (Code::CrossesDevices, -262),
    (Code::NotADirectory, -263),
    (Code::IsADirectory, -264),
    (Code::InvalidInput, -265),
    (Code::TooManyOpenFiles, -266),
    (Code::FileTooLarge, -267),
    (Code::StorageFull, -268),
    (Code::ReadOnlyFilesystem, -269),
    (Code::InvalidAttributeName, -270),
    (Code::Unsupported, -271),
    (Code::DirectoryNotEmpty, -272),
    (Code::FilesystemLoop, -273),
    (Code::AttributeNotFound, -274),
    (Code::UnknownOperation, -275),
    (Code::BadState, -276),
    (Code::Busy, -277),
];

/// **The numbers run down from -256 without a gap**, and each code's word decodes back to it.
#[test]
fn each_code_has_its_ruled_number_and_decodes_back() {
    for (index, (code, number)) in TABLE.iter().enumerate() {
        assert_eq!(code.word(), *number, "{code:?}");
        assert_eq!(
            *number,
            FIRST_SERVICE_CODE - index as i64,
            "{code:?} leaves a gap"
        );
        assert_eq!(Code::from_word(*number), Some(Decoded::Code(*code)));
    }
}

/// **A word decodes by its range alone**: a result is `None`, a word below the services' range is a
/// violation, a listed number is its code, and every other negative word keeps its number.
#[test]
fn a_word_decodes_by_its_range() {
    let edges = [i64::MIN, i64::MIN + 1, i64::MAX, i64::MAX - 1];
    for word in (-70_000_i64..=70_000).chain(edges) {
        let expected = if word >= 0 {
            None
        } else if word < LAST_SERVICE_CODE {
            Some(Decoded::ProtocolViolation)
        } else {
            Some(match TABLE.iter().find(|(_, number)| *number == word) {
                Some((code, _)) => Decoded::Code(*code),
                None => Decoded::Unrecognized(word),
            })
        };
        assert_eq!(Code::from_word(word), expected, "{word}");
    }
    assert_eq!(FIRST_SERVICE_CODE, -256);
    assert_eq!(LAST_SERVICE_CODE, -4095);
    assert_eq!(Code::from_word(-255), Some(Decoded::Unrecognized(-255)));
    assert_eq!(Code::from_word(-4095), Some(Decoded::Unrecognized(-4095)));
    assert_eq!(Code::from_word(-4096), Some(Decoded::ProtocolViolation));
}

/// **Each code prints a sentence of its own.**
#[test]
fn each_code_prints_a_distinct_sentence() {
    extern crate std;
    use std::string::ToString;
    let sentences: std::vec::Vec<_> = TABLE.iter().map(|(code, _)| code.to_string()).collect();
    for (index, sentence) in sentences.iter().enumerate() {
        assert!(!sentence.is_empty());
        assert!(
            !sentences[index + 1..].contains(sentence),
            "{sentence} twice"
        );
    }
}
