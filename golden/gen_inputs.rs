// SPDX-License-Identifier: GPL-2.0-or-later
//! Writes the inputs of the golden master to stdout: scenarios (settings and
//! GPS fixes), in the format read by `golden/xcsoar/golden_gen.cpp`, which
//! adds `XCSoar`'s outputs. Run by `golden/regenerate.sh`.
//!
//! ```sh
//! cargo run --manifest-path golden/Cargo.toml -- /path/to/XCSoar > inputs.txt
//! ```
//!
//! The `XCSoar` checkout provides the real flights (`test/data/*.igc`).
//!
//! Numbers are written in shortest round-trip form, with `NaN` and
//! `Infinity`. Any change to the arithmetic or to the formatting changes the
//! inputs, and so requires regenerating `golden/golden.txt`.

use std::f64::consts::PI;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, process};

const D: f64 = PI / 180.0;

#[derive(Clone, Copy)]
struct Fix {
    lat: f64,
    lon: f64,
    alt: f64,
    t: f64,
}

#[derive(Clone, Copy)]
enum Step {
    Fix(Fix),
    Reset,
}

struct Scenario {
    name: String,
    settings: Vec<(&'static str, String)>,
    steps: Vec<Step>,
}

/// `Math.round`: nearest integer, ties towards +infinity.
fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 {
        f + 1.0
    } else {
        f
    }
}

/// Inputs are quantised (1e-7 deg, 0.01 m) so they are written exactly: the
/// Rust test parses the very same doubles.
fn q(x: f64, s: f64) -> f64 {
    js_round(x * s) / s
}

fn fix_of(lat: f64, lon: f64, alt: f64, t: f64) -> Fix {
    Fix {
        lat: q(lat, 1e7),
        lon: q(lon, 1e7),
        alt: q(alt, 100.0),
        t,
    }
}

/// `Number.prototype.toString` for the values written here.
fn js_num(x: f64) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        if x > 0.0 { "Infinity" } else { "-Infinity" }.into()
    } else if x == 0.0 {
        "0".into() // also -0
    } else {
        let a = x.abs();
        assert!(
            (1e-6..1e21).contains(&a),
            "{x} would need JavaScript's exponent notation"
        );
        format!("{x}")
    }
}

/// Park–Miller minimal standard generator.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = (self.0 * 16807) % 2_147_483_647;
        f64::from(u32::try_from(self.0).expect("below 2^31")) / 2_147_483_647.0
    }
}

/// Randomised flight: on ground, then random speed, turns and vario.
fn fuzz(seed: u64, n: u32) -> Vec<Step> {
    const GROUND_STEPS: u32 = 60;
    let mut rnd = Rng(seed);
    let (mut lat, mut lon, mut trk, mut alt) = (46.0, 6.0, 0.0, 800.0);
    let mut steps = Vec::new();
    for t in 1..=n {
        let v = if t <= GROUND_STEPS {
            0.0
        } else {
            3.0 + rnd.next() * 30.0
        };
        let turn = if rnd.next() < 0.3 { 8.0 } else { 0.0 };
        trk = (trk + turn + rnd.next() * 3.0) % 360.0;
        lat += v * (trk * D).cos() / 111_320.0;
        lon += v * (trk * D).sin() / (111_320.0 * (lat * D).cos());
        alt += (rnd.next() - 0.55) * 3.0;
        steps.push(Step::Fix(fix_of(lat, lon, alt, f64::from(t))));
    }
    steps
}

/// Start of a scripted flight.
#[derive(Clone, Copy)]
struct Start {
    lat: f64,
    lon: f64,
    alt: f64,
    trk: f64,
    t0: f64,
    dt: f64,
}

const START: Start = Start {
    lat: 46.0,
    lon: 6.0,
    alt: 1000.0,
    trk: 0.0,
    t0: 1.0,
    dt: 1.0,
};

/// Scripted flight: segments of (duration s, speed m/s, turn deg/s, vario m/s).
fn scripted(segments: &[(f64, f64, f64, f64)], start: Start) -> Vec<Fix> {
    let Start {
        mut lat,
        mut lon,
        mut alt,
        mut trk,
        t0,
        dt,
    } = start;
    let mut t = t0;
    let mut steps = Vec::new();
    for &(dur, v, turn, vz) in segments {
        let mut i = 0.0;
        while i < dur {
            trk = (trk + turn * dt + 360.0) % 360.0;
            lat += v * dt * (trk * D).cos() / 111_320.0;
            lon += v * dt * (trk * D).sin() / (111_320.0 * (lat * D).cos());
            if lon > 180.0 {
                lon -= 360.0;
            }
            alt += vz * dt;
            steps.push(fix_of(lat, lon, alt, t));
            t += dt;
            i += dt;
        }
    }
    steps
}

fn fixes(fixes: &[Fix]) -> impl Iterator<Item = Step> + '_ {
    fixes.iter().copied().map(Step::Fix)
}

/// Unsigned decimal of ASCII digits, `None` if any byte is not a digit.
fn digits(b: &[u8]) -> Option<u32> {
    b.iter().try_fold(0, |n, &c| {
        c.is_ascii_digit().then(|| n * 10 + u32::from(c - b'0'))
    })
}

/// IGC altitude field: `[-\d]\d{4}`.
fn altitude(b: &[u8]) -> Option<f64> {
    let rest = f64::from(digits(&b[1..])?);
    match b[0] {
        b'-' => Some(-rest),
        c if c.is_ascii_digit() => Some(f64::from(u32::from(c - b'0')) * 1e4 + rest),
        _ => None,
    }
}

/// One IGC B record: (seconds of day, lat, lon, GPS altitude).
fn b_record(line: &[u8]) -> Option<(u32, f64, f64, f64)> {
    if line.len() < 35 || line[0] != b'B' || !matches!(line[24], b'A' | b'V') {
        return None;
    }
    let lat_sign = match line[14] {
        b'N' => 1.0,
        b'S' => -1.0,
        _ => return None,
    };
    let lon_sign = match line[23] {
        b'E' => 1.0,
        b'W' => -1.0,
        _ => return None,
    };
    let s = digits(&line[1..3])? * 3600 + digits(&line[3..5])? * 60 + digits(&line[5..7])?;
    let lat =
        (f64::from(digits(&line[7..9])?) + f64::from(digits(&line[9..14])?) / 60000.0) * lat_sign;
    let lon = (f64::from(digits(&line[15..18])?) + f64::from(digits(&line[18..23])?) / 60000.0)
        * lon_sign;
    altitude(&line[25..30])?; // pressure altitude: must parse, unused
    Some((s, lat, lon, altitude(&line[30..35])?))
}

/// IGC B records -> fixes (GPS altitude, t = seconds since first fix + 1).
fn igc(xcsoar: &Path, file: &str) -> Vec<Step> {
    let path = xcsoar.join(file);
    let data = fs::read(&path).unwrap_or_else(|e| {
        eprintln!("error: {}: {e}", path.display());
        process::exit(1);
    });
    let (mut t0, mut day, mut previous) = (None, 0, None);
    let mut steps = Vec::new();
    for line in data.split(|&c| c == b'\n') {
        let Some((s, lat, lon, alt)) = b_record(line) else {
            continue;
        };
        let mut s = s + day;
        // Past midnight: the time of day went back by more than 12 h.
        if previous.is_some_and(|p| s + 43200 < p) {
            day += 86400;
            s += 86400;
        }
        previous = Some(s);
        let t0 = *t0.get_or_insert(s);
        steps.push(Step::Fix(fix_of(lat, lon, alt, f64::from(s - t0 + 1))));
    }
    steps
}

#[allow(clippy::too_many_lines)] // the list of scenarios
fn scenarios(xcsoar: &Path) -> Vec<Scenario> {
    let mut list = Vec::new();
    let mut add = |name: String, settings: &[(&'static str, &str)], steps: Vec<Step>| {
        list.push(Scenario {
            name,
            settings: settings.iter().map(|&(k, v)| (k, v.to_owned())).collect(),
            steps,
        });
    };
    let glider: &[(&str, &str)] = &[("profile", "glider")];

    // Fuzz: every profile x three averaging windows.
    let mut seed = 1;
    for profile in ["glider", "paraglider", "hangglider"] {
        for average in ["15", "60", "180"] {
            let settings = [("profile", profile), ("average", average)];
            add(
                format!("fuzz-{profile}-{average}"),
                &settings,
                fuzz(seed, 400),
            );
            seed += 1;
        }
    }
    // Remaining windows, an invalid one (-> 60), a custom takeoff speed, no settings.
    for average in ["30", "90", "120", "45"] {
        let settings = [("profile", "glider"), ("average", average)];
        add(format!("fuzz-glider-{average}"), &settings, fuzz(seed, 400));
        seed += 1;
    }
    let settings = [("profile", "glider"), ("takeoff", "7")];
    add("fuzz-takeoff-7".into(), &settings, fuzz(seed, 400));
    seed += 1;
    add("fuzz-defaults".into(), &[], fuzz(seed, 400));

    // Scripted edge cases.
    let mut add_scripted = |name: &str, settings, segments: &[_], start| {
        add(
            name.into(),
            settings,
            fixes(&scripted(segments, start)).collect(),
        );
    };
    add_scripted("ground-only", glider, &[(300.0, 0.0, 0.0, 0.0)], START);
    add_scripted(
        "level-flight",
        glider,
        &[(30.0, 0.0, 0.0, 0.0), (200.0, 25.0, 0.0, 0.0)],
        START,
    );
    add_scripted(
        "climb-straight",
        glider,
        &[(30.0, 0.0, 0.0, 0.0), (200.0, 25.0, 0.0, 1.5)],
        START,
    );
    add_scripted(
        "thermal-cycle",
        glider,
        &[
            (30.0, 0.0, 0.0, 0.0),
            (60.0, 28.0, 0.0, -1.0),
            (120.0, 22.0, 6.0, 2.0),
            (90.0, 30.0, 0.0, -1.2),
            (90.0, 22.0, -6.0, 1.5),
            (120.0, 30.0, 0.0, -1.0),
        ],
        START,
    );
    add_scripted(
        "takeoff-landing",
        &[("profile", "paraglider")],
        &[
            (40.0, 0.0, 0.0, 0.0),
            (20.0, 4.0, 0.0, -0.3),
            (200.0, 10.0, 0.0, -1.0),
            (80.0, 10.0, 8.0, 0.5),
            (100.0, 10.0, 0.0, -1.0),
            (10.0, 2.0, 0.0, 0.0),
            (120.0, 0.0, 0.0, 0.0),
        ],
        START,
    );
    add_scripted(
        "near-takeoff-speed",
        &[("profile", "hangglider")],
        &[
            (30.0, 0.0, 0.0, 0.0),
            (60.0, 4.9, 0.0, -0.2),
            (60.0, 5.1, 0.0, -0.2),
            (60.0, 4.5, 0.0, -0.2),
            (60.0, 6.0, 0.0, -0.5),
            (120.0, 0.0, 0.0, 0.0),
        ],
        START,
    );
    add_scripted(
        "dateline-crossing",
        glider,
        &[(20.0, 0.0, 0.0, 0.0), (200.0, 30.0, 0.0, -1.0)],
        Start {
            lat: -16.5,
            lon: 179.97,
            trk: 90.0,
            ..START
        },
    );
    add_scripted(
        "high-latitude",
        glider,
        &[
            (20.0, 0.0, 0.0, 0.0),
            (100.0, 25.0, 0.0, -1.0),
            (120.0, 25.0, 5.0, 1.0),
            (100.0, 25.0, 0.0, -1.0),
        ],
        Start {
            lat: 78.2,
            lon: 15.6,
            ..START
        },
    );
    add_scripted(
        "sparse-fixes-4s",
        glider,
        &[
            (40.0, 0.0, 0.0, 0.0),
            (400.0, 28.0, 0.0, -1.0),
            (200.0, 22.0, 6.0, 1.5),
            (200.0, 28.0, 0.0, -1.0),
        ],
        Start { dt: 4.0, ..START },
    );
    {
        // Timestamp anomalies: repeated, gap, backwards.
        let s = scripted(
            &[
                (30.0, 0.0, 0.0, 0.0),
                (150.0, 25.0, 0.0, -1.0),
                (60.0, 22.0, 6.0, 1.0),
            ],
            START,
        );
        let mut steps: Vec<Fix> = s[..100].to_vec();
        steps.extend([s[100], s[100]]); // repeated fix
        steps.push(Fix {
            t: s[99].t,
            ..s[101]
        }); // same time as earlier fix
        steps.push(Fix {
            t: s[99].t - 5.0,
            ..s[102]
        }); // backwards
        steps.extend_from_slice(&s[103..160]);
        steps.extend(s[160..].iter().map(|f| Fix {
            t: f.t + 120.0,
            ..*f
        })); // 2 min gap
        add("time-anomalies".into(), glider, fixes(&steps).collect());
    }
    {
        // Invalid fixes (ignored), during a straight glide then in a thermal.
        let s = scripted(
            &[
                (30.0, 0.0, 0.0, 0.0),
                (100.0, 25.0, 0.0, -1.0),
                (60.0, 22.0, 6.0, 1.0),
            ],
            START,
        );
        let bad = |f: Fix| {
            [
                Fix { t: f64::NAN, ..f },
                Fix {
                    t: f64::INFINITY,
                    ..f
                },
                Fix {
                    t: f64::NEG_INFINITY,
                    ..f
                },
                Fix { alt: f64::NAN, ..f },
                Fix { lat: f64::NAN, ..f },
                Fix {
                    lon: f64::INFINITY,
                    ..f
                },
                Fix { lat: 90.5, ..f },
                Fix { lon: -180.5, ..f },
            ]
        };
        let mut steps = s[..80].to_vec();
        steps.extend(bad(s[80]));
        steps.extend_from_slice(&s[80..150]);
        steps.extend(bad(s[150]));
        steps.extend_from_slice(&s[150..]);
        add("invalid-inputs".into(), glider, fixes(&steps).collect());
    }
    {
        // Time warps: replay restarted without reset() (1 h back), then a 5 h gap,
        // then 60 s back (below the 3 min warp, above FlyingComputer's 20 s).
        let a = scripted(&[(30.0, 0.0, 0.0, 0.0), (3600.0, 25.0, 0.0, -0.1)], START);
        let b = scripted(
            &[
                (30.0, 0.0, 0.0, 0.0),
                (200.0, 25.0, 0.0, -1.0),
                (60.0, 22.0, 6.0, 1.0),
            ],
            Start { lat: 46.5, ..START },
        );
        let c = scripted(
            &[(20.0, 0.0, 0.0, 0.0), (100.0, 25.0, 0.0, -1.0)],
            Start {
                lat: 47.0,
                t0: b[b.len() - 1].t + 5.0 * 3600.0,
                ..START
            },
        );
        let d = scripted(
            &[(60.0, 25.0, 0.0, -1.0)],
            Start {
                lat: 47.1,
                alt: 900.0,
                t0: c[c.len() - 1].t - 60.0,
                ..START
            },
        );
        let steps = [a, b, c, d].concat();
        add("time-warps".into(), glider, fixes(&steps).collect());
    }
    {
        let a = scripted(
            &[
                (30.0, 0.0, 0.0, 0.0),
                (150.0, 25.0, 0.0, -1.0),
                (60.0, 22.0, 6.0, 1.0),
            ],
            START,
        );
        let b = scripted(
            &[(20.0, 0.0, 0.0, 0.0), (100.0, 25.0, 0.0, -1.0)],
            Start {
                lat: 46.2,
                t0: a[a.len() - 1].t + 10.0,
                ..START
            },
        );
        let steps = fixes(&a).chain([Step::Reset]).chain(fixes(&b)).collect();
        add("reset-mid-flight".into(), glider, steps);
    }

    // Real flights from XCSoar's test data.
    add(
        "igc-0asljd01".into(),
        glider,
        igc(xcsoar, "test/data/0asljd01.igc"),
    );
    add(
        "igc-apf-bug554".into(),
        glider,
        igc(xcsoar, "test/data/apf-bug554.igc"),
    );
    list
}

fn main() {
    let xcsoar = env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    let mut out = String::new();
    for Scenario {
        name,
        settings,
        steps,
    } in scenarios(&xcsoar)
    {
        out.push_str("@ ");
        out.push_str(&name);
        for (k, v) in settings {
            let _ = write!(out, " {k}={v}");
        }
        out.push('\n');
        for step in steps {
            match step {
                Step::Reset => out.push_str("reset\n"),
                Step::Fix(f) => {
                    let _ = writeln!(
                        out,
                        "{} {} {} {}",
                        js_num(f.lat),
                        js_num(f.lon),
                        js_num(f.alt),
                        js_num(f.t)
                    );
                }
            }
        }
    }
    print!("{out}");
}
