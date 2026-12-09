use serde::{Deserialize, Serialize};

/// Legacy renderer result retained while renderer implementations migrate.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DiagramResult {
    Ok(String),
    OkPng(Vec<u8>),
    RawCode {
        source: String,
        warning: String,
    },
    Err {
        source: String,
        error: String,
    },
    CommandNotFound {
        tool_name: String,
        install_hint: String,
        source: String,
    },
    NotInstalled {
        kind: String,
        download_url: String,
        install_path: std::path::PathBuf,
    },
}
