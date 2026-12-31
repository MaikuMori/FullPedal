//! The settings window. Opened from the menu bar, dropped entirely when closed.

mod about;
mod catalog;
mod other;
mod pedal_art;
mod pedals;
mod ui;

use fullpedal_core::config::{Action, Binding, Config, Step};
use fullpedal_core::keys::{KeyCombo, Modifiers};
use gpui_kit::component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::platform;
use crate::state::AppState;

actions!(fullpedal_settings, [CloseWindow]);

/// Wide enough for the sidebar and the content column, and no wider.
const MAX_WIDTH: f64 = 1000.;

#[derive(Clone)]
enum SettingsWindow {
    Closed,
    /// The pane to show once it's open. Also set while an open window closes to open
    /// again in front.
    Opening(Option<Pane>),
    Open(AnyWindowHandle, WeakEntity<SettingsView>),
}

impl Global for SettingsWindow {}

const CLOSE_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-w"
} else {
    "ctrl-w"
};

/// Placeholders for the Open and shell command fields, in this system's terms.
const OPEN_EXAMPLE: &str = if cfg!(target_os = "macos") {
    "/Applications/Safari.app or https://…"
} else if cfg!(windows) {
    r"C:\Windows\notepad.exe or https://…"
} else {
    "~/Documents or https://…"
};
const SHELL_EXAMPLE: &str = if cfg!(target_os = "macos") {
    "open -a Safari"
} else if cfg!(windows) {
    r"explorer %USERPROFILE%\Downloads"
} else {
    "xdg-open ~/Downloads"
};

pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(CLOSE_KEY, CloseWindow, Some("Settings"))]);
}

/// Opens the settings window, or brings it forward.
pub fn open(cx: &mut App) {
    show(None, cx);
}

/// Opens the settings window at `pane`.
pub fn open_at(pane: Pane, cx: &mut App) {
    show(Some(pane), cx);
}

fn show(pane: Option<Pane>, cx: &mut App) {
    match cx.try_global::<SettingsWindow>().cloned() {
        Some(SettingsWindow::Opening(pending)) => {
            cx.set_global(SettingsWindow::Opening(pane.or(pending)));
            return;
        }
        Some(SettingsWindow::Open(handle, view))
            if platform::reopens_to_raise(cx)
                && handle
                    .update(cx, |_, window, _| !window.is_window_active())
                    .unwrap_or(false) =>
        {
            let pane = pane.or_else(|| view.upgrade().map(|view| view.read(cx).pane));
            cx.set_global(SettingsWindow::Opening(pane));
            let _ = handle.update(cx, |_, window, _| window.remove_window());
            return;
        }
        Some(SettingsWindow::Open(handle, view))
            if handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok() =>
        {
            if let (Some(pane), Some(view)) = (pane, view.upgrade()) {
                view.update(cx, |view, cx| view.show_pane(pane, cx));
            }
            cx.set_activation_policy(ActivationPolicy::Regular);
            cx.activate(true);
            return;
        }
        _ => {}
    }
    cx.set_global(SettingsWindow::Opening(pane));
    open_settings_window(cx);
}

/// Opens the window for the `Opening` state, connecting to the display first if need be.
fn open_settings_window(cx: &mut App) {
    cx.set_reduce_motion(platform::reduce_motion());
    ui::init_fonts(cx);
    let windowed = match cx.graphical_environment() {
        Some(_) => Task::ready(Ok(())),
        None => cx.request_windowing(WindowingRequest::Windowed(platform::graphical_environment())),
    };
    cx.spawn(async move |cx| {
        if let Err(e) = windowed.await {
            eprintln!("fullpedal: connecting to the display: {e:#}");
        }
        let opening = cx.update(|cx| {
            open_window(window_options(cx), cx, |window, cx| {
                cx.new(|cx| SettingsView::new(window, cx))
            })
        });
        let opened = opening.await;
        cx.update(|cx| match opened {
            Ok((handle, view)) => {
                let _ = handle.update(cx, |_, window, _| {
                    platform::set_max_width(window, MAX_WIDTH);
                });
                if let Some(SettingsWindow::Opening(Some(pane))) =
                    cx.try_global::<SettingsWindow>().cloned()
                {
                    view.update(cx, |view, cx| view.show_pane(pane, cx));
                }
                cx.set_global(SettingsWindow::Open(handle, view.downgrade()));
                cx.activate(true);
            }
            Err(e) => {
                cx.set_global(SettingsWindow::Closed);
                eprintln!("fullpedal: opening settings: {e:#}");
            }
        });
    })
    .detach();
}

fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(960.), px(700.)), cx)),
        window_min_size: Some(size(px(780.), px(560.))),
        titlebar: Some(TitlebarOptions {
            title: Some("FullPedal".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(22.), px(22.))),
        }),
        focus: true,
        show: true,
        app_id: Some("fullpedal".into()),
        ..WindowOptions::default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Pedals,
    Profiles,
    Device,
    General,
    About,
}

impl Pane {
    const ALL: [Pane; 5] = [
        Pane::Pedals,
        Pane::Profiles,
        Pane::Device,
        Pane::General,
        Pane::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Pane::Pedals => "Pedals",
            Pane::Profiles => "Profiles",
            Pane::Device => "Device",
            Pane::General => "General",
            Pane::About => "About",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Pane::Pedals => "tray/connected.svg",
            Pane::Profiles => "icons/gallery-vertical-end.svg",
            Pane::Device => "icons/cpu.svg",
            Pane::General => "icons/settings.svg",
            Pane::About => "icons/info.svg",
        }
    }

    /// The tile behind the icon, as in System Settings.
    fn tile(self) -> u32 {
        match self {
            Pane::Pedals => 0xff7955,
            Pane::Profiles => 0x8e6cf0,
            Pane::Device => 0x2f8cf5,
            Pane::General | Pane::About => 0x8a8d94,
        }
    }
}

/// Which of a pedal's actions the editor is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Press,
    DoubleTap,
    LongPress,
    Layer,
}

/// Where a recorded key goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recording {
    Action,
    MacroStep(usize),
}

impl Slot {
    const ALL: [Slot; 4] = [Slot::Press, Slot::DoubleTap, Slot::LongPress, Slot::Layer];
}

/// The controls for one of a pedal's actions.
pub struct SlotEditor {
    text: Entity<InputState>,
    target: Entity<InputState>,
    repeat_delay: Entity<SliderState>,
    repeat_rate: Entity<SliderState>,
    scroll_speed: Entity<SliderState>,
    delay: Entity<SliderState>,
    macro_step: usize,
    /// The selection and action kind the controls were last filled from.
    synced: Option<(usize, usize, usize, catalog::Kind)>,
}

pub struct SettingsView {
    state: Entity<AppState>,
    pane: Pane,
    profile: usize,
    pedal: usize,
    recording: Option<(Slot, Recording)>,
    login: bool,
    /// Why turning "Open at login" on or off failed.
    login_error: Option<String>,
    /// Asking before the selected profile is deleted.
    confirm_delete: bool,
    /// Says where the last added app was taken from.
    app_note: Option<String>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    name: Entity<InputState>,
    color: Entity<ColorPickerState>,
    sensitivity: Entity<SliderState>,
    long_press: Entity<SliderState>,
    double_tap: Entity<SliderState>,
    slots: Vec<SlotEditor>,
    /// How much the pedal picture shrinks to fit its card, up to 1.
    picture_scale: f32,
    /// The pedals on screen, which another device or its settings can change.
    slots_shown: &'static [usize],
    hovered_pedal: Option<usize>,
    /// The pedal picture's animation, from its first frame.
    motion: Option<pedal_art::Motion>,
    /// App names by identifier, looked up once.
    app_names: std::collections::HashMap<String, String>,
    /// The profile, pedal and custom light colour the shared controls were last filled from.
    synced: Option<(usize, usize, Option<fullpedal_core::config::Color>)>,
    _subscriptions: Vec<Subscription>,
}

fn slider(cx: &mut App, min: f32, max: f32, step: f32) -> Entity<SliderState> {
    cx.new(|_| {
        SliderState::new()
            .min(min)
            .max(max)
            .step(step)
            .default_value(min)
    })
}

/// Calls `apply` with the value when the slider is let go.
fn on_release(
    entity: &Entity<SliderState>,
    cx: &mut Context<SettingsView>,
    apply: impl Fn(&mut SettingsView, f32, &mut Context<SettingsView>) + 'static,
) -> Subscription {
    cx.subscribe(entity, move |this, _, event: &SliderEvent, cx| {
        if let SliderEvent::Release(value) = event {
            apply(this, value.start(), cx);
        }
    })
}

impl SettingsView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = AppState::entity(cx);
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Profile name"));
        let color = cx.new(|cx| ColorPickerState::new(window, cx));
        let sensitivity = slider(cx, 0., 100., 1.);
        let long_press = slider(cx, 200., 1200., 50.);
        let double_tap = slider(cx, 120., 500., 10.);
        let mut subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe(&name, |this, input, event, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = input.read(cx).value().trim().to_string();
                    let profile = this.profile;
                    if !value.is_empty() {
                        this.edit(cx, |c| c.rename_profile(profile, value));
                    }
                }
            }),
            cx.subscribe(&color, |this, _, event: &ColorPickerEvent, cx| {
                if let ColorPickerEvent::Change(Some(hsla)) = event {
                    let rgba = Rgba::from(*hsla);
                    let channel = |v: f32| clamp_u8(v.clamp(0., 1.) * 255.);
                    let color = fullpedal_core::config::Color::rgb(
                        channel(rgba.r),
                        channel(rgba.g),
                        channel(rgba.b),
                    );
                    this.edit(cx, |c| {
                        c.device.custom_led = Some(color);
                        c.device.led = color;
                    });
                }
            }),
            on_release(&sensitivity, cx, |this, v, cx| {
                this.edit(cx, |c| c.device.sensitivity = Some(clamp_u8(v)));
            }),
            on_release(&long_press, cx, |this, v, cx| {
                this.edit_binding(cx, |b| {
                    if let Some(g) = &mut b.gestures {
                        g.long_press_ms = clamp_u32(v);
                    }
                });
            }),
            on_release(&double_tap, cx, |this, v, cx| {
                this.edit_binding(cx, |b| {
                    if let Some(g) = &mut b.gestures {
                        g.double_tap_ms = clamp_u32(v);
                    }
                });
            }),
        ];
        let mut slots = Vec::new();
        for slot in Slot::ALL {
            let editor = SlotEditor {
                text: cx.new(|cx| InputState::new(window, cx).placeholder("Text to type")),
                target: cx.new(|cx| InputState::new(window, cx)),
                repeat_delay: slider(cx, 100., 1000., 50.),
                repeat_rate: slider(cx, 2., 60., 1.),
                scroll_speed: slider(cx, 1., 10., 1.),
                delay: slider(cx, 10., 2000., 10.),
                macro_step: 0,
                synced: None,
            };
            subscriptions.extend([
                cx.subscribe(&editor.text, move |this, input, event, cx| {
                    if matches!(event, InputEvent::Change) {
                        let value = input.read(cx).value().to_string();
                        this.set_text(slot, value, cx);
                    }
                }),
                cx.subscribe(&editor.target, move |this, input, event, cx| {
                    if matches!(event, InputEvent::Change) {
                        let value = input.read(cx).value().to_string();
                        this.edit_action(slot, cx, |action| match action {
                            Action::Open { target } => *target = value,
                            Action::Shell { command } => *command = value,
                            _ => {}
                        });
                    }
                }),
                on_release(&editor.repeat_delay, cx, move |this, v, cx| {
                    this.edit_action(slot, cx, |a| {
                        if let Action::Repeat { delay_ms, .. } = a {
                            *delay_ms = clamp_u32(v);
                        }
                    });
                }),
                on_release(&editor.repeat_rate, cx, move |this, v, cx| {
                    this.edit_action(slot, cx, |a| {
                        if let Action::Repeat { per_second, .. } = a {
                            *per_second = clamp_u32(v);
                        }
                    });
                }),
                on_release(&editor.scroll_speed, cx, move |this, v, cx| {
                    this.edit_action(slot, cx, |a| {
                        if let Action::Scroll { speed, .. } = a {
                            *speed = clamp_u8(v);
                        }
                    });
                }),
                on_release(&editor.delay, cx, move |this, v, cx| {
                    let step = this.editor(slot).macro_step;
                    this.edit_action(slot, cx, |a| {
                        if let Action::Macro { steps } = a
                            && let Some(Step::Delay { ms }) = steps.get_mut(step)
                        {
                            *ms = clamp_u32(v);
                        }
                    });
                }),
            ]);
            slots.push(editor);
        }
        cx.on_release(|_, cx| {
            let reopen = matches!(
                cx.try_global::<SettingsWindow>(),
                Some(SettingsWindow::Opening(_))
            );
            if !reopen {
                cx.set_global(SettingsWindow::Closed);
            }
            // In the tray the app holds no graphics device or display connection.
            cx.defer(move |cx| {
                let headless = cx.request_windowing(WindowingRequest::Headless);
                if reopen {
                    cx.spawn(async move |cx| {
                        if let Err(e) = headless.await {
                            eprintln!("fullpedal: leaving the display: {e:#}");
                        }
                        cx.update(open_settings_window);
                    })
                    .detach();
                } else {
                    headless.detach_and_log_err(cx);
                    platform::release_memory();
                }
            });
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            state,
            pane: Pane::Pedals,
            profile: 0,
            pedal: 1,
            recording: None,
            login: platform::login::enabled(),
            login_error: None,
            confirm_delete: false,
            app_note: None,
            focus,
            scroll: ScrollHandle::new(),
            name,
            color,
            sensitivity,
            long_press,
            double_tap,
            slots,
            picture_scale: 1.,
            slots_shown: &[],
            hovered_pedal: None,
            motion: None,
            app_names: std::collections::HashMap::new(),
            synced: None,
            _subscriptions: subscriptions,
        }
    }

    fn editor(&self, slot: Slot) -> &SlotEditor {
        &self.slots[slot as usize]
    }

    fn editor_mut(&mut self, slot: Slot) -> &mut SlotEditor {
        &mut self.slots[slot as usize]
    }

    fn config<'a>(&self, cx: &'a App) -> &'a Config {
        &self.state.read(cx).config
    }

    fn edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Config)) {
        self.state.update(cx, |s, cx| s.edit(cx, f));
    }

    fn edit_binding(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Binding)) {
        let (profile, pedal) = (self.profile, self.pedal);
        self.edit(cx, |c| {
            if let Some(p) = c.profiles.get_mut(profile) {
                let binding = p.pedals.get_mut(pedal);
                f(binding);
                tidy(binding);
            }
        });
    }

    fn edit_action(&mut self, slot: Slot, cx: &mut Context<Self>, f: impl FnOnce(&mut Action)) {
        self.edit_binding(cx, |b| f(slot_action_mut(b, slot)));
    }

    fn action(&self, slot: Slot, cx: &App) -> Action {
        let config = self.config(cx);
        config.profiles.get(self.profile).map_or(Action::None, |p| {
            slot_action(p.pedals.get(self.pedal), slot)
        })
    }

    fn set_text(&mut self, slot: Slot, value: String, cx: &mut Context<Self>) {
        let step = self.editor(slot).macro_step;
        self.edit_action(slot, cx, |a| match a {
            Action::Text { text, .. } => *text = value,
            Action::Macro { steps } => {
                if let Some(Step::Text { text }) = steps.get_mut(step) {
                    *text = value;
                }
            }
            _ => {}
        });
    }

    fn reset_editors(&mut self) {
        self.recording = None;
        for editor in &mut self.slots {
            editor.macro_step = 0;
        }
    }

    /// Makes the next render refill every control from the config.
    fn resync(&mut self) {
        self.synced = None;
        for editor in &mut self.slots {
            editor.synced = None;
        }
    }

    fn show_pane(&mut self, pane: Pane, cx: &mut Context<Self>) {
        self.pane = pane;
        self.recording = None;
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn select_pedal(&mut self, pedal: usize, cx: &mut Context<Self>) {
        self.pedal = pedal;
        self.reset_editors();
        cx.notify();
    }

    fn select_profile(&mut self, profile: usize, cx: &mut Context<Self>) {
        self.profile = profile;
        self.confirm_delete = false;
        self.app_note = None;
        self.reset_editors();
        cx.notify();
    }

    /// Fills inputs and sliders from the config when the selection changes.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let slots = self.state.read(cx).slots();
        if self.slots_shown != slots {
            self.slots_shown = slots;
            if !slots.contains(&self.pedal) {
                self.pedal = 0;
            }
            self.reset_editors();
        }
        let config = self.config(cx).clone();
        let set = |entity: &Entity<SliderState>, value: f32, window: &mut Window, cx: &mut App| {
            entity.update(cx, |s, cx| s.set_value(value, window, cx));
        };
        let custom = config.device.custom_led;
        if self.synced != Some((self.profile, self.pedal, custom)) {
            self.synced = Some((self.profile, self.pedal, custom));
            self.color.update(cx, |s, cx| match custom {
                Some(c) => s.set_value(ui::led(c), window, cx),
                None => s.clear_value(window, cx),
            });
            let name = config
                .profiles
                .get(self.profile)
                .map_or_else(String::new, |p| p.name.clone());
            self.name.update(cx, |s, cx| s.set_value(name, window, cx));
            let gestures = config
                .profiles
                .get(self.profile)
                .and_then(|p| p.pedals.get(self.pedal).gestures.clone())
                .unwrap_or_default();
            #[allow(clippy::cast_precision_loss)]
            {
                set(
                    &self.sensitivity,
                    f32::from(
                        config
                            .device
                            .sensitivity
                            .unwrap_or(other::DEFAULT_SENSITIVITY),
                    ),
                    window,
                    cx,
                );
                set(&self.long_press, gestures.long_press_ms as f32, window, cx);
                set(&self.double_tap, gestures.double_tap_ms as f32, window, cx);
            }
        }
        for slot in Slot::ALL {
            let action = self.action(slot, cx);
            let editor = self.editor(slot);
            let key = (
                self.profile,
                self.pedal,
                editor.macro_step,
                catalog::Kind::of(&action),
            );
            if editor.synced == Some(key) {
                continue;
            }
            self.editor_mut(slot).synced = Some(key);
            let editor = self.editor(slot);
            let step = editor.macro_step;
            let text = match &action {
                Action::Text { text, .. } => text.clone(),
                Action::Macro { steps } => match steps.get(step) {
                    Some(Step::Text { text }) => text.clone(),
                    _ => String::new(),
                },
                _ => String::new(),
            };
            let (target, placeholder) = match &action {
                Action::Open { target } => (target.clone(), OPEN_EXAMPLE),
                Action::Shell { command } => (command.clone(), SHELL_EXAMPLE),
                _ => (String::new(), ""),
            };
            editor
                .text
                .update(cx, |s, cx| s.set_value(text, window, cx));
            editor.target.update(cx, |s, cx| {
                s.set_value(target, window, cx);
                s.set_placeholder(placeholder, window, cx);
            });
            #[allow(clippy::cast_precision_loss)]
            match &action {
                Action::Repeat {
                    delay_ms,
                    per_second,
                    ..
                } => {
                    set(&editor.repeat_delay, *delay_ms as f32, window, cx);
                    set(&editor.repeat_rate, *per_second as f32, window, cx);
                }
                Action::Scroll { speed, .. } => {
                    set(&editor.scroll_speed, f32::from(*speed), window, cx);
                }
                Action::Macro { steps } => {
                    if let Some(Step::Delay { ms }) = steps.get(step) {
                        set(&editor.delay, *ms as f32, window, cx);
                    }
                }
                _ => {}
            }
        }
    }

    fn start_recording(
        &mut self,
        slot: Slot,
        target: Recording,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.recording = Some((slot, target));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some((slot, target)) = self.recording else {
            return;
        };
        cx.stop_propagation();
        let keystroke = &event.keystroke;
        if keystroke.key == "escape" && !keystroke.modifiers.modified() {
            self.recording = None;
            cx.notify();
            return;
        }
        let Some(key) = catalog::key_from_gpui(&keystroke.key) else {
            return;
        };
        let m = keystroke.modifiers;
        let combo = KeyCombo {
            key: Some(key),
            mods: Modifiers {
                cmd: m.platform,
                shift: m.shift,
                alt: m.alt,
                ctrl: m.control,
            },
        };
        self.recording = None;
        self.set_combo(slot, target, combo, cx);
    }

    fn set_combo(
        &mut self,
        slot: Slot,
        target: Recording,
        combo: KeyCombo,
        cx: &mut Context<Self>,
    ) {
        self.edit_action(slot, cx, |a| match (target, a) {
            (
                Recording::Action,
                Action::Hold { key }
                | Action::Tap { key }
                | Action::Toggle { key }
                | Action::Repeat { key, .. },
            ) => *key = combo,
            (Recording::MacroStep(i), Action::Macro { steps }) => {
                if let Some(Step::Key { key }) = steps.get_mut(i) {
                    *key = combo;
                }
            }
            _ => {}
        });
        cx.notify();
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let update = state.updates.latest.is_some();
        let needs_access = state.needs_access();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(220.))
            .h_full()
            // Room for the traffic lights, which macOS draws over the sidebar.
            .pt(px(if cfg!(target_os = "macos") { 54. } else { 12. }))
            .px_2p5()
            .gap_0p5()
            .id("sidebar")
            .role(Role::TabList)
            .aria_label("Settings sections")
            .bg(ui::sidebar_bg())
            .border_r_1()
            .border_color(rgb(0x0d090c))
            .children(Pane::ALL.into_iter().map(|pane| {
                let on = self.pane == pane;
                let warn = needs_access && pane == Pane::General;
                div()
                    .id(pane.label())
                    .role(Role::Tab)
                    .aria_label(if warn {
                        format!("{}, {}", pane.label(), platform::access_needed_title())
                    } else {
                        pane.label().to_string()
                    })
                    .aria_selected(on)
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py(px(5.))
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .when(on, |d| d.bg(ui::accent()).text_color(ui::on_accent()))
                    .when(!on, |d| {
                        d.text_color(ui::text()).hover(|d| d.bg(rgb(0x36252e)))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(22.))
                            .rounded(px(6.))
                            .bg(rgb(pane.tile()))
                            .when(on && pane == Pane::Pedals, |d| d.bg(rgb(0x361d29)))
                            .child(
                                svg()
                                    .path(pane.icon())
                                    .size(px(14.))
                                    .text_color(rgb(0xffffff)),
                            ),
                    )
                    .child(pane.label())
                    .when(warn, |d| {
                        d.child(
                            svg()
                                .path("icons/triangle-alert.svg")
                                .ml_auto()
                                .size(px(14.))
                                .text_color(if on { ui::on_accent() } else { ui::bad() }),
                        )
                    })
                    .when(update && pane == Pane::About, |d| {
                        d.child(
                            div()
                                .ml_auto()
                                .mr_1()
                                .size(px(7.))
                                .rounded_full()
                                .bg(if on { ui::on_accent() } else { ui::accent() }),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.show_pane(pane, cx)))
            }))
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        fullpedal_core::trace(format_args!("render {:?}", self.state.read(cx).down));
        self.sync(window, cx);
        let needs_access = self.state.read(cx).needs_access();
        let problem = self.state.read(cx).problem.clone();
        let content = match self.pane {
            Pane::Pedals => self.pedals_pane(window, cx).into_any_element(),
            Pane::Profiles => self.profiles_pane(cx).into_any_element(),
            Pane::Device => self.device_pane(cx).into_any_element(),
            Pane::General => self.general_pane(cx).into_any_element(),
            Pane::About => self.about_pane(cx).into_any_element(),
        };
        let body = div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(self.sidebar(cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(
                        div()
                            .id("content")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(
                                div()
                                    .max_w(px(760.))
                                    .px_7()
                                    .pt(px(26.))
                                    .pb_8()
                                    .flex()
                                    .flex_col()
                                    .gap_5()
                                    .when(needs_access, |d| d.child(other::access_banner()))
                                    .when_some(problem, |d, p| d.child(other::problem_banner(p)))
                                    .child(content),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .child(Scrollbar::vertical(&self.scroll)),
                    ),
            );
        div()
            .key_context("Settings")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_action(cx.listener(|_, _: &CloseWindow, window, _| window.remove_window()))
            .size_full()
            .flex()
            .flex_col()
            .bg(ui::window_bg())
            .text_color(ui::text())
            .font_family(ui::sans())
            .when(needs_title_bar(window), |d| {
                d.child(
                    component::TitleBar::new()
                        .bg(ui::sidebar_bg())
                        .border_color(rgb(0x0d090c))
                        .child(div().text_sm().text_color(ui::muted()).child("FullPedal")),
                )
            })
            .child(body)
    }
}

/// Whether the window draws its own title bar: always on Windows, where the native one is
/// hidden, and on Linux when the compositor leaves decorations to the app (GNOME does; KDE
/// draws its own).
fn needs_title_bar(window: &Window) -> bool {
    cfg!(windows)
        || (cfg!(target_os = "linux")
            && matches!(window.window_decorations(), Decorations::Client { .. }))
}

/// The action in `slot`, with an unset gesture or layer shown as its default.
pub fn slot_action(binding: &Binding, slot: Slot) -> Action {
    match slot {
        Slot::Press => binding.action.clone(),
        Slot::DoubleTap => binding
            .gestures
            .as_ref()
            .and_then(|g| g.double_tap.clone())
            .unwrap_or(Action::None),
        Slot::LongPress => binding
            .gestures
            .as_ref()
            .and_then(|g| g.long_press.clone())
            .unwrap_or(Action::None),
        Slot::Layer => binding.layer.clone().unwrap_or(Action::Inherit),
    }
}

fn slot_action_mut(binding: &mut Binding, slot: Slot) -> &mut Action {
    match slot {
        Slot::Press => &mut binding.action,
        Slot::DoubleTap => binding
            .gestures
            .get_or_insert_default()
            .double_tap
            .get_or_insert(Action::None),
        Slot::LongPress => binding
            .gestures
            .get_or_insert_default()
            .long_press
            .get_or_insert(Action::None),
        Slot::Layer => binding.layer.get_or_insert(Action::Inherit),
    }
}

/// Drops gesture and layer actions that do nothing, so the engine never waits on them.
fn tidy(binding: &mut Binding) {
    if let Some(g) = &mut binding.gestures {
        if g.double_tap == Some(Action::None) {
            g.double_tap = None;
        }
        if g.long_press == Some(Action::None) {
            g.long_press = None;
        }
    }
    if binding.layer == Some(Action::Inherit) {
        binding.layer = None;
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn clamp_u8(v: f32) -> u8 {
    v.round().clamp(0., 255.) as u8
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn clamp_u32(v: f32) -> u32 {
    v.round().max(0.) as u32
}
