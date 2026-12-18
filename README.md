# Rust Crowd Manager for Godot 4

![Rust Crowd Manager](.github/assets/screenshot-logo.jpg)

**v0.2.1 — Compatibility and Documentation Update** · MIT License · Free and Open Source

A high-performance, multithreaded 3D crowd simulation and management extension for Godot 4, written in Rust using gdext, Rayon and MultiMeshInstance3D.

Designed to efficiently simulate, render and manage large populations of agents without the overhead of individual scene nodes or physics bodies. Provides an extensive Gameplay API for building custom behaviors, interactions and gameplay systems.

Control crowds and individual agents directly from GDScript. No Rust programming is required to use the packaged extension. Built-in class documentation is available in the Godot editor.

[Download releases](https://github.com/aleksandrovskoye/godot-rust-crowd-manager/releases) · [Godot Asset Library](https://godotengine.org/asset-library/asset/5651) · [Godot Asset Store](https://store.godotengine.org/asset/aleksandrovskoye/rust-crowd-manager/) · [Documentation](docs/GETTING_STARTED.md)

### Massive Crowd Simulation — 35,000 Agents
<p align="center">
  <img src=".github/assets/worktest1.gif" alt="Crowd simulation demonstration" width="100%">
</p>

### Gameplay API — Individual Agent Control
<p align="center">
  <img src=".github/assets/worktest2.gif" alt="Crowd simulation demonstration" width="100%">
</p>

## What's new in v0.2.1?

- **Godot 4.4 support:** the extension now targets the Godot 4.4 API.
- **Built-in API documentation:** access property, method and signal descriptions for `RustCrowdManager` directly in the editor through F1. Thanks to @DarkMessiah for the documentation contribution.
- **Updated demo scenes:** Playground and Unit Management, with reorganized resources and updated layouts and settings.
- **HUD toggle:** press F2 to hide or show the demo HUD.
- **Standard Godot shadows:** the experimental shared crowd shadow feature is disabled by default and remains available as an opt-in option.

See the [Changelog](CHANGELOG.md) for all changes.

## Gameplay API

The Gameplay API expands the original crowd simulation into a programmable foundation for your own gameplay systems: **120 public methods, 8 signals and 17 Inspector properties**.

- **Agent lifecycle:** stable IDs, individual and batch spawning/removal, population limits and reusable MultiMesh capacity.
- **Individual movement:** speed and target overrides, teleportation, velocity access, pause/resume and decaying impulses.
- **Batch API:** configure thousands of agents with fewer GDScript-to-Rust calls.
- **Spatial queries:** radius, rectangle, cone, segment, nearest and K-nearest searches, plus agent raycasts in the XZ plane.
- **Metadata:** integer tags and bitmask filtering for factions, unit types and gameplay selection.
- **Visual control:** per-agent colors, uniform scale, custom shader data, facing and procedural animation speed/phase.
- **Target arrival:** configurable detection radii, hysteresis and arrival/departure signals.
- **Dynamic obstacles:** create, update and remove cylinders and rotated boxes using stable obstacle IDs.
- **Lifecycle signals:** deferred batch notifications for spawning, removal, clearing, population, capacity and limits.

Build your own combat, health, targeting and animation systems using the public API.

## Core simulation

- Native Rust simulation with Rayon parallel processing and a spatial hash grid for local separation.
- Shared or individual targets, local steering and obstacle correction.
- Bulk RenderingServer uploads, including managed instance colors and custom data.
- Automatic or manually configured simulation worker counts.
- Optional shared crowd shadow texture (disabled by default) and built-in CPU profiler.
- Scene obstacle discovery using the `crowd_obstacle` group.

## Performance

Final v0.2.0 development measurements with **35,000 agents** on a Ryzen 5 5600, RTX 4070 Ti and 16 GB RAM, using 10 simulation workers at 60 Hz.

| Scenario | Average CPU time |
|---|---:|
| Core simulation | 5.29 ms |
| Visual API and individual overrides | 5.44 ms |
| Gameplay configuration + 100 moving obstacles | 6.78 ms |
| Same scenario including obstacle API updates | 6.84 ms |

These simulation benchmarks used a camera-free test scene. The visual configuration added approximately 2.88% to the baseline Rust processing time. The combined obstacle scenario includes separately measured GDScript obstacle update calls, not the entire engine frame.

### Rendered arena demo (historical benchmarks)

**Test hardware:** AMD Ryzen 5 5600, NVIDIA GeForce RTX 4070 Ti (12 GB), 16 GB RAM.

| Version | Idle FPS | Moving FPS |
|---|---:|---:|
| v0.1.5 | 147 | 180 |
| v0.2.0 | 143 | 193 |

35,000 zombie models, 703 base triangles per model (24.605 million instance triangles before render passes), 2560 × 1440 resolution, Forward+ renderer, VSync and Depth Prepass disabled.

These results represent observed performance snapshots rather than controlled A/B benchmark averages or guaranteed FPS.

v0.2.0 validation included 84 automated checks and a combined stress test that created 535,000 agents across 100 replacement cycles with 35,000 active agents. See the [Performance Guide](docs/PERFORMANCE.md) for methodology, historical thread scaling, batch timings, spatial queries and optimization advice.

**Rendering tip:** disabling Depth Prepass in Project Settings → Rendering → Driver improved performance in the benchmark scene. This is optional and may affect other scenes differently. The extension never changes this project-wide setting automatically.

## Installation

**Requirements:**
- Minimum Godot version: 4.4
- Godot 4.4.1 extension loading verified on Windows; previous development testing used Godot 4.7.2.

1. Download the packaged ZIP from [GitHub Releases](https://github.com/aleksandrovskoye/godot-rust-crowd-manager/releases).
2. Copy `addons/aleksandrovskoye_crowd` into your project's `addons/` directory.
3. Reload the project using **Project → Reload Current Project**.
4. Add a `RustCrowdManager` node to a 3D scene.

The extension inherits from `MultiMeshInstance3D`. Use a native binary matching your operating system and architecture. The build targets are Windows x86_64, Linux x86_64 and universal macOS (Intel and Apple Silicon); consult the release assets for actual availability. Windows is the primary tested platform. Linux and macOS runtime compatibility and every Godot version above the minimum have not been independently verified for this release. Godot 4.2 and 4.3 are not supported. The descriptor's minimum version is not a guarantee of compatibility.

## Quick start

Set **Count** to `0`, **Initial Capacity** to `1000`, and optionally enable **Agent Colors** before running the scene. Keep the manager and its parent transforms at identity. A fallback capsule mesh is created if no MultiMesh is assigned.

Attach a script to the parent of the manager:

```gdscript
extends Node3D

@onready var crowd = $RustCrowdManager

func _ready() -> void:
    var positions := PackedVector3Array()
    for i in range(1000):
        positions.append(Vector3(randf_range(-30.0, 30.0), 0.0,
            randf_range(-30.0, 30.0)))

    var ids: PackedInt64Array = crowd.spawn_agents(positions)
    var valid_ids := PackedInt64Array()
    for id in ids:
        if id != 0:
            valid_ids.append(id)

    crowd.set_agents_speed(valid_ids, 6.0)
    crowd.set_agents_target(valid_ids, Vector3(20, 0, 20))
    crowd.set_agents_color(valid_ids, Color.GREEN)
```

For visible instance colors, enable **Vertex Color → Use as Albedo** on the mesh material or use a shader that consumes instance colors. Add a floor, camera and light to view the crowd.

### Query and interact

```gdscript
# Find a nearby agent, then apply knockback.
var id: int = crowd.get_nearest_agent(Vector3.ZERO, 10.0)
if id != 0:
    crowd.apply_agent_impulse(id, Vector3(12, 0, 0))

# Remove agents in an area using stable IDs.
var hits: PackedInt64Array = crowd.get_agent_ids_in_radius(Vector3.ZERO, 5.0)
crowd.remove_agents(hits)
```

### Dynamic obstacles

Add a `MeshInstance3D` with a BoxMesh or CylinderMesh to the `crowd_obstacle` group for scene discovery, or manage obstacles directly:

```gdscript
var obstacle_id: int = crowd.create_box_obstacle(10.0, 0.0, 4.0, 2.0, 0.0)
if obstacle_id != 0:
    crowd.update_box_obstacle(obstacle_id, 12.0, 0.0, 4.0, 2.0, PI / 4.0)
```

Runtime obstacles survive scene rescans. Box dimensions are full sizes and yaw is in radians.

## Included demos

Open the corresponding scene under `res://addons/aleksandrovskoye_crowd/demo/` and press **F6**.

### Playground

`res://addons/aleksandrovskoye_crowd/demo/playground/playground.tscn`

Large crowd pursuit, separation, obstacles, procedural animation, standard Godot shadows, combat and profiling.

| Control | Action |
|---|---|
| WASD / Arrow keys | Move player |
| Left mouse button | Melee attack |
| Right mouse button | Explosion |
| R | Respawn crowd |
| F2 | Toggle HUD |

### Unit Management

`res://addons/aleksandrovskoye_crowd/demo/unit_management/unit_management.tscn`

Three runtime spawners with different speeds, colors, scales and individual destinations. Includes a live population and event HUD.

| Control | Action |
|---|---|
| 1 / 2 | Follow player / Individual targets |
| 3 / 4 / 5 | Toggle slow / normal / fast spawner |
| 6 | Toggle all spawners |
| C | Clear agents |
| WASD / Arrow keys | Move player |
| Left / right mouse button | Melee / explosion |
| F2 | Toggle HUD |

## Documentation

The full `RustCrowdManager` class reference is integrated into the Godot editor. Press **F1** and search for `RustCrowdManager` to inspect its properties, signals and methods without leaving your project.

| Guide | Description |
|---|---|
| [Getting Started](docs/GETTING_STARTED.md) | Installation, first crowd and configuration |
| [API Reference](docs/API_REFERENCE.md) | All 120 methods, 8 signals and 17 properties |
| [Examples](docs/EXAMPLES.md) | Wave spawners, RTS orders, tower defense, combat and shaders |
| [Performance](docs/PERFORMANCE.md) | Benchmarks, profiling and optimization |
| [Limitations](docs/LIMITATIONS.md) | Architecture, compatibility and current scope |
| [Changelog](CHANGELOG.md) | Release history |

## Important usage notes

- Simulation is planar (XZ); terrain following, vertical physics and global pathfinding are not implemented.
- Agents are lightweight data, not individual Godot nodes. IDs are stable during an agent's lifetime; MultiMesh slot indices are not.
- Queries use agent positions, not mesh collision shapes. Agent raycasts do not test walls. Public spatial queries currently scan the active population.
- Visual scale does not change collision radius. Animation is procedural, not skeletal.
- Use managed custom data for reliable per-agent shader values through population changes.
- Prefer batch operations, preallocate capacity and stagger frequent gameplay queries. Automatic threading uses available logical CPUs minus two (minimum one), and sequential simulation below 1,024 agents.
- Signals are deferred; event payloads describe the operation or transition, not necessarily the current live state when received.

See [Limitations](docs/LIMITATIONS.md) for details and workarounds.

## Roadmap

| Version | Planned focus |
|---|---|
| v0.3.0 | Advanced Crowd Behavior — improved steering, individual separation settings, zones, debugging, and Inspector organization and presets |
| v0.4.0 | Terrain & Vertical Movement — height sampling, slopes and vertical state |
| v0.5.0 | Large World & Navigation — pathfinding, flow fields, spatial indexing and streaming |

The roadmap is provisional, without guaranteed dates. Optional future combat and animation extensions may provide ready-made gameplay systems.

## Building from source

Install Rust and Cargo, then run from the repository root:

```sh
cd addons/aleksandrovskoye_crowd/rust
cargo fmt --check
cargo check --release --locked
cargo build --release --locked
```

Copy the resulting dynamic library from `target/release/` to the add-on's `bin/` directory. The intended packaged names are `rust_crowd_manager.dll`, `rust_crowd_manager.so` and `rust_crowd_manager.dylib`. Cargo normally adds a `lib` prefix on Unix platforms. Ensure the actual filenames match the `.gdextension` descriptor. GitHub Actions handles staging for packaged builds. Download a packaged release if you want to use prebuilt binaries without compiling Rust.

## Project status and support

This is a hobby open-source project, provided as-is without guaranteed update schedules or active support. Contributions, bug reports and feedback are welcome through [GitHub Issues](https://github.com/aleksandrovskoye/godot-rust-crowd-manager/issues) and [Discussions](https://github.com/aleksandrovskoye/godot-rust-crowd-manager/discussions).

If the project saved you time, you can optionally [support development on Lava.top](https://app.lava.top/aleksandrovskoye?tabId=donate).
Donations are not required to use the core, but every contribution is greatly appreciated and provides strong motivation to keep the project alive, continue development, and improve it over time.

## License

The extension code is released under the [MIT License](LICENSE).

The zombie model used in the demo is provided by [Kenney](https://kenney.nl/) under [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/), separately from the code license.
