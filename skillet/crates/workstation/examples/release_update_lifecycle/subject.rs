//! Synthetic verified inputs for activation-only VM acceptance. No trust bypass is
//! exposed by the production library. The actual runtime source is compiled here.
pub use skillet_workstation::release_update::{Error, Version};
pub type Result<T> = std::result::Result<T, Error>;
pub struct VerifiedRelease {
    pub version: String,
    pub commit: String,
    pub generic: std::path::PathBuf,
    pub caller: std::path::PathBuf,
}
fn download(_: &str, _: &str) -> Result<Option<VerifiedRelease>> {
    Err(Error::Invalid(
        "network release discovery is excluded from activation fixtures",
    ))
}
#[path = "../../src/release_update/runtime.rs"]
pub mod runtime;
