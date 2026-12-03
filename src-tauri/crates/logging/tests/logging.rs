use std::time::{Duration, Instant, SystemTime};

use logging::ratelimit::{LimitPolicy, RateLimiter};
use logging::redact::redact;
use logging::rolling::{is_expired, rotate_if_needed, rotated_path, RollingPolicy};
use logging::{parse_level, LogLevel, EVENTS};

#[test]
fn redact_masks_all_secret_fields_even_with_special_characters() {
    let line = r#"{"accessKeySecret":"p@ss\"w,rd}","securityToken":"sts-token","password":"s3cr3t!","token":"abc","signature":"sig==","path":"/a/b.txt","user":"alice"}"#;
    let masked = redact(line);

    for secret in ["p@ss", "sts-token", "s3cr3t!", "\"abc\"", "sig=="] {
        assert!(!masked.contains(secret), "口令泄露：{secret} in {masked}");
    }
    assert!(masked.contains("/a/b.txt"));
    assert!(masked.contains("alice"));
    assert!(masked.contains("***"));
}

#[test]
fn redact_handles_plain_key_value_and_multiple_occurrences() {
    let masked = redact("password=hunter2 user=bob token=xyz token=again");
    assert!(!masked.contains("hunter2"));
    assert!(!masked.contains("xyz"));
    assert!(!masked.contains("again"));
    assert!(masked.contains("user=bob"));
}

#[test]
fn rolling_rotates_when_size_exceeded_and_keeps_max_files() {
    let dir = std::env::temp_dir().join(format!("osb-logging-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let base = dir.join("app.log");
    let policy = RollingPolicy {
        max_bytes: 1024,
        max_files: 3,
        max_age: Duration::from_secs(7 * 24 * 3600),
    };

    for _ in 0..5 {
        std::fs::write(&base, "x".repeat(2048)).unwrap();
        assert!(rotate_if_needed(&base, policy).unwrap());
    }
    assert!(!base.exists());
    assert!(rotated_path(&base, 1).exists());
    assert!(rotated_path(&base, 3).exists());
    assert!(
        !rotated_path(&base, 4).exists(),
        "超过 max_files 的旧文件应被清理"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rolling_expiry_uses_seven_day_window() {
    let now = SystemTime::now();
    assert!(is_expired(
        now - Duration::from_secs(8 * 24 * 3600),
        now,
        Duration::from_secs(7 * 24 * 3600)
    ));
    assert!(!is_expired(
        now - Duration::from_secs(24 * 3600),
        now,
        Duration::from_secs(7 * 24 * 3600)
    ));
}

#[test]
fn renderer_error_burst_is_limited_to_twenty_per_minute() {
    let mut limiter = RateLimiter::new(LimitPolicy::default());
    let base = Instant::now();
    let mut allowed = 0;
    for index in 0..100 {
        let now = base + Duration::from_millis((index as u64) * 100);
        if limiter.allow(&format!("fingerprint-{index}"), now) {
            allowed += 1;
        }
    }
    assert_eq!(allowed, 20, "60s 窗口内最多 20 条");

    let next_window = base + Duration::from_secs(61);
    assert!(limiter.allow("fingerprint-new", next_window));
    assert_eq!(limiter.count(), 1);
}

#[test]
fn identical_fingerprint_is_deduped_within_five_seconds() {
    let mut limiter = RateLimiter::new(LimitPolicy::default());
    let base = Instant::now();
    assert!(limiter.allow("same-error", base));
    assert!(!limiter.allow("same-error", base + Duration::from_secs(4)));
    assert!(limiter.allow("same-error", base + Duration::from_secs(6)));
}

#[test]
fn event_codes_and_levels_match_contract() {
    assert_eq!(EVENTS.len(), 8);
    assert!(EVENTS.contains(&"app.start"));
    assert!(EVENTS.contains(&"app.login"));
    assert!(EVENTS.contains(&"app.migration"));
    assert!(EVENTS.contains(&"app.upgrade"));
    assert!(EVENTS.contains(&"app.transfer.error"));
    assert!(EVENTS.contains(&"app.ipc.error"));
    assert!(EVENTS.contains(&"single_instance.focus"));
    assert!(EVENTS.contains(&"window.created"));

    assert_eq!(parse_level("off"), LogLevel::Off);
    assert_eq!(parse_level("ERROR"), LogLevel::Error);
    assert_eq!(parse_level("info"), LogLevel::Info);
    assert_eq!(parse_level("verbose"), LogLevel::Verbose);
    assert_eq!(parse_level("unknown"), LogLevel::Info);
    assert_eq!(logging::to_tracing_level(LogLevel::Off), None);
    assert_eq!(
        logging::to_tracing_level(LogLevel::Verbose),
        Some(tracing::Level::TRACE)
    );
}
#[test]
fn default_rolling_policy_matches_contract() {
    let policy = RollingPolicy::default();
    assert_eq!(policy.max_bytes, 5 * 1024 * 1024);
    assert_eq!(policy.max_files, 5);
    assert_eq!(policy.max_age, Duration::from_secs(7 * 24 * 3600));

    let policy = LimitPolicy::default();
    assert_eq!(policy.window, Duration::from_secs(60));
    assert_eq!(policy.max, 20);
    assert_eq!(policy.dedupe, Duration::from_secs(5));
}
