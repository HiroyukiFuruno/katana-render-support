use super::{ENTRY_OVERHEAD, Identity, ResourceBytes, ResourceSnapshot};
use moka::sync::Cache;
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

const FONT_CACHE_BYTES: u64 = 32 * 1024 * 1024;
type SharedFontBytes = Arc<dyn AsRef<[u8]> + Send + Sync>;
type FontCache = Cache<PathBuf, Arc<FontSnapshot>>;
static FONT_FILES: OnceLock<FontCache> = OnceLock::new();

pub struct FontSnapshot {
    data: FontData,
}

enum FontData {
    Owned(Arc<ResourceSnapshot>),
    Mapped(Identity, SharedFontBytes),
}

impl AsRef<[u8]> for FontSnapshot {
    fn as_ref(&self) -> &[u8] {
        match &self.data {
            FontData::Owned(snapshot) => snapshot.bytes(),
            FontData::Mapped(_, data) => data.as_ref().as_ref(),
        }
    }
}

impl FontSnapshot {
    fn identity(&self) -> &Identity {
        match &self.data {
            FontData::Owned(snapshot) => &snapshot.identity,
            FontData::Mapped(identity, _) => identity,
        }
    }

    pub fn cache_key(&self) -> String {
        match &self.data {
            FontData::Owned(snapshot) => snapshot.digest().to_owned(),
            FontData::Mapped(identity, _) => {
                let (device, inode, seconds, nanoseconds) = identity.unix;
                format!(
                    "system:{device}:{inode}:{seconds}:{nanoseconds}:{}",
                    identity.len
                )
            }
        }
    }

    pub fn is_immutable_mapping(&self) -> bool {
        matches!(self.data, FontData::Mapped(..))
    }
}

impl ResourceBytes {
    pub fn font_snapshot(
        path: &Path,
        map_immutable: impl FnOnce(u64) -> Option<SharedFontBytes>,
    ) -> std::io::Result<Arc<FontSnapshot>> {
        let file = File::open(path)?;
        let identity = Identity::from_file(&file)?;
        let cache = FONT_FILES.get_or_init(font_cache);
        if identity.modified.is_some()
            && let Some(snapshot) = cache
                .get(path)
                .filter(|entry| entry.identity() == &identity)
        {
            return Ok(snapshot);
        }
        let data = match map_immutable(identity.len) {
            Some(bytes) if Identity::from_file(&File::open(path)?)? == identity => {
                FontData::Mapped(identity, bytes)
            }
            _ => FontData::Owned(Self::read_snapshot(file, identity)?),
        };
        let snapshot = Arc::new(FontSnapshot { data });
        publish_font_snapshot(cache, path, &snapshot);
        Ok(snapshot)
    }
}

fn publish_font_snapshot(cache: &FontCache, path: &Path, snapshot: &Arc<FontSnapshot>) {
    if snapshot.identity().modified.is_some() {
        cache.insert(path.to_path_buf(), Arc::clone(snapshot));
        cache.run_pending_tasks();
    }
}

fn font_cache() -> FontCache {
    Cache::builder()
        .max_capacity(FONT_CACHE_BYTES)
        .weigher(|path: &PathBuf, snapshot: &Arc<FontSnapshot>| {
            snapshot
                .as_ref()
                .as_ref()
                .len()
                .saturating_add(path.as_os_str().len())
                .saturating_add(ENTRY_OVERHEAD)
                .try_into()
                .unwrap_or(u32::MAX)
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resource_copy(directory: &tempfile::TempDir) -> std::io::Result<PathBuf> {
        let path = directory.path().join("runtime-bundles.sha256");
        // ファイルの同一性を扱う経路を、全OSで同じ物理入力から検証する。
        std::fs::write(
            &path,
            include_bytes!("../../tests/fixtures/runtime-bundles.sha256"),
        )?;
        Ok(path)
    }

    fn load_snapshot(
        path: &Path,
        map_immutable: &mut dyn FnMut(u64) -> Option<SharedFontBytes>,
    ) -> std::io::Result<Arc<FontSnapshot>> {
        ResourceBytes::font_snapshot(path, map_immutable)
    }

    #[test]
    fn font_snapshot_without_reliable_modification_time_is_not_cached() -> std::io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("font.bin");
        let bytes = b"font snapshot bytes".to_vec();
        std::fs::write(&path, &bytes)?;
        let mut identity = Identity::from_file(&File::open(&path)?)?;
        identity.modified = None;
        let font = Arc::new(FontSnapshot {
            data: FontData::Mapped(identity, Arc::new(bytes.clone())),
        });
        let cache = font_cache();
        publish_font_snapshot(&cache, &path, &font);
        assert!(cache.get(&path).is_none());
        assert_eq!(font.as_ref().as_ref(), bytes);
        Ok(())
    }

    #[test]
    fn font_snapshot_maps_file_bytes_and_reuses_matching_cache_entry() -> std::io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = resource_copy(&directory)?;
        let bytes = std::fs::read(&path)?;
        let mappings = std::cell::Cell::new(0);
        let mut map = |length| {
            mappings.set(mappings.get() + 1);
            (length == bytes.len() as u64).then(|| Arc::new(bytes.clone()) as SharedFontBytes)
        };
        let mapped = load_snapshot(&path, &mut map)?;
        assert!(mapped.is_immutable_mapping());
        assert_eq!(mapped.as_ref().as_ref(), bytes.as_slice());

        let cached = load_snapshot(&path, &mut map)?;
        assert_eq!(mappings.get(), 1);
        assert!(Arc::ptr_eq(&mapped, &cached));
        assert_eq!(mapped.cache_key(), cached.cache_key());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn font_snapshot_propagates_missing_file_before_and_during_mapping() -> std::io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = resource_copy(&directory)?;
        let original = std::fs::read(&path)?;
        let during_mapping = load_snapshot(&path, &mut |_| {
            std::fs::remove_file(&path).expect("remove the mapped file name");
            Some(Arc::new(original.clone()) as SharedFontBytes)
        });
        assert!(
            matches!(during_mapping, Err(error) if error.kind() == std::io::ErrorKind::NotFound)
        );
        let before_mapping = load_snapshot(&path, &mut |_| None);
        assert!(
            matches!(before_mapping, Err(error) if error.kind() == std::io::ErrorKind::NotFound)
        );
        Ok(())
    }

    #[test]
    fn font_snapshot_rejects_stale_mapping_when_file_identity_changes() -> std::io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = resource_copy(&directory)?;
        let original = std::fs::read(&path)?;
        let result = load_snapshot(&path, &mut |_| {
            std::fs::write(&path, b"shorter resource").expect("change the opened file identity");
            Some(Arc::new(original.clone()) as SharedFontBytes)
        });
        assert!(
            matches!(result, Err(error) if error.to_string() == "resource changed while reading")
        );
        assert!(
            FONT_FILES
                .get()
                .and_then(|cache| cache.get(&path))
                .is_none()
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn font_snapshot_uses_opened_bytes_if_the_named_file_is_replaced() -> std::io::Result<()> {
        use std::os::unix::fs::symlink;

        let directory = tempfile::tempdir()?;
        let initial = resource_copy(&directory)?;
        let original = std::fs::read(&initial)?;
        let replacement = directory.path().join("replacement");
        std::fs::write(&replacement, b"different file")?;
        let path = directory.path().join("font-link");
        let new_link = directory.path().join("replacement-link");
        symlink(&initial, &path)?;
        symlink(&replacement, &new_link)?;

        let snapshot = load_snapshot(&path, &mut |_| {
            std::fs::rename(&new_link, &path).expect("replace the opened file name");
            Some(Arc::new(original.clone()) as SharedFontBytes)
        })
        .expect("read the bytes from the original open file");
        assert!(!snapshot.is_immutable_mapping());
        assert_eq!(snapshot.as_ref().as_ref(), original.as_slice());
        assert_eq!(std::fs::read(path)?, b"different file");
        Ok(())
    }

    #[test]
    fn font_snapshot_reloads_owned_bytes_after_truncation() -> std::io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = resource_copy(&directory)?;
        let original = std::fs::read(&path)?;
        let mapped = load_snapshot(&path, &mut |length| {
            (length == original.len() as u64).then(|| Arc::new(original.clone()) as SharedFontBytes)
        })
        .expect("read the file before changing its length");
        assert!(mapped.is_immutable_mapping());

        std::fs::write(&path, b"truncated-font")?;
        let owned = load_snapshot(&path, &mut |_| None).expect("read the changed file");
        assert!(!owned.is_immutable_mapping());
        assert_eq!(owned.as_ref().as_ref(), b"truncated-font");
        assert_ne!(owned.cache_key(), mapped.cache_key());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn font_snapshot_accepts_a_symlink_with_a_distinct_path_cache() -> std::io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = resource_copy(&directory)?;
        let link = directory.path().join("font-link.ttf");
        std::os::unix::fs::symlink(&path, &link)?;
        let bytes = std::fs::read(&path)?;

        let direct = load_snapshot(&path, &mut |_| {
            Some(Arc::new(bytes.clone()) as SharedFontBytes)
        })
        .expect("read through the direct file name");
        let linked = load_snapshot(&link, &mut |_| {
            Some(Arc::new(bytes.clone()) as SharedFontBytes)
        })
        .expect("read through the symbolic link");
        assert!(direct.is_immutable_mapping());
        assert!(linked.is_immutable_mapping());
        assert_eq!(direct.cache_key(), linked.cache_key());
        assert_eq!(linked.as_ref().as_ref(), bytes.as_slice());
        Ok(())
    }
}
