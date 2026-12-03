use std::fs;
use std::io::Write;
use std::path::Path;

use osb_core::AppError;

pub fn assert_basename(name: &str) -> Result<(), AppError> {
    let invalid = name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0');
    if invalid {
        return Err(AppError::BadPath(format!("invalid file name: {name}")));
    }
    Ok(())
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::Io(format!("{} has no parent", path.display())))?;
    fs::create_dir_all(parent)
        .map_err(|error| AppError::Io(format!("create {}: {error}", parent.display())))?;

    let file_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("data");
    let temp = parent.join(format!(".{file_name}.tmp-{}", std::process::id()));

    let write_result = (|| -> Result<(), AppError> {
        let mut file = fs::File::create(&temp)
            .map_err(|error| AppError::Io(format!("create {}: {error}", temp.display())))?;
        file.write_all(bytes)
            .map_err(|error| AppError::Io(format!("write {}: {error}", temp.display())))?;
        file.sync_all()
            .map_err(|error| AppError::Io(format!("sync {}: {error}", temp.display())))?;
        Ok(())
    })();

    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }

    fs::rename(&temp, path).map_err(|error| {
        let _ = fs::remove_file(&temp);
        AppError::Io(format!("rename {}: {error}", path.display()))
    })
}

pub fn atomic_write_string(path: &Path, text: &str) -> Result<(), AppError> {
    atomic_write(path, text.as_bytes())
}
