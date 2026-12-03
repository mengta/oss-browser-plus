#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteRange {
    pub start: u64,
    pub end: u64,
}

impl ByteRange {
    pub fn len(&self) -> u64 {
        self.end - self.start + 1
    }

    pub fn is_empty(&self) -> bool {
        self.end < self.start
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeError {
    Invalid,
    Unsatisfiable,
}

pub fn parse_range(header: Option<&str>, total: u64) -> Result<Option<ByteRange>, RangeError> {
    let spec = match header {
        Some(value) => value.trim(),
        None => return Ok(None),
    };
    if total == 0 {
        return Err(RangeError::Unsatisfiable);
    }
    let body = spec
        .strip_prefix("bytes=")
        .ok_or(RangeError::Invalid)?
        .split(',')
        .next()
        .ok_or(RangeError::Invalid)?
        .trim();
    let (start_text, end_text) = body.split_once('-').ok_or(RangeError::Invalid)?;

    if start_text.is_empty() {
        let suffix: u64 = end_text.parse().map_err(|_| RangeError::Invalid)?;
        if suffix == 0 {
            return Err(RangeError::Unsatisfiable);
        }
        let start = total.saturating_sub(suffix);
        return Ok(Some(ByteRange {
            start,
            end: total - 1,
        }));
    }

    let start: u64 = start_text.parse().map_err(|_| RangeError::Invalid)?;
    if start >= total {
        return Err(RangeError::Unsatisfiable);
    }
    let end = if end_text.is_empty() {
        total - 1
    } else {
        let requested: u64 = end_text.parse().map_err(|_| RangeError::Invalid)?;
        if requested < start {
            return Err(RangeError::Invalid);
        }
        requested.min(total - 1)
    };
    Ok(Some(ByteRange { start, end }))
}
