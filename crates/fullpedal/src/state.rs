//! What the menu bar and the settings window show, kept in one place.

use fullpedal_core::config::Config;
use fullpedal_core::device::{Info, Model, PEDALS};
use fullpedal_core::engine::{Handle, Input, Status};
use gpui_kit::*;

pub struct AppState {
    pub config: Config,
    pub problem: Option<String>,
    /// The connected pedal.
    pub info: Option<Info>,
    /// The sensitivity the pedal has saved, when every pedal shares one.
    pub sensitivity: Option<u8>,
    pub down: [bool; PEDALS],
    pub paused: bool,
    pub profile: String,
    /// The user hasn't allowed sending input.
    pub input_denied: bool,
    /// A pedal is plugged in that the user may not open.
    pub pedal_denied: bool,
    pub updates: crate::update::Updates,
    engine: Handle,
}

/// The app's one `AppState`.
pub struct Shared(pub Entity<AppState>);

impl Global for Shared {}

impl AppState {
    pub fn init(config: Config, problem: Option<String>, engine: Handle, cx: &mut App) {
        let profile = config.default_profile().name.clone();
        let state = cx.new(|_| Self {
            config,
            problem,
            info: None,
            sensitivity: None,
            down: [false; PEDALS],
            paused: false,
            profile,
            input_denied: false,
            pedal_denied: false,
            updates: crate::update::Updates::default(),
            engine,
        });
        cx.set_global(Shared(state));
    }

    pub fn entity(cx: &App) -> Entity<AppState> {
        cx.global::<Shared>().0.clone()
    }

    pub fn needs_access(&self) -> bool {
        self.input_denied || self.pedal_denied
    }

    /// The connected pedal's model.
    pub fn model(&self) -> Option<Model> {
        self.info.as_ref().map(|info| info.model)
    }

    /// Which pedals to show: the connected pedal's, or three when there's none.
    pub fn slots(&self) -> &'static [usize] {
        self.model()
            .map_or(&[0, 1, 2], |m| m.slots(&self.config.device))
    }

    pub fn status(&mut self, status: Status, cx: &mut Context<Self>) {
        match status {
            Status::Connected(info) => self.info = Some(info),
            Status::Disconnected => {
                self.info = None;
                self.sensitivity = None;
                self.down = [false; PEDALS];
            }
            Status::Denied(denied) => self.pedal_denied = denied,
            Status::Down(down) => self.down = down,
            Status::Paused(paused) => self.paused = paused,
            Status::Profile(name) => self.profile = name,
            Status::Sensitivity(level) => self.sensitivity = level,
        }
        cx.notify();
    }

    /// Changes the config, saves it and hands it to the engine.
    pub fn edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Config)) {
        let before = self.config.clone();
        f(&mut self.config);
        if self.config == before {
            return;
        }
        if let Err(e) = self.config.save() {
            eprintln!("fullpedal: saving the config: {e:#}");
            self.problem = Some(format!("Couldn't save settings: {e}"));
        } else {
            self.problem = None;
        }
        self.engine
            .send(Input::Config(Box::new(self.config.clone())));
        cx.notify();
    }

    pub fn toggle_pause(&self) {
        self.engine.send(Input::TogglePause);
    }
}
