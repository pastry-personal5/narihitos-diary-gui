//! Lowercase hexadecimal text for stored digests and identifiers.
use sha2::{Digest, Sha256};

pub(crate) fn encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    encode(&Sha256::digest(bytes))
}

/// The form [`sha256`] writes: 64 characters, lowercase only.
pub(crate) fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_text_forms_are_fixed() {
        assert_eq!(encode(&[]), "");
        assert_eq!(encode(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(sha256(b""), empty);
        assert!(is_sha256(empty));
        for bad in [
            "",
            &empty[1..],
            &format!("{empty}0"),
            &empty.to_uppercase(),
            &"g".repeat(64),
            &"é".repeat(32),
        ] {
            assert!(!is_sha256(bad), "{bad}");
        }
    }
}
