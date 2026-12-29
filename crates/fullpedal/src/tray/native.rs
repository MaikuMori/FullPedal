//! The menu bar icon on macOS and the notification area icon on Windows, through tray-icon.

use anyhow::Result;
use tray_icon::menu::accelerator::{Accelerator, Code, Modifiers};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::{Action, Glyph, View, grant_label};

/// Rows shown only when they have something to say, in menu order after the status row.
const FIRMWARE: usize = 0;
const PROBLEM: usize = 1;
const ACCESS: usize = 2;
const UPDATE: usize = 3;

pub struct Tray {
    icon: TrayIcon,
    menu: Menu,
    status: MenuItem,
    optional: [MenuItem; 4],
    shown: [bool; 4],
    profile: MenuItem,
    pause: CheckMenuItem,
    glyph: Option<Glyph>,
}

impl Tray {
    pub fn new() -> Result<Self> {
        let status = MenuItem::new(super::NO_PEDAL, false, None);
        let optional = [
            MenuItem::new("", false, None),
            MenuItem::new("", false, None),
            MenuItem::with_id("access", grant_label(), true, None),
            MenuItem::with_id("update", "", true, None),
        ];
        let profile = MenuItem::new("", false, None);
        let pause = CheckMenuItem::with_id("pause", "Pause", true, false, None);
        // Windows menus show accelerators as text that does nothing.
        let shortcut =
            |code| cfg!(target_os = "macos").then(|| Accelerator::new(Modifiers::META, code));
        let settings = MenuItem::with_id("settings", "Settings…", true, shortcut(Code::Comma));
        let quit = MenuItem::with_id("quit", "Quit FullPedal", true, shortcut(Code::KeyQ));
        let menu = Menu::new();
        menu.append_items(&[
            &status,
            &PredefinedMenuItem::separator(),
            &profile,
            &PredefinedMenuItem::separator(),
            &pause,
            &settings,
            &PredefinedMenuItem::separator(),
            &quit,
        ])?;
        // macOS opens the menu on any click; Windows keeps it on the right button and opens
        // the app on the left.
        let builder = TrayIconBuilder::new();
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(icon(Glyph::Disconnected)?);
        #[cfg(windows)]
        let builder = builder.with_icon(icon(Glyph::Disconnected)?);
        let icon = builder
            .with_menu(Box::new(menu.clone()))
            .with_menu_on_left_click(cfg!(target_os = "macos"))
            .with_tooltip("FullPedal")
            .build()?;
        Ok(Self {
            icon,
            menu,
            status,
            optional,
            shown: [false; 4],
            profile,
            pause,
            glyph: None,
        })
    }

    pub fn update(&mut self, view: &View) {
        self.status.set_text(&view.status);
        if self.glyph != Some(view.glyph) {
            self.glyph = Some(view.glyph);
            if let Ok(image) = icon(view.glyph) {
                #[cfg(target_os = "macos")]
                let _ = self.icon.set_icon_templated(Some(image));
                #[cfg(windows)]
                let _ = self.icon.set_icon(Some(image));
            }
        }
        self.show(FIRMWARE, view.firmware.as_deref());
        self.show(PROBLEM, view.problem.as_deref());
        self.show(ACCESS, view.access.as_deref());
        self.show(UPDATE, view.update.as_deref());
        self.profile.set_text(&view.profile);
        self.pause.set_checked(view.paused);
        let _ = self.icon.set_visible(view.visible);
    }

    fn show(&mut self, row: usize, text: Option<&str>) {
        let item = &self.optional[row];
        if let Some(text) = text {
            item.set_text(text);
        }
        let visible = text.is_some();
        if self.shown[row] == visible {
            return;
        }
        self.shown[row] = visible;
        if visible {
            let position = 1 + self.shown[..row].iter().filter(|s| **s).count();
            let _ = self.menu.insert(item, position);
        } else {
            let _ = self.menu.remove(item);
        }
    }

    /// Calls `on_action` with each menu pick as it happens.
    pub fn forward_events(on_action: impl Fn(Action) + Send + Sync + 'static) {
        let on_action = std::sync::Arc::new(on_action);
        let on_click = on_action.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if cfg!(windows)
                && let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
            {
                on_click(Action::Settings);
            }
        }));
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            let action = match event.id.as_ref() {
                "pause" => Action::Pause,
                "settings" => Action::Settings,
                "access" => Action::GrantAccess,
                "update" => Action::Update,
                "quit" => Action::Quit,
                _ => return,
            };
            on_action(action);
        })));
    }
}

fn icon(glyph: Glyph) -> Result<tray_icon::Icon> {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut image = image::load_from_memory(glyph.png())?.into_rgba8();
    // macOS recolours template images itself; Windows shows pixels as they are.
    #[cfg(windows)]
    {
        let ink = if crate::platform::light_taskbar() {
            [0x1a, 0x10, 0x17]
        } else {
            [0xff, 0xfa, 0xf1]
        };
        for pixel in image.pixels_mut() {
            pixel.0[..3].copy_from_slice(&ink);
        }
    }
    let (w, h) = image.dimensions();
    Ok(tray_icon::Icon::from_rgba(image.into_raw(), w, h)?)
}
