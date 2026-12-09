use crate::resource_bytes::{ResourceBytes, ResourceSnapshot};
use std::borrow::Cow;
use std::{path::Path, sync::Arc};

pub type BundledScript = fn() -> std::io::Result<&'static str>;

pub struct LoadedResource {
    source: ResourceSource,
}

enum ResourceSource {
    Static(&'static str),
    File {
        snapshot: Arc<ResourceSnapshot>,
        text: Arc<String>,
    },
}

impl LoadedResource {
    pub fn text(&self) -> &str {
        match &self.source {
            ResourceSource::Static(text) => text,
            ResourceSource::File { text, .. } => text.as_str(),
        }
    }

    pub fn digest(&self) -> Option<&str> {
        match &self.source {
            ResourceSource::Static(_) => None,
            ResourceSource::File { snapshot, .. } => Some(snapshot.digest()),
        }
    }

    pub fn into_digest(self) -> Option<String> {
        self.digest().map(str::to_owned)
    }
}

pub struct RuntimeResourceLoader;

impl RuntimeResourceLoader {
    pub fn load(path: &Path, bundled: Option<BundledScript>) -> std::io::Result<LoadedResource> {
        let source = if let Some(read_bundled) = bundled {
            ResourceSource::Static(read_bundled()?)
        } else {
            let snapshot = ResourceBytes::snapshot(path)?;
            let text = snapshot.text_handle()?;
            ResourceSource::File { snapshot, text }
        };
        Ok(LoadedResource { source })
    }

    pub fn read_file(path: &Path) -> std::io::Result<String> {
        Self::load(path, None).map(|resource| resource.text().to_owned())
    }

    pub fn read(path: &Path, bundled: Option<BundledScript>) -> std::io::Result<Cow<'static, str>> {
        match bundled {
            Some(read_bundled) => read_bundled().map(Cow::Borrowed),
            None => Self::read_file(path).map(Cow::Owned),
        }
    }

    pub fn bundled_script_text(source: &[u8]) -> std::io::Result<&str> {
        std::str::from_utf8(source)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
    }
}

#[cfg(test)]
#[path = "runtime_resource_loader_tests.rs"]
mod tests;

#[cfg(feature = "test-support")]
#[path = "runtime_resource_loader_test_support.rs"]
pub mod test_support;
