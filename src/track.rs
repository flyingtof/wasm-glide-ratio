// SPDX-License-Identifier: GPL-2.0-or-later
//! Whole-track glide ratio computation: one call for all the fixes of a track.

use crate::engine::{Engine, Profile};
use crate::geo::{Fix, GeoPoint};

/// Per-fix outputs of [`compute_track`], one entry per input fix.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackOutput {
    /// Instantaneous glide ratio, low-pass filtered (999 when invalid).
    pub gr: Vec<f64>,
    /// Glide ratio averaged over the profile's window (0 when no data yet).
    pub average_gr: Vec<f64>,
    /// 1 when circling, 0 otherwise.
    pub circling: Vec<u8>,
    /// 1 when flying, 0 otherwise.
    pub flying: Vec<u8>,
}

/// Feeds every fix of a track to a fresh [`Engine`] using `profile`.
///
/// Same results as calling `Engine::compute_from_fix` fix by fix: an
/// invalid fix (see [`Fix::is_valid`]) repeats the previous outputs.
///
/// # Errors
///
/// When the four input slices do not have the same length.
pub fn compute_track(
    lat: &[f64],
    lon: &[f64],
    alt: &[f64],
    time: &[f64],
    profile: Profile,
) -> Result<TrackOutput, String> {
    let n = lat.len();
    if lon.len() != n || alt.len() != n || time.len() != n {
        return Err(format!(
            "length mismatch: lat={n}, lon={}, alt={}, time={}",
            lon.len(),
            alt.len(),
            time.len()
        ));
    }
    let mut engine = Engine::new();
    engine.set_profile(profile);
    let mut out = TrackOutput {
        gr: Vec::with_capacity(n),
        average_gr: Vec::with_capacity(n),
        circling: Vec::with_capacity(n),
        flying: Vec::with_capacity(n),
    };
    for i in 0..n {
        let r = engine.compute_from_fix(Fix {
            location: GeoPoint::new(lat[i], lon[i]),
            altitude: alt[i],
            timestamp: time[i],
        });
        out.gr.push(r.gr);
        out.average_gr.push(r.average_gr);
        out.circling.push(u8::from(r.circling));
        out.flying.push(u8::from(r.flying));
    }
    Ok(out)
}
