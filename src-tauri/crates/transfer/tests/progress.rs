use transfer::progress::{ProgressAggregator, SpeedWindow, MERGE_WINDOW_MS};

#[test]
fn speed_window_computes_bytes_per_second() {
    let mut window = SpeedWindow::default();
    // 每 10ms 增加 1000 字节 => 100000 B/s
    for step in 0..=100u64 {
        window.push(step * 10, step * 1000);
    }
    let speed = window.speed();
    assert!((90_000..=110_000).contains(&speed), "speed={speed}");
}

#[test]
fn speed_window_is_zero_with_single_sample() {
    let mut window = SpeedWindow::default();
    window.push(0, 500);
    assert_eq!(window.speed(), 0);
}

#[test]
fn aggregator_caps_emit_rate_below_63_per_second() {
    let mut aggregator = ProgressAggregator::new();
    let mut emits = 0u64;
    // 100 次/秒（每 10ms 一次），持续 1 秒
    for step in 0..=100u64 {
        let tick = aggregator.tick(step * 10, step * 1000);
        if tick.emit {
            emits += 1;
        }
    }
    assert!(emits <= 63, "emits={emits} 超过 63 次/秒上限");
    assert!(emits >= 40, "emits={emits} 过低");
}

#[test]
fn merge_window_is_sixteen_ms() {
    assert_eq!(MERGE_WINDOW_MS, 16);
    let mut aggregator = ProgressAggregator::new();
    assert!(aggregator.tick(0, 0).emit, "首次必发");
    assert!(!aggregator.tick(10, 10).emit, "10ms 内合并");
    assert!(aggregator.tick(16, 20).emit, "达到 16ms 窗口发送");
}
