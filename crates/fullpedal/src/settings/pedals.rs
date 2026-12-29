//! The Pedals pane: the pedal picture and the editor for the selected pedal.

use fullpedal_core::config::{Action, Step};
use std::time::Instant;

use fullpedal_core::device::{Model, PEDALS};
use fullpedal_core::keys::{Key, KeyCombo};
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::catalog::{self, GROUPS, Kind};
use super::pedal_art::{self, EVEN, Layout, Motion, Targets, WIDE_CENTRE, WIDTH};
use super::ui;
use super::{Recording, SettingsView, Slot, slot_action};

pub(super) const NAMES: [&str; PEDALS] = ["Left", "Centre", "Right", "Top"];

impl SettingsView {
    pub(super) fn pedals_pane(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let config = self.config(cx).clone();
        if self.profile >= config.profiles.len() {
            self.profile = 0;
        }
        let profile = &config.profiles[self.profile];
        let names: Vec<String> = config.profiles.iter().map(|p| p.name.clone()).collect();
        let view = cx.entity().downgrade();
        let current = self.profile;
        let picker = Button::new("profile-picker")
            .outline()
            .label(profile.name.clone())
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for (i, name) in names.iter().enumerate() {
                    let view = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(name.clone())
                            .checked(i == current)
                            .on_click(move |_, _, cx| {
                                let _ = view.update(cx, |this, cx| this.select_profile(i, cx));
                            }),
                    );
                }
                let view = view.clone();
                menu.separator()
                    .item(PopupMenuItem::new("Add Profile").on_click(move |_, _, cx| {
                        let _ = view.update(cx, SettingsView::add_profile);
                    }))
            });
        let note = (!profile.apps.is_empty()).then(|| {
            let apps: Vec<String> = profile
                .apps
                .iter()
                .map(|a| {
                    self.app_names
                        .entry(a.clone())
                        .or_insert_with(|| {
                            crate::platform::app_name(a).unwrap_or_else(|| a.clone())
                        })
                        .clone()
                })
                .collect();
            format!("Used while {} is in front.", or_list(&apps))
        });
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(ui::h1("Pedals"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(ui::label("Profile"))
                            .child(picker),
                    ),
            )
            .when_some(note, |d, n| d.child(ui::label(n)))
            .child(self.pedal_picture(window, cx))
            .child(self.pedal_editor(window, cx))
    }

    fn pedal_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let slots = state.slots();
        let widths = if state.info.is_some() {
            &WIDE_CENTRE
        } else {
            &EVEN
        };
        let down = state.down;
        let config = &state.config;
        let profile = &config.profiles[self.profile];
        let names: Vec<String> = config.profiles.iter().map(|p| p.name.clone()).collect();
        let summaries: Vec<String> = (0..PEDALS)
            .map(|i| {
                let action = &profile.pedals.get(i).action;
                catalog::summary(config.resolve(i, action, false), &names)
            })
            .collect();
        let targets = Targets {
            hovered: self.hovered_pedal,
            down: &down,
            selected: self.pedal,
            connected: state.info.is_some(),
            light_on: config.device.light,
            has_light: state.model().is_some_and(Model::has_light),
            light: ui::led(config.device.led).into(),
        };
        let now = Instant::now();
        let reduce = cx.reduce_motion();
        let motion = self
            .motion
            .get_or_insert_with(|| Motion::new(&targets, now, reduce));
        let (levels, device, moving) = motion.sample(&targets, now, reduce);
        if moving {
            window.request_animation_frame();
        }
        let s = self.picture_scale;
        let layout = Layout::new(widths, slots);
        let (w, h) = (WIDTH * s, layout.height() * s);
        let mut picture = div().relative().w(px(w)).h(px(h)).child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let layout = Layout::new(widths, slots);
                    pedal_art::paint(&layout, &levels, &device, bounds.origin, s, window);
                },
            )
            .absolute()
            .size_full(),
        );
        for (i, target) in layout.targets() {
            picture = picture.child(
                div()
                    .id(("pedal", i))
                    .role(Role::Button)
                    .aria_label(format!("{} pedal, {}", NAMES[i], summaries[i]))
                    .aria_selected(i == self.pedal)
                    .when(down[i], |d| d.aria_description("Pressed"))
                    .absolute()
                    .left(px(target.origin.x * s))
                    .top(px(target.origin.y * s))
                    .w(px(target.size.width * s))
                    .h(px(target.size.height * s))
                    .cursor_pointer()
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.hovered_pedal = Some(i);
                        } else if this.hovered_pedal == Some(i) {
                            this.hovered_pedal = None;
                        }
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_pedal(i, cx))),
            );
        }
        let label = |(i, (x0, x1)): (usize, (f32, f32))| {
            let selected = i == self.pedal;
            div()
                .absolute()
                .left(px(x0 * s - 30.))
                .w(px((x1 - x0) * s + 60.))
                .flex()
                .flex_col()
                .items_center()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(NAMES[i]),
                )
                .child(
                    ui::mono(summaries[i].clone())
                        .text_size(px(11.))
                        .text_color(if selected { ui::accent() } else { ui::muted() }),
                )
        };
        let labels = || div().relative().w(px(w)).h(px(40.));
        let top_label = layout.top_span().map(|place| labels().child(label(place)));
        let row_labels = labels().children(layout.spans().map(label));
        let view = cx.entity();
        let fit = canvas(
            move |bounds, window, cx| {
                // Room for the picture and its labels' overhang.
                let room = (bounds.size.width / px(1.) - 2. * 40.) / WIDTH;
                let scale = room.clamp(0.5, 1.);
                if (scale - s).abs() > 0.01 {
                    let view = view.clone();
                    window.defer(cx, move |_, cx| {
                        view.update(cx, |this, cx| {
                            this.picture_scale = scale;
                            cx.notify();
                        });
                    });
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        div()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .py_6()
            .rounded_xl()
            .bg(ui::inset())
            .border_1()
            .border_color(rgb(0x3c2a33))
            .child(fit)
            .children(top_label)
            .child(picture)
            .child(row_labels)
    }

    fn pedal_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.config(cx).clone();
        let binding = config.profiles[self.profile].pedals.get(self.pedal).clone();
        let gestures = binding.gestures.clone();
        let slots = self.state.read(cx).slots();
        let layer_pedal = slots.iter().copied().find(|&p| {
            p != self.pedal
                && *config.resolve(
                    p,
                    &config.profiles[self.profile].pedals.get(p).action,
                    false,
                ) == Action::Layer
        });
        // With a gesture set, the main action runs as a quick tap.
        let tapping = gestures
            .as_ref()
            .is_some_and(|g| g.double_tap.is_some() || g.long_press.is_some());
        let double_ms = gestures.as_ref().map_or(250, |g| g.double_tap_ms);
        let gesture_note = gestures
            .as_ref()
            .filter(|g| g.double_tap.is_some())
            .map(|_| {
                format!("Tap runs {double_ms} ms after you lift the pedal, if no second tap comes.")
            });
        let gestures_on = gestures.is_some();

        ui::section()
            .child(ui::h2(format!("{} pedal", NAMES[self.pedal])))
            .child(self.slot_block(
                Slot::Press,
                if tapping { "Tap" } else { "Action" }.into(),
                &binding,
                window,
                cx,
            ))
            .child(div().h(px(1.)).bg(ui::border()))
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
                            .child(div().text_sm().child("Double tap and long press"))
                            .when_some(gesture_note, |d, n| d.child(ui::label(n))),
                    )
                    .child(
                        Switch::new("gestures")
                            .checked(gestures_on)
                            .accessibility_label("Double tap and long press")
                            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                                let on = *on;
                                this.edit_binding(cx, |b| {
                                    b.gestures = on.then(Default::default);
                                });
                            })),
                    ),
            )
            .when(gestures_on, |d| {
                d.child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap_5()
                        .child(self.slider_field(
                            format!(
                                "Double tap within {} ms",
                                self.slider_value(&self.double_tap, cx)
                            ),
                            &self.double_tap.clone(),
                        ))
                        .child(self.slider_field(
                            format!(
                                "Long press after {} ms",
                                self.slider_value(&self.long_press, cx)
                            ),
                            &self.long_press.clone(),
                        )),
                )
                .child(self.slot_block(Slot::DoubleTap, "Double tap".into(), &binding, window, cx))
                .child(self.slot_block(
                    Slot::LongPress,
                    "Long press".into(),
                    &binding,
                    window,
                    cx,
                ))
            })
            .when_some(layer_pedal, |d, p| {
                let title = format!("With {} held", NAMES[p]).into();
                d.child(div().h(px(1.)).bg(ui::border()))
                    .child(self.slot_block(Slot::Layer, title, &binding, window, cx))
            })
    }

    /// One of the pedal's actions: its menu and the controls for it.
    fn slot_block(
        &mut self,
        slot: Slot,
        title: SharedString,
        binding: &fullpedal_core::config::Binding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let action = slot_action(binding, slot);
        let kind = Kind::of(&action);
        let view = cx.entity().downgrade();
        let allow_inherit = self.profile != 0 || slot == Slot::Layer;
        let default = self.config(cx).default_profile().name.clone();
        // With a gesture set, the main action runs as a quick tap.
        let tapping = slot == Slot::Press
            && binding
                .gestures
                .as_ref()
                .is_some_and(|g| g.double_tap.is_some() || g.long_press.is_some());
        let help = match kind {
            Kind::Hold | Kind::Repeat if tapping => {
                Some("Runs as a single press while a double tap or long press is set.")
            }
            Kind::Profile if !crate::platform::follows_front_app() => {
                Some("Lasts until a pedal switches profile again.")
            }
            _ => kind.help(),
        };
        let menu = Button::new("action-kind")
            .outline()
            .label(kind.label(&default))
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, window, _| {
                for (i, (group, kinds)) in GROUPS.iter().enumerate() {
                    if i > 0 {
                        menu = menu.separator();
                    }
                    if !group.is_empty() {
                        menu = menu.label(*group);
                    }
                    for &k in *kinds {
                        if k == Kind::Inherit && !allow_inherit {
                            continue;
                        }
                        let view = view.clone();
                        menu = menu.item(
                            PopupMenuItem::new(k.label(&default))
                                .checked(k == kind)
                                .on_click(move |_, _, cx| {
                                    let _ = view.update(cx, |this, cx| {
                                        this.recording = None;
                                        this.editor_mut(slot).macro_step = 0;
                                        let default =
                                            this.config(cx).default_profile().name.clone();
                                        this.edit_action(slot, cx, |a| {
                                            *a = match k.make(a) {
                                                Action::Profile { .. } => Action::Profile {
                                                    name: Some(default),
                                                },
                                                other => other,
                                            };
                                        });
                                    });
                                }),
                        );
                    }
                }
                // gpui-component otherwise caps a long menu at half the window.
                menu.max_h(window.viewport_size().height - px(24.))
            });
        div()
            .id(("slot", slot as usize))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_4()
                    .child(ui::field(title, menu))
                    .when_some(help, |d, h| d.child(ui::label(h))),
            )
            .child(self.action_editor(slot, &action, window, cx))
            .into_any_element()
    }

    pub(super) fn slider_value(&self, entity: &Entity<SliderState>, cx: &App) -> String {
        let v = entity.read(cx).value().start();
        format!("{v:.0}")
    }

    pub(super) fn slider_field(
        &self,
        label: String,
        entity: &Entity<SliderState>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(ui::label(label.clone()))
            .child(Slider::new(entity).accessibility_label(label))
    }

    fn action_editor(
        &mut self,
        slot: Slot,
        action: &Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let _ = window;
        match action {
            Action::Hold { key } | Action::Tap { key } | Action::Toggle { key } => self
                .key_editor(slot, *key, Recording::Action, cx)
                .into_any_element(),
            Action::Repeat { key, .. } => div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.key_editor(slot, *key, Recording::Action, cx))
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap_5()
                        .child(self.slider_field(
                            format!(
                                "Start repeating after {} ms",
                                self.slider_value(&self.editor(slot).repeat_delay, cx)
                            ),
                            &self.editor(slot).repeat_delay.clone(),
                        ))
                        .child(self.slider_field(
                            format!(
                                "{} times a second",
                                self.slider_value(&self.editor(slot).repeat_rate, cx)
                            ),
                            &self.editor(slot).repeat_rate.clone(),
                        )),
                )
                .into_any_element(),
            Action::Mouse { button, hold } => {
                let (button, hold) = (*button, *hold);
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(ui::field(
                        "Button",
                        div().flex().flex_wrap().gap_2().children(
                            catalog::MOUSE_BUTTONS.into_iter().map(|b| {
                                ui::chip(
                                    catalog::mouse_label(b),
                                    catalog::mouse_label(b),
                                    b == button,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.edit_action(slot, cx, |a| {
                                            if let Action::Mouse { button, .. } = a {
                                                *button = b;
                                            }
                                        });
                                    },
                                ))
                            }),
                        ),
                    ))
                    .child(ui::switch_row(
                        "mouse-hold",
                        "Hold the button down until you let go",
                        None,
                        hold,
                        self.listener_bool(slot, cx, |a, on| {
                            if let Action::Mouse { hold, .. } = a {
                                *hold = on;
                            }
                        }),
                    ))
                    .into_any_element()
            }
            Action::Scroll {
                direction,
                accelerate,
                ..
            } => {
                let (direction, accelerate) = (*direction, *accelerate);
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(ui::field(
                        "Direction",
                        div().flex().flex_wrap().gap_2().children(
                            catalog::DIRECTIONS.into_iter().map(|d| {
                                ui::chip(
                                    catalog::direction_label(d),
                                    catalog::direction_label(d),
                                    d == direction,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.edit_action(slot, cx, |a| {
                                            if let Action::Scroll { direction, .. } = a {
                                                *direction = d;
                                            }
                                        });
                                    },
                                ))
                            }),
                        ),
                    ))
                    .child(self.slider_field(
                        format!(
                            "Speed {}",
                            self.slider_value(&self.editor(slot).scroll_speed, cx)
                        ),
                        &self.editor(slot).scroll_speed.clone(),
                    ))
                    .child(ui::switch_row(
                        "scroll-accelerate",
                        "Speed up the longer it's held",
                        None,
                        accelerate,
                        self.listener_bool(slot, cx, |a, on| {
                            if let Action::Scroll { accelerate, .. } = a {
                                *accelerate = on;
                            }
                        }),
                    ))
                    .into_any_element()
            }
            Action::Media { key } => {
                let current = *key;
                div()
                    .grid()
                    .grid_cols(4)
                    .gap_2()
                    .children(fullpedal_core::config::MediaKey::ALL.into_iter().map(|k| {
                        ui::chip(
                            catalog::media_label(k),
                            catalog::media_label(k),
                            k == current,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_action(slot, cx, |a| {
                                if let Action::Media { key } = a {
                                    *key = k;
                                }
                            });
                        }))
                    }))
                    .into_any_element()
            }
            Action::Text { paste, .. } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(Input::new(&self.editor(slot).text))
                .child(ui::switch_row(
                    "text-paste",
                    "Paste instead of typing",
                    Some("Faster for long text. Replaces the clipboard.".into()),
                    *paste,
                    self.listener_bool(slot, cx, |a, on| {
                        if let Action::Text { paste, .. } = a {
                            *paste = on;
                        }
                    }),
                ))
                .into_any_element(),
            Action::Macro { steps } => self.macro_editor(slot, steps, cx).into_any_element(),
            Action::Open { .. } => div()
                .flex()
                .gap_2()
                .child(div().flex_1().child(Input::new(&self.editor(slot).target)))
                .child(ui::button("choose", "Choose…").on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.choose_open_target(slot, cx);
                    },
                )))
                .into_any_element(),
            Action::Shell { .. } => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(Input::new(&self.editor(slot).target))
                .child(ui::label(if cfg!(windows) {
                    "Runs with cmd in your home folder."
                } else {
                    "Runs with /bin/sh in your home folder."
                }))
                .into_any_element(),
            Action::Profile { name } => {
                let profiles: Vec<String> = self
                    .config(cx)
                    .profiles
                    .iter()
                    .map(|p| p.name.clone())
                    .collect();
                let current = name.clone();
                ui::field(
                    "Switch to",
                    div().flex().flex_wrap().gap_2().children(
                        profiles.into_iter().enumerate().map(|(i, p)| {
                            let on = current.as_deref() == Some(p.as_str());
                            ui::chip(("profile-target", i), p.clone(), on).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let p = p.clone();
                                    this.edit_action(slot, cx, |a| {
                                        *a = Action::Profile { name: Some(p) }
                                    });
                                },
                            ))
                        }),
                    ),
                )
                .into_any_element()
            }
            Action::Layer | Action::Pause | Action::Inherit | Action::None | Action::Unknown(_) => {
                div().into_any_element()
            }
        }
    }

    /// A switch handler that sets a flag on the edited action.
    fn listener_bool(
        &self,
        slot: Slot,
        cx: &mut Context<Self>,
        apply: fn(&mut Action, bool),
    ) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        cx.listener(move |this, on: &bool, _, cx| {
            let on = *on;
            this.edit_action(slot, cx, |a| apply(a, on));
        })
    }

    fn key_editor(
        &self,
        slot: Slot,
        combo: KeyCombo,
        target: Recording,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let recording = self.recording == Some((slot, target));
        let view = cx.entity().downgrade();
        let key_menu = Button::new("key-menu")
            .outline()
            .label(combo.key.map_or("No key".into(), catalog::key_label))
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, window, cx| {
                let pick = {
                    let view = view.clone();
                    move |key: Option<Key>| {
                        let view = view.clone();
                        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                            let mut next = combo;
                            next.key = key;
                            let _ =
                                view.update(cx, |this, cx| this.set_combo(slot, target, next, cx));
                        }
                    }
                };
                menu = menu
                    .item(
                        PopupMenuItem::new("No key")
                            .checked(combo.key.is_none())
                            .disabled(combo.mods.is_empty())
                            .on_click(pick(None)),
                    )
                    .separator();
                for &(group, keys) in catalog::PICKER {
                    let pick = pick.clone();
                    menu = menu.submenu(group, window, cx, move |mut menu, window, _| {
                        for &key in keys {
                            let label = catalog::key_label(key);
                            let item = match catalog::key_note(key) {
                                Some(note) => PopupMenuItem::element({
                                    let label = label.clone();
                                    move |_, _| {
                                        div()
                                            .flex()
                                            .gap_4()
                                            .justify_between()
                                            .child(label.clone())
                                            .child(div().text_color(ui::muted()).child(note))
                                    }
                                })
                                .accessibility_label(format!("{label}, {note}")),
                                None => PopupMenuItem::new(label),
                            };
                            menu = menu.item(
                                item.checked(combo.key == Some(key))
                                    .on_click(pick(Some(key))),
                            );
                        }
                        // gpui-component otherwise caps a long menu at half the window.
                        menu.max_h(window.viewport_size().height - px(24.))
                    });
                }
                menu
            });
        ui::field(
            "Key",
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .children(catalog::MODIFIERS.into_iter().map(|m| {
                            let on = combo.mods.contains(m);
                            let name = catalog::modifier_name(m);
                            ui::chip(name, catalog::modifier_label(m), on)
                                .aria_label(name)
                                .h(px(32.))
                                .min_w(px(32.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_sm()
                                .when(cfg!(target_os = "macos"), |d| {
                                    d.tooltip(move |window, cx| {
                                        Tooltip::new(name).build(window, cx)
                                    })
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let mut next = combo;
                                    next.mods.set(m, !on);
                                    if next.key.is_some() || !next.mods.is_empty() {
                                        this.set_combo(slot, target, next, cx);
                                    }
                                }))
                        })),
                )
                .child(key_menu)
                .child(
                    ui::button("record", if recording { "Press keys…" } else { "Record" })
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .text_sm()
                        .when(recording, |d| {
                            d.border_color(ui::accent()).text_color(ui::accent())
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if recording {
                                this.recording = None;
                                cx.notify();
                            } else {
                                this.start_recording(slot, target, window, cx);
                            }
                        })),
                )
                .when(recording, |d| d.child(ui::label("Esc to cancel"))),
        )
    }

    fn macro_editor(&self, slot: Slot, steps: &[Step], cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self
            .editor(slot)
            .macro_step
            .min(steps.len().saturating_sub(1));
        let count = steps.len();
        let step_label = |step: &Step| match step {
            Step::Key { key } => ("Key", catalog::combo_label(*key)),
            Step::Text { text } => ("Text", format!("\"{text}\"")),
            Step::Delay { ms } => ("Delay", format!("{ms} ms")),
        };
        let add =
            |id: &'static str, label: &'static str, step: fn() -> Step, cx: &mut Context<Self>| {
                ui::button(id, label).on_click(cx.listener(move |this, _, _, cx| {
                    let mut len = 0;
                    this.edit_action(slot, cx, |a| {
                        if let Action::Macro { steps } = a {
                            steps.push(step());
                            len = steps.len();
                        }
                    });
                    this.editor_mut(slot).macro_step = len.saturating_sub(1);
                    cx.notify();
                }))
            };
        let editor = steps.get(selected).map(|step| match step {
            Step::Key { key } => self
                .key_editor(slot, *key, Recording::MacroStep(selected), cx)
                .into_any_element(),
            Step::Text { .. } => Input::new(&self.editor(slot).text).into_any_element(),
            Step::Delay { .. } => self
                .slider_field(
                    format!(
                        "Delay {} ms",
                        self.slider_value(&self.editor(slot).delay, cx)
                    ),
                    &self.editor(slot).delay.clone(),
                )
                .into_any_element(),
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(steps.iter().enumerate().map(|(i, step)| {
                        let (kind, value) = step_label(step);
                        let on = i == selected;
                        div()
                            .id(("step", i))
                            .role(Role::Button)
                            .aria_label(format!("Step {}: {kind} {value}", i + 1))
                            .aria_selected(on)
                            .flex()
                            .items_center()
                            .gap_3()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .cursor_pointer()
                            .bg(ui::inset())
                            .border_1()
                            .border_color(if on {
                                ui::accent()
                            } else {
                                rgb(0x3c2a33).into()
                            })
                            .child(ui::label(format!("{}", i + 1)).w(px(16.)))
                            .child(ui::label(kind).w(px(52.)))
                            .child(ui::mono(value).flex_1())
                            .child(self.move_step(slot, i, -1, i > 0, cx))
                            .child(self.move_step(slot, i, 1, i + 1 < count, cx))
                            .child(
                                div()
                                    .id(("remove-step", i))
                                    .role(Role::Button)
                                    .aria_label(format!("Remove step {}", i + 1))
                                    .px_2()
                                    .text_color(ui::muted())
                                    .hover(|d| d.text_color(ui::bad()))
                                    .child("Remove")
                                    .text_xs()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.edit_action(slot, cx, |a| {
                                            if let Action::Macro { steps } = a
                                                && i < steps.len()
                                            {
                                                steps.remove(i);
                                            }
                                        });
                                        let editor = this.editor_mut(slot);
                                        editor.macro_step =
                                            editor.macro_step.min(i.saturating_sub(1));
                                    })),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.editor_mut(slot).macro_step = i;
                                this.recording = None;
                                cx.notify();
                            }))
                    })),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(add(
                        "add-key",
                        "Add Key",
                        || Step::Key {
                            key: KeyCombo::key(Key::Return),
                        },
                        cx,
                    ))
                    .child(add(
                        "add-text",
                        "Add Text",
                        || Step::Text {
                            text: String::new(),
                        },
                        cx,
                    ))
                    .child(add(
                        "add-delay",
                        "Add Delay",
                        || Step::Delay { ms: 100 },
                        cx,
                    )),
            )
            .when_some(editor, |d, e| {
                d.child(div().p_4().rounded_lg().bg(rgb(0x1f141b)).child(e))
            })
    }

    /// A button moving macro step `i` up (`-1`) or down (`1`).
    fn move_step(
        &self,
        slot: Slot,
        i: usize,
        by: isize,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(("move-step", i * 2 + usize::from(by > 0)))
            .role(Role::Button)
            .aria_label(format!(
                "Move step {} {}",
                i + 1,
                if by < 0 { "up" } else { "down" }
            ))
            .px_1p5()
            .rounded_sm()
            .text_xs()
            .when(enabled, |d| {
                d.cursor_pointer()
                    .text_color(ui::muted())
                    .hover(|d| d.text_color(ui::text()).bg(rgb(0x4a3640)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        let to = i.saturating_add_signed(by);
                        this.edit_action(slot, cx, |a| {
                            if let Action::Macro { steps } = a
                                && to < steps.len()
                            {
                                steps.swap(i, to);
                            }
                        });
                        this.editor_mut(slot).macro_step = to;
                        this.recording = None;
                    }))
            })
            .when(!enabled, |d| d.text_color(rgb(0x5c4650)))
            .child(if by < 0 { "↑" } else { "↓" })
    }

    fn choose_open_target(&mut self, slot: Slot, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let target = path.to_string_lossy().into_owned();
                let _ = this.update(cx, |this, cx| {
                    this.edit_action(slot, cx, |a| {
                        if let Action::Open { target: t } = a {
                            *t = target;
                        }
                    });
                    this.resync();
                });
            }
        })
        .detach();
    }
}

/// Names joined for a sentence: "A", "A or B", "A, B or C".
fn or_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}
