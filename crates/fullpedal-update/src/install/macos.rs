//! Replacing the app bundle. A Developer ID build takes only an update from its own team,
//! which keeps the Accessibility grant. An ad-hoc build loses the grant with every update,
//! so its stale entry is cleared for macOS to ask again.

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
    Mode::Automatic
}

pub fn download_dir() -> anyhow::Result<PathBuf> {
    Ok(dirs::cache_dir()
        .context("no cache folder")?
        .join(BUNDLE_ID)
        .join("update"))
}

/// Unpacks the zip and checks the app inside: from this app's team when it has one.
pub fn prepare(package: &Path) -> anyhow::Result<PathBuf> {
    let running = bundle().context("FullPedal isn't running from its app")?;
    let team = team_id(&running);
    let dir = package.with_extension("");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    run(Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(package)
        .arg(&dir))?;
    let app = dir.join(APP);
    ensure!(app.is_dir(), "the update has no {APP}");
    verify(&app, team.as_deref())?;
    Ok(app)
}

/// Checks `app` is an intact FullPedal, signed by `team` when given.
fn verify(app: &Path, team: Option<&str>) -> anyhow::Result<()> {
    let requirement = match team {
        Some(team) => format!(
            "=anchor apple generic and identifier \"{BUNDLE_ID}\" and certificate leaf[subject.OU] = \"{team}\""
        ),
        None => format!("=identifier \"{BUNDLE_ID}\""),
    };
    run(Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict", "-R", &requirement])
        .arg(app))
    .context(if team.is_some() {
        "the update isn't signed by FullPedal's developer"
    } else {
        "the update isn't an intact copy of FullPedal"
    })
}

pub fn apply(update: &Path) -> anyhow::Result<()> {
    let app = bundle().context("FullPedal isn't running from its app")?;
    let reset = if team_id(&app).is_none() {
        format!("/usr/bin/tccutil reset Accessibility {BUNDLE_ID}; ")
    } else {
        String::new()
    };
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
        &format!("rm -rf \"$1\"; {reset}exec /usr/bin/open \"$2\""),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// An ad-hoc signed bundle with `identifier`, in a folder of its own.
    fn signed_app(name: &str, identifier: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fullpedal-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = dir.join(APP);
        let exe = app.join("Contents/MacOS");
        std::fs::create_dir_all(&exe).unwrap();
        std::fs::write(
            app.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{identifier}</string>
<key>CFBundleExecutable</key><string>FullPedal</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
"#
            ),
        )
        .unwrap();
        std::fs::copy("/usr/bin/true", exe.join("FullPedal")).unwrap();
        run(Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&app))
        .unwrap();
        app
    }

    #[test]
    fn takes_an_intact_ad_hoc_build() {
        let app = signed_app("intact", BUNDLE_ID);
        assert!(team_id(&app).is_none());
        verify(&app, None).unwrap();
    }

    #[test]
    fn refuses_another_app() {
        verify(&signed_app("other", "com.example.other"), None).unwrap_err();
    }

    #[test]
    fn refuses_a_build_changed_after_signing() {
        let app = signed_app("changed", BUNDLE_ID);
        let exe = app.join("Contents/MacOS/FullPedal");
        let mut bytes = std::fs::read(&exe).unwrap();
        bytes.push(0);
        std::fs::write(&exe, bytes).unwrap();
        verify(&app, None).unwrap_err();
    }

    #[test]
    fn refuses_an_ad_hoc_build_when_a_team_is_expected() {
        verify(&signed_app("teamless", BUNDLE_ID), Some("B83UR8X75T")).unwrap_err();
    }
}
