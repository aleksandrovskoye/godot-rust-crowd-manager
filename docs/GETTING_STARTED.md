# Rust Crowd Manager — Getting Started

Create and control thousands of agents in Godot 4 using a single `RustCrowdManager` node. No individual agent scenes, physics bodies or Rust programming are required to use the packaged extension.

## 1. Installation

1. Download the packaged release ZIP from [GitHub Releases](https://github.com/aleksandrovskoye/godot-rust-crowd-manager/releases).
2. Extract it and copy `addons/aleksandrovskoye_crowd` into your project's `addons` directory.
3. Reload the project using **Project > Reload Current Project**.
4. Open a 3D scene and search for `RustCrowdManager` in the Add Node dialog.

Use a release package containing a native library for your operating system and CPU architecture. The GDExtension descriptor must reference the actual library files. A source-only archive is not a substitute for the compiled extension. Rust is only needed when building from source.

The minimum supported Godot version is **4.4**. Loading was verified on Windows with Godot 4.4; previous development testing used Godot 4.7.2. Godot 4.2 and 4.3 are not supported. Check the release notes for packaged platforms and tested engine versions.

### Built-in API documentation

Press **F1** in the Godot editor and search for `RustCrowdManager` to open its integrated class reference. It contains descriptions of the Inspector properties, methods and signals. See the [API Reference](API_REFERENCE.md) for additional integration details.

## 2. Try the included demos

Open a demo scene and press **F6** to run it.

### Playground

`res://addons/aleksandrovskoye_crowd/demo/playground/playground.tscn`

Demonstrates large crowds, pursuit, separation, obstacles, procedural animation, combat and the CPU profiler.

| Control | Action |
|---|---|
| WASD / Arrow keys | Move player |
| Left mouse button | Melee attack |
| Right mouse button | Explosion |
| R | Respawn crowd |
| F2 | Toggle HUD |

### Unit Management

`res://addons/aleksandrovskoye_crowd/demo/unit_management/unit_management.tscn`

Demonstrates runtime spawning, three groups with different speeds, colors and scales, individual targets, population limits and lifecycle signals.

| Control | Action |
|---|---|
| 1 | Follow player |
| 2 | Individual targets |
| 3 / 4 / 5 | Toggle slow / normal / fast spawner |
| 6 | Toggle all spawners |
| C | Clear agents |
| WASD / Arrow keys | Move player |
| Left / right mouse button | Melee / explosion |
| F2 | Toggle HUD |

## 3. Create your first crowd

Create a new 3D scene with the following structure:

```text
Main (Node3D)
├── RustCrowdManager
├── Floor (MeshInstance3D)
├── Camera3D
└── DirectionalLight3D
```

Keep the manager and its parent transforms at identity. Simulation takes place on the XZ plane at Y = 0. Use a PlaneMesh of approximately 100 × 100 units for the floor. Position the camera at `(0, 60, 60)`, rotate it approximately `(-45, 0, 0)` degrees and make it current. Add a directional light angled toward the floor.

Select the `RustCrowdManager` node. No additional configuration is required for the first run — the default settings are ready to use.

Leave the MultiMesh resource empty. The manager automatically creates a fallback capsule mesh.

Run the scene. Agents will spawn in a random area and move toward the shared target.

You can adjust the Inspector properties later to match your project's requirements. Press F1 and search for `RustCrowdManager` to learn what each property does.

`count` is the requested population for `spawn_crowd()`, not the live population. Use `get_active_count()` to read the current number of agents.

## 4. Follow a moving target

Add a `Marker3D` or a player node to the scene and assign it to the manager's **Target Node** property. The manager reads its global position each physics tick. **Target Radius** controls clearance around that shared node.

Alternatively, leave Target Node empty and change `target_position` from GDScript. An assigned valid target node overrides the shared position each physics tick.

## 5. Spawn agents through GDScript

For this example, set Count to 0, Initial Capacity to 1000 and Max Agents to 5000 before running. Attach this script to `Main` (the manager's parent):

```gdscript
extends Node3D

@onready var crowd: RustCrowdManager = $RustCrowdManager

func _ready() -> void:
    var positions := PackedVector3Array()
    for i in range(1000):
        var angle := randf() * TAU
        var radius := sqrt(randf()) * 30.0
        positions.append(Vector3(cos(angle) * radius, 0.0,
            sin(angle) * radius))

    var results: PackedInt64Array = crowd.spawn_agents(positions)
    var ids := PackedInt64Array()
    for id in results:
        if id != 0:
            ids.append(id)

    crowd.set_agents_speed(ids, 4.0)
    crowd.set_agents_target(ids, Vector3(15, 0, 0))
    print("Spawned: ", ids.size())
```

The parent `_ready()` runs after the child manager is initialized. Call the API on the main thread. Each successful spawn returns a positive stable ID; `0` indicates failure. Batch spawning returns one result per input position, including failures. IDs are local to the manager and are not MultiMesh instance indices.

## 6. Control individual agents

Add this example inside the previous `_ready()` function after spawning:

```gdscript
var id: int = crowd.spawn_agent(Vector3(-20, 0, 0))
if id != 0:
    crowd.set_agent_speed(id, 8.0)
    crowd.set_agent_target(id, Vector3(20, 0, 10))
    crowd.set_agent_scale(id, 1.5)
    print(crowd.get_agent_position(id))
```

Use `reset_agent_speed(id)` and `clear_agent_target(id)` to restore shared settings. Use `set_agent_paused(id, true)` to freeze movement and procedural animation while keeping the agent visible and participating in neighbor separation. Resume with `false`.

Use `remove_agent(id)` or `remove_agents(ids)` to despawn agents. `clear_agents()` removes the entire population without shrinking capacity or deleting obstacles.

## 7. Customize appearance

Assign a MultiMesh resource with **Transform Format = 3D** and a mesh of your choice. Give each manager its own MultiMesh resource. Let the manager control instance counts and transforms.

To use per-agent colors, enable **Enable Agent Colors** before running. For a StandardMaterial3D, enable **Vertex Color > Use as Albedo**. Use a white base albedo for predictable tinting; textures may multiply the tint.

```gdscript
crowd.set_agents_color(ids, Color(0.2, 0.8, 0.3))
crowd.set_agents_scale(ids, 1.25)
crowd.set_agents_animation_speed(ids, 0.8)
```

Scale is visual only: it does not change separation or obstacle clearance. Animation is procedural bobbing and wobble, not skeletal animation. Enable Agent Custom Data before initialization if your shader needs manager-owned `INSTANCE_CUSTOM` values. Leave unused visual channels disabled to reduce buffer size.

## 8. Add obstacles

For static scene obstacles, create `MeshInstance3D` nodes using BoxMesh or CylinderMesh and add them to the `crowd_obstacle` group before running. The manager scans the group during initialization. Use positive local scales; cylinders use X scale for radius, and boxes use X/Z scale and global Y rotation.

For moving or gameplay-created obstacles, prefer the runtime API:

```gdscript
var wall_id: int = crowd.create_box_obstacle(5.0, 0.0, 4.0, 12.0, 0.0)
if wall_id != 0:
    crowd.update_box_obstacle(wall_id, 8.0, 0.0, 4.0, 12.0, PI / 4.0)
    # Call crowd.remove_obstacle(wall_id) when the wall is no longer needed.
```

Coordinates are X/Z, box dimensions are full sizes and yaw is in radians. Runtime obstacles persist across scene scans and agent clearing. Enable Dynamic Obstacles only if you need automatic scene rescanning every physics tick. `clear_obstacles()` removes both managed and legacy obstacles; automatic scanning can restore scene obstacles on the next tick.

Obstacle avoidance is local and collision correction is discrete. This is not a navigation or pathfinding system.

## 9. Query and interact with agents

```gdscript
var nearby: PackedInt64Array = crowd.get_agent_ids_in_radius(Vector3.ZERO, 10.0)
var nearest: int = crowd.get_nearest_agent(Vector3.ZERO, 10.0)
if nearest != 0:
    crowd.apply_agent_impulse(nearest, Vector3(15, 0, 0))
```

Use tags for group identifiers and masks for bit-based filtering. For example, assign mask 2 to a group using `set_agents_mask(ids, 2)` and query it with `get_agent_ids_in_radius_filtered(Vector3.ZERO, 10.0, 2)`. Masks match when at least one bit overlaps; they do not affect separation or physical collisions.

Queries operate on XZ positions, including paused agents. The manager does not implement health, damage, loot or AI decision-making; build these systems around stable IDs and query results.

## 10. Listen for gameplay events

Connect signals in your parent script's `_ready()` before issuing runtime spawn calls:

```gdscript
crowd.agents_spawned.connect(_on_agents_spawned)
crowd.agents_removed.connect(_on_agents_removed)
crowd.agents_reached_target.connect(_on_agents_reached_target)
```

Add these functions at script scope:

```gdscript
func _on_agents_spawned(ids: PackedInt64Array) -> void:
    print("Spawned: ", ids.size())

func _on_agents_removed(ids: PackedInt64Array) -> void:
    print("Removed: ", ids.size())

func _on_agents_reached_target(ids: PackedInt64Array) -> void:
    print("Arrived: ", ids.size())
```

Signals are deferred and batched. They describe the operation or transition at the time it was queued; current state may differ when the callback executes. Read `get_active_count()` for the initial population rather than relying solely on receiving startup events. Arrival state is evaluated on physics ticks and is separate from movement stopping distance.

## 11. Capacity and performance

- Set Initial Capacity near the expected peak population to reduce reallocations. Max Agents = 0 means no user-defined limit, not infinite memory.
- Prefer batch methods over thousands of individual GDScript calls.
- Leave Simulation Threads at 0 initially. Automatic mode uses available logical CPUs minus two (minimum one), and uses one worker below 1024 agents.
- Use count or nearest queries when you do not need arrays of all matching IDs. Distribute large numbers of spatial queries across physics ticks when possible.
- Enable profiling for measurement. `get_profile_stats()` returns seven values in milliseconds: grid, separation/pursuit, movement/animation, RenderingServer submission, shadow, total Rust and peak Rust. Averages and peak update every 30 physics ticks; these are CPU timings, not GPU timings.
- The experimental crowd shadow is an optional density texture and is disabled by default. The demo scenes use standard Godot shadows. To experiment with the shared shadow texture, enable **Enable Crowd Shadow**, assign `get_crowd_shadow_texture()` to the `crowd_shadow_tex` parameter of a compatible floor ShaderMaterial when the texture becomes available, and configure its shadow area parameters. The included shader is `res://addons/aleksandrovskoye_crowd/demo/shared/models/shaders/crowd_floor_shadow.gdshader`.
- Rendering performance depends on mesh complexity, resolution, materials and project settings. Depth Prepass may be worth benchmarking in your own project; the extension does not change global rendering settings.

## 12. Troubleshooting

| Problem | Check |
|---|---|
| RustCrowdManager is missing | Native library exists, descriptor paths match, platform/architecture is supported, project reloaded. Inspect Godot Output for loading errors. Use a matching release build with Godot 4.4 or newer. |
| No agents appear | Count or runtime spawn results, Max Agents, camera, mesh and visible instance count. |
| Colors do not appear | Enable Agent Colors before initialization and enable vertex color albedo in the material. |
| Agents ignore a target | Individual target overrides, assigned Target Node, paused state and speed. |
| Obstacles are ignored | Supported mesh type, group name, valid dimensions and scan timing. |
| Spawn returns 0 | Population limit or non-finite X/Z input. |
| Profiler shows zeros | Enable Profiling, active population and at least 30 physics ticks. |

## Next steps

- [API Reference](API_REFERENCE.md) — complete method signatures, properties and signals.
- [Examples](EXAMPLES.md) — reusable gameplay patterns.
- [Performance](PERFORMANCE.md) — benchmarks and optimization guidance.
- [Limitations](LIMITATIONS.md) — simulation scope and integration constraints.
- [Project README](../README.md) — project overview and release information.
