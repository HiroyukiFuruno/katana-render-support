/// Renderer-supplied runtime metadata.
///
/// Version and checksum selection remains in each renderer backend.
#[derive(Clone, Copy)]
pub struct RuntimeDescriptor {
    pub name: &'static str,
    pub version: &'static str,
    pub checksum: &'static str,
    pub profile_id: &'static str,
}
