//! Dynamics: how pen pressure, tilt, the stroke's velocity and chance change a setting.
//!
//! Every setting with dynamics has an effector: which inputs it may use and which are on, a minimum
//! for each (a share of the set value), a maximum for tilt (tilt may grow a value past its set
//! value, up to five times), and a response curve for pressure, tilt and velocity. Each input that
//! is on gives a factor between its minimum and 1 (tilt: between its minimum and its maximum) as
//! its curve reads the input; the factors multiply. Random draws between its minimum and 1 for each
//! dab; a negative minimum (the colour jitter's) lets it swing either way.
//!
//! Inputs, each 0..1: pressure; tilt as how upright the pen stands (1 upright, 0 lying flat; a
//! mouse or finger counts as upright; measured: the tilt graph's input runs straight from lying
//! flat to upright with the pen's angle); velocity as the stroke's speed read through
//! [`velocity_input`].

use crate::curve::Curve;

/// The inputs, as the effector's bit masks keep them.
pub const PRESSURE: u32 = 0x10;
pub const TILT: u32 = 0x20;
pub const VELOCITY: u32 = 0x40;
pub const RANDOM: u32 = 0x80;
/// The setting can be driven by the stroke's starting and ending.
pub const START_END: u32 = 0x100;

/// The speed (canvas pixels a second) that counts as full velocity, and the power the input rises
/// by (measured: a size falling with velocity at constant speeds from 50 to 9600 px/s fits
/// (speed / 9150)^0.934 within 0.02, 0.005 on average).
pub const FULL_VELOCITY: f32 = 9150.0;
pub const VELOCITY_POWER: f32 = 0.934;

/// The velocity input (0..1) at `speed` canvas pixels a second.
pub fn velocity_input(speed: f32) -> f32 {
    if speed.is_finite() && speed > 0.0 { (speed / FULL_VELOCITY).powf(VELOCITY_POWER).clamp(0.0, 1.0) } else { 0.0 }
}

/// The speed (canvas pixels a second) whose [`velocity_input`] is `v` (0..1; full velocity's
/// speed for 1 and over).
pub fn speed_of_velocity(v: f32) -> f32 {
    if v.is_finite() && v > 0.0 { FULL_VELOCITY * v.min(1.0).powf(1.0 / VELOCITY_POWER) } else { 0.0 }
}

/// The highest tilt maximum the settings offer: five times the set value.
pub const MAX_TILT_MAX: f32 = 5.0;
/// The highest one kept: brush files hold up to ten times the set value.
pub const MOST_TILT_MAX: f32 = 10.0;

/// A setting's dynamics.
#[derive(Clone, Debug, PartialEq)]
pub struct Effector {
    /// The inputs this setting may use (bits).
    pub available: u32,
    /// The inputs turned on (bits).
    pub on: u32,
    /// Each input's minimum, a share of the set value: pressure, tilt and velocity 0..1, random
    /// -1..1.
    pub pressure_min: f32,
    pub tilt_min: f32,
    pub velocity_min: f32,
    pub random_min: f32,
    /// Tilt's maximum, 1..5.
    pub tilt_max: f32,
    pub pressure_curve: Curve,
    pub tilt_curve: Curve,
    pub velocity_curve: Curve,
}

impl Default for Effector {
    fn default() -> Effector {
        Effector::off()
    }
}

/// The tilt curve an effector starts with: full effect while the pen leans, none once it stands
/// up.
pub fn default_tilt_curve() -> Curve {
    Curve::new(&[(0.0, 1.0), (0.5, 1.0), (0.8, 0.0), (1.0, 0.0)])
}

impl Effector {
    /// No dynamics: every input available, none on.
    pub fn off() -> Effector {
        Effector {
            available: PRESSURE | TILT | VELOCITY | RANDOM | START_END,
            on: 0,
            pressure_min: 0.0,
            tilt_min: 1.0,
            velocity_min: 0.0,
            random_min: 0.0,
            tilt_max: 1.0,
            pressure_curve: Curve::linear(),
            tilt_curve: default_tilt_curve(),
            velocity_curve: Curve::falling(),
        }
    }

    /// Pen pressure on, from `min` of the value at no pressure, in a straight line.
    pub fn pressure(min: f32) -> Effector {
        Effector { on: PRESSURE, pressure_min: min, ..Effector::off() }
    }

    /// Random on, between `min` of the value and all of it.
    pub fn random(min: f32) -> Effector {
        Effector { on: RANDOM, random_min: min, ..Effector::off() }
    }

    /// Whether any input is on.
    pub fn is_on(&self) -> bool {
        self.on & (PRESSURE | TILT | VELOCITY | RANDOM) & self.available != 0
    }

    pub fn uses(&self, input: u32) -> bool {
        self.on & self.available & input != 0
    }

    /// The curve `input` goes by: pressure's, tilt's or velocity's (random has none: pressure's).
    pub fn curve(&self, input: u32) -> &Curve {
        match input {
            TILT => &self.tilt_curve,
            VELOCITY => &self.velocity_curve,
            _ => &self.pressure_curve,
        }
    }

    pub fn curve_mut(&mut self, input: u32) -> &mut Curve {
        match input {
            TILT => &mut self.tilt_curve,
            VELOCITY => &mut self.velocity_curve,
            _ => &mut self.pressure_curve,
        }
    }

    /// The same, every number within its range.
    pub fn clamped(mut self) -> Effector {
        let unit = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        self.pressure_min = unit(self.pressure_min);
        self.tilt_min = unit(self.tilt_min);
        self.velocity_min = unit(self.velocity_min);
        self.random_min = if self.random_min.is_finite() { self.random_min.clamp(-1.0, 1.0) } else { 0.0 };
        self.tilt_max = if self.tilt_max.is_finite() { self.tilt_max.clamp(1.0, MOST_TILT_MAX) } else { 1.0 };
        self
    }

    /// The factor the set value is multiplied by for `input`.
    pub fn factor(&self, input: &Input) -> f32 {
        self.factor_without(input, 0)
    }

    /// [`Effector::factor`] leaving out the inputs in `skip` (bits).
    pub fn factor_without(&self, input: &Input, skip: u32) -> f32 {
        self.factor_read(input, skip, false)
    }

    /// [`Effector::factor`] for a tip's thickness: its tilt curve read as settled from the first of
    /// its last points sharing the last one's height (measured: the pencil, whose thickness's tilt
    /// curve meets 0 at 0.49 upright, lays a tip as thin as upright at 40 degrees from upright, 0.56,
    /// where the smooth curve still reads a tenth and would thicken it by 0.3 of its set value; a
    /// size's tilt curve keeps that tail: the G-pen's at 20 and 30 degrees).
    pub fn thickness_factor(&self, input: &Input) -> f32 {
        self.factor_read(input, 0, true)
    }

    fn factor_read(&self, input: &Input, skip: u32, settled_tilt: bool) -> f32 {
        let uses = |i: u32| skip & i == 0 && self.uses(i);
        let mut f = 1.0;
        if uses(PRESSURE) {
            f *= lerp(self.pressure_min, 1.0, self.pressure_curve.eval(input.pressure));
        }
        if uses(TILT) {
            let curve = &self.tilt_curve;
            let read = if settled_tilt { curve.eval_settled(input.tilt) } else { curve.eval(input.tilt) };
            f *= lerp(self.tilt_min, self.tilt_max, read);
        }
        if uses(VELOCITY) {
            f *= lerp(self.velocity_min, 1.0, self.velocity_curve.eval(input.velocity));
        }
        if uses(RANDOM) {
            f *= lerp(self.random_min, 1.0, input.random);
        }
        if f.is_finite() { f } else { 1.0 }
    }

    /// `value` with these dynamics at `input`.
    pub fn apply(&self, value: f32, input: &Input) -> f32 {
        value * self.factor(input)
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The inputs at one dab, each 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    pub pressure: f32,
    /// How upright the pen stands: 1 upright, 0 flat.
    pub tilt: f32,
    pub velocity: f32,
    /// This dab's draw for this setting.
    pub random: f32,
}

impl Input {
    /// Full pressure, upright, still, the random draw at its top.
    pub const FULL: Input = Input { pressure: 1.0, tilt: 1.0, velocity: 0.0, random: 1.0 };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(pressure: f32, tilt: f32, velocity: f32, random: f32) -> Input {
        Input { pressure, tilt, velocity, random }
    }

    #[test]
    fn a_files_tilt_maximum_is_kept_past_the_settings_own() {
        let e = Effector { tilt_max: 8.0, ..Effector::default() }.clamped();
        assert_eq!(e.tilt_max, 8.0);
        assert_eq!(Effector { tilt_max: 80.0, ..Effector::default() }.clamped().tilt_max, MOST_TILT_MAX);
    }

    #[test]
    fn the_minimum_is_a_share_of_the_set_value() {
        // size 100 with a pressure minimum of 50 is 50 at no pressure (the official tip's example)
        let e = Effector::pressure(0.5);
        assert!((e.apply(100.0, &at(0.0, 1.0, 0.0, 0.0)) - 50.0).abs() < 1e-4);
        assert!((e.apply(100.0, &at(1.0, 1.0, 0.0, 0.0)) - 100.0).abs() < 1e-4);
        assert!((e.apply(100.0, &at(0.5, 1.0, 0.0, 0.0)) - 75.0).abs() < 1e-3);
        // nothing on: the set value
        assert_eq!(Effector::off().apply(40.0, &at(0.0, 0.0, 1.0, 0.0)), 40.0);
        assert!(!Effector::off().is_on() && e.is_on());
    }

    #[test]
    fn the_pressure_curve_shapes_the_response() {
        // the default pen's flow curve: little until three quarters of the pressure
        let e = Effector {
            pressure_curve: Curve::new(&[(0.0, 0.0), (0.7455, 0.2545), (1.0, 1.0)]),
            ..Effector::pressure(0.0)
        };
        let half = e.factor(&at(0.5, 1.0, 0.0, 0.0));
        assert!((half - 0.268).abs() < 0.01, "{half}");
        // the point steers the curve; it doesn't lie on it
        assert!((e.factor(&at(0.7455, 1.0, 0.0, 0.0)) - 0.517).abs() < 0.01);
    }

    #[test]
    fn tilt_grows_a_value_up_to_its_maximum() {
        // the pen's size tilt: min 100 %, max 150 %
        let e = Effector { on: PRESSURE | TILT, pressure_min: 0.0, tilt_min: 1.0, tilt_max: 1.5, ..Effector::off() };
        // upright: the set value
        assert!((e.factor(&at(1.0, 1.0, 0.0, 0.0)) - 1.0).abs() < 1e-4);
        // leaning far over: half as big again
        assert!((e.factor(&at(1.0, 0.0, 0.0, 0.0)) - 1.5).abs() < 1e-4);
        // the inputs multiply
        assert!((e.factor(&at(0.5, 0.0, 0.0, 0.0)) - 0.75).abs() < 1e-3);
        // a file's may be past what the settings offer (five real brushes' are), within a bound
        let wild = Effector { tilt_max: 90.0, tilt_min: -1.0, ..e }.clamped();
        assert_eq!((wild.tilt_max, wild.tilt_min), (MOST_TILT_MAX, 0.0));
    }

    #[test]
    fn a_thickness_tilt_stops_where_its_curve_settles() {
        // the pencil's thickness: tilt minimum 80 %, maximum 300 %, its curve meeting 0 at 0.49
        let e = Effector {
            on: PRESSURE | TILT,
            pressure_min: 0.6,
            tilt_min: 0.8,
            tilt_max: 3.0,
            tilt_curve: Curve::new(&[(0.0, 1.0), (0.25, 1.0), (0.3509, 0.6667), (0.4909, 0.0), (1.0, 0.0)]),
            ..Effector::off()
        };
        // 40 degrees from upright: as thin as upright (a size would read the curve's tail: 1.05)
        let upright = e.thickness_factor(&at(1.0, 1.0, 0.0, 0.0));
        assert!((upright - 0.8).abs() < 1e-4);
        assert!((e.thickness_factor(&at(1.0, 0.5556, 0.0, 0.0)) - upright).abs() < 1e-4);
        assert!((e.factor(&at(1.0, 0.5556, 0.0, 0.0)) - 1.05).abs() < 0.01);
        // leaning further, before the curve settles: the same as a size's, pressure still counting
        for t in [0.1, 0.3, 0.4444] {
            let i = at(0.5, t, 0.0, 0.0);
            assert!((e.thickness_factor(&i) - e.factor(&i)).abs() < 1e-5);
        }
        assert!(e.thickness_factor(&at(1.0, 0.4444, 0.0, 0.0)) > 1.3);
    }

    #[test]
    fn the_velocity_input_follows_the_measured_scale() {
        // (speed px/s, measured input): the size of a pen whose size falls with velocity
        for (v, want) in [(100.0, 0.015), (400.0, 0.05), (800.0, 0.1), (1600.0, 0.2), (3200.0, 0.39), (6400.0, 0.716)] {
            let got = velocity_input(v);
            assert!((got - want).abs() < 0.02, "{v}: {got} (measured {want})");
        }
        assert_eq!(velocity_input(0.0), 0.0);
        assert_eq!(velocity_input(20000.0), 1.0);
        assert_eq!(velocity_input(f32::NAN), 0.0);
        // and back: the speed of an input
        for v in [0.015f32, 0.2, 0.716, 1.0] {
            assert!((velocity_input(speed_of_velocity(v)) - v).abs() < 1e-4, "{v}");
        }
        assert_eq!((speed_of_velocity(0.0), speed_of_velocity(2.0)), (0.0, FULL_VELOCITY));
    }

    #[test]
    fn velocity_and_random() {
        let e = Effector { on: VELOCITY, velocity_min: 0.6, ..Effector::off() };
        // still: all of it; at full speed: its minimum
        assert!((e.factor(&at(1.0, 1.0, 0.0, 0.0)) - 1.0).abs() < 1e-4);
        assert!((e.factor(&at(1.0, 1.0, 1.0, 0.0)) - 0.6).abs() < 1e-4);
        let r = Effector::random(0.8);
        assert!((r.factor(&at(1.0, 1.0, 0.0, 0.0)) - 0.8).abs() < 1e-4);
        // a negative minimum swings either way (the colour jitter)
        let j = Effector::random(-1.0);
        assert!((j.factor(&at(1.0, 1.0, 0.0, 0.0)) + 1.0).abs() < 1e-4);
        assert!((j.factor(&at(1.0, 1.0, 0.0, 0.5))).abs() < 1e-4);
        // an input turned on but not available does nothing
        let n = Effector { available: PRESSURE, on: RANDOM, random_min: 0.0, ..Effector::off() };
        assert_eq!(n.factor(&at(1.0, 1.0, 0.0, 0.0)), 1.0);
    }
}
