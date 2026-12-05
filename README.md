# Rust Crowd Manager for Godot 4

![Rust Crowd Manager](.github/assets/screenshot-logo.jpg) 

A high-performance, multithreaded 3D crowd simulation plugin for **Godot 4**, written in **Rust** (`gdext`) and powered by `rayon` and `MultiMeshInstance3D`. Designed for games featuring massive hordes, large-scale battles, and dynamic swarm movement without GDScript overhead.

<p align="center">
  <img src=".github/assets/worktest.gif" alt="Demonstration" width="100%">
</p>

## Features

- **Native Rust Performance:** Uses `rayon` parallel iterators and a Spatial Hash Grid (`O(N)`) to calculate neighbor separation, target pursuit, and obstacle avoidance across all available CPU cores without GDScript overhead.
- **Zero-Code Obstacle Detection:** Automatically scans the scene on startup for any `MeshInstance3D` (`BoxMesh` or `CylinderMesh`) added to the `"crowd_obstacle"` group, supporting arbitrary Y-axis rotations and dynamic runtime updates.
- **Target Tracking & Personal Space:** Assign any `Node3D` to `target_node` in the Inspector (or pass coordinates via `target_position`) with a configurable `target_radius` buffer so enemies surround the player without clipping inside.
- **Built-in Combat API:** Fast spatial queries to detect enemies within attack range of the player and instantly remove single or multiple agents on hit.

## Installation

1. Copy the `addons/aleksandrovskoye_crowd` folder into your Godot 4 project's `res://addons/` directory.
2. Reload your project (`Project -> Reload Current Project`).
3. Add a **`RustCrowdManager`** node (inherits from `MultiMeshInstance3D`) to your 3D scene.

*(Note: Precompiled binaries are provided for **Windows (`x86_64`)**, **Linux (`x86_64`)**, and **macOS (Universal: Intel & Apple Silicon)** via automated GitHub Actions builds. Full Rust source code is included in addons/aleksandrovskoye_crowd/rust/ in this repository if you wish to compile it manually.)*

## Running the Demo Scene

This repository includes a ready-to-play demo arena in the addons/aleksandrovskoye_crowd/demo/ folder: 

1. Open `res://addons/aleksandrovskoye_crowd/demo/demo_arena.tscn` in Godot 4 and press **`F5`** (or **`F6`** to run the current scene).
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
Remove agents on hit and retrieve their world positions to spawn particles or loot:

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
| `target_position` | `(0, 0, 0)` | World coordinates target used when `target_node` is not assigned. |
| `target_radius` | `0.8` | Minimum stopping distance around the target node. |
| `dynamic_obstacles` | `false` | If enabled, re-scans `"crowd_obstacle"` transforms every physics frame for moving walls/doors. |


## Project Status & Support

This is a **hobby open-source project** created for fun and experimentation. It is provided *"as-is"* without guaranteed schedules for updates or active support. 
Feel free to use it in your games, fork it, or open a Pull Request if you'd like to add new features!

If this plugin saved you time or helped with your project, you can support my work here: **[Support on Lava.top](https://app.lava.top/aleksandrovskoye?tabId=donate)** ☕


## License

Released under the [MIT License](LICENSE).
