//! Fetching the manifest and packages over HTTPS.

use std::fs::File;
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, bail, ensure};
use semver::Version;
use sha2::{Digest, Sha256};
use ureq::Agent;
use ureq::tls::{TlsConfig, TlsProvider};

use crate::manifest::{Asset, Manifest};

const MANIFEST_LIMIT: u64 = 1 << 20;
const SIGNATURE_LIMIT: u64 = 16 << 10;
const PACKAGE_LIMIT: u64 = 1 << 30;

/// ring rather than rustls's default aws-lc: gpui already links it, and it builds without
/// cmake or NASM. It lacks only post-quantum key exchange.
#[allow(deprecated)]
fn agent(timeout: Duration) -> Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    Agent::config_builder()
        .tls_config(tls)
        .https_only(!cfg!(debug_assertions))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(timeout))
        .user_agent(concat!("FullPedal/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent()
}

fn get(agent: &Agent, url: &str, limit: u64) -> anyhow::Result<Vec<u8>> {
    let mut response = agent
        .get(url)
        .call()
        .with_context(|| format!("fetching {url}"))?;
    Ok(response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()?)
}

/// The newest release when it's newer than `current`, from a manifest signed by one of the
/// built-in keys.
pub fn check(manifest_url: &str, current: &Version) -> anyhow::Result<Option<Manifest>> {
    let agent = agent(Duration::from_secs(60));
    let bytes = get(&agent, manifest_url, MANIFEST_LIMIT)?;
    let signature = get(&agent, &format!("{manifest_url}.minisig"), SIGNATURE_LIMIT)?;
    let signature = String::from_utf8(signature).context("reading the signature")?;
    let manifest = Manifest::verify(&bytes, &signature, &crate::keys()?)?;
    Ok(manifest.is_newer_than(current).then_some(manifest))
}

/// Downloads `asset` into `dir` and checks its size and hash, calling `progress` with the
/// bytes so far. Returns the finished file.
pub fn download(
    asset: &Asset,
    dir: &Path,
    mut progress: impl FnMut(u64, u64),
) -> anyhow::Result<PathBuf> {
    ensure!(asset.size <= PACKAGE_LIMIT, "the update is too large");
    ensure!(
        !asset.name.contains(['/', '\\']) && !asset.name.starts_with('.'),
        "unexpected package name `{}`",
        asset.name
    );
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let path = dir.join(&asset.name);
    let partial = dir.join(format!(".{}.part", asset.name));
    let result = fetch_to(asset, &partial, &mut progress);
    if let Err(e) = result {
        let _ = std::fs::remove_file(&partial);
        return Err(e);
    }
    std::fs::rename(&partial, &path)?;
    Ok(path)
}

fn fetch_to(asset: &Asset, path: &Path, progress: &mut impl FnMut(u64, u64)) -> anyhow::Result<()> {
    let agent = agent(Duration::from_mins(30));
    let mut response = agent
        .get(&asset.url)
        .call()
        .with_context(|| format!("fetching {}", asset.url))?;
    let mut body = response
        .body_mut()
        .with_config()
        .limit(asset.size + 1)
        .reader();
    let mut file = File::create(path).with_context(|| format!("creating {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0; 64 << 10];
    let mut done = 0;
    loop {
        let n = body.read(&mut buf)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > asset.size {
            bail!("the update is larger than its manifest says");
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n])?;
        progress(done, asset.size);
    }
    ensure!(
        done == asset.size,
        "the update download stopped early ({done} of {} bytes)",
        asset.size
    );
    let hash = hex(&hasher.finalize());
    ensure!(
        hash.eq_ignore_ascii_case(&asset.sha256),
        "the update's checksum doesn't match"
    );
    file.sync_all()?;
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}
