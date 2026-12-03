use oss::crc64::crc64_str;
use serde_json::Value;

#[test]
fn crc64_matches_prep04_golden() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/fixtures/tauri-golden/crc64.json"
    );
    let raw = std::fs::read_to_string(path).expect("read crc64 fixture");
    let doc: Value = serde_json::from_str(&raw).unwrap();
    let cases = doc["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 5, "PREP-04 共 5 组 crc64 向量");
    for case in cases {
        let input = case["input"]["utf8"].as_str().unwrap();
        let expected = case["expected"]["crc64"].as_str().unwrap();
        assert_eq!(crc64_str(input.as_bytes()), expected, "input={input:?}");
    }
}

#[test]
fn crc64_known_values() {
    assert_eq!(crc64_str(b"123456789"), "11051210869376104954");
    assert_eq!(crc64_str(b""), "0");
}
