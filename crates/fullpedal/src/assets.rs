//! Images built into the app, ahead of the component library's icons.

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

const EMBEDDED: &[(&str, &[u8])] = &[
    ("icon.png", include_bytes!("../assets/icon.png")),
    (
        "tray/connected.svg",
        include_bytes!("../assets/tray/connected.svg"),
    ),
    ("circle.svg", include_bytes!("../assets/circle.svg")),
];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = EMBEDDED.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}
