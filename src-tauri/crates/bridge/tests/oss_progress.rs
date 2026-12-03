use bridge::progress::{ProgressRegistry, ProgressStream};

#[test]
fn payload_carries_progress_id_and_snapshot_fields() {
    let stream = ProgressStream::new("ossop-1");
    let payload = stream.payload(3, 10, 1).expect("active stream emits");
    assert_eq!(payload["progressId"], "ossop-1");
    assert_eq!(payload["progress"]["current"], 3);
    assert_eq!(payload["progress"]["total"], 10);
    assert_eq!(payload["progress"]["errorCount"], 1);
}

#[test]
fn concurrent_streams_do_not_cross_talk() {
    let registry = ProgressRegistry::default();
    let first = registry.start("ossop-a");
    let second = registry.start("ossop-b");
    assert_eq!(registry.active_count(), 2);

    let payload = first.payload(1, 2, 0).unwrap();
    assert_eq!(payload["progressId"], "ossop-a");
    let payload = second.payload(2, 2, 0).unwrap();
    assert_eq!(payload["progressId"], "ossop-b");
}

#[test]
fn closed_stream_stops_emitting_and_leaves_registry() {
    let registry = ProgressRegistry::default();
    let stream = registry.start("ossop-done");
    registry.close(&stream);

    assert!(!stream.is_active());
    assert!(stream.payload(1, 1, 0).is_none());
    assert_eq!(registry.active_count(), 0);
    assert!(!registry.is_active("ossop-done"));
}

#[test]
fn closing_one_stream_keeps_the_other_active() {
    let registry = ProgressRegistry::default();
    let first = registry.start("ossop-close");
    let second = registry.start("ossop-keep");
    registry.close(&first);

    assert_eq!(registry.active_count(), 1);
    assert!(registry.is_active("ossop-keep"));
    assert!(second.payload(1, 1, 0).is_some());
}

#[test]
fn starting_same_id_replaces_registry_entry() {
    let registry = ProgressRegistry::default();
    let first = registry.start("ossop-dup");
    let second = registry.start("ossop-dup");

    assert_eq!(registry.active_count(), 1);
    registry.close(&first);
    assert!(registry.is_active("ossop-dup"), "旧流关闭不影响新注册流");
    registry.close(&second);
    assert_eq!(registry.active_count(), 0);
}
