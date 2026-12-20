// SPDX-License-Identifier: GPL-2.0-or-later
//! Rust translation of `XCSoar`'s (<https://github.com/XCSoar/XCSoar>) glide
//! ratio computation (`GlideRatioComputer`, `GlideRatioCalculator`,
//! `CirclingComputer`, `FlyingComputer`) exposed to JavaScript through
//! `wasm-bindgen`.

pub mod circling;
pub mod engine;
pub mod flying;
pub mod geo;
pub mod glide;
pub mod track;

use engine::{AverageWindow, Engine, Output, Profile};
use geo::{Fix, GeoPoint};
use js_sys::Object;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// Plain JS object returned by `computeFromFix`. Its properties are set
    /// one by one with fixed names, so no key string crosses the boundary.
    #[wasm_bindgen(extends = Object, js_name = Object)]
    type OutputObject;

    #[wasm_bindgen(constructor, js_class = "Object")]
    fn new() -> OutputObject;

    #[wasm_bindgen(method, structural, setter = gr)]
    fn set_gr(this: &OutputObject, value: f64);
    #[wasm_bindgen(method, structural, setter = averageGr)]
    fn set_average_gr(this: &OutputObject, value: f64);
    #[wasm_bindgen(method, structural, setter = circling)]
    fn set_circling(this: &OutputObject, value: bool);
    #[wasm_bindgen(method, structural, setter = turning)]
    fn set_turning(this: &OutputObject, value: bool);
    #[wasm_bindgen(method, structural, setter = turnRate)]
    fn set_turn_rate(this: &OutputObject, value: f64);
    #[wasm_bindgen(method, structural, setter = flying)]
    fn set_flying(this: &OutputObject, value: bool);
    #[wasm_bindgen(method, structural, setter = onGround)]
    fn set_on_ground(this: &OutputObject, value: bool);
}

fn output_to_js(out: Output) -> Object {
    let obj = OutputObject::new();
    obj.set_gr(out.gr);
    obj.set_average_gr(out.average_gr);
    obj.set_circling(out.circling);
    obj.set_turning(out.turning);
    obj.set_turn_rate(out.turn_rate);
    obj.set_flying(out.flying);
    obj.set_on_ground(out.on_ground);
    obj.into()
}

/// Glide ratio computer (`XCSoar` `GlideRatioComputer`).
///
/// `computeFromFix` returns an object with `gr` (instantaneous glide
/// ratio, low-pass filtered; 999 when invalid) and `averageGr` (glide ratio
/// averaged over the averaging window; 0 when there is no data yet), plus
/// circling and flying state.
/// Timestamps are in seconds, strictly increasing and > 0.
#[wasm_bindgen(js_name = GlideRatioComputer)]
pub struct GlideRatioComputer {
    engine: Engine,
}

#[wasm_bindgen(js_class = GlideRatioComputer)]
impl GlideRatioComputer {
    /// Creates a computer with the "glider" profile and a 60 s average.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            engine: Engine::new(),
        }
    }

    /// Forgets all state (positions, averages, circling and flying detection).
    /// Keeps the settings (average time, takeoff speed, profile).
    pub fn reset(&mut self) {
        self.engine.reset();
    }

    /// Length of the averaging window used for `averageGr`.
    ///
    /// Like `XCSoar`, the window counts accepted fixes, not seconds: it is
    /// that many seconds only with one fix per second. Steps shorter than
    /// the profile's minimum (1 to 3 m) or longer than 150 m are skipped,
    /// so with 10 fixes/s or with sparse fixes (e.g. 35 m/s every 5 s)
    /// `averageGr` may stay unavailable (0).
    ///
    /// The new length applies when the average restarts, i.e. after the
    /// next circling or `reset()`.
    ///
    /// * `seconds` - 15, 30, 60, 90, 120 or 180; any other value selects 60.
    #[wasm_bindgen(js_name = setAverageTime)]
    pub fn set_average_time(&mut self, seconds: u32) {
        self.engine
            .set_average_window(AverageWindow::try_from(seconds).unwrap_or_default());
    }

    /// Ground speed above which the aircraft is considered flying.
    ///
    /// * `mps` - speed in metres per second; values that are not finite and
    ///   positive are ignored.
    #[wasm_bindgen(js_name = setTakeoffSpeed)]
    pub fn set_takeoff_speed(&mut self, mps: f64) {
        self.engine.set_takeoff_speed(mps);
    }

    /// Selects takeoff speed, averaging window and minimum step length.
    ///
    /// * `profile` - "glider" (10 m/s, 60 s, 3 m; default), "hangglider"
    ///   (5 m/s, 60 s, 2 m) or "paraglider" (3 m/s, 30 s, 1 m).
    ///
    /// The takeoff speed and minimum step apply at once, the averaging
    /// window when the average restarts (see `setAverageTime`). Selecting a
    /// profile overrides an earlier `setTakeoffSpeed`.
    #[wasm_bindgen(js_name = setProfile)]
    pub fn set_profile(&mut self, profile: &str) {
        self.engine
            .set_profile(profile.parse::<Profile>().unwrap_or_default());
    }

    /// Simplest entry point: only a GPS fix is needed. Ground speed and
    /// track are derived from the previous fix; flying and circling are
    /// detected from them.
    ///
    /// * `lat`, `lon` - position in degrees (WGS84).
    /// * `altitude` - altitude in metres.
    /// * `timestamp` - time of the fix in seconds, strictly increasing, > 0.
    ///
    /// A fix with a value that is not finite, or outside the globe, is
    /// ignored: the current outputs are returned unchanged.
    ///
    /// Returns `{gr, averageGr, circling, turning, turnRate, flying, onGround}`.
    #[wasm_bindgen(js_name = computeFromFix)]
    pub fn compute_from_fix(
        &mut self,
        lat: f64,
        lon: f64,
        altitude: f64,
        timestamp: f64,
    ) -> Object {
        let fix = Fix {
            location: GeoPoint::new(lat, lon),
            altitude,
            timestamp,
        };
        output_to_js(self.engine.compute_from_fix(fix))
    }
}

/// Per-fix results of [`compute_track_js`], one entry per input fix.
///
/// Each getter returns a new typed array, copied out of wasm memory on every
/// read: read it once (`const gr = track.gr`), not inside a loop
/// (`track.gr[i]` copies the whole array for each `i`).
#[wasm_bindgen(js_name = GlideRatioTrack)]
pub struct GlideRatioTrack {
    out: track::TrackOutput,
}

#[wasm_bindgen(js_class = GlideRatioTrack)]
impl GlideRatioTrack {
    /// Instantaneous glide ratio, low-pass filtered (999 when invalid).
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn gr(&self) -> Vec<f64> {
        self.out.gr.clone()
    }

    /// Glide ratio averaged over the profile's window (0 when no data yet).
    #[wasm_bindgen(getter, js_name = averageGr)]
    #[must_use]
    pub fn average_gr(&self) -> Vec<f64> {
        self.out.average_gr.clone()
    }

    /// 1 when circling, 0 otherwise.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn circling(&self) -> Vec<u8> {
        self.out.circling.clone()
    }

    /// 1 when flying, 0 otherwise.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn flying(&self) -> Vec<u8> {
        self.out.flying.clone()
    }
}

/// Computes the glide ratio of a whole track in one call.
///
/// * `lat`, `lon` - positions in degrees (WGS84).
/// * `alt` - altitudes in metres.
/// * `time_sec` - timestamps in seconds, increasing, > 0.
/// * `profile` - "glider", "hangglider" or "paraglider" (see `setProfile`).
///
/// Returns a `GlideRatioTrack` whose `gr`, `averageGr` (`Float64Array`),
/// `circling` and `flying` (`Uint8Array`) have one entry per fix. Each of
/// them is a new copy on every read: read them once, outside loops.
/// An invalid fix (not finite, or outside the globe) repeats the previous
/// entry.
///
/// # Errors
///
/// Throws when the input arrays do not have the same length.
#[wasm_bindgen(js_name = computeTrack)]
pub fn compute_track_js(
    lat: &[f64],
    lon: &[f64],
    alt: &[f64],
    time_sec: &[f64],
    profile: &str,
) -> Result<GlideRatioTrack, JsError> {
    let profile = profile.parse::<Profile>().unwrap_or_default();
    track::compute_track(lat, lon, alt, time_sec, profile)
        .map(|out| GlideRatioTrack { out })
        .map_err(|e| JsError::new(&e))
}

impl Default for GlideRatioComputer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod golden_tests;
#[cfg(test)]
mod tests;
