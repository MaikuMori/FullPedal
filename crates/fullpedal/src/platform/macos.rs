//! macOS services.

use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

/// Whether sending input needs a permission the user grants.
pub const ASKS_FOR_ACCESS: bool = true;
pub const ACCESS_WHY: &str = "Used to send keys and mouse events to other apps.";
pub const GRANT: &str = "Open System Settings";

/// macOS 27.3 renamed the permission to System & App Protection Override and stopped
/// listing apps that ask for it.
fn protection_override() -> bool {
    static OVERRIDE: OnceLock<bool> = OnceLock::new();
    *OVERRIDE.get_or_init(|| {
        objc2_foundation::NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(
            objc2_foundation::NSOperatingSystemVersion {
                majorVersion: 27,
                minorVersion: 3,
                patchVersion: 0,
            },
        )
    })
}

pub fn access_needed_title() -> &'static str {
    if protection_override() {
        "System & App Protection Override needed"
    } else {
        "Accessibility access needed"
    }
}

pub fn access_needed_note() -> &'static str {
    if protection_override() {
        "Add FullPedal with the + button and choose Override System Protections. Until then, \
         the pedals can't send keys or clicks to other apps."
    } else {
        "Until it's on, the pedals can't send keys or clicks to other apps."
    }
}

pub fn access_granted() -> &'static str {
    if protection_override() {
        "System & App Protection Override granted"
    } else {
        "Accessibility access granted"
    }
}

pub fn allow_access() -> &'static str {
    if protection_override() {
        "Allow System & App Protection Override…"
    } else {
        "Allow Accessibility Access…"
    }
}
pub const SHOW_ICON: &str = "Show the icon in the menu bar";

/// Whether this process may post key events. With `prompt`, macOS asks the
/// user to allow it if it can't.
#[allow(unsafe_code)]
pub fn input_permitted(prompt: bool) -> bool {
    use core_foundation::base::TCFType;
    use core_foundation::boolean::CFBoolean;
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::string::{CFString, CFStringRef};

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        static kAXTrustedCheckOptionPrompt: CFStringRef;
        fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
    }

    // SAFETY: a constant CFString owned by the framework.
    let key = unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) };
    let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::from(prompt))]);
    // SAFETY: `options` is a valid CFDictionary for the duration of the call.
    unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) }
}

pub fn grant_access() {
    super::spawn(
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"),
    );
}

/// Starting the app at login. Works only from an app bundle.
pub mod login {
    use smappservice_rs::{AppService, ServiceManagementError, ServiceStatus, ServiceType};

    fn item() -> AppService {
        AppService::new(ServiceType::MainApp)
    }

    /// Turned on, but waiting for the user to allow it in System Settings.
    pub fn pending() -> bool {
        item().status() == ServiceStatus::RequiresApproval
    }

    /// On, or waiting for approval in System Settings.
    pub fn enabled() -> bool {
        matches!(
            item().status(),
            ServiceStatus::Enabled | ServiceStatus::RequiresApproval
        )
    }

    /// When macOS wants approval first, opens Login Items in System Settings.
    pub fn set(on: bool) -> anyhow::Result<()> {
        let item = item();
        let result = if on {
            item.register()
        } else {
            item.unregister()
        };
        let pending = on && item.status() == ServiceStatus::RequiresApproval;
        if pending {
            AppService::open_system_settings_login_items();
        }
        match result {
            Err(e)
                if !pending
                    && !matches!(
                        e,
                        ServiceManagementError::AlreadyRegistered
                            | ServiceManagementError::JobNotFound
                    ) =>
            {
                Err(e.into())
            }
            _ => Ok(()),
        }
    }
}

/// Whether [`watch_front_app`] can tell which app is in front.
pub fn follows_front_app() -> bool {
    true
}

/// Calls `on_change` with the front app's bundle identifier now and whenever another app
/// comes to the front.
#[allow(unsafe_code)]
pub fn watch_front_app(on_change: impl Fn(String) + Send + 'static) {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2_app_kit::{NSWorkspace, NSWorkspaceDidActivateApplicationNotification};
    use objc2_foundation::NSNotification;

    let front = || {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .and_then(|app| app.bundleIdentifier())
            .map(|id| id.to_string())
    };
    if let Some(id) = front() {
        on_change(id);
    }
    let block = RcBlock::new(move |_: NonNull<NSNotification>| {
        if let Some(id) = front() {
            on_change(id);
        }
    });
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: the notification name is a framework constant; the block lives as long as the
    // observer, which is kept for the life of the process.
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(NSWorkspaceDidActivateApplicationNotification),
            None,
            None,
            &block,
        )
    };
    std::mem::forget(observer);
}

/// The bundle identifier in an `.app` bundle's `Info.plist`.
pub fn app_id(app: &Path) -> Option<String> {
    let output = Command::new("plutil")
        .args(["-extract", "CFBundleIdentifier", "raw", "-o", "-"])
        .arg(app.join("Contents/Info.plist"))
        .output()
        .ok()?;
    let id = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (output.status.success() && !id.is_empty()).then_some(id)
}

/// Whether the user asked the system to reduce motion.
pub fn reduce_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Hands memory freed by a closed window back to the system.
#[allow(unsafe_code)]
pub fn release_memory() {
    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
    }
    // SAFETY: a null zone means every zone; a zero goal releases as much as possible.
    unsafe {
        malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
}

/// The display to open a window on.
pub fn graphical_environment() -> gpui_kit::GraphicalEnvironment {
    gpui_kit::GraphicalEnvironment::detect()
}

/// Whether a window must open again to come to the front.
pub fn reopens_to_raise(_cx: &gpui_kit::App) -> bool {
    false
}

/// Stops the window growing wider than `width` points.
#[allow(unsafe_code)]
pub fn set_max_width(window: &gpui_kit::Window, width: f64) {
    use objc2_app_kit::NSView;
    use objc2_foundation::NSSize;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return;
    };
    // SAFETY: gpui hands out its live content view, used here on the main thread.
    let view: &NSView = unsafe { appkit.ns_view.cast().as_ref() };
    if let Some(ns_window) = view.window() {
        ns_window.setContentMaxSize(NSSize::new(width, f64::MAX));
    }
}

/// The display name of the installed app with `bundle_id`.
pub fn app_name(bundle_id: &str) -> Option<String> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::NSString;

    let url = NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))?;
    let name = url.lastPathComponent()?.to_string();
    Some(name.strip_suffix(".app").unwrap_or(&name).to_string())
}

/// macOS brings the running copy forward itself, through `on_reopen`.
pub fn reopen_running() -> bool {
    false
}

pub fn listen_reopen(_on_reopen: impl Fn() + Send + 'static) {}
