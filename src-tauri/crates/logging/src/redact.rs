pub const SECRET_KEYS: [&str; 6] = [
    "accessKeySecret",
    "securityToken",
    "password",
    "passwd",
    "token",
    "signature",
];

pub const MASK: &str = "***";

pub fn redact(text: &str) -> String {
    let mut output = text.to_string();
    for key in SECRET_KEYS {
        output = mask_values(&output, key);
    }
    output
}

fn find_unescaped_quote(value: &str) -> Option<usize> {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' {
            index += 2;
            continue;
        }
        if bytes[index] == b'"' {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn mask_values(text: &str, key: &str) -> String {
    let needle = key.to_ascii_lowercase();
    let mut output = String::with_capacity(text.len());
    let mut rest = text;

    loop {
        let lower = rest.to_ascii_lowercase();
        let Some(position) = lower.find(&needle) else {
            output.push_str(rest);
            break;
        };
        output.push_str(&rest[..position + key.len()]);
        let tail = &rest[position + key.len()..];
        let separator = tail.find([':', '=']);

        let separator = match separator {
            Some(index) if index <= 4 => index,
            _ => {
                rest = tail;
                continue;
            }
        };

        output.push_str(&tail[..=separator]);
        let value = &tail[separator + 1..];
        let lead = value.len() - value.trim_start().len();
        output.push_str(&value[..lead]);
        let trimmed = &value[lead..];

        if let Some(after_quote) = trimmed.strip_prefix('"') {
            output.push('"');
            match find_unescaped_quote(after_quote) {
                Some(end) => {
                    output.push_str(MASK);
                    output.push('"');
                    rest = &after_quote[end + 1..];
                }
                None => {
                    output.push_str(MASK);
                    output.push_str(after_quote);
                    rest = "";
                }
            }
            continue;
        }

        let end = trimmed
            .find(|character: char| {
                character.is_whitespace()
                    || character == ','
                    || character == '}'
                    || character == ']'
            })
            .unwrap_or(trimmed.len());
        output.push_str(MASK);
        rest = &trimmed[end..];
    }

    output
}
