use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use credential::envelope::{decode, encode, encode_legacy, Format};

const DEK: [u8; 32] = [7u8; 32];

#[test]
fn v2_and_v2d_roundtrip_six_cases() {
    for keyring_available in [true, false] {
        for plain in ["", "secret", "中文口令"] {
            let raw = encode(plain, &DEK, keyring_available).expect("encode");
            let prefix = if keyring_available {
                "enc:v2:"
            } else {
                "enc:v2d:"
            };
            assert!(raw.starts_with(prefix), "raw={raw}");

            let decoded = decode(&raw, Some(&DEK), false, true);
            assert_eq!(
                decoded.format,
                if keyring_available {
                    Format::V2
                } else {
                    Format::V2d
                }
            );
            assert_eq!(decoded.plain.as_deref(), Some(plain));
            assert_eq!(decoded.needs_upgrade, !keyring_available);
        }
    }
}

#[test]
fn v1_hex_roundtrip_three_cases() {
    for plain in ["", "旧版密文", "a"] {
        let raw = encode_legacy(plain).expect("legacy encode");
        let decoded = decode(&raw, Some(&DEK), false, true);
        assert_eq!(decoded.format, Format::V1);
        assert_eq!(decoded.plain.as_deref(), Some(plain));
        assert!(decoded.needs_upgrade);
    }
}

#[test]
fn v0_plain_requires_legacy_plain_flag() {
    assert_eq!(decode("", Some(&DEK), true, true).format, Format::Empty);
    assert_eq!(decode("", Some(&DEK), false, true).format, Format::Empty);

    for plain in ["plain text", "中文"] {
        let allowed = decode(plain, Some(&DEK), true, true);
        assert_eq!(allowed.format, Format::V0);
        assert_eq!(allowed.plain.as_deref(), Some(plain));
        assert!(allowed.needs_upgrade);

        let denied = decode(plain, Some(&DEK), false, true);
        assert_eq!(denied.format, Format::Corrupt);
        assert!(denied.plain.is_none());
    }
}

#[test]
fn corrupt_and_missing_dek_cases() {
    assert_eq!(decode("", Some(&DEK), false, true).format, Format::Empty);

    let raw = encode("secret", &DEK, true).unwrap();
    let without_dek = decode(&raw, None, false, true);
    assert_eq!(without_dek.format, Format::Corrupt);
    assert!(without_dek.plain.is_none());

    let wrong_dek = decode(&raw, Some(&[8u8; 32]), false, true);
    assert_eq!(wrong_dek.format, Format::Corrupt);

    assert_eq!(
        decode("enc:v2:AAAA", Some(&DEK), false, true).format,
        Format::Corrupt
    );
    assert_eq!(
        decode("enc:v2d:", Some(&DEK), false, true).format,
        Format::Corrupt
    );
    assert_eq!(
        decode("abcd", Some(&DEK), false, true).format,
        Format::Corrupt
    );
}

#[test]
fn encode_rejects_non_32_byte_dek() {
    assert!(encode("x", &[1u8; 16], true).is_none());
    assert!(encode("x", &[1u8; 31], true).is_none());
}

#[test]
fn encoded_payload_is_not_plaintext() {
    let raw = encode("LTAI-FIXTURE-SECRET", &DEK, true).unwrap();
    assert!(!raw.contains("LTAI-FIXTURE-SECRET"));
    assert!(!BASE64.encode("LTAI-FIXTURE-SECRET").is_empty());
}
