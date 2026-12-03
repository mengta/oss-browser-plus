use oss::preview::{classify, is_previewable, within_limit, PreviewKind, PREVIEW_LIMIT_BYTES};

#[test]
fn classify_covers_six_plus_kinds() {
    assert_eq!(classify("a/b/photo.PNG"), PreviewKind::Image);
    assert_eq!(classify("notes/readme.md"), PreviewKind::Markdown);
    assert_eq!(classify("song.mp3"), PreviewKind::Audio);
    assert_eq!(classify("clip.MP4"), PreviewKind::Video);
    assert_eq!(classify("src/main.rs"), PreviewKind::Code);
    assert_eq!(classify("report.pdf"), PreviewKind::Document);
    assert_eq!(classify("dir/app.log"), PreviewKind::Text);
    assert_eq!(classify("README"), PreviewKind::Text);
    assert_eq!(classify("weird.zzz"), PreviewKind::Unsupported);
    assert_eq!(classify("noext"), PreviewKind::Unsupported);
}

#[test]
fn previewable_flag() {
    assert!(is_previewable("a.png"));
    assert!(is_previewable("a.js"));
    assert!(!is_previewable("a.bin"));
}

#[test]
fn within_limit_boundary() {
    assert_eq!(PREVIEW_LIMIT_BYTES, 5 * 1024 * 1024);
    assert!(within_limit(0));
    assert!(within_limit(PREVIEW_LIMIT_BYTES));
    assert!(!within_limit(PREVIEW_LIMIT_BYTES + 1));
}
