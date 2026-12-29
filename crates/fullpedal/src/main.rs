//! FullPedal: foot pedals, from the menu bar.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// GPUI's styling API lives on traits re-exported through its prelude; views build long trees.
#![allow(clippy::wildcard_imports, clippy::too_many_lines, clippy::unused_self)]

mod assets;
mod platform;
mod settings;
mod state;
mod tray;
mod update;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use fullpedal_core::config::Config;
use fullpedal_core::engine;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{AsyncApp, WindowingRequest, application};

use crate::state::AppState;
use crate::tray::{Action, Tray, View};

const ACCESS_CHECK: Duration = Duration::from_secs(2);

fn main() {
    #[cfg(target_os = "linux")]
    platform::disable_huge_pages();
    if std::env::args().nth(1).as_deref() == Some("--udev-rules") {
        print!("{}", fullpedal_core::device::udev_rules());
        return;
    }
    #[cfg(target_os = "linux")]
    if std::env::args().nth(1).as_deref() == Some("--install-udev-rules") {
        if let Err(e) = platform::install_udev_rules() {
            eprintln!("fullpedal: {e:#}");
            std::process::exit(1);
        }
        return;
    }
    let Some(_instance) = claim_instance() else {
        if !platform::reopen_running() {
            eprintln!("fullpedal: already running");
        }
        return;
    };
    let (config, problem) = load_config();

    let (status_tx, status_rx) = async_channel::unbounded();
    let engine = engine::start(config.clone(), move |status| {
        let _ = status_tx.try_send(status);
    });

    let (menu_tx, menu_rx) = async_channel::unbounded();
    let reopen_tx = menu_tx.clone();
    Tray::forward_events(move |action| {
        let _ = menu_tx.try_send(action);
    });
    platform::listen_reopen(move || {
        let _ = reopen_tx.try_send(Action::Settings);
    });

    let app = application()
        .with_assets(assets::Assets)
        .with_windowing(WindowingRequest::Headless);
    app.on_reopen(settings::open);
    app.run(move |cx| {
        gpui_kit::init(cx);
        settings::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        let theme = Theme::global_mut(cx);
        let accent: gpui_kit::Hsla = gpui_kit::rgb(0xff7955).into();
        let ink: gpui_kit::Hsla = gpui_kit::rgb(0x1a1017).into();
        let colors = &mut theme.colors;
        colors.primary = accent;
        colors.primary_hover = gpui_kit::rgb(0xff8c6c).into();
        colors.primary_active = gpui_kit::rgb(0xe86a48).into();
        colors.primary_foreground = ink;
        colors.ring = accent;
        colors.caret = accent;
        colors.switch = gpui_kit::rgb(0x4a3640).into();
        colors.slider_bar = accent;
        colors.slider_thumb = gpui_kit::rgb(0xfffaf1).into();
        colors.background = ink;
        colors.foreground = gpui_kit::rgb(0xfffaf1).into();
        colors.muted_foreground = gpui_kit::rgb(0xc3b8b5).into();
        colors.border = gpui_kit::rgb(0x4a3640).into();
        colors.input = gpui_kit::rgb(0x6c5560).into();
        colors.popover = gpui_kit::rgb(0x2a1c24).into();
        colors.accent = gpui_kit::rgb(0x4a3640).into();
        colors.secondary = gpui_kit::rgb(0x3c2a33).into();
        colors.secondary_hover = gpui_kit::rgb(0x4a3640).into();
        colors.secondary_active = gpui_kit::rgb(0x56404a).into();
        colors.selection = gpui_kit::rgb(0x6a3a33).into();
        // The app lives in the tray: closing settings must not quit it, as gpui does by
        // default outside macOS.
        cx.set_quit_mode(gpui_kit::QuitMode::Explicit);
        let front_app = engine.clone();
        platform::watch_front_app(move |app| front_app.send(engine::Input::FrontApp(app)));
        AppState::init(config, problem, engine, cx);
        let state = AppState::entity(cx);
        update::start(state.clone(), cx);

        let tray = Rc::new(RefCell::new(
            Tray::new().expect("failed to create the menu bar icon"),
        ));
        tray.borrow_mut().update(&View::of(state.read(cx)));
        let observed = tray.clone();
        cx.observe(&state, move |state, cx| {
            observed.borrow_mut().update(&View::of(state.read(cx)));
        })
        .detach();

        let trusted = platform::input_permitted(true);
        state.update(cx, |s, cx| {
            s.input_denied = !trusted;
            cx.notify();
        });
        // macOS can take the permission back while the app runs; elsewhere it stays once given.
        if !trusted || cfg!(target_os = "macos") {
            let state = state.clone();
            cx.spawn(async move |cx: &mut AsyncApp| {
                loop {
                    cx.background_executor().timer(ACCESS_CHECK).await;
                    let needed = !platform::input_permitted(false);
                    state.update(cx, |s, cx| {
                        if s.input_denied != needed {
                            s.input_denied = needed;
                            cx.notify();
                        }
                    });
                    if !needed && !cfg!(target_os = "macos") {
                        break;
                    }
                }
            })
            .detach();
        }

        let status_state = state.clone();
        cx.spawn(async move |cx: &mut AsyncApp| {
            while let Ok(status) = status_rx.recv().await {
                fullpedal_core::trace(format_args!("main got {status:?}"));
                status_state.update(cx, |s, cx| s.status(status, cx));
            }
        })
        .detach();

        cx.spawn(async move |cx: &mut AsyncApp| {
            while let Ok(action) = menu_rx.recv().await {
                match action {
                    Action::Pause => state.read_with(cx, |s, _| s.toggle_pause()),
                    Action::Settings => cx.update(settings::open),
                    Action::GrantAccess => platform::grant_access(),
                    Action::Update => cx.update(|cx| settings::open_at(settings::Pane::About, cx)),
                    Action::Quit => cx.update(|cx| cx.quit()),
                }
            }
        })
        .detach();
    });
}

/// Held for the life of the process, so a second copy doesn't send every key twice.
/// Empty when the lock file can't be made, so the app still runs.
struct Instance(#[allow(dead_code)] Option<std::fs::File>);

/// `None` while another copy is running.
fn claim_instance() -> Option<Instance> {
    let path = Config::path().with_file_name("fullpedal.lock");
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match std::fs::File::create(&path) {
        Ok(file) => file.try_lock().ok().map(|()| Instance(Some(file))),
        Err(_) => Some(Instance(None)),
    }
}

/// The saved settings, or the defaults and what went wrong. An unreadable file is kept
/// beside the new one as `config.toml.bad`.
fn load_config() -> (Config, Option<String>) {
    match Config::load() {
        Ok(config) => (config, None),
        Err(e) => {
            eprintln!("fullpedal: {e:#}");
            let path = Config::path();
            let kept = std::fs::rename(&path, path.with_extension("toml.bad")).is_ok();
            let problem = if kept {
                "Couldn't read settings, using defaults. Old file kept as config.toml.bad"
            } else {
                "Couldn't read settings, using defaults."
            };
            (Config::default(), Some(problem.into()))
        }
    }
}
