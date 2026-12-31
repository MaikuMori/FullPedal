//! Colours and small building blocks for the settings window.

use std::sync::OnceLock;

use fullpedal_core::config::Color;
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn window_bg() -> Hsla {
    rgb(0x1a1017).into()
}
pub fn sidebar_bg() -> Hsla {
    rgb(0x251720).into()
}
pub fn card() -> Hsla {
    rgb(0x3c2a33).into()
}
pub fn inset() -> Hsla {
    rgb(0x110c11).into()
}
pub fn border() -> Hsla {
    rgb(0x3c2a33).into()
}
pub fn control() -> Hsla {
    rgb(0x4a3640).into()
}
pub fn control_border() -> Hsla {
    rgb(0x6c5560).into()
}
pub fn text() -> Hsla {
    rgb(0xfffaf1).into()
}
pub fn muted() -> Hsla {
    rgb(0xc3b8b5).into()
}
pub fn accent() -> Hsla {
    rgb(0xff7955).into()
}
pub fn accent_dim() -> Hsla {
    rgb(0x4a2422).into()
}
pub fn on_accent() -> Hsla {
    rgb(0x1a1017).into()
}
pub fn good() -> Hsla {
    rgb(0x93d69e).into()
}
pub fn bad() -> Hsla {
    rgb(0xff9096).into()
}

pub fn led(color: Color) -> Hsla {
    rgb((u32::from(color.r) << 16) | (u32::from(color.g) << 8) | u32::from(color.b)).into()
}

pub const SWATCH_NAMES: [&str; 7] = [
    "Persimmon",
    "Red",
    "Yellow",
    "Green",
    "Blue",
    "Purple",
    "White",
];

pub const SWATCHES: [Color; 7] = [
    Color::ACCENT,
    Color::rgb(0xff, 0x5a, 0x4f),
    Color::rgb(0xff, 0xd8, 0x4d),
    Color::rgb(0x3d, 0xdc, 0x84),
    Color::rgb(0x5a, 0xb0, 0xff),
    Color::rgb(0xb9, 0x8c, 0xff),
    Color::WHITE,
];

pub fn h1(title: &'static str) -> Div {
    div()
        .text_size(px(20.))
        .font_weight(FontWeight::BOLD)
        .text_color(text())
        .child(title)
}

pub fn h2(title: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.))
        .font_weight(FontWeight::BOLD)
        .text_color(text())
        .child(title.into())
}

pub fn section() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .p_5()
        .rounded_xl()
        .bg(card())
        .border_1()
        .border_color(border())
}

pub fn label(text: impl Into<SharedString>) -> Div {
    div().text_xs().text_color(muted()).child(text.into())
}

/// A row with a fixed-width label on the left.
pub fn field(name: impl Into<SharedString>, content: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_3()
        .child(label(name).w(px(96.)))
        .child(content)
}

static FONTS: OnceLock<(SharedString, SharedString)> = OnceLock::new();

/// Picks the UI and monospace families. GPUI draws a variable font at its regular weight
/// only, so on Linux, where the system font often is one, a family with real bold faces
/// stands in.
pub fn init_fonts(cx: &mut App) {
    if FONTS.get().is_some() {
        return;
    }
    let theme = component::Theme::global(cx);
    let (theme_sans, theme_mono) = (theme.font_family.clone(), theme.mono_font_family.clone());
    let text = cx.text_system();
    let installed = text.all_font_names();
    let is_installed = |family: &str| installed.iter().any(|name| name == family);
    let has_bold = |family: &str| {
        let regular = font(SharedString::from(family.to_string()));
        text.resolve_font(&regular) != text.resolve_font(&regular.bold())
    };
    let sans = if cfg!(target_os = "linux") && !has_bold(&theme_sans) {
        ["Noto Sans", "Ubuntu", "DejaVu Sans", "Liberation Sans"]
            .into_iter()
            .find(|family| is_installed(family) && has_bold(family))
            .map_or(theme_sans, SharedString::from)
    } else {
        theme_sans
    };
    let mono: &[&str] = if cfg!(target_os = "macos") {
        &["Menlo", "Monaco"]
    } else if cfg!(target_os = "windows") {
        &["Consolas", "Cascadia Mono"]
    } else {
        &[
            "DejaVu Sans Mono",
            "Noto Sans Mono",
            "Liberation Mono",
            "Ubuntu Mono",
        ]
    };
    let mono = mono
        .iter()
        .find(|family| is_installed(family))
        .map_or(theme_mono, |family| SharedString::from(*family));
    // Tooltips take the theme's family.
    component::Theme::global_mut(cx).font_family = sans.clone();
    let _ = FONTS.set((sans, mono));
}

pub fn sans() -> SharedString {
    FONTS
        .get()
        .map_or(".SystemUIFont".into(), |fonts| fonts.0.clone())
}

pub fn mono(text_: impl Into<SharedString>) -> Div {
    div()
        .font_family(FONTS.get().map_or("Menlo".into(), |fonts| fonts.1.clone()))
        .text_size(px(12.))
        .child(text_.into())
}

/// A small selectable button.
pub fn chip(id: impl Into<ElementId>, text_: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    chip_face(id, text_.into())
        .aria_selected(on)
        .cursor_pointer()
        .when(on, |d| d.bg(accent_dim()).border_color(accent()))
        .when(!on, |d| {
            d.bg(control())
                .border_color(control_border())
                .hover(|d| d.bg(rgb(0x33353b)))
        })
}

fn chip_face(id: impl Into<ElementId>, text_: SharedString) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(text_.clone())
        .px_3()
        .py(px(6.))
        .rounded_md()
        .text_xs()
        .border_1()
        .text_color(text())
        .child(text_)
}

pub fn button(id: impl Into<ElementId>, text_: impl Into<SharedString>) -> Stateful<Div> {
    chip(id, text_, false).py(px(7.))
}

pub fn primary_button(id: impl Into<ElementId>, text_: impl Into<SharedString>) -> Stateful<Div> {
    primary_face(id, text_.into())
        .cursor_pointer()
        .hover(|d| d.opacity(0.9))
}

fn primary_face(id: impl Into<ElementId>, text_: SharedString) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(text_.clone())
        .px_4()
        .py(px(7.))
        .rounded_md()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .bg(accent())
        .text_color(on_accent())
        .child(text_)
}

/// A button that can't be pressed for now, taking the same space as when it can.
pub fn inert_button(
    id: impl Into<ElementId>,
    text_: impl Into<SharedString>,
    primary: bool,
) -> Stateful<Div> {
    let text_ = text_.into();
    if primary {
        primary_face(id, text_)
    } else {
        chip_face(id, text_)
            .py(px(7.))
            .bg(control())
            .border_color(control_border())
    }
    .opacity(0.5)
}

/// A switch with its label, and an optional note under the label.
pub fn switch_row(
    id: impl Into<ElementId>,
    title: &'static str,
    note: Option<SharedString>,
    checked: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .py_2()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().text_sm().text_color(text()).child(title))
                .when_some(note, |d, n| d.child(label(n))),
        )
        .child(
            Switch::new(id)
                .checked(checked)
                .accessibility_label(title)
                .on_click(on_change),
        )
}

pub fn dot(color: Hsla) -> Div {
    div().size(px(10.)).rounded_full().bg(color)
}

pub fn swatch(
    id: impl Into<ElementId>,
    name: &'static str,
    color: Hsla,
    selected: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .aria_selected(selected)
        .size(px(26.))
        .rounded_full()
        .cursor_pointer()
        .bg(color)
        .border_2()
        .border_color(if selected {
            text()
        } else {
            transparent_black()
        })
}
