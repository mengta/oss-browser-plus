use std::collections::BTreeMap;

use ram_sts::signer::{percent_encode, signature};
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../../test/fixtures/tauri-golden/rpc-signer.json");

#[test]
fn rpc_signature_vectors_match() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("rpc fixture");
    let cases = fixture["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 3);

    for case in cases {
        let mut params = BTreeMap::new();
        for (key, value) in case["params"].as_object().expect("params") {
            params.insert(key.clone(), value.as_str().expect("string").to_string());
        }
        let secret = case["secret"].as_str().expect("secret");
        let method = case["method"].as_str().expect("method");
        let expected = case["expected"]["signature"].as_str().expect("signature");
        assert_eq!(
            signature(&params, secret, method),
            expected,
            "case={}",
            case["name"].as_str().unwrap_or("")
        );
    }
}

#[test]
fn percent_encode_matches_rfc3986() {
    assert_eq!(percent_encode("a b"), "a%20b");
    assert_eq!(percent_encode("a+b"), "a%2Bb");
    assert_eq!(percent_encode("~-_.*'()"), "~-_.%2A%27%28%29");
    assert_eq!(percent_encode("中文"), "%E4%B8%AD%E6%96%87");
    assert_eq!(percent_encode("a/b"), "a%2Fb");
}
