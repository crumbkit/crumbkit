//! Atomic write helper for `RELEASED_SHAPES=freeze`.

use std::path::Path;

use crumbkit_durable::Mode;

/// Writes `bytes` to `path` atomically, creating parent directories as needed.
pub(crate) fn write_golden(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("{}: cannot create directory ({err})", parent.display()))?;
    }
    crumbkit_durable::write_atomically(path, bytes, Mode::Umask)
        .map_err(|err| format!("{}: cannot write ({err})", path.display()))
}
