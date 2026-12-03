//! 预览阈值与文件类型分类（前端 preview.js 依据类型选择预览方式；此处仅提供可测的分类与阈值）。

pub const PREVIEW_LIMIT_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    Text,
    Code,
    Image,
    Markdown,
    Audio,
    Video,
    Document,
    Unsupported,
}

fn extension(key: &str) -> String {
    let name = key.rsplit('/').next().unwrap_or(key);
    match name.rsplit_once('.') {
        Some((_, ext)) => ext.to_ascii_lowercase(),
        None => String::new(),
    }
}

pub fn classify(key: &str) -> PreviewKind {
    let ext = extension(key);
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "ico" => PreviewKind::Image,
        "md" | "markdown" => PreviewKind::Markdown,
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => PreviewKind::Audio,
        "mp4" | "webm" | "mov" | "mkv" | "avi" | "flv" | "m3u8" => PreviewKind::Video,
        "js" | "mjs" | "ts" | "jsx" | "tsx" | "json" | "xml" | "html" | "htm" | "css" | "scss"
        | "less" | "vue" | "java" | "py" | "go" | "rs" | "c" | "cpp" | "h" | "hpp" | "cs"
        | "php" | "rb" | "swift" | "kt" | "sh" | "yml" | "yaml" | "toml" | "sql" => {
            PreviewKind::Code
        }
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" => PreviewKind::Document,
        "txt" | "log" | "csv" | "ini" | "cfg" | "conf" | "properties" => PreviewKind::Text,
        _ => {
            // 无扩展名的常见纯文本文件名
            let name = key.rsplit('/').next().unwrap_or(key).to_ascii_lowercase();
            if matches!(
                name.as_str(),
                "readme" | "license" | "makefile" | "dockerfile"
            ) {
                PreviewKind::Text
            } else {
                PreviewKind::Unsupported
            }
        }
    }
}

pub fn is_previewable(key: &str) -> bool {
    classify(key) != PreviewKind::Unsupported
}

pub fn within_limit(size: u64) -> bool {
    size <= PREVIEW_LIMIT_BYTES
}
