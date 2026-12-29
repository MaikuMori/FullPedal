//! Update checks against the signed manifest published with each release, and installing
//! the update it points to.

mod fetch;
pub mod install;
mod manifest;
mod notes;

pub use fetch::{check, download};
pub use manifest::{Asset, Manifest, Release, Section, public_key};
pub use notes::parse_release;

/// The newest release's manifest. GitHub redirects it to the asset of the latest release,
/// which skips the API and its rate limit.
pub const MANIFEST_URL: &str = match option_env!("FULLPEDAL_UPDATE_URL") {
    Some(url) => url,
    None => "https://github.com/MaikuMori/FullPedal/releases/latest/download/latest.json",
};

/// The minisign keys releases may be signed with, one per line: the current one, and the
/// next one ahead of a rotation. Forks build with their own through `FULLPEDAL_UPDATE_KEY`.
const RELEASE_KEY: &str = match option_env!("FULLPEDAL_UPDATE_KEY") {
    Some(key) => key,
    None => include_str!("../keys/release.pub"),
};

/// The keys an update manifest may be signed with.
pub fn keys() -> anyhow::Result<Vec<minisign_verify::PublicKey>> {
    let keys = RELEASE_KEY
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("untrusted comment:"))
        .map(public_key)
        .collect::<anyhow::Result<Vec<_>>>()?;
    anyhow::ensure!(!keys.is_empty(), "this build has no update key");
    Ok(keys)
}

/// Set by packagers whose builds update through their own channel, such as a distribution's
/// package manager: shown in place of the updater.
pub const DISABLED_BECAUSE: Option<&str> = option_env!("FULLPEDAL_UPDATE_EXPLANATION");

/// Whether this build checks for updates at all.
pub fn enabled() -> bool {
    DISABLED_BECAUSE.is_none() && keys().is_ok()
}

/// The manifest's name for this build's package.
pub fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(all(windows, target_arch = "x86_64")) {
        "windows-x86_64"
    } else if cfg!(all(windows, target_arch = "aarch64")) {
        "windows-aarch64"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "linux-x86_64"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "linux-aarch64"
    } else {
        "unsupported"
    }
}
