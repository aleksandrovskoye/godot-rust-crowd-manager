# Rust Crowd Manager for Godot 4

![Rust Crowd Manager](.github/assets/screenshot-logo.jpg) 

A high-performance, multithreaded 3D crowd simulation plugin for **Godot 4**, written in **Rust** (`gdext`) and powered by `rayon` and `MultiMeshInstance3D`. Designed for games featuring massive hordes, large-scale battles, and dynamic swarm movement without GDScript overhead.

<p align="center">
  <img src=".github/assets/worktest.gif" alt="Demonstration" width="100%">
</p>

**Version 0.1.5 — Performance Update**

## Features

- **Native Rust Performance:** Uses Rayon parallel iterators and a spatial hash grid for local neighbor separation, target pursuit, and obstacle handling in native Rust. Performance depends on crowd density and scene complexity.
- **Zero-Code Obstacle Detection:** Automatically scans the scene on startup for any `MeshInstance3D` (`BoxMesh` or `CylinderMesh`) added to the `"crowd_obstacle"` group, supporting arbitrary Y-axis rotations and dynamic runtime updates.
- **Target Tracking & Personal Space:** Assign any `Node3D` to `target_node` in the Inspector (or pass coordinates via `target_position`) with a configurable `target_radius` buffer to help keep agents outside the target.
- **Built-in Combat API:** Radius queries to detect enemies within attack range of the player and instantly remove single or multiple agents on hit.

- **Configurable Multithreading:** Automatic worker selection, sequential mode, and explicit worker counts.
- **Optimized Rendering:** Bulk MultiMesh transform uploads through RenderingServer when per-instance colors and custom data are disabled.
- **Crowd Shadows:** Optional shared crowd shadow texture.
- **Performance Profiling:** Built-in timings for simulation and rendering submission.

## Performance Benchmarks

Observed FPS snapshots with 35,000 agents using a 703-triangle zombie mesh (24,605,000 base instance triangles).

| CPU | GPU | Idle FPS | Moving FPS |
| :--- | :--- | ---: | ---: |
| Intel Core i5-13400 | NVIDIA RTX 4060 Ti | 101 | 109 |
| AMD Ryzen 5 5600 | NVIDIA RTX 4070 Ti | 147 | 180 |

Test configuration: Godot 4.7.2, Forward+, 2560 × 1440, automatic simulation threads, crowd shadows enabled, Depth Prepass disabled. These are individual observed readings, not averaged or guaranteed FPS. Base triangle count does not represent total GPU work across render passes.

**Rendering tip:** Disabling Depth Prepass in Project Settings → Rendering → Driver improved performance in the benchmark scene. This is optional and may affect other scenes differently. The plugin does not change this project-wide setting automatically.

## Installation

1. Download the packaged ZIP from [GitHub Releases](https://github.com/aleksandrovskoye/godot-rust-crowd-manager/releases) and extract it. Copy the `addons/aleksandrovskoye_crowd` folder into your Godot 4 project's `res://addons/` directory.
2. Reload your project (`Project -> Reload Current Project`).
3. Add a **`RustCrowdManager`** node (inherits from `MultiMeshInstance3D`) to your 3D scene.

*(Note: Precompiled binaries are provided for **Windows (`x86_64`)**, **Linux (`x86_64`)**, and **macOS (Universal: Intel & Apple Silicon)** via automated GitHub Actions builds. Full Rust source code is included in addons/aleksandrovskoye_crowd/rust/ in this repository if you wish to compile it manually.)*

## Running the Demo Scene

This repository includes a ready-to-play demo arena in the addons/aleksandrovskoye_crowd/demo/ folder: 

1. Open `res://addons/aleksandrovskoye_crowd/demo/demo_arena.tscn` in Godot 4 and press **`F6`** to run the current scene.
2. **Controls:**
   - **`WASD` / `Arrow Keys`:** Move the player capsule around the arena.
   - **`Left Mouse Button (LMB)`:** Melee AoE strike around the player.
   - **`Right Mouse Button (RMB)`:** Ranged explosion at the mouse cursor position.
   - **`R`:** Respawn the entire crowd.

## Quick Start & Combat API

### 1. Setting up Obstacles
Select any static wall, pillar, or crate (`MeshInstance3D` with `BoxMesh` or `CylinderMesh`), go to **Node -> Groups**, and add it to the **`crowd_obstacle`** group. `RustCrowdManager` will automatically register its bounds on start.

### 2. Enemy Attack Radius (Damaging the Player)
When enemies reach the player and stop at `target_radius`, you can check how many agents are within melee attack range around the player using `get_agents_in_radius(center, radius)`:

```gdscript
extends CharacterBody3D

@onready var crowd = $"../RustCrowdManager"
var hp: float = 100.0

func _physics_process(delta: float) -> void:
	# Check for agents within enemy attack range (slightly larger than target_radius)
	var attack_range = crowd.target_radius + 0.8
	var attackers: PackedVector3Array = crowd.get_agents_in_radius(global_position, attack_range)

	if attackers.size() > 0:
		hp = max(0.0, hp - attackers.size() * 10.0 * delta)
```

### 3. Player Attacks (Single-Target & AoE)
Remove agents on hit and retrieve their simulation positions to spawn particles or loot:

```gdscript
# Single-target hit (e.g., bullet impact): returns killed agent position or Vector3.INF
var hit_pos: Vector3 = crowd.kill_nearest_agent(bullet.global_position, 0.8)
if hit_pos != Vector3.INF:
	spawn_hit_effect(hit_pos)

# Area-of-effect (AoE) attack: kills all agents inside radius and returns their positions
var killed_positions: PackedVector3Array = crowd.kill_agents_in_radius(explosion_pos, 5.0)
for pos in killed_positions:
	spawn_explosion_effect(pos)
```

## Inspector Properties

| Property | Default | Description |
| :--- | :--- | :--- |
| `count` | `5000` | Number of agents spawned in the crowd. |
| `spawn_radius` | `40.0` | Radius of the initial circular spawn area. |
| `move_speed` | `6.0` | Movement speed of agents. |
| `separation_radius` | `1.1` | Personal space radius between neighboring agents. |
| `separation_force` | `12.0` | Repulsion strength keeping agents from stacking. |
| `target_node` | `null` | Optional `Node3D` target (e.g., Player) that the crowd automatically follows. |
| `target_position` | `(0, 0, 0)` | Target coordinates used when `target_node` is not assigned. |
| `target_radius` | `0.8` | Target-node spacing radius used by the simulation. |
| `dynamic_obstacles` | `false` | If enabled, re-scans `"crowd_obstacle"` transforms every physics frame for moving walls/doors. |


| `simulation_threads` | `0` | Automatic worker selection (0), sequential (1), or explicit worker count (2+). |
| `enable_profiling` | `false` | Collect internal performance timings. |
| `enable_crowd_shadow` | `true` | Update the shared crowd shadow texture. |
| `shadow_area_size` | `160.0` | Width of the shadow coverage area. |

## Multithreading

- `0` (default): automatic selection, normally available logical CPUs minus two, with at least one worker. Crowds below 1,024 agents use sequential simulation in automatic mode.
- `1`: sequential main simulation loops.
- `2+`: requested worker count, capped at available logical CPUs.

```gdscript
crowd.configure_simulation_threads(0)
print(crowd.get_active_simulation_threads())
```

Worker changes take effect during simulation. The active thread count refers to the main simulation worker pool, not all engine or Rayon activity.

## Performance Profiling

Enable `enable_profiling` and read `get_profile_stats()` from GDScript. The returned `PackedFloat32Array` contains timings in milliseconds:

| Index | Measurement |
| ---: | :--- |
| 0 | Spatial grid |
| 1 | Separation, target pursuit and velocity calculation |
| 2 | Movement, obstacle correction and procedural animation |
| 3 | RenderingServer submission |
| 4 | Crowd shadow update |
| 5 | Total Rust physics processing |
| 6 | Peak total processing time |

Statistics are updated every 30 profiled physics ticks. Indices 0–5 are averages; index 6 is the peak for that window. Rendering submission time is CPU-side, not GPU render time.

## Current Scope

Agents move on the XZ plane and share a target and movement speed within each manager. Animation is procedural mesh movement, not skeletal animation. For the current implementation, keep the manager at the world origin with identity rotation and scale when using world-space targets and queries.

`spawn_crowd()` replaces the entire crowd; incremental spawning, stable agent IDs, individual targets and speeds are not yet available. Full navigation/pathfinding and terrain following are outside the current implementation. A future Gameplay API update is planned.

## Building from Source

With Rust and Cargo installed, run from the repository root:

```sh
cd addons/aleksandrovskoye_crowd/rust
cargo build --release
```

Copy the resulting dynamic library from `target/release/` into the add-on's `bin/` directory. The packaged filenames are `rust_crowd_manager.dll`, `rust_crowd_manager.so`, and `rust_crowd_manager.dylib`. Cargo normally prefixes Unix library outputs with `lib`; rename those files to match the `.gdextension` configuration. GitHub Actions handles this for packaged builds.

## Project Status & Support

This is a **hobby open-source project** created for fun and experimentation. It is provided *"as-is"* without guaranteed schedules for updates or active support. 
Feel free to use it in your games, fork it, or open a Pull Request if you'd like to add new features!

If this plugin saved you time or helped with your project, you can support my work here: **[Support on Lava.top](https://app.lava.top/aleksandrovskoye?tabId=donate)** ☕


## License

The Rust Crowd Manager code is released under the [MIT License](LICENSE).

The zombie model used in the demo is provided by [Kenney](https://kenney.nl/) under [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/). Its license is separate from the plugin code license.

## Changelog

See [CHANGELOG.md](CHANGELOG.md) for release changes.
