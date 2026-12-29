//! Release tasks, run as `cargo xtask <task>`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail, ensure};
use fullpedal_update::{Asset, Manifest, Release, parse_release};
use semver::Version;
use sha2::{Digest, Sha256};

const USAGE: &str = "\
usage: cargo xtask <task>

  changes check                 check unreleased changelog entries and past notes
  release-files <version> <dir> write latest.json and SHA256SUMS for the packages in <dir>
  sign <file>...                sign files with $MINISIGN_SECRET_KEY ($MINISIGN_PASSWORD)";

const KINDS: [&str; 6] = [
    "added",
    "changed",
    "deprecated",
    "removed",
    "fixed",
    "security",
];

/// Notes for this many past releases ride along in the manifest.
const RELEASES_IN_MANIFEST: usize = 50;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("no workspace root")?;
    match args.as_slice() {
        ["changes", "check"] => check_changes(root),
        ["release-files", version, dir] => release_files(root, version, Path::new(dir)),
        ["sign", files @ ..] if !files.is_empty() => sign(files),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

/// Unreleased entries must be one plain line each, and every released version's notes must
/// read back the way the app will read them.
fn check_changes(root: &Path) -> anyhow::Result<()> {
    let mut problems = Vec::new();
    for path in files_in(&root.join(".changes/unreleased"), "yaml")? {
        if let Err(e) = check_entry(&fs::read_to_string(&path)?) {
            problems.push(format!("{}: {e}", path.display()));
        }
    }
    for path in files_in(&root.join(".changes"), "md")? {
        if is_version_file(&path)
            && let Err(e) = parse_release(&fs::read_to_string(&path)?)
        {
            problems.push(format!("{}: {e:#}", path.display()));
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    for p in &problems {
        eprintln!("{p}");
    }
    bail!("{} changelog problem(s)", problems.len())
}

fn check_entry(text: &str) -> anyhow::Result<()> {
    let mut fields = BTreeMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let (key, value) = line
            .split_once(':')
            .with_context(|| format!("expected `key: value`, found `{line}`"))?;
        ensure!(
            !key.starts_with(char::is_whitespace),
            "keep the entry on one line"
        );
        fields.insert(key.trim(), unquote(value.trim()));
    }
    let kind = fields.get("kind").context("no kind")?;
    ensure!(KINDS.contains(kind), "unknown kind `{kind}`");
    let body = fields.get("body").context("no body")?;
    ensure!(!body.is_empty(), "empty body");
    ensure!(
        !matches!(*body, "|" | ">" | "|-" | ">-"),
        "keep the entry on one line"
    );
    ensure!(
        body.starts_with(|c: char| !c.is_lowercase()),
        "start the entry with a capital letter"
    );
    ensure!(!body.ends_with('.'), "drop the full stop at the end");
    ensure!(
        body.chars().count() <= 200,
        "shorten the entry to 200 characters or fewer"
    );
    Ok(())
}

fn unquote(value: &str) -> &str {
    ['"', '\'']
        .iter()
        .find_map(|q| value.strip_prefix(*q)?.strip_suffix(*q))
        .unwrap_or(value)
}

fn is_version_file(path: &Path) -> bool {
    path.file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix('v'))
        .is_some_and(|v| v.parse::<Version>().is_ok())
}

fn files_in(dir: &Path, extension: &str) -> anyhow::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e == extension))
        .collect();
    files.sort();
    Ok(files)
}

/// The packages each platform's updater installs, by the manifest's platform names.
fn update_packages(version: &Version) -> [(&'static str, String); 5] {
    [
        ("macos", format!("FullPedal-{version}-macos.zip")),
        (
            "windows-x86_64",
            format!("FullPedal-{version}-windows-x64-setup.exe"),
        ),
        (
            "windows-aarch64",
            format!("FullPedal-{version}-windows-arm64-setup.exe"),
        ),
        (
            "linux-x86_64",
            format!("FullPedal-{version}-linux-x86_64.AppImage"),
        ),
        (
            "linux-aarch64",
            format!("FullPedal-{version}-linux-aarch64.AppImage"),
        ),
    ]
}

fn release_files(root: &Path, version: &str, dir: &Path) -> anyhow::Result<()> {
    let version: Version = version.trim_start_matches('v').parse()?;
    let repository =
        std::env::var("GITHUB_REPOSITORY").unwrap_or_else(|_| "MaikuMori/FullPedal".into());
    let download = std::env::var("FULLPEDAL_DOWNLOAD_BASE").unwrap_or_else(|_| {
        format!("https://github.com/{repository}/releases/download/v{version}")
    });

    let mut sums = String::new();
    let mut hashes = BTreeMap::new();
    for path in files_in_dir(dir)? {
        let name = file_name(&path)?;
        if name == "SHA256SUMS" || name.starts_with("latest.json") || name.ends_with(".minisig") {
            continue;
        }
        let (hash, size) = sha256(&path)?;
        let _ = writeln!(sums, "{hash}  {name}");
        hashes.insert(name, (hash, size));
    }

    let mut assets = BTreeMap::new();
    for (platform, name) in update_packages(&version) {
        match hashes.get(&name) {
            Some((hash, size)) => {
                assets.insert(
                    platform.to_string(),
                    Asset {
                        url: format!("{download}/{name}"),
                        name,
                        size: *size,
                        sha256: hash.clone(),
                    },
                );
            }
            None => eprintln!("warning: no {name}; {platform} won't update itself"),
        }
    }

    let mut releases: Vec<Release> = files_in(&root.join(".changes"), "md")?
        .into_iter()
        .filter(|p| is_version_file(p))
        .map(|p| parse_release(&fs::read_to_string(&p)?).with_context(|| p.display().to_string()))
        .collect::<anyhow::Result<_>>()?;
    releases.retain(|r| r.version <= version);
    releases.sort_by(|a, b| b.version.cmp(&a.version));
    releases.truncate(RELEASES_IN_MANIFEST);
    let date = releases
        .first()
        .filter(|r| r.version == version)
        .map(|r| r.date.clone())
        .with_context(|| format!("no notes for v{version} in .changes"))?;

    let manifest = Manifest {
        url: format!("https://github.com/{repository}/releases/tag/v{version}"),
        version,
        date,
        assets,
        releases,
    };
    fs::write(
        dir.join("latest.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    fs::write(dir.join("SHA256SUMS"), sums)?;
    println!("wrote latest.json and SHA256SUMS in {}", dir.display());
    Ok(())
}

fn files_in_dir(dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    Ok(files)
}

fn file_name(path: &Path) -> anyhow::Result<String> {
    Ok(path
        .file_name()
        .and_then(|n| n.to_str())
        .with_context(|| format!("odd file name {}", path.display()))?
        .to_string())
}

fn sha256(path: &Path) -> anyhow::Result<(String, u64)> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0; 1 << 16];
    let mut size = 0;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        hasher.update(&buf[..n]);
    }
    let hash = hasher.finalize().iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    });
    Ok((hash, size))
}

/// Writes `<file>.minisig` beside each file.
fn sign(files: &[&str]) -> anyhow::Result<()> {
    let key = std::env::var("MINISIGN_SECRET_KEY").context("MINISIGN_SECRET_KEY isn't set")?;
    let key = minisign::SecretKeyBox::from_string(&key).context("reading MINISIGN_SECRET_KEY")?;
    let password = std::env::var("MINISIGN_PASSWORD")
        .ok()
        .filter(|p| !p.is_empty());
    let key = match password {
        Some(password) => key.into_secret_key(Some(password)),
        None => key.into_unencrypted_secret_key(),
    }
    .context("unlocking MINISIGN_SECRET_KEY")?;
    for file in files {
        let path = Path::new(file);
        let comment = format!("file:{}", file_name(path)?);
        let signature = minisign::sign(None, &key, fs::File::open(path)?, Some(&comment), None)?;
        fs::write(format!("{file}.minisig"), signature.to_string())?;
        println!("signed {file}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_clean_entries() {
        check_entry("kind: added\nbody: Pedals can type text\ntime: 2026-12-20T10:00:00Z\n")
            .unwrap();
        check_entry("kind: fixed\nbody: '`--udev-rules` prints rules'\ntime: x\n").unwrap();
    }

    #[test]
    fn rejects_messy_entries() {
        for entry in [
            "kind: added\nbody: lowercase start\n",
            "kind: added\nbody: Ends with a full stop.\n",
            "kind: added\nbody: |\n  Two\n  lines\n",
            "kind: tweak\nbody: Unknown kind\n",
            "kind: added\nbody: \n",
        ] {
            assert!(check_entry(entry).is_err(), "{entry}");
        }
    }
}
