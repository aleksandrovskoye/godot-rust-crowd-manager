# Changelog

## [0.2.1] — Compatibility and Documentation Update

This update focuses on broader Godot compatibility, built-in API documentation, and improvements to the example scenes and release workflow.

### Added

- Built-in Godot class documentation for `RustCrowdManager`, including descriptions of properties, methods and signals. Open the class reference from the editor with F1.
- An F2 shortcut in the demo scenes to toggle the HUD.

### Changed

- Lowered the minimum supported Godot version to 4.4 by compiling godot-rust with the `api-4-4` feature and updating the GDExtension compatibility setting.
- Renamed the Arena and Gameplay API demos to Playground and Unit Management, respectively.
- Reorganized demo resources and scene files, and refined obstacle layouts and demo settings.
- Made the experimental crowd shadow feature opt-in by default. The demo scenes use standard Godot shadows.

### Documentation

- Enabled godot-rust's `register-docs` feature to expose integrated API documentation in the Godot editor.
- Updated preview images to reflect the Playground and Unit Management demos, Inspector settings and built-in API documentation.
- Thanks to DarkMessiah for contributing the built-in API documentation.

### Compatibility and validation

- Godot 4.4.1 loading was verified on Windows after rebuilding the extension against the Godot 4.4 API.
- Godot 4.2 and 4.3 are not supported by this release.
- The gameplay API introduced in 0.2.0 remains available. The experimental crowd shadow API is retained.
- Performance measurements in historical changelog entries refer to the releases in which they were recorded.

## [0.2.0] — Gameplay API Update

This update expands Rust Crowd Manager from a crowd simulation extension into a programmable foundation for custom gameplay systems. The free MIT-licensed core exposes 120 methods, 8 signals and 17 Inspector properties.

### Added

- Stable, positive 64-bit agent IDs that are not reused during the lifetime of a manager, including after clearing or respawning the crowd.
- Runtime single and batch spawning, removal, existence checks and empty initial crowds.
- Configurable initial capacity and population limit, automatic MultiMesh capacity growth, explicit capacity reservation and distance-based despawning. A limit of zero means no user-defined population cap.
- Individual movement speed and target overrides, teleportation, velocity access and batch movement operations.
- Native radius, rectangle, cone, segment, nearest-agent, K-nearest and agent raycast queries, plus bulk state access.
- Individual and batch pause controls. Paused agents remain visible and participate in neighbor separation as obstacles to moving agents.
- Additive horizontal impulses with exponential decay, suitable for implementing knockback.
- Per-agent colors and uniform visual scale, with individual and batch setters and resets.
- Integer tags and bit masks, metadata queries and mask-filtered spatial queries. Masks filter queries rather than movement or separation.
- Managed per-agent RGBA custom data for shaders, facing overrides, animation speed and animation phase controls.
- Target arrival state, configurable arrival radii and hysteresis to reduce repeated arrival/exit transitions.
- Eight deferred signals: `agents_spawned`, `agents_removed`, `agents_cleared`, `agent_count_changed`, `capacity_changed`, `agent_limit_reached`, `agents_reached_target` and `agents_left_target`.
- Runtime cylinder and rotated-box obstacles with stable obstacle IDs, creation, updates, removal and enumeration. Managed obstacles survive scene rescans and crowd respawns.
- A Gameplay API demo with three configurable spawners, individual targets, visual variation, population controls and an event-driven HUD.

### Changed

- Reworked agent storage around dense arrays and ID-to-index lookup. Removal uses swap-remove; instance indices are not stable agent identifiers.
- Separated active population from allocated MultiMesh capacity. Removing agents does not automatically shrink capacity.
- Extended bulk RenderingServer uploads to support managed colors and custom data, with buffer layouts matching enabled channels.
- Optimized large visual batches with bulk uploads while retaining per-instance updates for smaller batches and externally managed custom data.
- Integrated per-agent movement, visual state and arrival checks into the multithreaded simulation.
- Batched lifecycle and arrival notifications and deferred signal delivery to avoid reentrant Rust borrows.
- Kept legacy combat and obstacle APIs available; legacy removals now participate in lifecycle notifications.
- Unified the Arena and Gameplay demo HUD presentation, including population, capacity and profiling information.

### Fixed

- Reset stale profiler statistics when the crowd becomes empty, no MultiMesh is available, profiling is disabled during processing, or the crowd is respawned.
- Reject invalid horizontal coordinates and negative or non-finite radii in legacy radius queries and combat methods.
- Use double-precision distance calculations for radius queries and legacy combat selection to avoid squared-distance overflow for large finite inputs.
- Validate legacy cylinder and box obstacle geometry before insertion.
- Provide deterministic escape from the center of a cylinder obstacle for unpaused agents.
- Preserve manager-owned visual state across dense-slot removal and capacity growth; preserve externally supplied custom data during explicit capacity reservation.

### Documentation

- Updated [README](README.md) for the Gameplay API release.
- Added [API Reference](docs/API_REFERENCE.md), [Getting Started](docs/GETTING_STARTED.md), [Examples](docs/EXAMPLES.md), [Performance Guide](docs/PERFORMANCE.md) and [Limitations](docs/LIMITATIONS.md).
- Documented stable IDs, batch return values, signal timing, filtering semantics, visual channels, capacity management and current architectural limits.
- Included examples for wave spawning, squad commands, targeting, custom health and damage, knockback, arrival events and moving obstacles.

### Validation and performance

- Final development checks: 55 regression checks, 23 combined stress checks and 6 benchmark checks passed; both demos passed the final manual checklist.
- Combined stress test: 35,000 active agents, 100 replacement cycles, 535,000 agents created, 3,535,000 agent-state checks and 10,000 obstacle updates.
- On Ryzen 5 5600 with 10 Rust workers at 60 Hz, 35,000 agents averaged 5.29 ms for core simulation and 5.44 ms with the visual API scenario enabled.
- The full gameplay benchmark with 100 moving obstacles averaged 6.78 ms in Rust, or 6.84 ms including separately measured obstacle update calls.
- Rendered demo snapshots with 35,000 zombie models at 2560×1440 on RTX 4070 Ti: 143 FPS idle and 193 FPS moving.
- Native filtered radius queries were 4.60× faster than the equivalent GDScript filtering benchmark on the tested machine.

See the [Performance Guide](docs/PERFORMANCE.md) for methodology and historical comparisons. These measurements are not performance guarantees or proof of leak-free operation.

### Compatibility and notes

- The simulation remains horizontal (XZ); terrain following, vertical physics and global pathfinding are not included.
- Spatial gameplay queries currently scan the active population. Obstacle processing scales with agent and obstacle counts.
- Collision correction is discrete, not continuous collision detection. Overlapping obstacles and exactly overlapping agents have limitations.
- Agent scale is visual only. Tags and masks do not change collision behavior. The core does not include built-in health, damage or skeletal animation systems.
- Enable managed color and custom-data channels before crowd initialization. External custom data is not guaranteed to follow agent IDs through automatic growth or swap-remove; use managed custom data for that purpose.
- Existing scripts can continue using legacy spawning and combat methods. Use stable IDs instead of MultiMesh indices for new gameplay systems.
- Windows development validation is complete; final Linux and macOS build/runtime compatibility and older Godot versions have not yet been verified.
- Depth Prepass remains an optional project-side tuning setting. The extension does not change global rendering settings.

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
