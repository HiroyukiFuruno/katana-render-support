use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static RUNTIME_ASSET_WRITE_SEQUENCE: AtomicU64 = AtomicU64::new(1);

pub struct RuntimeAsset<F>
where
    F: Fn() -> Result<&'static [u8], String> + Send + Sync,
{
    kind: &'static str,
    version: &'static str,
    filename: &'static str,
    bytes: F,
}

impl<F> RuntimeAsset<F>
where
    F: Fn() -> Result<&'static [u8], String> + Send + Sync,
{
    pub fn new(
        kind: &'static str,
        version: &'static str,
        filename: &'static str,
        bytes: F,
    ) -> Self {
        Self {
            kind,
            version,
            filename,
            bytes,
        }
    }

    pub fn materialized_path(&self) -> PathBuf {
        std::env::temp_dir()
            .join("katana-render-runtime")
            .join("vendor")
            .join(self.kind)
            .join(self.version)
            .join(self.filename)
    }

    pub fn materialize_at(&self, path: PathBuf) -> Result<PathBuf, String> {
        if self.exists_with_same_bytes(&path)? {
            return Ok(path);
        }
        let Some(parent) = path.parent() else {
            return Err(format!("{} runtime asset path has no parent", self.kind));
        };
        std::fs::create_dir_all(parent).map_err(runtime_asset_error)?;
        self.write_atomically(&path, parent)?;
        Ok(path)
    }

    pub fn bytes(&self) -> Result<&'static [u8], String> {
        (self.bytes)()
    }

    pub(crate) fn exists_with_matching_bytes(
        path: &Path,
        matches: impl FnOnce(&[u8]) -> Result<bool, String>,
    ) -> Result<bool, String> {
        match std::fs::read(path) {
            Ok(existing) => matches(&existing),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.to_string()),
        }
    }

    fn write_atomically(&self, path: &Path, parent: &Path) -> Result<(), String> {
        let bytes = self.bytes()?;
        let (temp_path, mut temporary) = self.create_temporary_file(parent)?;
        if let Err(error) = temporary.write_all(bytes) {
            return Self::cleanup_temp_and_report(temp_path, temporary, error);
        }
        match std::fs::rename(&temp_path, path) {
            Ok(()) => Ok(()),
            #[cfg(windows)]
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                self.handle_existing_destination(path, &temp_path)
            }
            Err(error) => Self::cleanup_temp_and_report(temp_path, temporary, error),
        }
    }

    fn create_temporary_file(&self, parent: &Path) -> Result<(PathBuf, File), String> {
        loop {
            let temp_path = self.temporary_write_path(parent);
            match open_temporary_file(&temp_path) {
                Ok(file) => return Ok((temp_path, file)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(runtime_asset_error(error)),
            }
        }
    }

    fn temporary_write_path(&self, parent: &Path) -> PathBuf {
        let sequence = RUNTIME_ASSET_WRITE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        parent.join(format!(
            ".{}.{}.{}.tmp",
            self.filename,
            std::process::id(),
            sequence
        ))
    }

    #[cfg(windows)]
    fn handle_existing_destination(&self, path: &Path, temp_path: &Path) -> Result<(), String> {
        if self.exists_with_same_bytes(path)? {
            std::fs::remove_file(temp_path).map_err(runtime_asset_error)?;
            return Ok(());
        }
        remove_existing_destination(path)?;
        std::fs::rename(temp_path, path).map_err(runtime_asset_error)
    }

    fn cleanup_temp_and_report(
        temp_path: PathBuf,
        temporary: File,
        error: std::io::Error,
    ) -> Result<(), String> {
        cleanup_created_temp_file(&temp_path, temporary);
        Err(runtime_asset_error(error))
    }

    fn exists_with_same_bytes(&self, path: &Path) -> Result<bool, String> {
        Self::exists_with_matching_bytes(path, |existing| Ok(existing == self.bytes()?))
    }
}

fn open_temporary_file(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

fn cleanup_created_temp_file(path: &Path, file: File) {
    let owned = same_file_identity(path, &file).unwrap_or(false);
    drop(file);
    if owned {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(unix)]
fn same_file_identity(path: &Path, file: &File) -> std::io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let opened = file.metadata()?;
    let named = std::fs::symlink_metadata(path)?;
    Ok(named.is_file() && opened.dev() == named.dev() && opened.ino() == named.ino())
}

#[cfg(windows)]
fn same_file_identity(path: &Path, file: &File) -> std::io::Result<bool> {
    if !std::fs::symlink_metadata(path)?.is_file() {
        return Ok(false);
    }
    let opened = same_file::Handle::from_file(file.try_clone()?)?;
    let named = same_file::Handle::from_path(path)?;
    Ok(opened == named)
}

#[cfg(not(any(unix, windows)))]
fn same_file_identity(_path: &Path, _file: &File) -> std::io::Result<bool> {
    Ok(false)
}

fn runtime_asset_error(error: std::io::Error) -> String {
    error.to_string()
}

#[cfg(windows)]
fn remove_existing_destination(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(runtime_asset_error(error)),
    }
}

#[cfg(test)]
#[path = "runtime_asset_materialization_tests.rs"]
mod tests;
