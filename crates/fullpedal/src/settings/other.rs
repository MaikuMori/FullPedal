//! The Profiles, Device and General panes.

use fullpedal_core::config::{self, Action, Profile};
use fullpedal_core::device::{Model, PEDALS};
use gpui_kit::component::color_picker::ColorPicker;
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::catalog;
use super::pedals::NAMES;
use super::ui;
use super::{Pane, SettingsView};
use crate::platform;

/// Elgato's default, near the factory setting.
pub(super) const DEFAULT_SENSITIVITY: u8 = 20;

/// Lights up the name of each pedal while it's down.
fn try_it(slots: &[usize], down: [bool; PEDALS]) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(ui::label("Try it"))
        .children(slots.iter().map(|&i| {
            let down = down[i];
            div()
                .px_2p5()
                .py_0p5()
                .rounded_full()
                .text_xs()
                .border_1()
                .when(down, |d| {
                    d.bg(ui::accent())
                        .border_color(ui::accent())
                        .text_color(ui::on_accent())
                })
                .when(!down, |d| d.border_color(ui::control_border()))
                .child(NAMES[i])
        }))
}

impl SettingsView {
    pub(super) fn profiles_pane(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.config(cx).clone();
        let slots = self.state.read(cx).slots();
        if self.profile >= config.profiles.len() {
            self.profile = 0;
        }
        let names: Vec<String> = config.profiles.iter().map(|p| p.name.clone()).collect();
        for p in &config.profiles {
            for app in &p.apps {
                if !self.app_names.contains_key(app) {
                    let name = platform::app_name(app).unwrap_or_else(|| app.clone());
                    self.app_names.insert(app.clone(), name);
                }
            }
        }
        let selected = &config.profiles[self.profile];
        let rows = config.profiles.iter().enumerate().map(|(i, p)| {
            let on = i == self.profile;
            let bindings = slots
                .iter()
                .copied()
                .map(|pedal| {
                    let action = &p.pedals.get(pedal).action;
                    catalog::summary(config.resolve(pedal, action, false), &names)
                })
                .collect::<Vec<_>>()
                .join(", ");
            let when = if i == 0 {
                "Every other app".to_string()
            } else if p.apps.is_empty() {
                "When a pedal switches to it".to_string()
            } else {
                apps_label(&p.apps, &self.app_names)
            };
            div()
                .id(("profile-row", i))
                .role(Role::Button)
                .aria_label(p.name.clone())
                .aria_description(when.clone())
                .aria_selected(on)
                .flex()
                .items_center()
                .gap_4()
                .pl_2()
                .pr_3()
                .py_2p5()
                .rounded_lg()
                .cursor_pointer()
                .when(on, |d| d.bg(rgb(0x4a3640)))
                .when(!on, |d| d.hover(|d| d.bg(rgb(0x2e1f27))))
                .child(
                    div()
                        .w(px(3.))
                        .h(px(30.))
                        .rounded_full()
                        .when(on, |d| d.bg(ui::accent())),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .w(px(200.))
                        .flex_none()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(p.name.clone()),
                        )
                        .child(ui::label(when)),
                )
                .child(
                    ui::mono(bindings)
                        .flex_1()
                        .min_w_0()
                        .text_size(px(11.))
                        .text_color(rgb(0xddd3cf)),
                )
                .child(
                    ui::button(("edit-profile", i), "Edit Pedals")
                        .flex_none()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.select_profile(i, cx);
                            this.pane = Pane::Pedals;
                        })),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.select_profile(i, cx)))
        });
        let deletable = self.profile != 0;
        let default = names[0].clone();
        let switches_here =
            |a: &Action| matches!(a, Action::Profile { name: Some(n) } if *n == selected.name);
        let switched_by_pedal = config.profiles.iter().any(|p| {
            (0..PEDALS).map(|i| p.pedals.get(i)).any(|b| {
                let mut actions = vec![&b.action];
                actions.extend(&b.layer);
                if let Some(g) = &b.gestures {
                    actions.extend(&g.double_tap);
                    actions.extend(&g.long_press);
                }
                actions.into_iter().any(switches_here)
            })
        });
        let mut delete_prompt = format!("Delete {}?", selected.name);
        if !selected.apps.is_empty() {
            delete_prompt.push_str(" Its apps go back to ");
            delete_prompt.push_str(&default);
            delete_prompt.push('.');
        }
        if switched_by_pedal {
            delete_prompt += " Pedals that switch to it will do nothing.";
        }
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(ui::h1("Profiles"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .p_1()
                    .rounded_xl()
                    .bg(ui::card())
                    .border_1()
                    .border_color(ui::border())
                    .children(rows),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        ui::primary_button("add-profile", "Add Profile")
                            .on_click(cx.listener(|this, _, _, cx| this.add_profile(cx))),
                    )
                    .child(
                        ui::button("duplicate-profile", "Duplicate").on_click(cx.listener(
                            |this, _, _, cx| {
                                let index = this.profile;
                                let mut new_index = 0;
                                this.edit(cx, |c| {
                                    let mut copy = c.profiles[index].clone();
                                    copy.name = format!("{} copy", copy.name);
                                    if index == 0 {
                                        copy.apps.clear();
                                    }
                                    c.profiles.push(copy);
                                    new_index = c.profiles.len() - 1;
                                });
                                this.select_profile(new_index, cx);
                            },
                        )),
                    ),
            )
            .child(
                ui::section()
                    .child(ui::h2(selected.name.clone()))
                    .child(ui::field(
                        "Name",
                        div().w(px(280.)).child(Input::new(&self.name)),
                    ))
                    .when(deletable, |d| {
                        d.child(ui::field(
                            "Apps",
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .children(selected.apps.iter().enumerate().map(|(i, app)| {
                                    let name = self
                                        .app_names
                                        .get(app)
                                        .cloned()
                                        .unwrap_or_else(|| app.clone());
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .pl_3()
                                        .pr_1()
                                        .py_1()
                                        .rounded_md()
                                        .text_xs()
                                        .bg(ui::control())
                                        .border_1()
                                        .border_color(ui::control_border())
                                        .child(name.clone())
                                        .child(
                                            div()
                                                .id(("remove-app", i))
                                                .role(Role::Button)
                                                .aria_label(format!("Remove {name}"))
                                                .px_1()
                                                .rounded_sm()
                                                .cursor_pointer()
                                                .text_color(ui::muted())
                                                .hover(|d| d.text_color(ui::bad()))
                                                .child("✕")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let index = this.profile;
                                                    this.edit(cx, |c| {
                                                        if let Some(p) = c.profiles.get_mut(index)
                                                            && i < p.apps.len()
                                                        {
                                                            p.apps.remove(i);
                                                        }
                                                    });
                                                })),
                                        )
                                }))
                                .child(
                                    ui::button("add-app", "Add App…")
                                        .on_click(cx.listener(|this, _, _, cx| this.add_app(cx))),
                                ),
                        ))
                        .when_some(self.app_note.clone(), |d, note| d.child(ui::label(note)))
                        .when(!platform::follows_front_app(), |d| {
                            d.child(ui::label(
                                "This desktop doesn't report the app in front, so only a pedal can switch profiles.",
                            ))
                        })
                    })
                    .when(deletable && !self.confirm_delete, |d| {
                        d.child(
                            div().child(
                                ui::button("delete-profile", "Delete Profile…")
                                    .text_color(ui::bad())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_delete = true;
                                        cx.notify();
                                    })),
                            ),
                        )
                    })
                    .when(deletable && self.confirm_delete, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_3()
                                .child(ui::label(delete_prompt))
                                .child(
                                    ui::button("confirm-delete", "Delete Profile")
                                        .text_color(ui::bad())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let index = this.profile;
                                            this.edit(cx, |c| {
                                                if index > 0 && index < c.profiles.len() {
                                                    c.profiles.remove(index);
                                                }
                                            });
                                            this.select_profile(0, cx);
                                        })),
                                )
                                .child(ui::button("cancel-delete", "Cancel").on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.confirm_delete = false;
                                        cx.notify();
                                    },
                                ))),
                        )
                    }),
            )
    }

    /// A circle for the light's hand-picked colour. Clicking it uses that colour and opens the
    /// picker to change it.
    fn custom_color(&self, device: &config::Device, cx: &mut Context<Self>) -> impl IntoElement {
        let custom = device.custom_led;
        let active = custom.is_some_and(|c| c == device.led);
        let icon = match custom {
            Some(c) => Icon::empty()
                .path("circle.svg")
                .with_size(px(22.))
                .text_color(ui::led(c)),
            None => Icon::new(IconName::Plus)
                .with_size(px(14.))
                .text_color(ui::muted()),
        };
        div()
            .id("custom-led")
            .role(Role::Button)
            .aria_label("Use custom colour")
            .aria_selected(active)
            .size(px(26.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .border_2()
            .border_color(if active {
                ui::text()
            } else {
                transparent_black()
            })
            .when(custom.is_none(), |d| {
                d.border_1().border_color(ui::control_border())
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if let Some(c) = custom {
                        this.edit(cx, |config| config.device.led = c);
                    }
                }),
            )
            .child(
                ColorPicker::new(&self.color)
                    .icon(icon)
                    .with_size(px(22.))
                    .accessibility_label("Custom colour"),
            )
    }

    /// Adds a profile with no apps and opens it for editing.
    pub(super) fn add_profile(&mut self, cx: &mut Context<Self>) {
        let mut index = 0;
        self.edit(cx, |c| {
            let name = (2..=c.profiles.len() + 1)
                .map(|n| format!("Profile {n}"))
                .find(|n| c.profiles.iter().all(|p| &p.name != n))
                .unwrap_or_default();
            c.profiles.push(Profile::new(name, None));
            index = c.profiles.len() - 1;
        });
        self.select_profile(index, cx);
        self.pane = Pane::Profiles;
    }

    /// Asks for an app and makes the selected profile follow it, taking it from any other.
    fn add_app(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Add".into()),
        });
        let profile = self.profile;
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(app) = paths.into_iter().next() else {
                return;
            };
            let Some(id) = platform::app_id(&app) else {
                eprintln!("fullpedal: {} isn't an app", app.display());
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let mut moved_from = None;
                this.edit(cx, |c| {
                    for (i, p) in c.profiles.iter_mut().enumerate() {
                        if i != profile && p.apps.contains(&id) {
                            moved_from = Some(p.name.clone());
                        }
                        p.apps.retain(|a| a != &id);
                    }
                    if let Some(p) = c.profiles.get_mut(profile) {
                        p.apps.push(id.clone());
                    }
                });
                this.app_note = moved_from.map(|from| {
                    let name = platform::app_name(&id).unwrap_or(id);
                    format!("Moved {name} here from {from}.")
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn device_pane(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let connected = state.info.is_some();
        let denied = state.pedal_denied;
        let model = state.model();
        let info = state.info.clone();
        let down = state.down;
        let device = state.config.device.clone();
        let custom = device.sensitivity.is_some();
        let sensitivity = self.slider_value(&self.sensitivity, cx);
        let own_setting = match state.sensitivity.filter(|_| !custom) {
            Some(level) => format!("Off keeps the pedal's own setting, now {level}."),
            None => "Off keeps the pedal's own setting.".to_string(),
        };
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(ui::h1("Device"))
            .child(
                ui::section()
                    .id("device-status")
                    .role(Role::Status)
                    .aria_label(match &info {
                        Some(info) => format!("{} connected", info.model.name()),
                        None if denied => crate::tray::DENIED.into(),
                        None => crate::tray::NO_PEDAL.into(),
                    })
                    .flex_row()
                    .items_center()
                    .child(ui::dot(if connected { ui::good() } else { ui::muted() }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .flex_1()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                match &info {
                                    Some(i) => i.model.name(),
                                    None if denied => crate::tray::DENIED,
                                    None => crate::tray::NO_PEDAL,
                                },
                            ))
                            .when_some(model.map(Model::tested), |d, tested| {
                                d.child(ui::label(if tested {
                                    "Connected over USB"
                                } else {
                                    "Connected over USB, experimental support"
                                }))
                            }),
                    )
                    .when_some(info, |d, info| {
                        d.child(
                            div().grid().grid_cols(2).gap_x_3().gap_y_1().children(
                                [
                                    ("Firmware", info.firmware),
                                    ("Bootloader", info.bootloader),
                                    ("Serial", info.serial),
                                ]
                                .into_iter()
                                .filter_map(|(name, value)| value.map(|v| (name, v)))
                                .flat_map(|(name, value)| {
                                    [
                                        ui::label(name).into_any_element(),
                                        ui::mono(value).into_any_element(),
                                    ]
                                }),
                            ),
                        )
                    }),
            )
            .when(model.is_some_and(Model::has_sensitivity), |d| {
                d.child(
                    ui::section()
                        .child(ui::h2("Sensitivity"))
                        .child(ui::switch_row(
                            "custom-sensitivity",
                            "Set sensitivity",
                            Some(own_setting.into()),
                            custom,
                            cx.listener(|this, on: &bool, _, cx| {
                                let value = on.then_some(DEFAULT_SENSITIVITY);
                                this.edit(cx, |c| c.device.sensitivity = value);
                                this.resync();
                            }),
                        ))
                        .when(custom, |d| {
                            d.child(self.slider_field(
                                format!("How far a pedal travels before it counts: {sensitivity}"),
                                &self.sensitivity.clone(),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .child(ui::label("Light touch"))
                                    .child(ui::label("Firm press")),
                            )
                        })
                        .child(try_it(state.slots(), down)),
                )
            })
            .when(model.is_some_and(|m| !m.has_sensitivity()), |d| {
                d.child(
                    ui::section()
                        .child(ui::h2("Pedals"))
                        .when(model == Some(Model::PhilipsThreePedal), |d| {
                            d.child(ui::field(
                                "Model",
                                div().flex().gap_2().children(
                                    [("ACC2320", false), ("ACC2310", true)].map(
                                        |(name, acc2310)| {
                                            ui::chip(name, name, device.acc2310 == acc2310)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.edit(cx, |c| c.device.acc2310 = acc2310);
                                                }))
                                        },
                                    ),
                                ),
                            ))
                        })
                        .when(model.is_some_and(Model::can_swap_left_right), |d| {
                            d.child(ui::switch_row(
                                "swap-left-right",
                                "Swap left and right",
                                None,
                                device.swap_left_right,
                                cx.listener(|this, on: &bool, _, cx| {
                                    let on = *on;
                                    this.edit(cx, |c| c.device.swap_left_right = on);
                                }),
                            ))
                        })
                        .child(try_it(state.slots(), down)),
                )
            })
            .when(model.is_some_and(Model::has_light), |d| {
                d.child(
                    ui::section()
                        .child(ui::switch_row(
                            "light",
                            "Status light",
                            None,
                            device.light,
                            cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.edit(cx, |c| c.device.light = on);
                            }),
                        ))
                        .when(device.light, |d| {
                            d.child(ui::field(
                                "Colour",
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2p5()
                                    .children(ui::SWATCHES.iter().enumerate().map(|(i, c)| {
                                        let c = *c;
                                        ui::swatch(
                                            ("led", i),
                                            ui::SWATCH_NAMES[i],
                                            ui::led(c),
                                            device.led == c,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.edit(cx, |config| config.device.led = c);
                                            }),
                                        )
                                    }))
                                    .child(self.custom_color(&device, cx)),
                            ))
                        }),
                )
            })
    }

    pub(super) fn general_pane(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        // While access is missing, the banner above every pane says so.
        let show_access = platform::ASKS_FOR_ACCESS && !state.needs_access();
        let access = format!("{} access granted", platform::ACCESS);
        let general = state.config.general.clone();
        let login_note = self.login_error.clone().or_else(|| {
            (self.login && platform::login::pending())
                .then(|| "Turn FullPedal on in Login Items to finish.".to_string())
        });
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(ui::h1("General"))
            .when(show_access, |d| {
                d.child(
                    ui::section()
                        .id("access-status")
                        .role(Role::Status)
                        .aria_label(access.clone())
                        .flex_row()
                        .items_center()
                        .child(ui::dot(ui::good()))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .flex_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(access),
                                )
                                .child(ui::label(platform::ACCESS_WHY)),
                        ),
                )
            })
            .child(
                ui::section()
                    .gap_1()
                    .child(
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
                                    .child(div().text_sm().child("Open at login"))
                                    .when_some(login_note, |d, n| d.child(ui::label(n))),
                            )
                            .child(
                                Switch::new("login")
                                    .checked(self.login)
                                    .accessibility_label("Open at login")
                                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                                        this.login_error =
                                            platform::login::set(*on).err().map(|e| {
                                                eprintln!("fullpedal: open at login: {e:#}");
                                                format!("Couldn't change it: {e}")
                                            });
                                        this.login = platform::login::enabled();
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(ui::switch_row(
                        "menu-bar-icon",
                        platform::SHOW_ICON,
                        Some("When hidden, open FullPedal again to get back here.".into()),
                        general.show_menu_bar_icon,
                        cx.listener(|this, on: &bool, _, cx| {
                            let on = *on;
                            this.edit(cx, |c| c.general.show_menu_bar_icon = on);
                        }),
                    ))
                    .child(ui::switch_row(
                        "release-on-switch",
                        "Release held keys when switching apps",
                        None,
                        general.release_on_app_switch,
                        cx.listener(|this, on: &bool, _, cx| {
                            let on = *on;
                            this.edit(cx, |c| c.general.release_on_app_switch = on);
                        }),
                    ))
                    .when(fullpedal_update::enabled(), |d| {
                        d.child(ui::switch_row(
                            "check-for-updates",
                            "Check for updates automatically",
                            None,
                            general.check_for_updates,
                            cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.edit(cx, |c| c.general.check_for_updates = on);
                                if on {
                                    crate::update::check(this.state.clone(), cx);
                                }
                            }),
                        ))
                    }),
            )
    }
}

fn apps_label(apps: &[String], names: &std::collections::HashMap<String, String>) -> String {
    apps.iter()
        .map(|a| names.get(a).cloned().unwrap_or_else(|| a.clone()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Shown above every pane while the app can't send input.
pub(super) fn access_banner() -> impl IntoElement {
    let title = format!("{} access needed", platform::ACCESS);
    div()
        .id("access-banner")
        .role(Role::Alert)
        .aria_label(title.clone())
        .flex()
        .items_center()
        .gap_3()
        .p_4()
        .rounded_xl()
        .bg(rgb(0x3d1f28))
        .border_1()
        .border_color(ui::bad().opacity(0.5))
        .child(
            svg()
                .path("icons/triangle-alert.svg")
                .flex_none()
                .size(px(20.))
                .text_color(ui::bad()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(ui::label(platform::ACCESS_NEEDED)),
        )
        .child(
            ui::primary_button("grant-access", platform::GRANT)
                .on_click(|_, _, _| platform::grant_access()),
        )
}

/// Shown above every pane while something the app tried went wrong.
pub(super) fn problem_banner(problem: String) -> impl IntoElement {
    div()
        .id("problem-banner")
        .role(Role::Alert)
        .aria_label(problem.clone())
        .flex()
        .items_center()
        .gap_3()
        .p_4()
        .rounded_xl()
        .bg(rgb(0x3d1f28))
        .border_1()
        .border_color(ui::bad().opacity(0.5))
        .child(
            svg()
                .path("icons/triangle-alert.svg")
                .flex_none()
                .size(px(20.))
                .text_color(ui::bad()),
        )
        .child(div().flex_1().min_w_0().text_sm().child(problem))
}
