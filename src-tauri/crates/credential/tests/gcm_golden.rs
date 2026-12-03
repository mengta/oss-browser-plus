use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use credential::gcm::{gcm_decrypt, gcm_encrypt_with_iv};

const FIXTURE: &str = include_str!("../../../../test/fixtures/tauri-golden/gcm.json");

fn decode(value: &str) -> Vec<u8> {
    BASE64.decode(value).expect("valid base64")
}

#[test]
fn gcm_vectors_match_node_output() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let cases = fixture["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 6, "PREP-04 GCM 向量 6 组");

    for case in cases {
        let key = decode(case["input"]["keyB64"].as_str().expect("keyB64"));
        let iv = decode(case["input"]["ivB64"].as_str().expect("ivB64"));
        let plain = decode(case["input"]["plainB64"].as_str().expect("plainB64"));
        let expected = case["expected"]["cipherB64"].as_str().expect("cipherB64");

        let cipher = gcm_encrypt_with_iv(&key, &iv, &plain).expect("encrypt");
        assert_eq!(BASE64.encode(&cipher), expected);

        let back = gcm_decrypt(&key, &cipher).expect("decrypt");
        assert_eq!(back, plain);
    }
}

#[test]
fn wrong_key_or_bad_payload_returns_none() {
    let key = [1u8; 32];
    let other = [2u8; 32];
    let iv = [3u8; 12];
    let cipher = gcm_encrypt_with_iv(&key, &iv, b"hello").expect("encrypt");

    assert!(gcm_decrypt(&other, &cipher).is_none(), "错 key 返回 None");
    assert!(gcm_encrypt_with_iv(&key[..31], &iv, b"hello").is_none());
    assert!(gcm_encrypt_with_iv(&key, &iv[..11], b"hello").is_none());
    assert!(
        gcm_decrypt(&key, &cipher[..27]).is_none(),
        "短 payload 返回 None"
    );
    assert!(
        gcm_decrypt(&key[..16], &cipher).is_none(),
        "非 32B key 返回 None"
    );
}
