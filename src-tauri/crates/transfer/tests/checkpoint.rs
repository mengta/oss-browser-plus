#![allow(clippy::field_reassign_with_default)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use transfer::checkpoint::{DownloadCheckpoint, UploadCheckpoint};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_path(tag: &str) -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir();
    path.push(format!("osb-cp-{tag}-{}-{seq}.json", std::process::id()));
    let _ = fs::remove_file(&path);
    path
}

#[test]
fn upload_checkpoint_tracks_parts() {
    let mut checkpoint = UploadCheckpoint::default();
    checkpoint.set_upload_id("UP-9");
    assert!(!checkpoint.is_part_done(1));
    checkpoint.mark_part(1, "\"E1\"".to_string(), 100);
    assert!(checkpoint.is_part_done(1));
    assert_eq!(checkpoint.part_etag(1).as_deref(), Some("\"E1\""));
    assert_eq!(checkpoint.done_part_numbers(), vec![1]);
    // 幂等：再次 mark 同片更新而非重复
    checkpoint.mark_part(1, "\"E1b\"".to_string(), 100);
    assert_eq!(checkpoint.done_part_numbers(), vec![1]);
    assert_eq!(checkpoint.part_etag(1).as_deref(), Some("\"E1b\""));
}

#[test]
fn upload_checkpoint_save_load_roundtrip() {
    let path = temp_path("up");
    let mut checkpoint = UploadCheckpoint::default();
    checkpoint.set_upload_id("UP-9");
    checkpoint.chunk_size = 100;
    checkpoint.mark_part(1, "\"E1\"".to_string(), 100);
    checkpoint.save(&path).unwrap();

    let loaded = UploadCheckpoint::load(&path).expect("load");
    assert_eq!(loaded.upload_id.as_deref(), Some("UP-9"));
    assert_eq!(loaded.chunk_size, 100);
    assert!(loaded.is_part_done(1));
    fs::remove_file(&path).ok();
}

#[test]
fn download_checkpoint_tracks_done_starts() {
    let path = temp_path("down");
    let mut checkpoint = DownloadCheckpoint::default();
    checkpoint.chunk_size = 100;
    checkpoint.mark_done(0);
    checkpoint.mark_done(100);
    checkpoint.mark_done(100); // 幂等
    assert!(checkpoint.is_done(0));
    assert!(checkpoint.is_done(100));
    assert!(!checkpoint.is_done(200));
    checkpoint.save(&path).unwrap();
    let loaded = DownloadCheckpoint::load(&path).expect("load");
    assert_eq!(loaded.done_starts.len(), 2);
    fs::remove_file(&path).ok();
}

#[test]
fn corrupted_checkpoint_loads_as_none() {
    let path = temp_path("bad");
    fs::write(&path, b"{ not json").unwrap();
    assert!(UploadCheckpoint::load(&path).is_none());
    assert!(DownloadCheckpoint::load(&path).is_none());
    fs::remove_file(&path).ok();
}

#[test]
fn missing_checkpoint_loads_as_none() {
    let path = temp_path("missing");
    assert!(UploadCheckpoint::load(&path).is_none());
}
