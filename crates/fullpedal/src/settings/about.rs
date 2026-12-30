//! The About pane: the version, updates and what changed, and the licence.

use std::path::PathBuf;

use fullpedal_update::install::Mode;
use fullpedal_update::{Manifest, Release};
use gpui_kit::base::{TextView, TextViewStyle};
use gpui_kit::component::progress::Progress;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{SettingsView, ui};
use crate::update::{self, Status};

const REPOSITORY: &str = "https://github.com/MaikuMori/FullPedal";

impl SettingsView {
    pub(super) fn about_pane(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_6()
            .pt_10()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(img("icon.png").size(px(96.)))
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::BOLD)
                            .child("FullPedal"),
                    )
                    .child(ui::label(format!("Version {}", update::current()))),
            )
            .children(self.updates_section(cx))
            .child(ui::label(
                "Not affiliated with or endorsed by any pedal maker.",
            ))
            .child(legal())
    }

    /// Nothing when this build doesn't check for updates and no packager said why.
    fn updates_section(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(reason) = fullpedal_update::DISABLED_BECAUSE {
            return Some(card().child(ui::label(reason)).into_any_element());
        }
        if !fullpedal_update::enabled() {
            return None;
        }
        let state = self.state.read(cx);
        let updates = state.updates.clone();
        let latest = updates.latest.clone();
        let version = latest.as_ref().map(|m| m.version.to_string());

        let (title, detail): (String, Option<String>) = match (&updates.status, &version) {
            (Status::Checking, _) => ("Checking for updates…".into(), None),
            (Status::Downloading(_), Some(v)) => (format!("Downloading FullPedal {v}…"), None),
            (Status::Installing, Some(v)) => (format!("Installing FullPedal {v}…"), None),
            (Status::Failed(e), Some(v)) => {
                (format!("Couldn't install FullPedal {v}"), Some(sentence(e)))
            }
            (Status::Failed(e), None) => ("Couldn't check for updates".into(), Some(sentence(e))),
            (_, Some(v)) => (
                format!("FullPedal {v} is available"),
                match &updates.mode {
                    Some(Mode::Manual(reason)) => Some((*reason).to_string()),
                    _ => None,
                },
            ),
            (Status::UpToDate, None) => ("FullPedal is up to date".into(), None),
            _ => ("Not checked for updates yet".into(), None),
        };

        let busy = updates.busy();
        let check = || cx.listener(|this, _, _, cx| update::check(this.state.clone(), cx));
        let action = match (&updates.status, &latest) {
            (_, Some(latest)) if matches!(updates.mode, Some(Mode::Manual(_))) => {
                let url = latest.url.clone();
                pressable(
                    "download-update",
                    "Download",
                    true,
                    busy,
                    move |_, _, cx| cx.open_url(&url),
                )
            }
            (_, Some(_)) => pressable(
                "install-update",
                "Install and Restart",
                true,
                busy,
                cx.listener(|this, _, _, cx| update::install(this.state.clone(), cx)),
            ),
            (Status::Failed(_), None) => {
                pressable("check-updates", "Try Again", false, busy, check())
            }
            _ => pressable("check-updates", "Check Now", false, busy, check()),
        };

        let notes: Vec<Release> = latest.as_deref().map_or_else(Vec::new, |m: &Manifest| {
            m.changes_since(&update::current()).cloned().collect()
        });

        Some(
            card()
                .id("updates")
                .role(Role::Status)
                .aria_label(title.clone())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title),
                                )
                                .when_some(detail, |d, detail| d.child(ui::label(detail))),
                        )
                        .child(action.flex_none()),
                )
                .when_some(
                    match updates.status {
                        Status::Downloading(fraction) => Some(fraction),
                        _ => None,
                    },
                    |d, fraction| {
                        d.child(
                            Progress::new("update-progress")
                                .value(fraction * 100.)
                                .color(ui::accent())
                                .accessibility_label("Download progress"),
                        )
                    },
                )
                .when(!notes.is_empty(), |d| d.child(release_notes(&notes)))
                .into_any_element(),
        )
    }
}

/// A button running `on_click`, or inert while an update is under way.
fn pressable(
    id: &'static str,
    text_: &'static str,
    primary: bool,
    busy: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    match (busy, primary) {
        (true, _) => ui::inert_button(id, text_, primary),
        (false, true) => ui::primary_button(id, text_).on_click(on_click),
        (false, false) => ui::button(id, text_).on_click(on_click),
    }
}

fn card() -> Div {
    ui::section().w_full().max_w(px(520.)).gap_3()
}

/// What changed in each release since this one, newest first.
fn release_notes(releases: &[Release]) -> impl IntoElement {
    div()
        .id("release-notes")
        .flex()
        .flex_col()
        .gap_4()
        .pt_1()
        .children(releases.iter().map(|release| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(release.version.to_string()),
                        )
                        .child(ui::label(release.date.clone())),
                )
                .children(release.sections.iter().enumerate().map(|(s, section)| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ui::muted())
                                .child(section.kind.clone()),
                        )
                        .children(section.items.iter().enumerate().map(|(i, item)| {
                            div()
                                .flex()
                                .gap_2()
                                .text_sm()
                                .child(div().flex_none().text_color(ui::muted()).child("•"))
                                .child(
                                    div().min_w_0().flex_1().child(note(
                                        format!("note-{}-{s}-{i}", release.version),
                                        item,
                                    )),
                                )
                        }))
                }))
        }))
}

/// A changelog entry, whose Markdown is drawn in the pane's colours.
fn note(id: String, markdown: &str) -> TextView {
    TextView::markdown(SharedString::from(id), markdown.to_string())
        .text_sm()
        .style(
            TextViewStyle::default()
                .with_dark(true)
                .with_foreground(ui::text())
                .with_muted_foreground(ui::muted())
                .with_link(ui::accent())
                .with_code_background(ui::inset())
                .with_inline_code(HighlightStyle {
                    color: Some(ui::text()),
                    background_color: Some(ui::inset()),
                    ..HighlightStyle::default()
                })
                .with_border(ui::control_border()),
        )
}

/// The copyright, the licence and where the source is, as the GPL asks an app to show.
fn legal() -> impl IntoElement {
    let version = update::current();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .max_w(px(440.))
        .pt_2()
        .pb_6()
        .text_center()
        .child(ui::label("Copyright © 2026 Miks Kalnins"))
        .child(ui::label(
            "FullPedal is free software under the GNU General Public License, version 3 or later, and comes with no warranty.",
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .justify_center()
                .gap_2()
                .pt_1()
                .child(ui::button("licence", "Licence").on_click(|_, _, cx| {
                    open_bundled(&["LICENSE", "LICENSE.txt"], "https://www.gnu.org/licenses/gpl-3.0.html", cx);
                }))
                .child(ui::button("notices", "Third-Party Notices").on_click(move |_, _, cx| {
                    open_bundled(
                        &["THIRD-PARTY-NOTICES.html"],
                        &format!("{REPOSITORY}/releases/tag/v{}", update::current()),
                        cx,
                    );
                }))
                .child(ui::button("source", "Source Code").on_click(move |_, _, cx| {
                    cx.open_url(&format!("{REPOSITORY}/tree/v{version}"));
                })),
        )
}

/// Opens the first of `names` shipped beside the app, or `fallback` when none is.
fn open_bundled(names: &[&str], fallback: &str, cx: &mut App) {
    match bundled(names) {
        Some(path) => cx.open_with_system(&path),
        None => cx.open_url(fallback),
    }
}

/// Where packages put documents: beside the executable on Windows and in the tarball, in
/// `Resources` on macOS, and in `share/doc` in the AppImage and `.deb`.
fn bundled(names: &[&str]) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [
        dir.to_path_buf(),
        dir.join("../Resources"),
        dir.join("../share/doc/fullpedal"),
    ]
    .into_iter()
    .flat_map(|d| names.iter().map(move |n| d.join(n)))
    .find(|p| p.is_file())
}

/// An error's text with its first letter capitalised, as a sentence on its own.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
