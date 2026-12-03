use transfer::scheduler::{apply_transition, can_transition, ConcurrencyLimiter};
use transfer::task::{TaskStatus, TaskType};

use TaskStatus::*;

#[test]
fn valid_transitions_follow_design_state_machine() {
    let valid = [
        (Waiting, Started),
        (Started, Paused),
        (Paused, Started),
        (Started, Failed),
        (Failed, Started),
        (Started, Finished),
        (Started, Canceled),
        (Paused, Canceled),
    ];
    assert_eq!(valid.len(), 8, "design 2.1.3(2) 共 8 条转移");
    for (from, to) in valid {
        assert!(
            can_transition(from, to),
            "{} -> {}",
            from.as_str(),
            to.as_str()
        );
        assert_eq!(apply_transition(from, to).unwrap(), to);
    }
}

#[test]
fn invalid_transitions_are_rejected() {
    let invalid = [
        (Finished, Started),
        (Canceled, Started),
        (Waiting, Finished),
        (Failed, Finished),
        (Finished, Canceled),
        (Started, Waiting),
    ];
    for (from, to) in invalid {
        assert!(
            !can_transition(from, to),
            "{} -> {} 应被拒绝",
            from.as_str(),
            to.as_str()
        );
        assert!(apply_transition(from, to).is_err());
    }
}

#[test]
fn upload_slots_block_after_limit() {
    let mut limiter = ConcurrencyLimiter::new(3, 1);
    assert!(limiter.try_acquire(TaskType::Upload));
    assert!(limiter.try_acquire(TaskType::Upload));
    assert!(limiter.try_acquire(TaskType::Upload));
    assert_eq!(limiter.running(TaskType::Upload), 3);
    // 第 4 个上传超限
    assert!(!limiter.try_acquire(TaskType::Upload));
    assert!(!limiter.can_acquire(TaskType::Upload));
    limiter.release(TaskType::Upload);
    assert!(limiter.try_acquire(TaskType::Upload));
}

#[test]
fn download_slots_default_one() {
    let mut limiter = ConcurrencyLimiter::new(3, 1);
    assert!(limiter.try_acquire(TaskType::Download));
    assert!(!limiter.try_acquire(TaskType::Download));
    limiter.release(TaskType::Download);
    assert!(limiter.try_acquire(TaskType::Download));
}

#[test]
fn limits_are_clamped_to_one_through_ten() {
    let mut limiter = ConcurrencyLimiter::new(0, 99);
    // 上传下限钳到 1
    assert!(limiter.try_acquire(TaskType::Upload));
    assert!(!limiter.try_acquire(TaskType::Upload));
    // 下载钳到 10
    for _ in 0..10 {
        assert!(limiter.try_acquire(TaskType::Download));
    }
    assert!(!limiter.try_acquire(TaskType::Download));
}
