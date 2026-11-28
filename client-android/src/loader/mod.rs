pub mod downloader;
pub mod manifest;

pub use downloader::{run_updater, UpdaterResult};
pub use manifest::{LocalIndex, RemoteManifest, VersionInfo};
