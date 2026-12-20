# Changelog

All notable changes to this package are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and versions follow [Semantic Versioning](https://semver.org/).

## [0.2.0] - 2026-12-20

### Added

- The npm archive now includes `CHANGELOG.md` (#8).

### Changed

- `computeFromFix` is about 7 times faster: it returns the same plain object,
  with the same keys (#9).
- The docs of `setAverageTime` now say that the window counts accepted fixes,
  not seconds: at 10 fixes/s, or with sparse fixes, `averageGr` may stay 0.
  They also say when `setAverageTime` and `setProfile` take effect (#5).
- The docs of `computeTrack` now say that each read of `gr`, `averageGr`,
  `circling` or `flying` copies the whole array: read it once, outside
  loops (#9).

### Fixed

- `computeFromFix` ignores a fix with a latitude, longitude, altitude or time
  that is not finite, or a position outside the globe, and returns the
  current outputs; before, such a fix could freeze the glide ratio or stop
  circling detection for good. In `computeTrack` an invalid fix repeats the
  previous entry (#3).
- `setTakeoffSpeed` ignores values that are not finite and positive (#3).
- When time goes back by 3 minutes or more (e.g. a replay restarted without
  `reset()`) or jumps forward by more than 4 hours, the flight is reset,
  keeping the settings; before, a flying aircraft could be reported on the
  ground with a frozen glide ratio until time caught up (#2).

## [0.1.0] - 2026-12-19

### Added

- `computeTrack(lat, lon, alt, timeSec, profile)` computes the glide ratio of
  a whole track in one call, from `Float64Array`s, with the same results as
  feeding `GlideRatioComputer` fix by fix (#1).

## [0.0.0] - 2026-12-19

### Added

- First release: `GlideRatioComputer` computes the instantaneous and average
  glide ratio fix by fix (`computeFromFix`, `reset`, `setAverageTime`,
  `setTakeoffSpeed`, `setProfile` with `glider`, `hangglider` or
  `paraglider`), with takeoff, landing and circling detection, translated
  from XCSoar and checked against its C++ output.
- Installable from the GitHub release as an npm package
  (`glide-ratio-<version>.tgz`) or as a classic script
  (`glide_ratio_bundle.js`, `.wasm` inlined, works from `file://`).

[0.2.0]: https://github.com/flyingtof/wasm-glide-ratio/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/flyingtof/wasm-glide-ratio/compare/v0.0.0...v0.1.0
[0.0.0]: https://github.com/flyingtof/wasm-glide-ratio/releases/tag/v0.0.0
