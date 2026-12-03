use std::collections::BTreeMap;
use std::path::PathBuf;

use oss::signer_v1::{build_canonical_string, percent_encode_path, sign, SignInput};
use serde_json::Value;

fn fixture() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/fixtures/tauri-golden/signature-v1.json");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("读取签名向量失败 {}: {error}", path.display()));
    serde_json::from_str(&raw).expect("签名向量 JSON 解析失败")
}

fn string_map(value: Option<&Value>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(Value::Object(map)) = value {
        for (key, item) in map {
            out.insert(key.clone(), item.as_str().unwrap_or_default().to_string());
        }
    }
    out
}

const ACCESS_KEY_ID: &str = "LTAI-FIXTURE-ACCESS";
const ACCESS_KEY_SECRET: &str = "LTAI-FIXTURE-SECRET";

#[test]
fn canonical_string_and_signature_match_golden_vectors() {
    let document = fixture();
    let cases = document
        .get("cases")
        .and_then(Value::as_array)
        .expect("cases 数组缺失");
    assert_eq!(cases.len(), 8, "签名向量应为 8 组");

    for case in cases {
        let label = case.get("label").and_then(Value::as_str).unwrap_or("");
        let input = case.get("input").expect("input 缺失");
        let expected = case.get("expected").expect("expected 缺失");

        let headers = string_map(input.get("headers"));
        let parameters = string_map(input.get("parameters"));
        let method = input.get("method").and_then(Value::as_str).unwrap_or("GET");
        let resource_path = input
            .get("resourcePath")
            .and_then(Value::as_str)
            .unwrap_or("/");
        let expires = input.get("expires").and_then(Value::as_str);

        let signed = sign(&SignInput {
            method,
            resource_path,
            headers: &headers,
            parameters: &parameters,
            expires,
            access_key_id: ACCESS_KEY_ID,
            access_key_secret: ACCESS_KEY_SECRET,
        });

        assert_eq!(
            signed.canonical_string,
            expected
                .get("canonicalString")
                .and_then(Value::as_str)
                .unwrap_or(""),
            "canonicalString 不一致：{label}"
        );
        assert_eq!(
            signed.signature,
            expected
                .get("signature")
                .and_then(Value::as_str)
                .unwrap_or(""),
            "signature 不一致：{label}"
        );
        assert_eq!(
            signed.authorization,
            expected
                .get("authorization")
                .and_then(Value::as_str)
                .unwrap_or(""),
            "authorization 不一致：{label}"
        );
    }
}

#[test]
fn canonical_string_builder_matches_sign_helper() {
    let headers = BTreeMap::new();
    let parameters = BTreeMap::new();
    let input = SignInput {
        method: "GET",
        resource_path: "/demo-bucket",
        headers: &headers,
        parameters: &parameters,
        expires: None,
        access_key_id: ACCESS_KEY_ID,
        access_key_secret: ACCESS_KEY_SECRET,
    };
    assert_eq!(build_canonical_string(&input), "GET\n\n\n\n/demo-bucket");
}

#[test]
fn percent_encoding_keeps_chinese_keys_and_slash() {
    assert_eq!(
        percent_encode_path("/deep/dir/中文 对象.txt"),
        "/deep/dir/%E4%B8%AD%E6%96%87%20%E5%AF%B9%E8%B1%A1.txt"
    );
    assert_eq!(percent_encode_path("/a-b_c.d~e"), "/a-b_c.d~e");
}
