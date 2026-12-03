use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use credential::legacy::{
    legacy_cipher, legacy_decipher, LEGACY_DEFAULT_ALGORITHM, LEGACY_DEFAULT_KEY,
};

const FIXTURE: &str = include_str!("../../../../test/fixtures/tauri-golden/legacy-cbc.json");

#[test]
fn legacy_vectors_match_node_output() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let cases = fixture["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 6, "PREP-04 legacy 向量 6 组");

    for case in cases {
        let input = &case["input"];
        let algorithm = input["algorithm"].as_str().expect("algorithm");
        let plain = input["plain"].as_str().expect("plain");
        let key_b64 = input["keyB64"].as_str().unwrap_or_default();
        let key = if key_b64.is_empty() {
            LEGACY_DEFAULT_KEY.to_vec()
        } else {
            BASE64.decode(key_b64).expect("key base64")
        };
        let expected = case["expected"]["cipherHex"].as_str().expect("cipherHex");

        let cipher = legacy_cipher(plain, &key, Some(algorithm)).expect("cipher");
        assert_eq!(cipher, expected, "algorithm={algorithm}");

        let back = legacy_decipher(&cipher, &key, Some(algorithm)).expect("decipher");
        assert_eq!(back, plain);
    }
}

#[test]
fn default_algorithm_is_aes192() {
    assert_eq!(LEGACY_DEFAULT_ALGORITHM, "aes192");
    let cipher = legacy_cipher("a", LEGACY_DEFAULT_KEY, None).expect("cipher");
    assert_eq!(cipher.len(), 32);
    assert_eq!(
        legacy_decipher(&cipher, LEGACY_DEFAULT_KEY, None).unwrap(),
        "a"
    );
}

#[test]
fn odd_hex_and_unknown_algorithm_return_none() {
    assert!(legacy_decipher("abc", LEGACY_DEFAULT_KEY, Some("aes128")).is_none());
    assert!(legacy_cipher("x", LEGACY_DEFAULT_KEY, Some("aes512")).is_none());
    assert!(legacy_decipher("ab", LEGACY_DEFAULT_KEY, Some("aes-512-cbc")).is_none());
    assert!(legacy_decipher("zz", LEGACY_DEFAULT_KEY, Some("aes128")).is_none());
}

#[test]
fn canonical_algorithm_names_are_accepted() {
    let long = legacy_cipher("hello", LEGACY_DEFAULT_KEY, Some("aes-256-cbc")).unwrap();
    assert_eq!(
        legacy_decipher(&long, LEGACY_DEFAULT_KEY, Some("aes256")).unwrap(),
        "hello"
    );
}
