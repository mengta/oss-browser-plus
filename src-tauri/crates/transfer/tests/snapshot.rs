use serde_json::Value;
use transfer::task::{percent_of, Prog, Registry, TaskSnapshot, TaskStatus, TaskType};

fn build_snapshot(case_input: &Value) -> TaskSnapshot {
    let extra = &case_input["extra"];
    let prog = &case_input["prog"];
    let loaded = prog["loaded"].as_u64().unwrap();
    let total = prog["total"].as_u64().unwrap();
    TaskSnapshot {
        task_id: case_input["taskId"].as_str().unwrap().to_string(),
        task_type: case_input["type"].as_str().unwrap().to_string(),
        status: extra["status"].as_str().unwrap_or("waiting").to_string(),
        percent: percent_of(loaded, total),
        prog: Prog { loaded, total },
        speed: extra["speed"].as_u64().unwrap_or(0),
        message: extra["message"].as_str().unwrap_or("").to_string(),
        ec_code: extra["ecCode"].as_str().unwrap_or("").to_string(),
        request_id: extra["requestId"].as_str().unwrap_or("").to_string(),
        from: extra.get("from").filter(|value| !value.is_null()).cloned(),
        to: extra.get("to").filter(|value| !value.is_null()).cloned(),
        check_points: None,
        crc64_str: None,
        hash_crc64ecma: None,
        retry_times: extra["retryTimes"].as_u64().map(|value| value as u32),
        provider: None,
    }
}

#[test]
fn snapshot_matches_prep04_golden() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/fixtures/tauri-golden/snapshot.json"
    );
    let raw = std::fs::read_to_string(path).expect("read snapshot fixture");
    let doc: Value = serde_json::from_str(&raw).unwrap();
    let cases = doc["cases"].as_array().expect("cases array");
    assert!(!cases.is_empty());
    for case in cases {
        let input = &case["input"];
        let expected = &case["expected"];
        let snapshot = build_snapshot(input);
        let got = serde_json::to_value(&snapshot).unwrap();
        assert_eq!(&got, expected, "case {}", input["taskId"]);
    }
}

#[test]
fn percent_rounds_half_up_and_guards_zero_total() {
    assert_eq!(percent_of(0, 100), 0);
    assert_eq!(percent_of(37, 100), 37);
    assert_eq!(percent_of(100, 100), 100);
    assert_eq!(percent_of(5, 0), 0);
    assert_eq!(percent_of(1, 2), 50);
}

#[test]
fn registry_creates_unique_ids_with_type_prefix() {
    let registry = Registry::new();
    let up1 = registry.create(TaskType::Upload, None, None, 100);
    let up2 = registry.create(TaskType::Upload, None, None, 100);
    let down = registry.create(TaskType::Download, None, None, 50);

    assert!(up1.starts_with("up-"), "{up1}");
    assert!(up2.starts_with("up-"), "{up2}");
    assert!(down.starts_with("down-"), "{down}");
    assert_ne!(up1, up2);

    let task = registry.get(&up1).unwrap();
    assert_eq!(task.status, TaskStatus::Waiting);
    assert_eq!(task.task_type, TaskType::Upload);
    assert_eq!(registry.list().len(), 3);
}

#[test]
fn progress_is_monotonic_but_resettable() {
    let registry = Registry::new();
    let id = registry.create(TaskType::Upload, None, None, 100);
    registry.update_progress(&id, 40, 100).unwrap();
    assert_eq!(registry.snapshot_of(&id).unwrap().percent, 40);
    // 回退不降低 percent
    registry.update_progress(&id, 20, 100).unwrap();
    assert_eq!(registry.snapshot_of(&id).unwrap().percent, 40);
    // 重试重置
    registry.reset_progress(&id, 10, 100).unwrap();
    assert_eq!(registry.snapshot_of(&id).unwrap().percent, 10);
}

#[test]
fn status_literals_are_restricted_set() {
    for status in [
        TaskStatus::Waiting,
        TaskStatus::Started,
        TaskStatus::Paused,
        TaskStatus::Failed,
        TaskStatus::Finished,
        TaskStatus::Canceled,
    ] {
        let literal = status.as_str();
        assert!(
            ["waiting", "started", "paused", "failed", "finished", "canceled"].contains(&literal)
        );
        assert_eq!(TaskStatus::parse(literal), Some(status));
    }
    assert_eq!(TaskStatus::parse("running"), None);
}

#[test]
fn clear_failed_removes_only_failed() {
    let registry = Registry::new();
    let ok = registry.create(TaskType::Upload, None, None, 1);
    let failed = registry.create(TaskType::Upload, None, None, 1);
    registry.set_status(&ok, TaskStatus::Finished).unwrap();
    registry.set_status(&failed, TaskStatus::Failed).unwrap();
    assert_eq!(registry.clear_failed(), 1);
    assert!(registry.get(&failed).is_none());
    assert!(registry.get(&ok).is_some());
}
