# Changelog

All notable changes to this package are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and versions follow [Semantic Versioning](https://semver.org/).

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

[0.1.0]: https://github.com/flyingtof/wasm-glide-ratio/compare/v0.0.0...v0.1.0
[0.0.0]: https://github.com/flyingtof/wasm-glide-ratio/releases/tag/v0.0.0
