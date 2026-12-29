//! The tray icon on Linux, as a `StatusNotifierItem` over D-Bus.

use std::sync::OnceLock;

use anyhow::Result;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{Icon, MenuItem};

use super::{Action, Glyph, View};

type OnAction = Box<dyn Fn(Action) + Send + Sync>;

static ON_ACTION: OnceLock<OnAction> = OnceLock::new();

fn act(action: Action) {
    if matches!(action, Action::Settings | Action::Update)
        && let Some(token) = ksni::current_xdg_activation_token()
    {
        crate::platform::offer_activation_token(token);
    }
    if let Some(on_action) = ON_ACTION.get() {
        on_action(action);
    }
}

/// Glyph colour: tray hosts don't recolour pixmaps the way macOS template images are.
const INK: [u8; 3] = [0xff, 0xfa, 0xf1];

struct Item {
    view: Option<View>,
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "fullpedal".into()
    }

    fn title(&self) -> String {
        "FullPedal".into()
    }

    fn status(&self) -> ksni::Status {
        match &self.view {
            Some(view) if !view.visible => ksni::Status::Passive,
            _ => ksni::Status::Active,
        }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let glyph = self.view.as_ref().map_or(Glyph::Disconnected, |v| v.glyph);
        pixmap(glyph).into_iter().collect()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        act(Action::Settings);
    }

    fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool {
        eprintln!("fullpedal: waiting for a tray: {reason:?}");
        true
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let Some(view) = &self.view else {
            return Vec::new();
        };
        let label = |text: &str| -> MenuItem<Self> {
            StandardItem {
                label: text.replace('_', "__"),
                enabled: false,
                ..Default::default()
            }
            .into()
        };
        let action = |text: &str, action: Action| -> MenuItem<Self> {
            StandardItem {
                label: text.into(),
                activate: Box::new(move |_: &mut Self| act(action)),
                ..Default::default()
            }
            .into()
        };
        let mut items = vec![label(&view.status)];
        items.extend(view.firmware.as_deref().map(label));
        items.extend(view.problem.as_deref().map(label));
        if let Some(access) = &view.access {
            items.push(action(access, Action::GrantAccess));
        }
        if let Some(update) = &view.update {
            items.push(action(update, Action::Update));
        }
        items.extend([
            MenuItem::Separator,
            label(&view.profile),
            MenuItem::Separator,
            CheckmarkItem {
                label: "Pause".into(),
                checked: view.paused,
                activate: Box::new(|_: &mut Self| act(Action::Pause)),
                ..Default::default()
            }
            .into(),
            action("Settings…", Action::Settings),
            MenuItem::Separator,
            action("Quit FullPedal", Action::Quit),
        ]);
        items
    }
}

pub struct Tray(Handle<Item>);

impl Tray {
    /// Registers with the tray host once there is one: at login the app can start first.
    pub fn new() -> Result<Self> {
        Ok(Self(
            Item { view: None }.assume_sni_available(true).spawn()?,
        ))
    }

    pub fn update(&mut self, view: &View) {
        let view = view.clone();
        self.0.update(move |item| {
            if item.view.as_ref() != Some(&view) {
                item.view = Some(view);
            }
        });
    }

    /// Calls `on_action` with each menu pick as it happens.
    pub fn forward_events(on_action: impl Fn(Action) + Send + Sync + 'static) {
        let _ = ON_ACTION.set(Box::new(on_action));
    }
}

/// The glyph as ARGB32 in network byte order, tinted with [`INK`].
fn pixmap(glyph: Glyph) -> Option<Icon> {
    let image = image::load_from_memory(glyph.png()).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    let data = image
        .pixels()
        .flat_map(|p| [p.0[3], INK[0], INK[1], INK[2]])
        .collect();
    Some(Icon {
        width: i32::try_from(width).ok()?,
        height: i32::try_from(height).ok()?,
        data,
    })
}
