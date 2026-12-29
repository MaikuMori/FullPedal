//! The pedal picture: a drawing of the device, 420 units wide, and how it moves between states.

use std::time::{Duration, Instant};

use gpui_kit::base::animation::cubic_bezier;
use gpui_kit::*;

/// The drawing's width in design units.
pub const WIDTH: f32 = 420.;
/// Its height without a top pedal.
const HEIGHT: f32 = 192.;

/// Narrow outer pedals around a wide centre, as on the Stream Deck Pedal.
pub const WIDE_CENTRE: [f32; 3] = [80., 160., 80.];
/// No pedal in particular, for when none is connected.
pub const EVEN: [f32; 3] = [100., 100., 100.];

const GAP: f32 = 16.;
/// How far the outer pedals' click targets reach past their edges.
const OUTER_REACH: f32 = 20.;
/// Case around the pedals, above and beside them.
const MARGIN: f32 = 22.;
/// Where the row of pedals starts, and how tall they are.
const ROW: f32 = 38.;
const ROW_HEIGHT: f32 = 100.;
/// A pedal above the centre one, and the room it adds to the drawing.
const TOP_HEIGHT: f32 = 52.;
const RISE: f32 = TOP_HEIGHT + GAP;

/// Where the pedals sit: a row given by its widths left to right, centred in the drawing, and
/// maybe one more above the row's middle one. Pedals go by their index in the row, with the top
/// one after them. Room in the row for a pedal the device lacks stays blank.
pub struct Layout<'a> {
    widths: &'a [f32],
    slots: &'a [usize],
    start: f32,
    end: f32,
}

impl<'a> Layout<'a> {
    pub fn new(widths: &'a [f32], slots: &'a [usize]) -> Self {
        let length: f32 =
            widths.iter().sum::<f32>() + widths.iter().skip(1).map(|_| GAP).sum::<f32>();
        let start = ((WIDTH - length) / 2.).floor();
        Self {
            widths,
            slots,
            start,
            end: start + length,
        }
    }

    pub fn height(&self) -> f32 {
        HEIGHT + self.rise()
    }

    fn has_top(&self) -> bool {
        self.slots.contains(&self.widths.len())
    }

    /// How far a top pedal pushes the row down.
    fn rise(&self) -> f32 {
        if self.has_top() { RISE } else { 0. }
    }

    /// The left and right edge of each place in the row, with a pedal or not.
    fn places(&self) -> impl Iterator<Item = (usize, (f32, f32))> + '_ {
        self.widths
            .iter()
            .scan(self.start, |x, w| {
                let span = (*x, *x + w);
                *x += w + GAP;
                Some(span)
            })
            .enumerate()
    }

    /// Each pedal in the row and its left and right edge.
    pub fn spans(&self) -> impl Iterator<Item = (usize, (f32, f32))> + '_ {
        self.places().filter(|(i, _)| self.slots.contains(i))
    }

    /// The top pedal and its left and right edge.
    pub fn top_span(&self) -> Option<(usize, (f32, f32))> {
        let (_, span) = self.places().nth(self.widths.len() / 2)?;
        self.has_top().then_some((self.widths.len(), span))
    }

    fn well((x0, x1): (f32, f32), y: f32, height: f32) -> Bounds<f32> {
        Bounds::new(point(x0, y), size(x1 - x0, height))
    }

    /// Each pedal's outline.
    fn wells(&self) -> impl Iterator<Item = (usize, Bounds<f32>)> + '_ {
        let row = ROW + self.rise();
        let top = self.top_span();
        self.spans()
            .map(move |(i, span)| (i, Self::well(span, row, ROW_HEIGHT)))
            .chain(top.map(|(i, span)| (i, Self::well(span, ROW, TOP_HEIGHT))))
    }

    /// The outline of each place in the row without a pedal.
    fn blanks(&self) -> impl Iterator<Item = Bounds<f32>> + '_ {
        let row = ROW + self.rise();
        self.places()
            .filter(|(i, _)| !self.slots.contains(i))
            .map(move |(_, span)| Self::well(span, row, ROW_HEIGHT))
    }

    /// Each pedal's click target. Neighbours split the gap between them.
    pub fn targets(&self) -> impl Iterator<Item = (usize, Bounds<f32>)> + '_ {
        let last = self.widths.len().saturating_sub(1);
        let (top, bottom) = (28. + self.rise(), 168. + self.rise());
        let row = self.spans().map(move |(i, (x0, x1))| {
            let left = if i == 0 {
                x0 - OUTER_REACH
            } else {
                x0 - GAP / 2.
            };
            let right = if i == last {
                x1 + OUTER_REACH
            } else {
                x1 + GAP / 2.
            };
            let top = if self.has_top() && i == self.widths.len() / 2 {
                top + 2.
            } else {
                top
            };
            (
                i,
                Bounds::new(point(left, top), size(right - left, bottom - top)),
            )
        });
        row.chain(self.top_span().map(|(i, (x0, x1))| {
            let bottom = ROW + TOP_HEIGHT + GAP / 2.;
            let target = Bounds::new(point(x0 - GAP / 2., 28.), size(x1 - x0 + GAP, bottom - 28.));
            (i, target)
        }))
    }
}

/// One pedal's levels, each from 0 to 1, and whether it is selected.
#[derive(Clone, Copy, Default)]
pub struct Pedal {
    pub hover: f32,
    pub press: f32,
    pub selected: bool,
}

/// The device's levels, each from 0 to 1, and its light's colour.
#[derive(Clone, Copy)]
pub struct Device {
    pub offline: f32,
    pub power: f32,
    pub presence: f32,
    pub appearance: f32,
    pub light: Rgba,
}

const INSET: u32 = 0x110c11;
const CONTROL: u32 = 0x4a3640;
const EDGE: u32 = 0x826e75;
const BONE: u32 = 0xd2c4b9;
const STEEL: u32 = 0x99888c;
const CHALK: u32 = 0xf0eae2;
const GRAPE: u32 = 0x5b4650;
const CONTROL_BORDER: u32 = 0x6c5560;
const CARD: u32 = 0x3c2a33;
const SIDEBAR: u32 = 0x251720;
const CREAM: u32 = 0xffe9c6;
const INK: u32 = 0x271b22;
const UMBER: u32 = 0xb49e92;
const SAND: u32 = 0xdecebd;
const PLUM: u32 = 0x361d29;
const PERSIMMON: u32 = 0xff7955;

/// Mixes two colours channel by channel in encoded sRGB.
fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn faded(color: Rgba, opacity: f32) -> Rgba {
    Rgba {
        a: color.a * opacity.clamp(0., 1.),
        ..color
    }
}

/// Paints the drawing with its top left corner at `origin`, `scale` pixels to the unit.
pub fn paint(
    layout: &Layout,
    pedals: &[Pedal],
    device: &Device,
    origin: Point<Pixels>,
    scale: f32,
    window: &mut Window,
) {
    let unit = |v: f32| px(v * scale);
    // Everything below is placed as if there were no top pedal.
    let rise = layout.rise();
    let at = |x: f32, y: f32| point(origin.x + unit(x), origin.y + unit(y + rise));
    let area = |[x, y, w, h]: [f32; 4]| Bounds::new(at(x, y), size(unit(w), unit(h)));
    // `[x, y, width, height, corner radius]`
    let rect = |window: &mut Window, [x, y, w, h, radius]: [f32; 5], color: Rgba| {
        if color.a > 0. {
            window.paint_quad(fill(area([x, y, w, h]), color).corner_radii(unit(radius)));
        }
    };
    // A stroke of `width` centred on the rounded rect's edge.
    let ring = |window: &mut Window, [x, y, w, h, radius]: [f32; 5], width: f32, color: Rgba| {
        if color.a > 0. {
            let half = width / 2.;
            window.paint_quad(quad(
                area([x - half, y - half, w + width, h + width]),
                unit(radius + half),
                transparent_black(),
                unit(width),
                color,
                BorderStyle::Solid,
            ));
        }
    };
    let finish = |on: u32, off: u32| mix(rgb(on), rgb(off), device.offline);
    let (start, end) = (layout.start, layout.end);
    let length = end - start;

    for x in [start, end - 24.] {
        rect(window, [x, 158., 24., 8., 2.], rgb(CONTROL));
    }
    rect(
        window,
        [start - MARGIN, 22., length + 2. * MARGIN, 140., 12.],
        rgb(EDGE),
    );
    let shell = finish(BONE, STEEL);
    let lip = finish(CHALK, STEEL);
    rect(
        window,
        [start - MARGIN, 16., length + 2. * MARGIN, 140., 12.],
        shell,
    );
    if let Some((_, (x0, x1))) = layout.top_span() {
        // The case rises around the top pedal, so its lip steps up with it.
        let (left, right) = (x0 - MARGIN, x1 + MARGIN);
        rect(window, [left, 16. - rise, right - left, 140., 12.], shell);
        rect(
            window,
            [left + 10., 16. - rise, right - left - 20., 4., 2.],
            lip,
        );
        rect(window, [start - 12., 16., left - start + 12., 4., 2.], lip);
        rect(window, [right, 16., end + 12. - right, 4., 2.], lip);
    } else {
        rect(window, [start - 12., 16., length + 24., 4., 2.], lip);
    }
    for x in [start - 10., end + 10.] {
        rect(
            window,
            [x - 4., 140., 8., 8., 4.],
            finish(STEEL, CONTROL_BORDER),
        );
        let mut slot = PathBuilder::stroke(unit(2.));
        slot.move_to(at(x - 2., 146.));
        slot.line_to(at(x + 2., 142.));
        if let Ok(path) = slot.build() {
            window.paint_path(path, rgb(CONTROL));
        }
    }

    let lx = start - 10.;
    let lens = [lx - 4., 28., 8., 8., 4.];
    rect(
        window,
        [lx - 7., 25., 14., 14., 7.],
        faded(rgb(GRAPE), device.presence),
    );
    rect(window, lens, faded(rgb(CONTROL_BORDER), device.presence));
    let glow = 0.48 * device.power * device.presence * device.appearance;
    if glow > 0. {
        window.paint_drop_shadows(
            area([lx - 4., 28., 8., 8.]),
            unit(4.).into(),
            &[BoxShadow {
                color: faded(device.light, glow).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: unit(10.),
                spread_radius: unit(2.),
                inset: false,
            }],
        );
    }
    rect(
        window,
        lens,
        faded(device.light, device.power * device.presence),
    );

    for blank in layout.blanks() {
        let (x, y) = (blank.origin.x, blank.origin.y - rise);
        let (width, height) = (blank.size.width, blank.size.height);
        rect(window, [x + 2., y, width - 4., height, 16.], rgb(STEEL));
        rect(
            window,
            [x + 4., y + 2., width - 8., height - 4., 14.],
            shell,
        );
    }
    for (i, well) in layout.wells() {
        let level = pedals.get(i).copied().unwrap_or_default();
        let (x, y) = (well.origin.x, well.origin.y - rise);
        let (width, height) = (well.size.width, well.size.height);
        let press = level.press;
        // A press overrides hover.
        let surface = |rest: u32, hot: u32, held: u32| {
            mix(mix(rgb(rest), rgb(hot), level.hover), rgb(held), press)
        };
        rect(window, [x + 2., y, width - 4., height, 16.], rgb(STEEL));
        rect(
            window,
            [x + 4., y + 2., width - 8., height - 4., 14.],
            rgb(INSET),
        );
        let top = 8. * press;
        // A part of the treadle `inset` in from its sides, `drop` below the well's top edge and
        // `less` shorter than the well. A press lowers its top.
        let part = |inset: f32, drop: f32, less: f32, radius: f32| {
            [
                x + inset,
                y + drop + top,
                width - 2. * inset,
                height - less - top,
                radius,
            ]
        };
        rect(window, part(6., 4., 8., 12.), rgb(CARD));
        rect(window, part(6., 4., 14., 12.), rgb(EDGE));
        rect(
            window,
            part(8., 6., 18., 10.),
            surface(SIDEBAR, GRAPE, SIDEBAR),
        );
        rect(
            window,
            part(10., 8., 20., 8.),
            surface(CARD, CONTROL, CREAM),
        );
        let (cut, edge) = (
            mix(rgb(INK), rgb(UMBER), press),
            mix(rgb(GRAPE), rgb(SAND), press),
        );
        let count = ((width - 32.) / 16.).floor();
        let (flute_top, flute_height) = (y + 16. + top, height - 36. - top);
        let mut flute = -count;
        while flute <= count {
            let fx = x + (width / 2.).floor() + 8. * flute;
            rect(window, [fx - 2., flute_top, 4., flute_height, 2.], cut);
            rect(window, [fx, flute_top, 2., flute_height, 1.], edge);
            flute += 1.;
        }
        let toe = surface(CONTROL, CONTROL_BORDER, CONTROL);
        rect(
            window,
            [x + 12., y + height - 12., width - 24., 8., 4.],
            toe,
        );

        if level.selected {
            let frame = [x - 2., y - 4., width + 4., height + 8., 20.];
            ring(window, frame, 8., finish(PLUM, INK));
            ring(window, frame, 4., finish(PERSIMMON, BONE));
        }
    }

    let cable = faded(rgb(EDGE), device.offline);
    let plug = faded(rgb(STEEL), device.offline);
    for (wire, body) in [(178., 190.), (230., 218.)] {
        rect(window, [wire, 178., 12., 4., 0.], cable);
        rect(window, [body, 174., 12., 12., 2.], plug);
    }
    for y in [176., 182.] {
        rect(window, [202., y, 6., 2., 1.], plug);
    }
}

#[derive(Clone, Copy)]
enum Curve {
    /// Starts at full speed, for input that must feel immediate.
    Direct,
    Standard,
}

impl Curve {
    fn at(self, t: f32) -> f32 {
        match self {
            Self::Direct => cubic_bezier(0., 0., 0.38, 0.9)(t),
            Self::Standard => cubic_bezier(0.2, 0., 0.38, 0.9)(t),
        }
    }
}

/// How a level moves to a new target: its full-distance duration and its easing.
#[derive(Clone, Copy)]
struct Move(f32, Curve);

const HOVER: Move = Move(110., Curve::Standard);
const PRESS: Move = Move(70., Curve::Direct);
const RELEASE: Move = Move(110., Curve::Standard);
const RECOLOUR: Move = Move(150., Curve::Standard);
const LIGHT_ON: Move = Move(110., Curve::Direct);
const LIGHT_OFF: Move = Move(110., Curve::Standard);
const FIT: Move = Move(110., Curve::Standard);
const CONNECTION: Move = Move(150., Curve::Standard);

/// A value easing towards a target.
#[derive(Clone, Copy)]
struct Level {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
    curve: Curve,
}

impl Level {
    fn rest(value: f32, now: Instant) -> Self {
        Self {
            from: value,
            to: value,
            start: now,
            duration: Duration::ZERO,
            curve: Curve::Standard,
        }
    }

    fn at(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= self.duration {
            return self.to;
        }
        let t = elapsed.as_secs_f32() / self.duration.as_secs_f32();
        self.from + (self.to - self.from) * self.curve.at(t)
    }

    fn moving(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start) < self.duration
    }

    /// Heads for `target` from wherever the level is now, taking the share of the full
    /// duration that the distance left calls for.
    fn head(&mut self, target: f32, how: Move, now: Instant, instant: bool) {
        if (target - self.to).abs() < f32::EPSILON {
            return;
        }
        let from = self.at(now);
        let Move(ms, curve) = how;
        let share = (target - from).abs().min(1.);
        let duration = if instant {
            Duration::ZERO
        } else {
            Duration::from_secs_f32(ms * share / 1000.)
        };
        *self = Self {
            from,
            to: target,
            start: now,
            duration,
            curve,
        };
    }
}

/// A colour crossfading towards a target.
#[derive(Clone, Copy)]
struct Colour {
    from: Rgba,
    to: Rgba,
    progress: Level,
}

impl Colour {
    fn at(&self, now: Instant) -> Rgba {
        mix(self.from, self.to, self.progress.at(now))
    }

    fn head(&mut self, target: Rgba, now: Instant, instant: bool) {
        if target == self.to {
            return;
        }
        let from = self.at(now);
        let distance = [from.r - target.r, from.g - target.g, from.b - target.b]
            .into_iter()
            .fold(0., |m: f32, d| m.max(d.abs()));
        let mut progress = Level::rest(1. - distance, now);
        progress.head(1., RECOLOUR, now, instant);
        *self = Self {
            from,
            to: target,
            progress: Level {
                from: 0.,
                ..progress
            },
        };
    }
}

/// What the picture should settle on.
pub struct Targets<'a> {
    pub hovered: Option<usize>,
    pub down: &'a [bool],
    pub selected: usize,
    pub connected: bool,
    pub light_on: bool,
    pub has_light: bool,
    pub light: Rgba,
}

/// Every level in the picture, easing towards its targets.
pub struct Motion {
    hover: Vec<Level>,
    press: Vec<Level>,
    offline: Level,
    power: Level,
    presence: Level,
    appearance: Level,
    light: Colour,
}

fn level(on: bool) -> f32 {
    if on { 1. } else { 0. }
}

impl Motion {
    /// Settled on `targets`, with the light's glow still to come up.
    pub fn new(targets: &Targets, now: Instant, reduce: bool) -> Self {
        let pedals = targets.down.len();
        let per_pedal = |f: &dyn Fn(usize) -> bool| {
            (0..pedals).map(|i| Level::rest(level(f(i)), now)).collect()
        };
        let connected = targets.connected;
        let mut appearance = Level::rest(0., now);
        appearance.head(1., FIT, now, reduce);
        Self {
            hover: per_pedal(&|i| connected && targets.hovered == Some(i)),
            press: per_pedal(&|i| connected && targets.down[i]),
            offline: Level::rest(level(!connected), now),
            power: Level::rest(level(connected && targets.light_on), now),
            presence: Level::rest(level(targets.has_light), now),
            appearance,
            light: Colour {
                from: targets.light,
                to: targets.light,
                progress: Level::rest(1., now),
            },
        }
    }

    /// Heads every level for `targets` and samples them at `now`. Also says whether
    /// anything is still moving, so the caller keeps drawing frames.
    pub fn sample(
        &mut self,
        targets: &Targets,
        now: Instant,
        reduce: bool,
    ) -> (Vec<Pedal>, Device, bool) {
        if targets.down.len() != self.press.len() {
            *self = Self::new(targets, now, true);
        }
        let connected = targets.connected;
        for i in 0..self.press.len() {
            let hover = level(connected && targets.hovered == Some(i));
            self.hover[i].head(hover, HOVER, now, reduce);
            let press = level(connected && targets.down[i]);
            let how = if press > 0. { PRESS } else { RELEASE };
            self.press[i].head(press, how, now, reduce);
        }
        self.offline
            .head(level(!connected), CONNECTION, now, reduce);
        let power = level(connected && targets.light_on);
        let how = if power > 0. { LIGHT_ON } else { LIGHT_OFF };
        self.power.head(power, how, now, reduce);
        self.presence
            .head(level(targets.has_light), FIT, now, reduce);
        self.light.head(targets.light, now, reduce);

        let mut levels = self
            .hover
            .iter()
            .chain(&self.press)
            .chain([&self.offline, &self.power, &self.presence, &self.appearance])
            .chain([&self.light.progress]);
        let moving = !reduce && levels.any(|l| l.moving(now));
        let pedals = (0..self.press.len())
            .map(|i| Pedal {
                hover: self.hover[i].at(now),
                press: self.press[i].at(now),
                selected: i == targets.selected,
            })
            .collect();
        let device = Device {
            offline: self.offline.at(now),
            power: self.power.at(now),
            presence: self.presence.at(now),
            appearance: if reduce { 1. } else { self.appearance.at(now) },
            light: if reduce {
                targets.light
            } else {
                self.light.at(now)
            },
        };
        (pedals, device, moving)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Layout, Level, PRESS, RELEASE, WIDE_CENTRE};

    fn targets(widths: &[f32]) -> Vec<(f32, f32, f32)> {
        let slots: Vec<_> = (0..widths.len()).collect();
        let layout = Layout::new(widths, &slots);
        layout
            .targets()
            .map(|(_, target)| target)
            .zip(layout.spans())
            .map(|(t, (_, (x0, x1)))| (t.origin.x, t.size.width, f32::midpoint(x0, x1)))
            .collect()
    }

    #[test]
    fn lays_out_every_pedal_count() {
        assert_eq!(targets(&[120.]), [(130., 160., 210.)]);
        assert_eq!(targets(&[112.; 2]), [(70., 140., 146.), (210., 140., 274.)]);
        assert_eq!(
            targets(&[100.; 3]),
            [(24., 128., 94.), (152., 116., 210.), (268., 128., 326.)]
        );
        assert_eq!(
            targets(&WIDE_CENTRE),
            [(14., 108., 74.), (122., 176., 210.), (298., 108., 346.)]
        );
        assert_eq!(
            targets(&[76.; 4]),
            [
                (14., 104., 72.),
                (118., 92., 164.),
                (210., 92., 256.),
                (302., 104., 348.)
            ]
        );
    }

    #[test]
    fn a_top_pedal_sits_above_the_centre_and_shares_its_gap() {
        let layout = Layout::new(&WIDE_CENTRE, &[0, 1, 2, 3]);
        let targets: Vec<_> = layout.targets().map(|(_, target)| target).collect();
        let [left, centre, _, top] = targets[..] else {
            panic!("{} targets", targets.len());
        };
        assert_eq!(top.origin.x, centre.origin.x);
        assert_eq!(top.size.width, centre.size.width);
        assert_eq!(top.origin.y + top.size.height, centre.origin.y);
        assert_eq!(
            left.origin.y + left.size.height,
            centre.origin.y + centre.size.height
        );
        assert_eq!(layout.wells().count(), 4);
        assert!(layout.height() > Layout::new(&WIDE_CENTRE, &[0, 1, 2]).height());
    }

    #[test]
    fn a_missing_centre_pedal_leaves_its_place_blank() {
        let layout = Layout::new(&WIDE_CENTRE, &[0, 2, 3]);
        let targets: Vec<_> = layout.targets().map(|(i, _)| i).collect();
        assert_eq!(targets, [0, 2, 3]);
        assert_eq!(layout.wells().count(), 3);
        assert_eq!(layout.blanks().count(), 1);
    }

    #[test]
    fn a_turned_back_level_takes_only_the_time_it_needs() {
        let start = Instant::now();
        let mut level = Level::rest(0., start);
        level.head(1., RELEASE, start, false);
        let half = start + Duration::from_millis(30);
        let reached = level.at(half);
        level.head(0., RELEASE, half, false);
        assert!((level.at(half) - reached).abs() < 1e-6);
        assert!(level.duration < Duration::from_millis(110));
        assert!(!level.moving(half + level.duration));
    }

    #[test]
    fn reduced_motion_settles_at_once() {
        let now = Instant::now();
        let mut level = Level::rest(0., now);
        level.head(1., PRESS, now, true);
        assert!((level.at(now) - 1.).abs() < f32::EPSILON);
        assert!(!level.moving(now));
    }
}
