use std::{
    io::Write,
    path::{Path, PathBuf},
};

pub struct TempProbeDirectory {
    root: PathBuf,
    _owner: tempfile::TempDir,
}

impl TempProbeDirectory {
    pub fn create(root: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let temp_root = root.join("tmp/html-fidelity");
        std::fs::create_dir_all(&temp_root)?;
        let owner = tempfile::Builder::new()
            .prefix("text-probe-test-")
            .tempdir_in(temp_root)?;
        Ok(Self {
            root: owner.path().to_path_buf(),
            _owner: owner,
        })
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

pub fn write_fresh_file(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    Ok(())
}

pub fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
