use super::{BundledScript, RuntimeResourceLoader};
use std::{borrow::Cow, path::Path};

pub fn assert_bundled_resource_shares_the_same_immutable_source(
    path: &Path,
    bundled: BundledScript,
) -> std::io::Result<()> {
    let first = RuntimeResourceLoader::read(path, Some(bundled))?;
    let second = RuntimeResourceLoader::read(path, Some(bundled))?;
    assert!(matches!(&first, Cow::Borrowed(_)));
    assert_eq!(first.as_ptr(), second.as_ptr());
    assert_eq!(first, second);
    let loaded = RuntimeResourceLoader::load(path, Some(bundled))?;
    assert_eq!(loaded.text().as_ptr(), first.as_ptr());
    assert!(loaded.digest().is_none());
    assert!(
        RuntimeResourceLoader::read(path, None)
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
    );
    Ok(())
}
