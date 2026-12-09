use std::{error::Error, fs};

use super::katana_env_override::EnvOverride;
use super::katana_transfer::{env_guard, missing_runtime_path, test_error};
use super::probe_io::{TempProbeDirectory, sha256, write_fresh_file};
use super::probe_process::run_exact_probe;

#[test]
fn probe_output_is_written_once_and_cleaned_on_drop() -> Result<(), Box<dyn Error>> {
    let root = tempfile::tempdir()?;
    let output = {
        let directory = TempProbeDirectory::create(root.path())?;
        let output = directory.file("probe-output");
        write_fresh_file(&output, b"abc")?;
        let repeated = write_fresh_file(&output, b"replacement")
            .expect_err("a probe must not overwrite an existing result");
        assert_eq!(
            repeated
                .downcast_ref::<std::io::Error>()
                .map(std::io::Error::kind),
            Some(std::io::ErrorKind::AlreadyExists)
        );
        assert_eq!(
            sha256(&fs::read(&output)?),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        output
    };
    assert!(!output.try_exists()?);
    Ok(())
}

#[test]
fn environment_and_lock_failure_are_isolated_from_other_test_processes()
-> Result<(), Box<dyn Error>> {
    run_exact_probe("test_support::tests::environment_and_lock_child", &[])?;
    Ok(())
}

#[test]
#[ignore = "started as an exact child by environment_and_lock_failure_are_isolated_from_other_test_processes"]
fn environment_and_lock_child() {
    const KEY: &str = "KRR_SUPPORT_TEST_OVERRIDE";
    let root = tempfile::tempdir().expect("temporary test root");
    let missing = missing_runtime_path(
        root.path()
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .expect("temporary root name"),
    );
    assert!(!missing.exists());

    {
        let _guard = env_guard().expect("uncontended environment lock");
        let _override = EnvOverride::set(KEY, &missing);
        assert_eq!(std::env::var_os(KEY).as_deref(), Some(missing.as_os_str()));
    }
    assert!(std::env::var_os(KEY).is_none());
    assert_eq!(
        test_error("probe input missing").to_string(),
        "probe input missing"
    );

    let panic = std::panic::catch_unwind(|| {
        let _guard = env_guard().expect("environment lock before a test panic");
        panic!("probe setup failed");
    });
    assert!(panic.is_err());
    assert!(
        env_guard()
            .expect_err("poisoned environment lock")
            .to_string()
            .contains("environment lock is poisoned")
    );
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn file_size_limit_rejects_writes_and_restores_the_original_limit() -> Result<(), Box<dyn Error>> {
    use super::file_size_limit::FileSizeLimitTest;
    use nix::sys::resource::{Resource, getrlimit};

    FileSizeLimitTest::run_in_child(
        module_path!(),
        "file_size_limit_rejects_writes_and_restores_the_original_limit",
        || {
            let directory = tempfile::tempdir()?;
            let path = directory.path().join("test-output");
            let limit = Resource::RLIMIT_FSIZE;
            let original_limits = getrlimit(limit)?;
            let observed = FileSizeLimitTest::with_zero_limit(|| fs::write(&path, b"a"))?
                .expect_err("zero file size limit must reject a nonempty write");
            assert_eq!(
                observed.raw_os_error(),
                FileSizeLimitTest::limit_error().raw_os_error()
            );
            assert_eq!(getrlimit(limit)?, original_limits);
            fs::write(&path, b"without limit")?;
            assert_eq!(fs::read(&path)?, b"without limit");
            Ok(())
        },
    )
}
