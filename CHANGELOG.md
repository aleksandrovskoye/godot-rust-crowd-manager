# Changelog

## [0.1.5] — Performance Update

### Added

- Configurable simulation worker count with automatic and sequential modes.
- Built-in performance profiling with average and peak processing times.
- Zombie mesh benchmark resource with Kenney CC0 licensing.
- Documentation for threading, profiling, benchmarks and rendering settings.

### Changed

- Optimized spatial hash grid and neighbor separation processing.
- Parallelized velocity calculation and movement/transform updates using Rayon.
- Optimized MultiMesh transform submission using bulk RenderingServer buffer uploads, with a fallback for per-instance colors and custom data.
- Standardized packaged dynamic library names to `rust_crowd_manager.dll`, `rust_crowd_manager.so` and `rust_crowd_manager.dylib`.
- Updated GitHub Actions packaging to avoid nested ZIP archives in workflow artifacts.

### Notes

- Existing crowd spawning and combat API methods remain available.
- Dynamic per-agent spawning and stable agent IDs are planned for a future Gameplay API update, not included in this release.
- Disabling Depth Prepass is an optional benchmark tuning recommendation, not an automatic plugin setting.

## [0.1.0] — Initial release

- Initial Rust-based crowd simulation, target tracking, separation, obstacle handling and radius-based combat API.
