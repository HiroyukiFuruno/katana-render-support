use super::RuntimeResourceLoader;

#[test]
fn loaded_file_returns_its_owned_digest_and_invalid_bundle_is_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    fn malformed_bundle() -> std::io::Result<&'static str> {
        RuntimeResourceLoader::bundled_script_text(&[0xff])
    }

    let directory = tempfile::tempdir()?;
    let path = directory.path().join("runtime.js");
    std::fs::write(&path, b"abc")?;
    let resource = RuntimeResourceLoader::load(&path, None)?;
    assert_eq!(resource.text(), "abc");
    assert_eq!(
        resource.into_digest().as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert!(matches!(
        RuntimeResourceLoader::load(&path, Some(malformed_bundle)),
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData
    ));
    Ok(())
}
use std::borrow::Cow;

const CONCURRENT_READERS: usize = 4;
const INVALID_UTF8: [u8; 1] = [0xff];

#[cfg(feature = "test-support")]
fn checked_in_bundled_resource() -> std::io::Result<&'static str> {
    Ok(include_str!("../tests/fixtures/runtime-bundles.sha256"))
}

#[cfg(feature = "test-support")]
#[test]
fn bundled_resource_test_support_preserves_checked_in_source_identity() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("not-installed.js");
    super::test_support::assert_bundled_resource_shares_the_same_immutable_source(
        &path,
        checked_in_bundled_resource,
    )
}

#[test]
fn bundled_script_text_rejects_invalid_utf8() {
    assert!(
        RuntimeResourceLoader::bundled_script_text(&INVALID_UTF8)
            .is_err_and(|error| error.kind() == std::io::ErrorKind::InvalidData)
    );
}

#[test]
fn external_resources_reflect_replacement_removal_and_invalid_utf8() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    for extension in ["js", "svg", "xml"] {
        let path = dir.path().join(format!("resource.{extension}"));
        check_updates(&path, &dir.path().join("replacement"))?;
        check_read_failures(&path)?;
    }
    Ok(())
}

fn check_updates(path: &std::path::Path, replacement: &std::path::Path) -> std::io::Result<()> {
    std::fs::write(path, "first")?;
    assert!(matches!(
        RuntimeResourceLoader::read(path, None)?,
        Cow::Owned(text) if text == "first"
    ));
    let first = RuntimeResourceLoader::load(path, None)?;
    let repeated = RuntimeResourceLoader::load(path, None)?;
    assert_eq!(first.digest(), repeated.digest());
    std::fs::write(path, "second")?;
    assert!(matches!(
        RuntimeResourceLoader::read_file(path).as_deref(),
        Ok("second")
    ));
    let changed = RuntimeResourceLoader::load(path, None)?;
    assert_ne!(first.digest(), changed.digest());
    check_replacement(path, replacement)?;
    assert_eq!(first.text(), "first");
    assert_eq!(changed.text(), "second");
    Ok(())
}

fn check_replacement(path: &std::path::Path, replacement: &std::path::Path) -> std::io::Result<()> {
    std::fs::write(replacement, "replacement")?;
    #[cfg(windows)]
    std::fs::remove_file(path)?;
    std::fs::rename(replacement, path)?;
    assert!(matches!(
        RuntimeResourceLoader::read_file(path).as_deref(),
        Ok("replacement")
    ));
    check_parallel_reads(path);
    Ok(())
}

fn check_parallel_reads(path: &std::path::Path) {
    std::thread::scope(|scope| {
        for _ in 0..CONCURRENT_READERS {
            scope.spawn(move || {
                assert!(matches!(
                    RuntimeResourceLoader::read_file(path).as_deref(),
                    Ok("replacement")
                ));
            });
        }
    });
}

fn check_read_failures(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::write(path, INVALID_UTF8)?;
    assert_external_load_error(path, std::io::ErrorKind::InvalidData);
    std::fs::remove_file(path)?;
    assert_external_load_error(path, std::io::ErrorKind::NotFound);
    Ok(())
}

fn assert_external_load_error(path: &std::path::Path, kind: std::io::ErrorKind) {
    assert!(RuntimeResourceLoader::read_file(path).is_err_and(|error| error.kind() == kind));
    assert!(RuntimeResourceLoader::load(path, None).is_err_and(|error| error.kind() == kind));
}
