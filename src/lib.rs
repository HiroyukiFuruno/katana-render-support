pub mod color_preset;
pub mod fingerprint;
pub mod legacy;
pub mod metadata;
pub mod output;
pub mod process;
pub mod resource_bytes;
pub mod runtime;
pub mod runtime_asset_materialization;
pub mod runtime_resource_loader;
#[cfg(feature = "test-support")]
pub mod test_support;

#[cfg(test)]
mod baseline_test_support {
    use std::sync::{Mutex, MutexGuard};

    static MODE_LOCK: Mutex<()> = Mutex::new(());

    pub(crate) const PACKAGE_VERSION: &str = "0.4.26";
    pub(crate) const RUNTIME_BUNDLES_CHECKSUM: &str =
        include_str!("../tests/fixtures/runtime-bundles.sha256");

    pub(crate) fn mode_guard() -> MutexGuard<'static, ()> {
        match MODE_LOCK.lock() {
            Ok(guard) => guard,
            Err(error) => error.into_inner(),
        }
    }
}
