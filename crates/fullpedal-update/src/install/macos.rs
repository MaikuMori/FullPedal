//! Replacing the app bundle. Only Developer ID builds update themselves: macOS keys the
//! Accessibility grant to the signing team, and the new bundle must come from the same one.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail, ensure};

use super::Mode;

const APP: &str = "FullPedal.app";
const BUNDLE_ID: &str = "com.maikumori.fullpedal";

/// The bundle this process runs from.
fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    exe.ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .map(Path::to_path_buf)
}

/// The signing team of `app`, if it has one. Ad-hoc signed builds don't.
fn team_id(app: &Path) -> Option<String> {
    let output = Command::new("/usr/bin/codesign")
        .args(["-dv", "--verbose=2"])
        .arg(app)
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .find_map(|l| l.strip_prefix("TeamIdentifier="))
        .filter(|t| *t != "not set")
        .map(str::to_string)
}

pub fn mode() -> Mode {
    let Some(app) = bundle() else {
        return Mode::Manual("FullPedal isn't running from its app.");
    };
    if app.to_string_lossy().contains("/AppTranslocation/") {
        return Mode::Manual("Move FullPedal to Applications to update it from here.");
    }
    if !app.parent().is_some_and(super::writable) {
        return Mode::Manual("FullPedal can't write to its folder, so it can't update itself.");
    }
    if team_id(&app).is_none() {
        return Mode::Manual("This build isn't signed for automatic updates.");
    }
    Mode::Automatic
}

pub fn download_dir() -> anyhow::Result<PathBuf> {
    Ok(dirs::cache_dir()
        .context("no cache folder")?
        .join(BUNDLE_ID)
        .join("update"))
}

/// Unpacks the zip and checks the app inside is signed by this app's team.
pub fn prepare(package: &Path) -> anyhow::Result<PathBuf> {
    let running = bundle().context("FullPedal isn't running from its app")?;
    let team = team_id(&running).context("this build isn't signed for automatic updates")?;
    let dir = package.with_extension("");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    run(Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(package)
        .arg(&dir))?;
    let app = dir.join(APP);
    ensure!(app.is_dir(), "the update has no {APP}");
    let requirement = format!(
        "=anchor apple generic and identifier \"{BUNDLE_ID}\" and certificate leaf[subject.OU] = \"{team}\""
    );
    run(Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict", "-R", &requirement])
        .arg(&app))
    .context("the update isn't signed by FullPedal's developer")?;
    Ok(app)
}

pub fn apply(update: &Path) -> anyhow::Result<()> {
    let app = bundle().context("FullPedal isn't running from its app")?;
    let parent = app.parent().context("the app has no folder")?;
    let old = parent.join(format!(".FullPedal-replaced-{}.app", std::process::id()));
    std::fs::rename(&app, &old).context("moving the old version aside")?;
    let moved = std::fs::rename(update, &app).is_ok()
        || Command::new("/usr/bin/ditto")
            .arg(update)
            .arg(&app)
            .status()
            .is_ok_and(|s| s.success());
    if !moved {
        let _ = std::fs::remove_dir_all(&app);
        std::fs::rename(&old, &app).context("putting the old version back")?;
        bail!("couldn't put the new version in place");
    }
    super::after_exit(
        "rm -rf \"$1\"; exec /usr/bin/open \"$2\"",
        &[old.as_os_str(), app.as_os_str()],
    )
}

fn run(command: &mut Command) -> anyhow::Result<()> {
    let output = command.output()?;
    if !output.status.success() {
        bail!(
            "{} failed: {}",
            command.get_program().to_string_lossy(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}
