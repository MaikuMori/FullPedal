//! Supported pedals over USB HID. Each model's protocol lives in its own module.
//!
//! Handles open non-exclusively, so settings can be written through a second handle while
//! another one reads.

mod infinity;
mod olympus;
mod philips;
mod stream_deck;

use std::ffi::CStr;
use std::fmt::Write as _;
use std::time::Duration;

use anyhow::Context;
use hidapi::{HidApi, HidDevice, HidResult};

use crate::config::{self, Color};

pub use stream_deck::Thresholds;

/// The most pedals a device has: left, centre, right and top.
pub const PEDALS: usize = 4;

const RETRY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    StreamDeckPedal,
    Infinity,
    PhilipsThreePedal,
    PhilipsFourPedal,
    OlympusThreePedal,
    OlympusFourPedal,
}

impl Model {
    pub const ALL: [Self; 6] = [
        Self::StreamDeckPedal,
        Self::Infinity,
        Self::PhilipsThreePedal,
        Self::PhilipsFourPedal,
        Self::OlympusThreePedal,
        Self::OlympusFourPedal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::StreamDeckPedal => "Elgato Stream Deck Pedal",
            Self::Infinity => "VEC Infinity",
            Self::PhilipsThreePedal => "Philips ACC2310/ACC2320",
            Self::PhilipsFourPedal => "Philips ACC2330",
            Self::OlympusThreePedal => "Olympus RS27/RS28",
            Self::OlympusFourPedal => "Olympus RS31",
        }
    }

    /// USB vendor and product ids.
    pub fn usb_ids(self) -> &'static [(u16, u16)] {
        match self {
            Self::StreamDeckPedal => stream_deck::USB_IDS,
            Self::Infinity => infinity::USB_IDS,
            Self::PhilipsThreePedal => philips::THREE_PEDAL_USB_IDS,
            Self::PhilipsFourPedal => philips::FOUR_PEDAL_USB_IDS,
            Self::OlympusThreePedal => olympus::THREE_PEDAL_USB_IDS,
            Self::OlympusFourPedal => olympus::FOUR_PEDAL_USB_IDS,
        }
    }

    /// Which of the left, centre, right and top pedals it has, by index.
    pub fn slots(self, settings: &config::Device) -> &'static [usize] {
        match self {
            Self::PhilipsFourPedal | Self::OlympusFourPedal => &[0, 1, 2, 3],
            Self::PhilipsThreePedal if settings.acc2310 => &[0, 2, 3],
            _ => &[0, 1, 2],
        }
    }

    /// Whether it has been tried on the hardware, rather than only built from published protocol
    /// details.
    pub fn tested(self) -> bool {
        self == Self::StreamDeckPedal
    }

    pub fn has_light(self) -> bool {
        self == Self::StreamDeckPedal
    }

    pub fn has_sensitivity(self) -> bool {
        self == Self::StreamDeckPedal
    }

    /// Whether units differ in which way round they report left and right.
    pub fn can_swap_left_right(self) -> bool {
        matches!(self, Self::OlympusThreePedal | Self::OlympusFourPedal)
    }

    /// Whether its buttons reach Linux desktops as mouse clicks, unless the udev rules were there
    /// when it was plugged in.
    pub fn clicks(self) -> bool {
        matches!(self, Self::OlympusThreePedal | Self::OlympusFourPedal)
    }

    /// Puts pedals in the order the user's settings give for this model, without any it lacks.
    pub fn arrange(self, down: [bool; PEDALS], settings: &config::Device) -> [bool; PEDALS] {
        let [left, centre, right, top] = down;
        let down = if self == Self::PhilipsThreePedal && settings.acc2310 {
            philips::as_acc2310(down)
        } else if self.can_swap_left_right() && settings.swap_left_right {
            [right, centre, left, top]
        } else {
            down
        };
        let slots = self.slots(settings);
        std::array::from_fn(|i| down[i] && slots.contains(&i))
    }
}

pub struct Device {
    model: Model,
    vendor: u16,
    hid: HidDevice,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub model: Model,
    pub firmware: Option<String>,
    pub bootloader: Option<String>,
    pub serial: Option<String>,
}

impl Device {
    /// Opens the first connected pedal of a supported model.
    pub fn open() -> anyhow::Result<Self> {
        Self::open_with(&mut HidApi::new()?).context("no pedal connected")
    }

    fn open_with(api: &mut HidApi) -> Option<Self> {
        list_devices(api)
            .inspect_err(|e| crate::trace(format_args!("listing HID devices: {e}")))
            .ok()?;
        candidates(&interfaces(api)).find_map(|(model, interface)| {
            let hid = api
                .open_path(interface.path)
                .inspect_err(|e| crate::trace(format_args!("opening {}: {e}", model.name())))
                .ok()?;
            let vendor = interface.id.0;
            Some(Self { model, vendor, hid })
        })
    }

    pub fn model(&self) -> Model {
        self.model
    }

    pub fn info(&self) -> Info {
        match self.model {
            Model::StreamDeckPedal => stream_deck::info(&self.hid),
            model => Info {
                model,
                firmware: None,
                bootloader: None,
                serial: None,
            },
        }
    }

    /// Shows `color`, given in sRGB, on a model with a light.
    pub fn set_led(&self, color: Color) -> anyhow::Result<()> {
        match self.model {
            Model::StreamDeckPedal => stream_deck::set_led(&self.hid, color),
            _ => Ok(()),
        }
    }

    /// Sets how far every pedal travels before it counts as down, 0 to 100, on a model that can.
    pub fn set_sensitivity(&self, level: u8) -> anyhow::Result<()> {
        match self.model {
            Model::StreamDeckPedal => stream_deck::set_sensitivity(&self.hid, level),
            _ => Ok(()),
        }
    }

    /// The sensitivity the pedal has saved, on a model that reports it.
    pub fn thresholds(&self) -> Option<Thresholds> {
        match self.model {
            Model::StreamDeckPedal => stream_deck::thresholds(&self.hid),
            _ => None,
        }
    }

    /// Which pedals an input report says are down, if it's a pedal report.
    fn parse(&self, report: &[u8]) -> Option<[bool; PEDALS]> {
        match self.model {
            Model::StreamDeckPedal => stream_deck::parse(report),
            Model::Infinity => infinity::parse(report),
            Model::PhilipsThreePedal | Model::PhilipsFourPedal => philips::parse(report),
            Model::OlympusThreePedal | Model::OlympusFourPedal => {
                olympus::parse(report, self.vendor)
            }
        }
    }
}

/// Fills `api`'s device list with at least the supported pedals.
fn list_devices(api: &mut HidApi) -> HidResult<()> {
    if !cfg!(windows) {
        return api.refresh_devices();
    }
    // Windows asks each listed device for its strings, so list only the pedals' makers.
    let mut vendors: Vec<_> = Model::ALL
        .iter()
        .flat_map(|m| m.usb_ids())
        .map(|id| id.0)
        .collect();
    vendors.sort_unstable();
    vendors.dedup();
    api.reset_devices()?;
    vendors
        .into_iter()
        .try_for_each(|vendor| api.add_devices(vendor, 0))
}

fn interfaces(api: &HidApi) -> Vec<Interface<'_>> {
    api.device_list()
        .map(|i| Interface {
            id: (i.vendor_id(), i.product_id()),
            usage: (i.usage_page(), i.usage()),
            path: i.path(),
        })
        .collect()
}

/// Whether a pedal in `api`'s device list is one this user may not open. Only Linux can say.
#[cfg(target_os = "linux")]
fn denied(api: &HidApi) -> bool {
    use std::os::unix::ffi::OsStrExt;
    candidates(&interfaces(api)).any(|(_, i)| {
        let path = std::ffi::OsStr::from_bytes(i.path.to_bytes());
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)
    })
}

#[cfg(not(target_os = "linux"))]
fn denied(_: &HidApi) -> bool {
    false
}

/// One usage of a HID interface; an interface with several is listed once for each.
struct Interface<'a> {
    id: (u16, u16),
    usage: (u16, u16),
    path: &'a CStr,
}

impl Interface<'_> {
    /// Whether it's a mouse, keyboard or keypad.
    fn types(&self) -> bool {
        matches!(self.usage, (0x01, 0x02 | 0x06 | 0x07))
    }
}

/// The interfaces that may be a supported pedal, in [`Model::ALL`]'s order. Leaves out keyboards
/// and mice: some pedals can type keys, and those reports mustn't be read as pedals.
fn candidates<'a>(
    interfaces: &'a [Interface<'a>],
) -> impl Iterator<Item = (Model, &'a Interface<'a>)> {
    Model::ALL.into_iter().flat_map(move |model| {
        interfaces
            .iter()
            .filter(move |i| {
                model.usb_ids().contains(&i.id)
                    && !interfaces.iter().any(|o| o.path == i.path && o.types())
            })
            .map(move |i| (model, i))
    })
}

/// Whether each of `masks` is set in `byte`.
fn bits(byte: u8, masks: [u8; PEDALS]) -> [bool; PEDALS] {
    masks.map(|mask| byte & mask != 0)
}

/// udev rules giving the logged-in user every supported pedal and `/dev/uinput`.
pub fn udev_rules() -> String {
    let mut rules = String::from(
        "# FullPedal: pedals and the virtual keyboard, for the logged-in user.\n\
         KERNEL==\"uinput\", SUBSYSTEM==\"misc\", OPTIONS+=\"static_node=uinput\", TAG+=\"uaccess\"\n",
    );
    for model in Model::ALL {
        let _ = writeln!(rules, "# {}", model.name());
        for (vendor, product) in model.usb_ids() {
            let hid = format!("KERNELS==\"*:{vendor:04X}:{product:04X}.*\"");
            let _ = writeln!(rules, "KERNEL==\"hidraw*\", {hid}, TAG+=\"uaccess\"");
            if model.clicks() {
                let _ = writeln!(
                    rules,
                    "SUBSYSTEM==\"input\", KERNEL==\"event*\", {hid}, \
                     ENV{{ID_INPUT_KEY}}!=\"1\", ENV{{LIBINPUT_IGNORE_DEVICE}}=\"1\""
                );
            }
        }
    }
    rules
}

/// Receives pedal events on the thread running [`watch`].
pub trait Handler {
    fn connected(&mut self, device: &Device);
    fn pedals(&mut self, down: [bool; PEDALS]);
    fn disconnected(&mut self);
    /// A pedal is plugged in that this user may not open, or no longer is.
    fn denied(&mut self, denied: bool);
}

/// Connects to a pedal and feeds `handler` forever, reconnecting when it's unplugged.
pub fn watch(handler: &mut impl Handler) -> ! {
    let mut api = loop {
        match HidApi::new() {
            Ok(api) => break api,
            Err(e) => {
                eprintln!("fullpedal: HID unavailable: {e}");
                std::thread::sleep(RETRY);
            }
        }
    };
    // udev grants access a moment after a pedal appears, so one refusal says nothing.
    let (mut refusals, mut reported) = (0u8, false);
    loop {
        let device = Device::open_with(&mut api);
        refusals = if device.is_none() && denied(&api) {
            refusals.saturating_add(1)
        } else {
            0
        };
        if reported != (refusals > 1) {
            reported = !reported;
            handler.denied(reported);
        }
        if let Some(device) = device {
            handler.connected(&device);
            read(&device, handler);
            handler.disconnected();
        }
        std::thread::sleep(RETRY);
    }
}

fn read(device: &Device, handler: &mut impl Handler) {
    let debug = std::env::var_os("FULLPEDAL_DEBUG").is_some();
    let mut buf = [0u8; 64];
    loop {
        match device.hid.read(&mut buf) {
            Ok(n) => {
                if debug {
                    crate::trace(format_args!("report {:02x?}", &buf[..n]));
                }
                if let Some(down) = device.parse(&buf[..n]) {
                    handler.pedals(down);
                }
            }
            Err(e) => {
                eprintln!("fullpedal: pedal read failed: {e}");
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Interface, Model, candidates, udev_rules};
    use crate::config;

    #[test]
    fn every_usb_id_belongs_to_one_model() {
        let mut ids: Vec<_> = Model::ALL.iter().flat_map(|m| m.usb_ids()).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    #[test]
    fn settings_rearrange_only_the_models_they_are_for() {
        let settings = config::Device {
            acc2310: true,
            swap_left_right: true,
            ..config::Device::default()
        };
        let left = [true, false, false, false];
        assert_eq!(Model::Infinity.arrange(left, &settings), left);
        assert_eq!(Model::PhilipsFourPedal.arrange(left, &settings), left);
        assert_eq!(
            Model::PhilipsThreePedal.arrange(left, &settings),
            [false, false, false, true]
        );
        assert_eq!(
            Model::OlympusThreePedal.arrange(left, &settings),
            [false, false, true, false]
        );
    }

    #[test]
    fn drops_pedals_the_model_lacks() {
        let mut settings = config::Device::default();
        let all = [true; 4];
        let three = [true, true, true, false];
        assert_eq!(Model::OlympusThreePedal.arrange(all, &settings), three);
        assert_eq!(Model::OlympusFourPedal.arrange(all, &settings), all);
        assert_eq!(Model::PhilipsThreePedal.arrange(all, &settings), three);
        settings.acc2310 = true;
        assert_eq!(
            Model::PhilipsThreePedal.arrange(all, &settings),
            [true, false, true, true]
        );
    }

    #[test]
    fn passes_over_keyboards_mice_and_other_devices() {
        let interface = |id, usage, path| Interface { id, usage, path };
        let olympus = (0x07b4, 0x0218);
        let interfaces = [
            interface((0x046d, 0xc52b), (0x0c, 0x01), c"other"),
            interface(olympus, (0x01, 0x06), c"keyboard"),
            interface(olympus, (0x0c, 0x01), c"mouse"),
            interface(olympus, (0x01, 0x02), c"mouse"),
            interface(olympus, (0x0c, 0x01), c"pedals"),
            interface((0x05f3, 0x00ff), (0x0c, 0x03), c"infinity"),
        ];
        let found: Vec<_> = candidates(&interfaces).map(|(m, i)| (m, i.path)).collect();
        assert_eq!(
            found,
            [
                (Model::Infinity, c"infinity"),
                (Model::OlympusThreePedal, c"pedals")
            ]
        );
    }

    #[test]
    fn udev_rules_cover_every_pedal() {
        let rules = udev_rules();
        assert!(rules.contains("KERNEL==\"hidraw*\", KERNELS==\"*:05F3:00FF.*\""));
        assert!(rules.contains("KERNELS==\"*:07B4:0218.*\", ENV{ID_INPUT_KEY}!=\"1\", ENV{LIBINPUT_IGNORE_DEVICE}=\"1\""));
        assert_eq!(rules.matches("hidraw").count(), 8);
        assert_eq!(rules.matches("LIBINPUT_IGNORE_DEVICE").count(), 4);
    }
}
