use media_server::object_stream::{ObjectStream, STREAM_ROUTE_PREFIX};
use media_server::range::{parse_range, ByteRange, RangeError};
use media_server::token::PathToken;

fn stream() -> ObjectStream {
    ObjectStream::new(PathToken::new("stream-secret"))
}

#[test]
fn only_registered_keys_issue_and_verify() {
    let stream = stream();
    assert!(!stream.is_registered("videos/a.mp4"));
    assert!(stream.issue_path("videos/a.mp4").is_none());
    assert!(!stream.verify("videos/a.mp4", "whatever"));

    stream.register("videos/a.mp4");
    assert!(stream.is_registered("videos/a.mp4"));
    let path = stream.issue_path("videos/a.mp4").expect("issued");
    assert!(path.starts_with(STREAM_ROUTE_PREFIX));
    let token = path.split("token=").nth(1).unwrap();
    assert!(stream.verify("videos/a.mp4", token));
    // 错误令牌 / 未注册键 拒绝
    assert!(!stream.verify("videos/a.mp4", "bad"));
    assert!(!stream.verify("videos/b.mp4", token));
}

#[test]
fn blank_keys_ignored() {
    let stream = stream();
    stream.register("   ");
    assert!(!stream.is_registered(""));
}

#[test]
fn range_206_semantics() {
    // 无 Range → 全量
    assert_eq!(parse_range(None, 1000), Ok(None));
    // 闭区间
    assert_eq!(
        parse_range(Some("bytes=0-99"), 1000),
        Ok(Some(ByteRange { start: 0, end: 99 }))
    );
    // 开区间到尾
    assert_eq!(
        parse_range(Some("bytes=100-"), 1000),
        Ok(Some(ByteRange {
            start: 100,
            end: 999
        }))
    );
    // 后缀长度
    assert_eq!(
        parse_range(Some("bytes=-50"), 1000),
        Ok(Some(ByteRange {
            start: 950,
            end: 999
        }))
    );
    // 超界截断
    assert_eq!(
        parse_range(Some("bytes=0-5000"), 1000),
        Ok(Some(ByteRange { start: 0, end: 999 }))
    );
    // 起点越界 → 不可满足
    assert_eq!(
        parse_range(Some("bytes=1000-1200"), 1000),
        Err(RangeError::Unsatisfiable)
    );
    // 非法 → Invalid
    assert_eq!(
        parse_range(Some("bytes=abc"), 1000),
        Err(RangeError::Invalid)
    );
    // 空对象
    assert_eq!(parse_range(None, 0), Ok(None));
    assert_eq!(
        parse_range(Some("bytes=0-0"), 0),
        Err(RangeError::Unsatisfiable)
    );
}
