//! Windows services.
#![allow(unsafe_code)]

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, HWND, INVALID_HANDLE_VALUE, LPARAM,
};
use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND;
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, EnumChildWindows, GetForegroundWindow, GetMessageW,
    GetWindowThreadProcessId, MSG, WINEVENT_OUTOFCONTEXT,
};
use windows_sys::core::BOOL;

/// Whether sending input needs a permission the user grants.
pub const ASKS_FOR_ACCESS: bool = false;
pub const ACCESS_WHY: &str = "Used to send keys and mouse events.";
pub const GRANT: &str = "Allow Access…";
pub const SHOW_ICON: &str = "Show the icon in the notification area";

pub fn access_needed_title() -> &'static str {
    "Input access needed"
}

pub fn access_needed_note() -> &'static str {
    "Until it's allowed, the pedals can't send keys or clicks."
}

pub fn access_granted() -> &'static str {
    "Input access granted"
}

pub fn allow_access() -> &'static str {
    "Allow Input Access…"
}

/// Windows needs no permission to read HID devices or send input.
pub fn input_permitted(_prompt: bool) -> bool {
    true
}

pub fn grant_access() {}

fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

/// One pipe per user, so two people signed in at once each get their own copy.
fn pipe_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_default();
    format!(r"\\.\pipe\fullpedal-{user}")
}

/// Asks the copy that's already running to open its settings. False when none answers.
pub fn reopen_running() -> bool {
    std::fs::OpenOptions::new()
        .write(true)
        .open(pipe_name())
        .is_ok()
}

/// Calls `on_reopen` whenever another launch asks this copy to come forward.
pub fn listen_reopen(on_reopen: impl Fn() + Send + 'static) {
    let name = wide(pipe_name());
    let spawned = std::thread::Builder::new()
        .name("reopen".into())
        .spawn(move || {
            loop {
                // SAFETY: `name` is NUL-terminated and outlives the call.
                let pipe = unsafe {
                    CreateNamedPipeW(
                        name.as_ptr(),
                        PIPE_ACCESS_INBOUND,
                        PIPE_TYPE_BYTE | PIPE_WAIT,
                        PIPE_UNLIMITED_INSTANCES,
                        0,
                        0,
                        0,
                        null(),
                    )
                };
                if pipe == INVALID_HANDLE_VALUE {
                    eprintln!(
                        "fullpedal: reopen pipe: {}",
                        std::io::Error::last_os_error()
                    );
                    return;
                }
                // SAFETY: `pipe` is a valid pipe handle; blocking, so no OVERLAPPED.
                let connected = unsafe { ConnectNamedPipe(pipe, null_mut()) } != 0
                    || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
                if connected {
                    on_reopen();
                }
                // SAFETY: `pipe` is ours and closed once.
                unsafe {
                    DisconnectNamedPipe(pipe);
                    CloseHandle(pipe);
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("fullpedal: {e}");
    }
}

/// Starting the app at login, through the `Run` key in the user's registry.
pub mod login {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };

    use super::wide;

    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "FullPedal";

    /// Only macOS asks the user to approve a login item.
    pub fn pending() -> bool {
        false
    }

    pub fn enabled() -> bool {
        let (key, value) = (wide(KEY), wide(VALUE));
        // SAFETY: probes for the value's existence; no output buffer.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        status == ERROR_SUCCESS
    }

    pub fn set(on: bool) -> anyhow::Result<()> {
        let (key, value) = (wide(KEY), wide(VALUE));
        let status = if on {
            let exe = std::env::current_exe()?;
            let command = wide(format!("\"{}\"", exe.display()));
            let bytes = u32::try_from(command.len() * 2)?;
            // SAFETY: `command` is a NUL-terminated UTF-16 string of `bytes` bytes.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    value.as_ptr(),
                    REG_SZ,
                    command.as_ptr().cast::<c_void>(),
                    bytes,
                )
            }
        } else {
            // SAFETY: plain NUL-terminated strings.
            let status =
                unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) };
            if status == 2 {
                ERROR_SUCCESS // ERROR_FILE_NOT_FOUND: already off.
            } else {
                status
            }
        };
        #[allow(clippy::cast_possible_wrap)]
        let error = std::io::Error::from_raw_os_error(status as i32);
        anyhow::ensure!(status == ERROR_SUCCESS, "startup entry: {error}");
        Ok(())
    }
}

type OnChange = Box<dyn Fn(String)>;

thread_local! {
    static ON_CHANGE: std::cell::RefCell<Option<OnChange>> = const { std::cell::RefCell::new(None) };
}

/// Whether [`watch_front_app`] can tell which program is in front.
pub fn follows_front_app() -> bool {
    true
}

/// Calls `on_change` with the program in front (its file name without `.exe`) now and
/// whenever another window comes forward.
pub fn watch_front_app(on_change: impl Fn(String) + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("front-app".into())
        .spawn(move || {
            // SAFETY: GetForegroundWindow has no preconditions.
            if let Some(name) = program_of(unsafe { GetForegroundWindow() }) {
                on_change(name);
            }
            ON_CHANGE.with(|cell| *cell.borrow_mut() = Some(Box::new(on_change)));
            // SAFETY: an out-of-context hook delivered to this thread's message loop below.
            let hook = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    null_mut(),
                    Some(foreground_changed),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            if hook.is_null() {
                eprintln!("fullpedal: can't follow the window in front");
                return;
            }
            let mut msg = std::mem::MaybeUninit::<MSG>::uninit();
            // SAFETY: `msg` is written by GetMessageW before it returns a positive value.
            while unsafe { GetMessageW(msg.as_mut_ptr(), null_mut(), 0, 0) } > 0 {}
        });
    if let Err(e) = spawned {
        eprintln!("fullpedal: {e}");
    }
}

unsafe extern "system" fn foreground_changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if let Some(name) = program_of(hwnd) {
        ON_CHANGE.with(|cell| {
            if let Some(on_change) = cell.borrow().as_ref() {
                on_change(name);
            }
        });
    }
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: `pid` is a valid out pointer; a stale HWND just yields 0.
    unsafe { GetWindowThreadProcessId(hwnd, &raw mut pid) };
    pid
}

/// The program that owns `hwnd`. Store apps are hosted by `ApplicationFrameHost`; their own
/// process owns a child window.
fn program_of(hwnd: HWND) -> Option<String> {
    if hwnd.is_null() {
        return None;
    }
    let name = program_name(window_pid(hwnd))?;
    if !name.eq_ignore_ascii_case("ApplicationFrameHost") {
        return Some(name);
    }
    let host = window_pid(hwnd);
    let mut found = (host, 0u32);
    // SAFETY: the callback only runs during this call, while `found` is alive.
    unsafe {
        EnumChildWindows(hwnd, Some(hosted_child), (&raw mut found) as LPARAM);
    }
    if found.1 == 0 {
        Some(name)
    } else {
        program_name(found.1)
    }
}

unsafe extern "system" fn hosted_child(child: HWND, found: LPARAM) -> BOOL {
    // SAFETY: `found` is the `(host, child)` pair `program_of` passed in.
    let found = unsafe { &mut *(found as *mut (u32, u32)) };
    let pid = window_pid(child);
    if pid != found.0 {
        found.1 = pid;
        return 0;
    }
    1
}

fn program_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: a handle we close below; null when access is denied.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut len = u32::try_from(buf.len()).unwrap_or(0);
    // SAFETY: `buf` holds `len` UTF-16 units.
    let ok = unsafe {
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &raw mut len)
    };
    // SAFETY: opened above, closed once.
    unsafe { CloseHandle(process) };
    if ok == 0 {
        return None;
    }
    let path = OsString::from_wide(&buf[..len as usize]);
    Some(Path::new(&path).file_stem()?.to_string_lossy().into_owned())
}

/// A program's name as profiles match it: the `.exe` file name without the extension.
pub fn app_id(app: &Path) -> Option<String> {
    if !app.extension()?.eq_ignore_ascii_case("exe") {
        return None;
    }
    Some(app.file_stem()?.to_string_lossy().into_owned())
}

pub fn app_name(_id: &str) -> Option<String> {
    None
}

/// Whether the taskbar uses the light theme, so its icons need dark ink.
pub fn light_taskbar() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide("SystemUsesLightTheme");
    let mut data = 0u32;
    let mut size = 4u32;
    // SAFETY: `data` holds the `size` bytes a REG_DWORD needs.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut data).cast(),
            &raw mut size,
        )
    };
    status == 0 && data == 1
}

/// Whether the user turned off animations in Windows.
pub fn reduce_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut animate: BOOL = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to `animate`.
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animate).cast(), 0)
    };
    ok != 0 && animate == 0
}

pub fn release_memory() {}

/// The display to open a window on.
pub fn graphical_environment() -> gpui_kit::GraphicalEnvironment {
    gpui_kit::GraphicalEnvironment::detect()
}

/// Whether a window must open again to come to the front.
pub fn reopens_to_raise(_cx: &gpui_kit::App) -> bool {
    false
}

pub fn set_max_width(_window: &gpui_kit::Window, _width: f64) {}
