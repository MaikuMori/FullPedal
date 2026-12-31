//! Linux services.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use fullpedal_core::device::Model;
use gpui_kit::{App, GraphicalEnvironment};

/// Whether sending input needs a permission the user grants.
pub const ASKS_FOR_ACCESS: bool = true;
pub const ACCESS_WHY: &str = "Used to read the pedal and to send keys and mouse events.";
pub const GRANT: &str = "Allow Access…";
pub const SHOW_ICON: &str = "Show the tray icon";

pub fn access_needed_title() -> &'static str {
    "Input access needed"
}

pub fn access_needed_note() -> &'static str {
    "Until it's allowed, FullPedal can't read the pedal or send keys and clicks. \
     Allowing it asks for an administrator password to add a udev rule."
}

pub fn access_granted() -> &'static str {
    "Input access granted"
}

pub fn allow_access() -> &'static str {
    "Allow Input Access…"
}

const RULES: &str = "/etc/udev/rules.d/70-fullpedal.rules";
const PACKAGED_RULES: &str = "/usr/lib/udev/rules.d/70-fullpedal.rules";
const MODULES: &str = "/etc/modules-load.d/fullpedal.conf";
const MODULES_TEXT: &str = "uinput\n";

/// Whether this process may make a virtual keyboard, which it then makes. Linux has no
/// prompt to show.
pub fn input_permitted(_prompt: bool) -> bool {
    fullpedal_core::output::permitted()
        && fullpedal_core::output::init()
            .inspect_err(|e| eprintln!("fullpedal: virtual keyboard: {e}"))
            .is_ok()
}

/// The program to start again: the AppImage itself rather than the copy it mounted, which
/// root can't read and which goes away when the app quits.
fn program() -> std::io::Result<PathBuf> {
    match std::env::var_os("APPIMAGE") {
        Some(path) => Ok(PathBuf::from(path)),
        None => std::env::current_exe(),
    }
}

/// Asks for an administrator password through polkit, then installs the udev rules as root
/// by running this binary with `--install-udev-rules`.
pub fn grant_access() {
    match program() {
        Ok(exe) => super::spawn(Command::new("pkexec").arg(exe).arg("--install-udev-rules")),
        Err(e) => eprintln!("fullpedal: {e}"),
    }
}

/// Gives the logged-in user the pedals and `/dev/uinput`. Needs root.
pub fn install_udev_rules() -> anyhow::Result<()> {
    let rules = fullpedal_core::device::udev_rules();
    if std::fs::read_to_string(PACKAGED_RULES).is_ok_and(|packaged| packaged == rules) {
        // A copy in /etc hides the package's, even an older one. One the admin wrote stays.
        let header = rules.lines().next().unwrap_or_default();
        remove_if(RULES, |text| text.lines().next() == Some(header))?;
        remove_if(MODULES, |text| text == MODULES_TEXT)?;
    } else {
        std::fs::write(RULES, rules)?;
        std::fs::write(MODULES, MODULES_TEXT)?;
    }
    for args in [
        &["modprobe", "uinput"][..],
        &["udevadm", "control", "--reload-rules"],
        &[
            "udevadm",
            "trigger",
            "--action=change",
            "--subsystem-match=misc",
            "--subsystem-match=hidraw",
        ],
    ] {
        let status = Command::new(args[0]).args(&args[1..]).status()?;
        anyhow::ensure!(status.success(), "{} {status}", args.join(" "));
    }
    replug_clicking_pedals()?;
    Ok(())
}

/// Deletes `path` when `is_ours` accepts its text. A missing file is fine.
fn remove_if(path: &str, is_ours: impl Fn(&str) -> bool) -> std::io::Result<()> {
    match std::fs::read_to_string(path) {
        Ok(text) if is_ours(&text) => std::fs::remove_file(path),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Makes the kernel plug in again the pedals whose buttons click the mouse: desktops only
/// follow the rule that stops it when a device appears.
fn replug_clicking_pedals() -> std::io::Result<()> {
    let ids: Vec<_> = Model::ALL
        .into_iter()
        .filter(|m| m.clicks())
        .flat_map(Model::usb_ids)
        .collect();
    for device in std::fs::read_dir("/sys/bus/usb/devices")?.flatten() {
        let path = device.path();
        let id = |name| {
            let hex = std::fs::read_to_string(path.join(name)).ok()?;
            u16::from_str_radix(hex.trim(), 16).ok()
        };
        let (Some(vendor), Some(product)) = (id("idVendor"), id("idProduct")) else {
            continue;
        };
        if ids.contains(&&(vendor, product)) {
            let authorized = path.join("authorized");
            std::fs::write(&authorized, "0")?;
            std::fs::write(&authorized, "1")?;
        }
    }
    Ok(())
}

fn reopen_socket() -> Option<PathBuf> {
    Some(Path::new(&std::env::var_os("XDG_RUNTIME_DIR")?).join("fullpedal.sock"))
}

/// Asks the copy that's already running to open its settings, passing on this launch's
/// activation token. False when none answers.
pub fn reopen_running() -> bool {
    let message = match std::env::var("XDG_ACTIVATION_TOKEN") {
        Ok(token) => format!("open {token}"),
        Err(_) => "open".into(),
    };
    reopen_socket()
        .and_then(|path| UnixStream::connect(path).ok())
        .is_some_and(|mut stream| stream.write_all(message.as_bytes()).is_ok())
}

/// Calls `on_reopen` whenever another launch asks this copy to come forward.
pub fn listen_reopen(on_reopen: impl Fn() + Send + 'static) {
    let Some(path) = reopen_socket() else { return };
    let _ = std::fs::remove_file(&path);
    let listener = match std::os::unix::net::UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("fullpedal: {}: {e}", path.display());
            return;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("reopen".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                let mut message = String::new();
                let _ = stream.take(4096).read_to_string(&mut message);
                if let Some(token) = message.strip_prefix("open ") {
                    offer_activation_token(token.into());
                }
                on_reopen();
            }
        });
    if let Err(e) = spawned {
        eprintln!("fullpedal: {e}");
    }
}

/// The activation token of the last request to show settings, and when it came.
static ACTIVATION_TOKEN: Mutex<Option<(Instant, String)>> = Mutex::new(None);

/// Compositors expire tokens; an older one is for a request that has been handled.
const TOKEN_LIFETIME: Duration = Duration::from_secs(10);

/// Keeps the XDG activation token of a request to show settings, for the window it opens.
pub fn offer_activation_token(token: String) {
    if let Ok(mut slot) = ACTIVATION_TOKEN.lock() {
        *slot = Some((Instant::now(), token));
    }
}

/// The display to open a window on, with the activation token that lets it take focus.
pub fn graphical_environment() -> GraphicalEnvironment {
    let token = ACTIVATION_TOKEN
        .lock()
        .ok()
        .and_then(|mut slot| slot.take());
    GraphicalEnvironment {
        activation_token: token
            .filter(|(at, _)| at.elapsed() < TOKEN_LIFETIME)
            .map(|(_, token)| token),
        ..GraphicalEnvironment::detect()
    }
}

/// Whether a window must open again to come to the front. Wayland compositors raise a
/// window only for an activation token, which gpui passes to new windows alone.
pub fn reopens_to_raise(cx: &App) -> bool {
    cx.compositor_name() == "Wayland"
}

/// Starting the app at login, through an XDG autostart entry.
pub mod login {
    use std::path::PathBuf;

    fn entry() -> Option<PathBuf> {
        Some(dirs::config_dir()?.join("autostart/fullpedal.desktop"))
    }

    /// Only macOS asks the user to approve a login item.
    pub fn pending() -> bool {
        false
    }

    pub fn enabled() -> bool {
        entry().is_some_and(|path| path.exists())
    }

    pub fn set(on: bool) -> anyhow::Result<()> {
        let path = entry().ok_or_else(|| anyhow::anyhow!("no config folder"))?;
        if !on {
            return match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
                _ => Ok(()),
            };
        }
        let exe = super::program()?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(
            &path,
            format!(
                "[Desktop Entry]\nType=Application\nName=FullPedal\nExec=\"{}\"\nIcon=fullpedal\n\
                 X-GNOME-Autostart-enabled=true\n",
                exe.display()
            ),
        )?;
        Ok(())
    }
}

/// Whether [`watch_front_app`] can tell which window has focus: only on Hyprland.
pub fn follows_front_app() -> bool {
    hyprland_dir().is_some()
}

/// Calls `on_change` with the focused window's class now and whenever focus moves.
/// Follows Hyprland; other desktops don't say which window has focus.
pub fn watch_front_app(on_change: impl Fn(String) + Send + 'static) {
    let Some(dir) = hyprland_dir() else {
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("front-app".into())
        .spawn(move || {
            if let Some(class) = hyprland_active_class(&dir) {
                on_change(class);
            }
            let events = match UnixStream::connect(dir.join(".socket2.sock")) {
                Ok(stream) => stream,
                Err(e) => {
                    eprintln!("fullpedal: Hyprland events: {e}");
                    return;
                }
            };
            for line in BufReader::new(events).lines() {
                let Ok(line) = line else { return };
                if let Some(rest) = line.strip_prefix("activewindow>>") {
                    let class = rest.split(',').next().unwrap_or_default();
                    if !class.is_empty() {
                        on_change(class.to_string());
                    }
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("fullpedal: {e}");
    }
}

fn hyprland_dir() -> Option<PathBuf> {
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(Path::new(&runtime).join("hypr").join(signature))
}

fn hyprland_active_class(dir: &Path) -> Option<String> {
    let mut stream = UnixStream::connect(dir.join(".socket.sock")).ok()?;
    stream.write_all(b"activewindow").ok()?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).ok()?;
    reply
        .lines()
        .find_map(|l| l.trim().strip_prefix("class: "))
        .map(str::to_string)
        .filter(|c| !c.is_empty())
}

/// The window class an app's `.desktop` file declares, or its file name.
pub fn app_id(app: &Path) -> Option<String> {
    if app.extension()? != "desktop" {
        return None;
    }
    let text = std::fs::read_to_string(app).ok()?;
    desktop_key(&text, "StartupWMClass")
        .or_else(|| Some(app.file_stem()?.to_string_lossy().into_owned()))
}

/// The name of the installed app whose window class is `id`.
pub fn app_name(id: &str) -> Option<String> {
    desktop_dirs()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "desktop"))
        .find_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let matches = desktop_key(&text, "StartupWMClass")
                .is_some_and(|class| class.eq_ignore_ascii_case(id))
                || path
                    .file_stem()
                    .is_some_and(|stem| stem.to_string_lossy().eq_ignore_ascii_case(id));
            if matches {
                desktop_key(&text, "Name")
            } else {
                None
            }
        })
}

fn desktop_dirs() -> impl Iterator<Item = PathBuf> {
    let data =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs::data_dir()
        .into_iter()
        .chain(data.split(':').map(PathBuf::from).collect::<Vec<_>>())
        .map(|dir| dir.join("applications"))
}

/// A key's value in the `[Desktop Entry]` group.
fn desktop_key(text: &str, key: &str) -> Option<String> {
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
        } else if in_entry
            && let Some(value) = line
                .strip_prefix(key)
                .and_then(|l| l.trim().strip_prefix('='))
        {
            return Some(value.trim().to_string());
        }
    }
    None
}

/// Hands memory freed by a closed window back to the system.
/// Whether the desktop has animations turned off, through GNOME's setting.
pub fn reduce_motion() -> bool {
    Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output()
        .is_ok_and(|o| o.status.success() && o.stdout.starts_with(b"false"))
}

/// Keeps every thread's malloc arena from taking a 2 MB huge page on kernels that default
/// transparent huge pages to always.
#[allow(unsafe_code)]
pub fn disable_huge_pages() {
    const PR_SET_THP_DISABLE: i32 = 41;
    unsafe extern "C" {
        fn prctl(option: i32, ...) -> i32;
    }
    // SAFETY: PR_SET_THP_DISABLE only sets a flag on this process.
    unsafe {
        prctl(PR_SET_THP_DISABLE, 1u64, 0u64, 0u64, 0u64);
    }
}

#[allow(unsafe_code)]
pub fn release_memory() {
    unsafe extern "C" {
        fn malloc_trim(pad: usize) -> i32;
    }
    // SAFETY: glibc's malloc_trim only releases free heap pages.
    unsafe {
        malloc_trim(0);
    }
}

pub fn set_max_width(_window: &gpui_kit::Window, _width: f64) {}

#[cfg(test)]
mod tests {
    use super::desktop_key;

    #[test]
    fn reads_desktop_entry_keys() {
        let text =
            "[Desktop Entry]\nName=Code\nStartupWMClass = Code\n[Desktop Action new]\nName=New";
        assert_eq!(desktop_key(text, "Name").as_deref(), Some("Code"));
        assert_eq!(desktop_key(text, "StartupWMClass").as_deref(), Some("Code"));
        assert_eq!(desktop_key(text, "Icon"), None);
    }
}
