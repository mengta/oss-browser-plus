use transfer::chunk::{chunk_count, plan_chunks, sensible_chunk_size, Chunk};

#[test]
fn sensible_chunk_size_below_base_returns_file_size() {
    assert_eq!(sensible_chunk_size(50, 100), 50);
    assert_eq!(sensible_chunk_size(256, 1024), 256);
    assert_eq!(sensible_chunk_size(0, 100), 0);
}

#[test]
fn sensible_chunk_size_above_base_uses_base_or_part_cap() {
    // base 100 大于 ceil(250/10000)=1 → 100
    assert_eq!(sensible_chunk_size(250, 100), 100);
    // 大文件：ceil(size/10000) 超过 base 时取均分
    assert_eq!(sensible_chunk_size(20_000, 1), 2);
}

#[test]
fn chunk_count_matches_node_preparechunks() {
    assert_eq!(chunk_count(0, 100), 0);
    assert_eq!(chunk_count(50, 100), 1);
    assert_eq!(chunk_count(100, 100), 1);
    assert_eq!(chunk_count(250, 100), 3);
    assert_eq!(chunk_count(200, 100), 2);
}

#[test]
fn plan_chunks_last_chunk_takes_remainder() {
    assert_eq!(
        plan_chunks(250, 100),
        vec![
            Chunk { start: 0, len: 100 },
            Chunk {
                start: 100,
                len: 100
            },
            Chunk {
                start: 200,
                len: 50
            }
        ]
    );
    assert_eq!(plan_chunks(50, 100), vec![Chunk { start: 0, len: 50 }]);
    assert!(plan_chunks(0, 100).is_empty());
}

#[test]
fn plan_chunks_covers_full_file_contiguously() {
    let chunks = plan_chunks(1000, 128);
    let mut covered = 0u64;
    for chunk in &chunks {
        assert_eq!(chunk.start, covered);
        covered += chunk.len;
    }
    assert_eq!(covered, 1000);
}
