//! Turns pedal presses into actions. Runs on its own thread, asleep until input arrives or a
//! timer (gesture, repeat, scroll) is due.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::config::{Action, Color, Config, Direction, MouseButton, Step};
use crate::device::{self, Device, Info, Model, PEDALS, Thresholds};
use crate::keys::KeyCombo;
use crate::output;

const SCROLL_TICK: Duration = Duration::from_millis(16);

/// Sent to the engine from other threads.
#[derive(Debug)]
pub enum Input {
    Connected(Info),
    Disconnected,
    /// Whether a pedal is plugged in that this user may not open.
    Denied(bool),
    Pedals([bool; PEDALS]),
    Config(Box<Config>),
    /// The bundle identifier of the app that came to the front.
    FrontApp(String),
    TogglePause,
    /// The sensitivity the pedal has saved, when every pedal shares one.
    Sensitivity(Option<u8>),
}

/// Reported by the engine as things change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Connected(Info),
    Disconnected,
    /// Whether a pedal is plugged in that this user may not open.
    Denied(bool),
    Down([bool; PEDALS]),
    Paused(bool),
    /// The name of the profile now in use.
    Profile(String),
    /// The sensitivity the pedal has saved, when every pedal shares one.
    Sensitivity(Option<u8>),
}

#[derive(Clone)]
pub struct Handle(Sender<Input>);

impl Handle {
    pub fn send(&self, input: Input) {
        let _ = self.0.send(input);
    }
}

/// Starts the engine and the pedal reader. `on_status` runs on the engine thread.
pub fn start(config: Config, on_status: impl FnMut(Status) + Send + 'static) -> Handle {
    let (tx, rx) = mpsc::channel();
    let (device_tx, device_rx) = mpsc::channel();
    let to_engine = tx.clone();
    std::thread::Builder::new()
        .name("device".into())
        .spawn(move || write_device(&device_rx, &to_engine))
        .expect("failed to start the device thread");
    std::thread::Builder::new()
        .name("engine".into())
        .spawn(move || Engine::new(config, on_status, device_tx).run(&rx))
        .expect("failed to start the engine thread");
    let reader = tx.clone();
    std::thread::Builder::new()
        .name("pedal".into())
        .spawn(move || device::watch(&mut Forward(reader)))
        .expect("failed to start the pedal thread");
    Handle(tx)
}

/// Passes pedal events from the reader thread to the engine.
struct Forward(Sender<Input>);

impl device::Handler for Forward {
    fn connected(&mut self, device: &Device) {
        let _ = self.0.send(Input::Connected(device.info()));
    }

    fn pedals(&mut self, down: [bool; PEDALS]) {
        let _ = self.0.send(Input::Pedals(down));
    }

    fn disconnected(&mut self) {
        let _ = self.0.send(Input::Disconnected);
    }

    fn denied(&mut self, denied: bool) {
        let _ = self.0.send(Input::Denied(denied));
    }
}

/// Settings for the pedal itself, which it saves to flash. They run on their own thread, and
/// a setting is written only when the pedal doesn't already have it.
#[derive(Debug)]
enum DeviceCommand {
    Open,
    Close,
    Led(Color),
    /// Unset keeps the pedal's own setting.
    Sensitivity(Option<u8>),
    /// Reads the sensitivity again, which the pedal can lose when a magnet reads reversed.
    Check,
}

/// How long the light's colour has to stay put before it's written, so dragging through
/// colours writes once.
const LIGHT_SETTLE: Duration = Duration::from_millis(500);

fn write_device(rx: &Receiver<DeviceCommand>, engine: &Sender<Input>) {
    let mut device: Option<Device> = None;
    let mut serial = String::new();
    let mut saved: Option<Thresholds> = None;
    // Written since the pedal was last read, so a pedal that reports something else isn't
    // written again on every change.
    let mut level_written: Option<u8> = None;
    let mut want_led: Option<Color> = None;
    let mut led_due: Option<Instant> = None;
    let mut want_level: Option<u8> = None;
    let mut lights = Lights::load();
    let report = |saved: Option<Thresholds>| {
        let _ = engine.send(Input::Sensitivity(saved.and_then(|t| t.level())));
    };
    loop {
        let first = match led_due {
            Some(due) => match rx.recv_timeout(due.saturating_duration_since(Instant::now())) {
                Ok(command) => Some(command),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(command) => Some(command),
                Err(_) => return,
            },
        };
        let mut check = false;
        for command in first.into_iter().chain(rx.try_iter()) {
            match command {
                DeviceCommand::Open => {
                    device = Device::open()
                        .inspect_err(|e| eprintln!("fullpedal: {e:#}"))
                        .ok();
                    serial = device
                        .as_ref()
                        .and_then(|d| d.info().serial)
                        .unwrap_or_default();
                    led_due = Some(Instant::now());
                    check = true;
                }
                DeviceCommand::Close => {
                    device = None;
                    saved = None;
                }
                DeviceCommand::Led(c) => {
                    if want_led != Some(c) {
                        want_led = Some(c);
                        led_due = Some(Instant::now() + LIGHT_SETTLE);
                    }
                }
                DeviceCommand::Sensitivity(level) => want_level = level,
                DeviceCommand::Check => check = true,
            }
        }
        let Some(device) = &device else {
            led_due = None;
            continue;
        };
        if check && device.model().has_sensitivity() {
            saved = device.thresholds();
            level_written = None;
            report(saved);
        }
        if let Some(level) = want_level
            && device.model().has_sensitivity()
            && level_written != Some(level)
            && !saved.is_some_and(|t| t.is(level))
        {
            match device.set_sensitivity(level) {
                Ok(()) => level_written = Some(level),
                Err(e) => eprintln!("fullpedal: {e:#}"),
            }
            saved = device.thresholds();
            report(saved);
        }
        if led_due.is_some_and(|due| due > Instant::now()) {
            continue;
        }
        led_due = None;
        if let Some(color) = want_led
            && device.model().has_light()
            && lights.shown.get(&serial) != Some(&color)
        {
            match device.set_led(color) {
                Ok(()) => {
                    lights.shown.insert(serial.clone(), color);
                    lights.save();
                }
                Err(e) => eprintln!("fullpedal: {e:#}"),
            }
        }
    }
}

/// The colour last written to each pedal, by serial number. A pedal's light can't be read
/// back, and every write wears its flash.
#[derive(Default, Deserialize, Serialize)]
struct Lights {
    #[serde(default)]
    shown: BTreeMap<String, Color>,
}

impl Lights {
    fn path() -> PathBuf {
        Config::path().with_file_name("lights.toml")
    }

    fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self) {
        let result = toml::to_string(self)
            .map_err(anyhow::Error::from)
            .and_then(|text| Ok(std::fs::write(Self::path(), text)?));
        if let Err(e) = result {
            eprintln!("fullpedal: saving {}: {e:#}", Self::path().display());
        }
    }
}

/// Something a pedal started that stops when the pedal comes up.
#[derive(Debug)]
enum Active {
    Key(KeyCombo),
    Mouse(MouseButton),
    Repeat {
        key: KeyCombo,
        next: Instant,
        every: Duration,
    },
    Scroll {
        direction: Direction,
        speed: u8,
        accelerate: bool,
        since: Instant,
        next: Instant,
    },
    Layer,
}

/// The actions a pressed pedal can still choose between, fixed when it went down.
#[derive(Clone, Debug)]
struct Armed {
    tap: Action,
    double_tap: Option<Action>,
    long_press: Option<Action>,
    long_press_after: Duration,
    double_tap_within: Duration,
}

impl Armed {
    fn plain(tap: Action) -> Self {
        Self {
            tap,
            double_tap: None,
            long_press: None,
            long_press_after: Duration::ZERO,
            double_tap_within: Duration::ZERO,
        }
    }
}

#[derive(Debug, Default)]
enum Gesture {
    #[default]
    Idle,
    /// Down, not yet long enough for a long press.
    Down {
        armed: Armed,
        long_at: Option<Instant>,
    },
    /// The pressed action runs until the pedal comes up.
    Holding,
}

#[derive(Debug, Default)]
struct PedalState {
    active: Vec<Active>,
    /// A toggle's key, down until the next press.
    latched: Option<KeyCombo>,
    gesture: Gesture,
    /// A tap waiting out the double-tap window, fired at the deadline.
    pending_tap: Option<(Instant, Armed)>,
}

struct Engine<F> {
    config: Config,
    on_status: F,
    paused: bool,
    front_app: Option<String>,
    /// A profile picked with a Switch Profile action, until the front app changes.
    chosen_profile: Option<usize>,
    reported_profile: Option<usize>,
    /// As the pedal reports them, before the user's settings rearrange them.
    reported: [bool; PEDALS],
    down: [bool; PEDALS],
    pedals: [PedalState; PEDALS],
    /// The connected pedal's model.
    model: Option<Model>,
    device: Sender<DeviceCommand>,
    /// Pedals not yet let go since the pedal connected, after which its sensitivity is checked.
    unchecked: [bool; PEDALS],
}

impl<F: FnMut(Status)> Engine<F> {
    fn new(config: Config, on_status: F, device: Sender<DeviceCommand>) -> Self {
        Self {
            config,
            on_status,
            paused: false,
            front_app: None,
            chosen_profile: None,
            reported_profile: None,
            reported: [false; PEDALS],
            down: [false; PEDALS],
            pedals: Default::default(),
            model: None,
            device,
            unchecked: [false; PEDALS],
        }
    }

    fn run(mut self, rx: &Receiver<Input>) {
        self.report_profile();
        loop {
            let input = match self.next_deadline() {
                Some(at) => match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                    Ok(input) => Some(input),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match rx.recv() {
                    Ok(input) => Some(input),
                    Err(_) => return,
                },
            };
            if let Some(input) = input {
                self.handle(input);
            }
            self.tick(Instant::now());
        }
    }

    fn handle(&mut self, input: Input) {
        match input {
            Input::Connected(info) => {
                eprintln!(
                    "fullpedal: {} connected, firmware {:?}",
                    info.model.name(),
                    info.firmware
                );
                self.model = Some(info.model);
                if info.model.has_light() || info.model.has_sensitivity() {
                    let _ = self.device.send(DeviceCommand::Open);
                }
                self.unchecked = [info.model.has_sensitivity(); PEDALS];
                self.apply_device();
                (self.on_status)(Status::Connected(info));
            }
            Input::Disconnected => {
                eprintln!("fullpedal: pedal disconnected");
                self.release_all();
                self.model = None;
                let _ = self.device.send(DeviceCommand::Close);
                self.reported = [false; PEDALS];
                self.down = [false; PEDALS];
                (self.on_status)(Status::Disconnected);
            }
            Input::Denied(denied) => (self.on_status)(Status::Denied(denied)),
            Input::Pedals(down) => {
                let released =
                    (0..PEDALS).any(|i| self.reported[i] && !down[i] && self.unchecked[i]);
                for i in 0..PEDALS {
                    self.unchecked[i] &= down[i] || !self.reported[i];
                }
                if released {
                    let _ = self.device.send(DeviceCommand::Check);
                }
                self.reported = down;
                self.pedals();
            }
            Input::Config(config) => {
                self.config = *config;
                if self
                    .chosen_profile
                    .is_some_and(|p| p >= self.config.profiles.len())
                {
                    self.chosen_profile = None;
                }
                self.apply_device();
                self.report_profile();
                self.rearrange();
            }
            Input::FrontApp(app) => {
                if self.front_app.as_deref() == Some(app.as_str()) {
                    return;
                }
                self.front_app = Some(app);
                self.chosen_profile = None;
                if self.config.general.release_on_app_switch {
                    self.release_all();
                }
                self.report_profile();
            }
            Input::TogglePause => self.set_paused(!self.paused),
            Input::Sensitivity(level) => (self.on_status)(Status::Sensitivity(level)),
        }
    }

    fn profile_index(&self) -> usize {
        self.chosen_profile
            .or_else(|| {
                self.front_app
                    .as_deref()
                    .and_then(|a| self.config.profile_for_app(a))
            })
            .unwrap_or(0)
    }

    fn report_profile(&mut self) {
        let index = self.profile_index();
        if self.reported_profile != Some(index) {
            self.reported_profile = Some(index);
            let name = self.config.profiles[index].name.clone();
            (self.on_status)(Status::Profile(name));
        }
    }

    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        (self.on_status)(Status::Paused(paused));
    }

    /// Hands the pedal's settings to the device thread, which writes what the pedal lacks.
    fn apply_device(&mut self) {
        let Some(model) = self.model else { return };
        let device = &self.config.device;
        if model.has_sensitivity() {
            let _ = self
                .device
                .send(DeviceCommand::Sensitivity(device.sensitivity));
        }
        if model.has_light() {
            let color = if device.light { device.led } else { Color::OFF };
            let _ = self.device.send(DeviceCommand::Led(color));
        }
    }

    /// Moves held pedals to where the settings now put them. What they were doing stops, and
    /// nothing new starts until they're pressed again.
    fn rearrange(&mut self) {
        let Some(model) = self.model else { return };
        let down = model.arrange(self.reported, &self.config.device);
        if down == self.down {
            return;
        }
        for pedal in 0..PEDALS {
            if down[pedal] != self.down[pedal] {
                self.release(pedal);
                self.pedals[pedal].gesture = Gesture::Idle;
                self.pedals[pedal].pending_tap = None;
            }
        }
        self.down = down;
        (self.on_status)(Status::Down(down));
    }

    /// Acts on whatever changed since the last report.
    fn pedals(&mut self) {
        let Some(model) = self.model else { return };
        let down = model.arrange(self.reported, &self.config.device);
        crate::trace(format_args!("engine got {down:?}"));
        if down == self.down {
            return;
        }
        let now = Instant::now();
        for (pedal, &is_down) in down.iter().enumerate() {
            if is_down != self.down[pedal] {
                self.down[pedal] = is_down;
                if is_down {
                    self.pedal_down(pedal, now);
                } else {
                    self.pedal_up(pedal, now);
                }
            }
        }
        crate::trace(format_args!("engine reported {down:?}"));
        (self.on_status)(Status::Down(down));
    }

    /// What `pedal` would do if pressed now.
    fn arm(&self, pedal: usize) -> Armed {
        let layer = (0..PEDALS).any(|p| {
            p != pedal
                && self.pedals[p]
                    .active
                    .iter()
                    .any(|a| matches!(a, Active::Layer))
        });
        let config = &self.config;
        let mut binding = config.profiles[self.profile_index()].pedals.get(pedal);
        if layer {
            let action = binding.layer.as_ref().unwrap_or(&Action::Inherit);
            return Armed::plain(config.resolve(pedal, action, true).clone());
        }
        if binding.action == Action::Inherit {
            binding = config.default_profile().pedals.get(pedal);
        }
        let tap = config.resolve(pedal, &binding.action, false).clone();
        match &binding.gestures {
            Some(g) => Armed {
                tap,
                double_tap: g.double_tap.clone(),
                long_press: g.long_press.clone(),
                long_press_after: Duration::from_millis(g.long_press_ms.into()),
                double_tap_within: Duration::from_millis(g.double_tap_ms.into()),
            },
            None => Armed::plain(tap),
        }
    }

    fn pedal_down(&mut self, pedal: usize, now: Instant) {
        if let Some((_, armed)) = self.pedals[pedal].pending_tap.take() {
            if let Some(double) = armed.double_tap {
                self.pedals[pedal].gesture = Gesture::Holding;
                self.press(pedal, &double, now);
                return;
            }
            self.momentary(pedal, &armed.tap, now);
        }
        let armed = self.arm(pedal);
        if armed.double_tap.is_none() && armed.long_press.is_none() {
            self.pedals[pedal].gesture = Gesture::Holding;
            self.press(pedal, &armed.tap, now);
        } else {
            let long_at = armed
                .long_press
                .as_ref()
                .map(|_| now + armed.long_press_after);
            self.pedals[pedal].gesture = Gesture::Down { armed, long_at };
        }
    }

    fn pedal_up(&mut self, pedal: usize, now: Instant) {
        match std::mem::take(&mut self.pedals[pedal].gesture) {
            Gesture::Down { armed, .. } => {
                if armed.double_tap.is_some() {
                    let at = now + armed.double_tap_within;
                    self.pedals[pedal].pending_tap = Some((at, armed));
                } else {
                    self.momentary(pedal, &armed.tap, now);
                }
            }
            Gesture::Holding | Gesture::Idle => self.release(pedal),
        }
    }

    /// Runs an action as a quick press and release.
    fn momentary(&mut self, pedal: usize, action: &Action, now: Instant) {
        self.press(pedal, action, now);
        self.release(pedal);
    }

    fn press(&mut self, pedal: usize, action: &Action, now: Instant) {
        if self.paused && *action != Action::Pause {
            return;
        }
        let state = &mut self.pedals[pedal];
        match action {
            Action::Hold { key } => {
                output::key(*key, true);
                state.active.push(Active::Key(*key));
            }
            Action::Tap { key } => output::tap(*key),
            Action::Toggle { key } => {
                if let Some(latched) = state.latched.take() {
                    output::key(latched, false);
                } else {
                    output::key(*key, true);
                    state.latched = Some(*key);
                }
            }
            Action::Repeat {
                key,
                delay_ms,
                per_second,
            } => {
                output::tap(*key);
                state.active.push(Active::Repeat {
                    key: *key,
                    next: now + Duration::from_millis((*delay_ms).into()),
                    every: Duration::from_secs(1) / (*per_second).max(1),
                });
            }
            Action::Mouse { button, hold } => {
                if *hold {
                    output::mouse(*button, true);
                    state.active.push(Active::Mouse(*button));
                } else {
                    output::click(*button);
                }
            }
            Action::Scroll {
                direction,
                speed,
                accelerate,
            } => {
                output::scroll(*direction, scroll_step(*speed, Duration::ZERO, false));
                state.active.push(Active::Scroll {
                    direction: *direction,
                    speed: *speed,
                    accelerate: *accelerate,
                    since: now,
                    next: now + SCROLL_TICK,
                });
            }
            Action::Media { key } => output::media(*key),
            Action::Text { text, paste } => {
                if *paste {
                    output::paste(text);
                } else {
                    output::text(text);
                }
            }
            Action::Macro { steps } => {
                let steps = steps.clone();
                std::thread::spawn(move || run_macro(&steps));
            }
            Action::Open { target } => output::open(target),
            Action::Shell { command } => output::shell(command),
            Action::Layer => state.active.push(Active::Layer),
            Action::Profile { name } => {
                let next = name
                    .as_ref()
                    .and_then(|name| self.config.profiles.iter().position(|p| &p.name == name));
                if let Some(next) = next {
                    self.chosen_profile = Some(next);
                    self.report_profile();
                }
            }
            Action::Pause => self.set_paused(!self.paused),
            Action::Inherit | Action::None | Action::Unknown(_) => {}
        }
    }

    fn release(&mut self, pedal: usize) {
        for active in self.pedals[pedal].active.drain(..) {
            match active {
                Active::Key(key) => output::key(key, false),
                Active::Mouse(button) => output::mouse(button, false),
                Active::Repeat { .. } | Active::Scroll { .. } | Active::Layer => {}
            }
        }
    }

    fn release_all(&mut self) {
        for pedal in 0..PEDALS {
            self.release(pedal);
            let state = &mut self.pedals[pedal];
            state.pending_tap = None;
            state.gesture = Gesture::Idle;
            if let Some(latched) = state.latched.take() {
                output::key(latched, false);
            }
        }
    }

    fn next_deadline(&self) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut consider = |at: Instant| next = Some(next.map_or(at, |n| n.min(at)));
        for state in &self.pedals {
            if let Some((at, _)) = &state.pending_tap {
                consider(*at);
            }
            if let Gesture::Down {
                long_at: Some(at), ..
            } = &state.gesture
            {
                consider(*at);
            }
            for active in &state.active {
                if let Active::Repeat { next, .. } | Active::Scroll { next, .. } = active {
                    consider(*next);
                }
            }
        }
        next
    }

    fn tick(&mut self, now: Instant) {
        for pedal in 0..PEDALS {
            if self.pedals[pedal]
                .pending_tap
                .as_ref()
                .is_some_and(|(at, _)| *at <= now)
                && let Some((_, armed)) = self.pedals[pedal].pending_tap.take()
            {
                self.momentary(pedal, &armed.tap, now);
            }
            let long_due = matches!(
                self.pedals[pedal].gesture,
                Gesture::Down { long_at: Some(at), .. } if at <= now
            );
            if long_due
                && let Gesture::Down { armed, .. } =
                    std::mem::replace(&mut self.pedals[pedal].gesture, Gesture::Holding)
                && let Some(long) = armed.long_press
            {
                self.press(pedal, &long, now);
            }
            for active in &mut self.pedals[pedal].active {
                match active {
                    Active::Repeat { key, next, every } if *next <= now => {
                        output::tap(*key);
                        *next += *every;
                    }
                    Active::Scroll {
                        direction,
                        speed,
                        accelerate,
                        since,
                        next,
                    } if *next <= now => {
                        let held = now.duration_since(*since);
                        output::scroll(*direction, scroll_step(*speed, held, *accelerate));
                        *next += SCROLL_TICK;
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Pixels per scroll tick: speed 1 to 10, sped up the longer it's held when `accelerate`.
fn scroll_step(speed: u8, held: Duration, accelerate: bool) -> f64 {
    let base = f64::from(speed.clamp(1, 10)) * 1.5;
    if accelerate {
        base * (1. + held.as_secs_f64() * 1.5).min(6.)
    } else {
        base
    }
}

fn run_macro(steps: &[Step]) {
    for step in steps {
        match step {
            Step::Key { key } => output::tap(*key),
            Step::Text { text } => output::text(text),
            Step::Delay { ms } => std::thread::sleep(Duration::from_millis((*ms).into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::{Engine, Input};
    use crate::config::{Action, Config};
    use crate::device::{Info, Model};

    #[test]
    fn rearranging_a_held_pedal_starts_nothing() {
        let mut config = Config::default();
        let pedals = &mut config.profiles[0].pedals;
        pedals.left.action = Action::Layer;
        pedals.right.action = Action::Layer;
        let (device, _commands) = mpsc::channel();
        let mut engine = Engine::new(config.clone(), |_| {}, device);
        engine.handle(Input::Connected(Info {
            model: Model::OlympusThreePedal,
            firmware: None,
            bootloader: None,
            serial: None,
        }));
        let left = [true, false, false, false];
        engine.handle(Input::Pedals(left));
        assert_eq!(engine.pedals[0].active.len(), 1);

        config.device.swap_left_right = true;
        engine.handle(Input::Config(Box::new(config)));
        assert_eq!(engine.down, [false, false, true, false]);
        assert!(engine.pedals.iter().all(|p| p.active.is_empty()));

        engine.handle(Input::Pedals([false; 4]));
        engine.handle(Input::Pedals(left));
        assert_eq!(engine.pedals[2].active.len(), 1);
    }
}
