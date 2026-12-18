# Rust Crowd Manager — API Reference
Version: **0.2.1 — Compatibility and Documentation Update**
`RustCrowdManager` extends `MultiMeshInstance3D`. This reference covers 120 extension methods, 8 signals and 17 exported properties; inherited Godot members are not enumerated.

The minimum supported Godot version is **4.4**. Integrated class documentation is available directly in the Godot editor: press **F1** and search for `RustCrowdManager` to view its properties, methods and signals. This reference provides additional usage conventions and integration details.
## Usage conventions
- Add the manager to the scene tree and call the API after `_ready`. Keep the manager at the world origin with identity transform: simulation coordinates are used directly as instance-local XZ coordinates, while scene targets and obstacles use global coordinates.
- GDScript `int` represents IDs and integer arguments; Rust count arguments are i32 and float arguments are f32.
- Boolean setters return true on success and false on invalid IDs or invalid arguments. Batch setters return the number of successful input entries; invalid entries are skipped, and duplicate IDs may count more than once. Batch removal counts actual removals only.
- Use `has_agent` to distinguish missing IDs from valid default values. Do not treat an ID as a MultiMesh slot index.
- Call from the Godot main thread. Internal worker parallelism does not make the public API thread-safe.
- Configure Inspector values before starting simulation; direct property writes do not necessarily perform the validation or side effects of API setters.
## Inspector properties
| Property | Type | Default | Description |
|---|---|---|---|
| `count` | `int` | `500` | Population requested by spawn_crowd, not live count. |
| `initial_capacity` | `int` | `0` | Minimum initial allocation; 0 uses active population. Existing larger capacity is retained. |
| `max_agents` | `int` | `0` | Logical population limit; 0 means no user-defined limit (internal i32 maximum still applies). Use set_agent_limit at runtime for validation. |
| `spawn_radius` | `float` | `40.0` | Random spawn disk radius. |
| `move_speed` | `float` | `6.0` | Shared movement speed. |
| `separation_radius` | `float` | `2.5` | Neighbor separation distance. |
| `separation_force` | `float` | `80.0` | Separation strength. |
| `target_position` | `Vector3` | `Vector3.ZERO` | Shared target, overwritten by a valid target_node each physics tick. |
| `target_node` | `Node3D` | `null` | Optional shared target node. |
| `target_radius` | `float` | `3.0` | Shared target-node collision clearance radius; not used for individual target overrides. |
| `dynamic_obstacles` | `bool` | `false` | Rescan scene obstacles every physics tick; unmanaged manual additions are replaced. |
| `enable_crowd_shadow` | `bool` | `false` | Opt into updating the experimental crowd density shadow texture during simulation. Standard Godot shadows are independent of this setting. |
| `shadow_area_size` | `float` | `160.0` | Width of square shadow region centered at origin; effective minimum 10. |
| `enable_profiling` | `bool` | `false` | Collect CPU profiler statistics. |
| `enable_agent_colors` | `bool` | `false` | Enable MultiMesh colors during spawn_crowd. |
| `enable_agent_custom_data` | `bool` | `false` | Enable manager-owned MultiMesh custom data during spawn_crowd. |
| `simulation_threads` | `int` | `0` | Automatic: available logical CPUs minus two, minimum one; below 1024 agents automatic mode uses one worker. Positive requests are capped by available CPUs. |

## Signals
Signals are deferred, not synchronous. Payloads describe the operation or physics transition when queued; live state may already have changed when a callback runs. Lifecycle operations queue removed, cleared, spawned, capacity, count and limit events in that order when applicable. Empty/failed operations do not emit successful lifecycle events.
| Signal | Description |
|---|---|
| `agents_spawned(ids: PackedInt64Array)` | Successful new IDs, once per spawn operation. |
| `agents_removed(ids: PackedInt64Array)` | Removed IDs, including legacy kills and respawn replacement. |
| `agents_cleared()` | Nonempty clear_agents operation; not emitted by spawn_crowd. |
| `agent_count_changed(count: int)` | Population changed; no event if old and new counts match. |
| `capacity_changed(capacity: int)` | MultiMesh capacity changed. |
| `agent_limit_reached()` | Transition from below a positive limit to full, or validated limit change from not full to full. |
| `agents_reached_target(ids: PackedInt64Array)` | Batch of entry transitions on a physics tick. |
| `agents_left_target(ids: PackedInt64Array)` | Batch of exit transitions on a physics tick. |

## Method index
- [Lifecycle and capacity](#lifecycle-and-capacity) (13)
- [Movement and batch access](#movement-and-batch-access) (20)
- [Pause and impulses](#pause-and-impulses) (9)
- [Visual properties and animation](#visual-properties-and-animation) (25)
- [Metadata and filtering](#metadata-and-filtering) (8)
- [Spatial queries](#spatial-queries) (18)
- [Legacy combat API](#legacy-combat-api) (3)
- [Target arrival](#target-arrival) (7)
- [Obstacles](#obstacles) (12)
- [Threading, profiling and shadows](#threading-profiling-and-shadows) (5)

## Lifecycle and capacity
IDs are positive, manager-local, stable until removal, and never reused during the manager lifetime. Internal storage order may change after removal. Capacity is allocated MultiMesh slots, not population; it does not shrink automatically.

### `spawn_crowd`
```gdscript
spawn_crowd() -> void
```
Replace all agents with a random disk population using count, spawn_radius and the configured limit. Creates a fallback capsule MultiMesh if absent; resets profiling. Existing obstacles remain.

### `spawn_agent`
```gdscript
spawn_agent(position: Vector3) -> int
```
Create one agent at XZ position; return its ID or 0 on failure.

### `spawn_agents`
```gdscript
spawn_agents(positions: PackedVector3Array) -> PackedInt64Array
```
Create agents in input order; return one ID per position, including 0 for each failed spawn.

### `has_agent`
```gdscript
has_agent(id: int) -> bool
```
Return whether the ID currently exists.

### `remove_agent`
```gdscript
remove_agent(id: int) -> bool
```
Remove the specified agent; return false if absent.

### `remove_agents`
```gdscript
remove_agents(ids: PackedInt64Array) -> int
```
Remove existing IDs and return the number removed; repeated IDs are removed only once.

### `clear_agents`
```gdscript
clear_agents() -> void
```
Remove all agents without clearing obstacles or shrinking capacity.

### `get_active_count`
```gdscript
get_active_count() -> int
```
Return the number of existing agents, including paused agents.

### `get_all_agent_ids`
```gdscript
get_all_agent_ids() -> PackedInt64Array
```
Return all IDs in current dense storage order.

### `get_capacity`
```gdscript
get_capacity() -> int
```
Return allocated MultiMesh instance count, or 0 without a MultiMesh.

### `get_agent_limit`
```gdscript
get_agent_limit() -> int
```
Return configured max_agents; 0 means no user-defined limit.

### `set_agent_limit`
```gdscript
set_agent_limit(limit: int) -> bool
```
Change the logical limit; reject negative values or positive limits below current population. Does not shrink capacity or remove agents.

### `reserve_capacity`
```gdscript
reserve_capacity(capacity: int) -> bool
```
Grow MultiMesh capacity without spawning; reject negative values, requests above the logical limit or missing MultiMesh. Requests at or below existing capacity succeed without shrinking. Preserves active transforms, colors and custom data; does not reserve Rust agent storage.


## Movement and batch access
Positions and individual targets use XZ only; Y is discarded. Speed and target overrides persist until reset. Teleportation clears ordinary velocity and impulse. Batch getters preserve input order and use the same invalid-ID sentinels as single getters.

### `get_agent_position`
```gdscript
get_agent_position(id: int) -> Vector3
```
Return simulation position or Vector3.INF.

### `set_agent_position`
```gdscript
set_agent_position(id: int, position: Vector3) -> bool
```
Teleport to finite XZ coordinates, update the visual origin immediately and clear velocity and impulse.

### `get_agent_velocity`
```gdscript
get_agent_velocity(id: int) -> Vector3
```
Return ordinary steering velocity (excluding impulse), or Vector3.INF.

### `set_agent_speed`
```gdscript
set_agent_speed(id: int, speed: float) -> bool
```
Set finite nonnegative individual speed.

### `get_agent_speed`
```gdscript
get_agent_speed(id: int) -> float
```
Return effective speed, or -1.0 for an invalid ID.

### `reset_agent_speed`
```gdscript
reset_agent_speed(id: int) -> bool
```
Restore inheritance of move_speed.

### `set_agent_target`
```gdscript
set_agent_target(id: int, position: Vector3) -> bool
```
Set a finite individual XZ target, overriding the shared target.

### `get_agent_target`
```gdscript
get_agent_target(id: int) -> Vector3
```
Return effective target (shared position or override), or Vector3.INF. Shared node position is refreshed during physics.

### `clear_agent_target`
```gdscript
clear_agent_target(id: int) -> bool
```
Restore shared target inheritance.

### `set_agents_speed`
```gdscript
set_agents_speed(ids: PackedInt64Array, speed: float) -> int
```
Apply the same speed to the supplied IDs.

### `reset_agents_speed`
```gdscript
reset_agents_speed(ids: PackedInt64Array) -> int
```
Restore shared speed for the supplied IDs.

### `set_agents_target`
```gdscript
set_agents_target(ids: PackedInt64Array, position: Vector3) -> int
```
Apply the same individual target to the supplied IDs.

### `clear_agents_target`
```gdscript
clear_agents_target(ids: PackedInt64Array) -> int
```
Restore shared target inheritance for the supplied IDs.

### `set_agents_positions`
```gdscript
set_agents_positions(ids: PackedInt64Array, positions: PackedVector3Array) -> int
```
Teleport corresponding IDs to positions. Unequal array lengths return 0 without changes.

### `get_agents_positions`
```gdscript
get_agents_positions(ids: PackedInt64Array) -> PackedVector3Array
```
Return positions corresponding to input IDs.

### `get_agents_velocities`
```gdscript
get_agents_velocities(ids: PackedInt64Array) -> PackedVector3Array
```
Return ordinary velocities corresponding to input IDs.

### `get_agents_speeds`
```gdscript
get_agents_speeds(ids: PackedInt64Array) -> PackedFloat32Array
```
Return effective speeds corresponding to input IDs.

### `get_agents_targets`
```gdscript
get_agents_targets(ids: PackedInt64Array) -> PackedVector3Array
```
Return effective targets corresponding to input IDs.

### `get_all_agent_positions`
```gdscript
get_all_agent_positions() -> PackedVector3Array
```
Return all positions in current dense order, matching get_all_agent_ids if population is unchanged.

### `get_all_agent_velocities`
```gdscript
get_all_agent_velocities() -> PackedVector3Array
```
Return all ordinary velocities in the same dense order.


## Pause and impulses
Paused agents remain visible and participate as neighbors in separation, but skip their own movement, obstacle correction and procedural animation. Arrival state still updates. Impulses are additive XZ velocities, capped at 100 m/s, exponentially decayed at 6 per second; they are not rigid-body forces.

### `set_agent_paused`
```gdscript
set_agent_paused(id: int, paused: bool) -> bool
```
Set pause state; pausing clears velocity and impulse immediately.

### `is_agent_paused`
```gdscript
is_agent_paused(id: int) -> bool
```
Return pause state; false for missing ID.

### `set_agents_paused`
```gdscript
set_agents_paused(ids: PackedInt64Array, paused: bool) -> int
```
Set pause state for supplied IDs.

### `get_paused_agent_ids`
```gdscript
get_paused_agent_ids() -> PackedInt64Array
```
Return all paused agent IDs.

### `apply_agent_impulse`
```gdscript
apply_agent_impulse(id: int, impulse: Vector3) -> bool
```
Add finite XZ impulse; reject paused or missing agents.

### `apply_agents_impulse`
```gdscript
apply_agents_impulse(ids: PackedInt64Array, impulse: Vector3) -> int
```
Add the same impulse to supplied eligible agents.

### `get_agent_impulse`
```gdscript
get_agent_impulse(id: int) -> Vector3
```
Return remaining impulse or Vector3.INF.

### `clear_agent_impulse`
```gdscript
clear_agent_impulse(id: int) -> bool
```
Clear accumulated impulse.

### `clear_agents_impulse`
```gdscript
clear_agents_impulse(ids: PackedInt64Array) -> int
```
Clear impulses for supplied IDs.


## Visual properties and animation
Enable colors and managed custom data before initial spawn. Colors require MultiMesh Use Colors and a material that consumes vertex colors. Managed custom data requires both enable_agent_custom_data and MultiMesh Use Custom Data; use INSTANCE_CUSTOM in a spatial shader. RGBA inputs must be finite and are not clamped by this API. Scale is visual only, not a collision or separation radius. Large visual batches may upload the entire capacity buffer; avoid redundant updates. External custom data is not guaranteed to follow IDs through swap-removal or automatic growth.

### `set_agent_color`
```gdscript
set_agent_color(id: int, color: Color) -> bool
```
Set instance color; requires a color-enabled MultiMesh.

### `get_agent_color`
```gdscript
get_agent_color(id: int) -> Color
```
Return stored color; default white, missing ID transparent black.

### `set_agents_color`
```gdscript
set_agents_color(ids: PackedInt64Array, color: Color) -> int
```
Set the same color for supplied IDs.

### `reset_agent_color`
```gdscript
reset_agent_color(id: int) -> bool
```
Restore white.

### `reset_agents_color`
```gdscript
reset_agents_color(ids: PackedInt64Array) -> int
```
Restore white for supplied IDs.

### `set_agent_scale`
```gdscript
set_agent_scale(id: int, scale: float) -> bool
```
Set uniform visual scale in [0.01, 100].

### `get_agent_scale`
```gdscript
get_agent_scale(id: int) -> float
```
Return scale (default 1.0), or -1.0 for missing ID.

### `set_agents_scale`
```gdscript
set_agents_scale(ids: PackedInt64Array, scale: float) -> int
```
Set uniform visual scale for supplied IDs.

### `reset_agent_scale`
```gdscript
reset_agent_scale(id: int) -> bool
```
Restore scale 1.0.

### `reset_agents_scale`
```gdscript
reset_agents_scale(ids: PackedInt64Array) -> int
```
Restore scale 1.0 for supplied IDs.

### `set_agent_custom_data`
```gdscript
set_agent_custom_data(id: int, data: Color) -> bool
```
Set managed per-instance RGBA data.

### `get_agent_custom_data`
```gdscript
get_agent_custom_data(id: int) -> Color
```
Return stored data; default and invalid-ID value Color(0, 0, 0, 0).

### `set_agents_custom_data`
```gdscript
set_agents_custom_data(ids: PackedInt64Array, data: Color) -> int
```
Set identical managed data for supplied IDs.

### `reset_agent_custom_data`
```gdscript
reset_agent_custom_data(id: int) -> bool
```
Restore zero RGBA data.

### `reset_agents_custom_data`
```gdscript
reset_agents_custom_data(ids: PackedInt64Array) -> int
```
Restore zero RGBA data for supplied IDs.

### `set_agent_facing`
```gdscript
set_agent_facing(id: int, direction: Vector3) -> bool
```
Override facing with a finite nonzero XZ direction, normalized internally; applied on a subsequent unpaused physics tick.

### `get_agent_forward`
```gdscript
get_agent_forward(id: int) -> Vector3
```
Return normalized actual transform +Z axis, or Vector3.INF. May reflect the previous physics tick.

### `clear_agent_facing`
```gdscript
clear_agent_facing(id: int) -> bool
```
Restore automatic target-facing behavior on a subsequent unpaused tick.

### `set_agents_facing`
```gdscript
set_agents_facing(ids: PackedInt64Array, direction: Vector3) -> int
```
Apply the same facing override to supplied IDs.

### `clear_agents_facing`
```gdscript
clear_agents_facing(ids: PackedInt64Array) -> int
```
Clear facing overrides for supplied IDs.

### `set_agent_animation_speed`
```gdscript
set_agent_animation_speed(id: int, speed: float) -> bool
```
Set procedural phase speed multiplier in [0, 100]; 0 freezes phase, not necessarily the complete pose.

### `get_agent_animation_speed`
```gdscript
get_agent_animation_speed(id: int) -> float
```
Return multiplier (default 1.0), or -1.0 for missing ID.

### `set_agents_animation_speed`
```gdscript
set_agents_animation_speed(ids: PackedInt64Array, speed: float) -> int
```
Set animation multiplier for supplied IDs.

### `set_agent_animation_phase`
```gdscript
set_agent_animation_phase(id: int, phase: float) -> bool
```
Set finite phase in radians, wrapped modulo TAU; visual pose updates on an unpaused tick.

### `get_agent_animation_phase`
```gdscript
get_agent_animation_phase(id: int) -> float
```
Return current phase in radians, or -1.0 for missing ID.


## Metadata and filtering
Tags are signed integer labels (default 0). Masks are signed 64-bit bitfields (default 1). Filtered queries match any overlapping bit: (agent_mask & query_mask) != 0. Query mask 0 matches nothing. Neither tags nor masks affect movement or separation.

### `set_agent_tag`
```gdscript
set_agent_tag(id: int, tag: int) -> bool
```
Assign a tag.

### `get_agent_tag`
```gdscript
get_agent_tag(id: int) -> int
```
Return tag or 0 for missing ID.

### `set_agents_tag`
```gdscript
set_agents_tag(ids: PackedInt64Array, tag: int) -> int
```
Assign the same tag to supplied IDs.

### `get_agent_ids_by_tag`
```gdscript
get_agent_ids_by_tag(tag: int) -> PackedInt64Array
```
Return IDs with exactly the specified tag.

### `set_agent_mask`
```gdscript
set_agent_mask(id: int, mask: int) -> bool
```
Assign a mask.

### `get_agent_mask`
```gdscript
get_agent_mask(id: int) -> int
```
Return mask or 0 for missing ID.

### `set_agents_mask`
```gdscript
set_agents_mask(ids: PackedInt64Array, mask: int) -> int
```
Assign the same mask to supplied IDs.

### `get_agent_ids_by_mask`
```gdscript
get_agent_ids_by_mask(mask: int) -> PackedInt64Array
```
Return IDs with any overlapping mask bit.


## Spatial queries
All queries use current simulation XZ positions, including paused agents. They scan the population rather than using the separation grid. Radius must be finite and nonnegative; XZ inputs must be finite. Boundaries are inclusive unless stated otherwise. Invalid input returns an empty array or 0. Unfiltered queries include mask-zero agents. Results are not sorted unless explicitly specified. Raycasts and segments ignore scene geometry, height and visual scale.

### `get_agent_ids_in_radius`
```gdscript
get_agent_ids_in_radius(center: Vector3, radius: float) -> PackedInt64Array
```
Return IDs within the inclusive radius.

### `count_agents_in_radius`
```gdscript
count_agents_in_radius(center: Vector3, radius: float) -> int
```
Count agents within radius without allocating a result array.

### `get_nearest_agent`
```gdscript
get_nearest_agent(center: Vector3, radius: float) -> int
```
Return nearest ID within radius, or 0; equal distances favor lower ID.

### `get_agent_ids_in_box`
```gdscript
get_agent_ids_in_box(corner_a: Vector3, corner_b: Vector3) -> PackedInt64Array
```
Return IDs inside an axis-aligned XZ rectangle; corners may be supplied in either order.

### `get_agent_ids_outside_radius`
```gdscript
get_agent_ids_outside_radius(center: Vector3, radius: float) -> PackedInt64Array
```
Return IDs strictly outside radius.

### `remove_agents_outside_radius`
```gdscript
remove_agents_outside_radius(center: Vector3, radius: float) -> int
```
Remove agents strictly outside radius and return removed count.

### `get_agent_ids_in_radius_filtered`
```gdscript
get_agent_ids_in_radius_filtered(center: Vector3, radius: float, mask: int) -> PackedInt64Array
```
Radius ID query with mask filtering.

### `count_agents_in_radius_filtered`
```gdscript
count_agents_in_radius_filtered(center: Vector3, radius: float, mask: int) -> int
```
Radius count with mask filtering.

### `get_nearest_agent_filtered`
```gdscript
get_nearest_agent_filtered(center: Vector3, radius: float, mask: int) -> int
```
Nearest ID with mask filtering; equal distances favor lower ID.

### `get_agent_ids_in_box_filtered`
```gdscript
get_agent_ids_in_box_filtered(corner_a: Vector3, corner_b: Vector3, mask: int) -> PackedInt64Array
```
Axis-aligned rectangle query with mask filtering.

### `get_agent_ids_in_cone`
```gdscript
get_agent_ids_in_cone(origin: Vector3, direction: Vector3, radius: float, angle: float) -> PackedInt64Array
```
Return IDs inside a cone with full aperture angle in radians [0, TAU], finite nonzero XZ direction and inclusive radius; includes agents at origin.

### `get_agent_ids_in_cone_filtered`
```gdscript
get_agent_ids_in_cone_filtered(origin: Vector3, direction: Vector3, radius: float, angle: float, mask: int) -> PackedInt64Array
```
Cone query with mask filtering.

### `get_agent_ids_along_segment`
```gdscript
get_agent_ids_along_segment(a: Vector3, b: Vector3, radius: float) -> PackedInt64Array
```
Return IDs within radius of the finite segment, including endpoints. Identical endpoints act as a radius query.

### `get_agent_ids_along_segment_filtered`
```gdscript
get_agent_ids_along_segment_filtered(a: Vector3, b: Vector3, radius: float, mask: int) -> PackedInt64Array
```
Segment query with mask filtering.

### `get_k_nearest_agents`
```gdscript
get_k_nearest_agents(center: Vector3, k: int, radius: float) -> PackedInt64Array
```
Return up to k nearest IDs within radius, sorted by distance then ID. Nonpositive k returns empty.

### `get_k_nearest_agents_filtered`
```gdscript
get_k_nearest_agents_filtered(center: Vector3, k: int, radius: float, mask: int) -> PackedInt64Array
```
K-nearest query with mask filtering and identical sorting.

### `raycast_agents`
```gdscript
raycast_agents(from: Vector3, to: Vector3, radius: float) -> int
```
Return ID of first intersection along finite segment with circles of supplied radius around agent centers, or 0. Starting inside a circle is a hit at distance zero; ties favor lower ID.

### `raycast_agents_filtered`
```gdscript
raycast_agents_filtered(from: Vector3, to: Vector3, radius: float, mask: int) -> int
```
Agent raycast with mask filtering.


## Legacy combat API
These methods operate on XZ positions and remove agents rather than applying damage or health. Invalid coordinates or negative/nonfinite radius return empty arrays or Vector3.INF without removing agents. Removal emits normal lifecycle signals.

### `get_agents_in_radius`
```gdscript
get_agents_in_radius(center: Vector3, radius: float) -> PackedVector3Array
```
Return positions within inclusive radius, not IDs.

### `kill_nearest_agent`
```gdscript
kill_nearest_agent(hit_pos: Vector3, radius: float) -> Vector3
```
Remove nearest agent within radius and return its previous position, or Vector3.INF. Equal distances favor the last matching dense slot.

### `kill_agents_in_radius`
```gdscript
kill_agents_in_radius(center: Vector3, radius: float) -> PackedVector3Array
```
Remove all agents within inclusive radius and return their previous positions.


## Target arrival
Arrival is geometric and does not change steering. Default entry radius is 0.5 for individual targets or shared position targets, and max(target_radius, 0) + 0.5 for a valid shared target node. Exit radius is 1.25 times entry radius. State is evaluated on physics ticks, including paused agents; new agents start not reached. Removing an agent does not synthesize an exit event.

### `has_agent_reached_target`
```gdscript
has_agent_reached_target(id: int) -> bool
```
Return last evaluated arrival state; false for missing ID.

### `get_agents_at_target`
```gdscript
get_agents_at_target() -> PackedInt64Array
```
Return IDs currently marked reached.

### `set_agent_arrival_radius`
```gdscript
set_agent_arrival_radius(id: int, radius: float) -> bool
```
Set finite nonnegative entry radius override.

### `get_agent_arrival_radius`
```gdscript
get_agent_arrival_radius(id: int) -> float
```
Return effective entry radius or -1.0 for missing ID.

### `reset_agent_arrival_radius`
```gdscript
reset_agent_arrival_radius(id: int) -> bool
```
Restore default entry radius calculation.

### `set_agents_arrival_radius`
```gdscript
set_agents_arrival_radius(ids: PackedInt64Array, radius: float) -> int
```
Set entry radius for supplied IDs.

### `reset_agents_arrival_radius`
```gdscript
reset_agents_arrival_radius(ids: PackedInt64Array) -> int
```
Restore default radius for supplied IDs.


## Obstacles
Obstacles are XZ simulation geometry, not rendered nodes or Godot physics bodies. Cylinder radius and box full dimensions must be finite and positive; coordinates and yaw must be finite. Yaw is in radians. Runtime obstacle IDs are independent of agent IDs and are never reused during the manager lifetime. Collision correction is discrete and sequential; no CCD or pathfinding. Overlapping obstacles may produce unresolved penetration. Paused agents skip correction.

### `add_cylinder_obstacle`
```gdscript
add_cylinder_obstacle(x: float, z: float, radius: float) -> void
```
Add an unmanaged cylinder; invalid geometry is ignored.

### `add_box_obstacle`
```gdscript
add_box_obstacle(center_x: float, center_z: float, size_x: float, size_z: float, yaw: float) -> void
```
Add an unmanaged rotated box; invalid geometry is ignored.

### `clear_obstacles`
```gdscript
clear_obstacles() -> void
```
Clear all managed and unmanaged obstacles, without resetting ID sequence. Automatic scanning may restore scene obstacles on the next tick.

### `scan_scene_obstacles`
```gdscript
scan_scene_obstacles() -> void
```
Replace unmanaged obstacles with MeshInstance3D nodes in group crowd_obstacle using CylinderMesh or BoxMesh. Uses global position/yaw and local scale; cylinder uses max(top_radius, bottom_radius) times scale.x. Managed obstacles survive. Requires scene tree.

### `create_cylinder_obstacle`
```gdscript
create_cylinder_obstacle(x: float, z: float, radius: float) -> int
```
Create managed cylinder; return positive ID or 0 on failure.

### `create_box_obstacle`
```gdscript
create_box_obstacle(x: float, z: float, size_x: float, size_z: float, yaw: float) -> int
```
Create managed rotated box; return positive ID or 0 on failure.

### `remove_obstacle`
```gdscript
remove_obstacle(id: int) -> bool
```
Remove managed obstacle by ID; false if missing.

### `has_obstacle`
```gdscript
has_obstacle(id: int) -> bool
```
Return whether managed obstacle exists.

### `update_cylinder_obstacle`
```gdscript
update_cylinder_obstacle(id: int, x: float, z: float, radius: float) -> bool
```
Replace geometry of existing managed cylinder; false for wrong type, missing ID or invalid geometry, preserving previous geometry.

### `update_box_obstacle`
```gdscript
update_box_obstacle(id: int, x: float, z: float, size_x: float, size_z: float, yaw: float) -> bool
```
Replace geometry of existing managed box; same failure behavior as cylinder update.

### `get_obstacle_count`
```gdscript
get_obstacle_count() -> int
```
Return managed obstacle count only.

### `get_all_obstacle_ids`
```gdscript
get_all_obstacle_ids() -> PackedInt64Array
```
Return managed IDs, cylinders then boxes in dense order; order may change after removal.


## Threading, profiling and shadows
The profiler reports CPU-side Rust physics work, not GPU frame time. Values are milliseconds, refreshed every 30 physics ticks. Statistics reset on respawn, empty population, missing MultiMesh or a physics tick with profiling disabled.

### `configure_simulation_threads`
```gdscript
configure_simulation_threads(threads: int) -> void
```
Set requested worker count; negative values become 0 (automatic). Applied during a subsequent nonempty physics tick.

### `get_active_simulation_threads`
```gdscript
get_active_simulation_threads() -> int
```
Return actual worker pool size, or 1 when no pool exists. Read after simulation starts.

### `get_profile_stats`
```gdscript
get_profile_stats() -> PackedFloat32Array
```
Return seven floats: grid, separation/steering, movement/animation/arrival, RenderingServer submission, shadow, total Rust, peak total for the last completed sample window.

### `get_shadow_center`
```gdscript
get_shadow_center() -> Vector3
```
Return Vector3.ZERO, the fixed center of the shadow map.

### `get_crowd_shadow_texture`
```gdscript
get_crowd_shadow_texture() -> ImageTexture
```
Return the generated 128 x 128 L8 ImageTexture, or null if unavailable. The experimental feature is disabled by default; enable `enable_crowd_shadow` to generate the density texture. A compatible floor shader is needed to display it.

## Quick example
```gdscript
@onready var crowd = $RustCrowdManager

func _ready() -> void:
    var ids: PackedInt64Array = crowd.spawn_agents(PackedVector3Array([
        Vector3(0, 0, 0), Vector3(3, 0, 0)
    ]))
    crowd.set_agents_speed(ids, 4.0)
    crowd.set_agents_target(ids, Vector3(20, 0, 20))
    crowd.set_agents_mask(ids, 2)
    crowd.agents_reached_target.connect(_on_arrival)

func _on_arrival(ids: PackedInt64Array) -> void:
    print("Arrived: ", ids)
```
## Current scope
Flat XZ crowd simulation with procedural bobbing and wobble. No terrain following, navigation mesh pathfinding, skeletal animation, health system or continuous collision detection. Spatial queries accepting large finite coordinates do not imply large-world simulation support. Exact overlapping agents may not separate. Avoid modifying manager-owned MultiMesh slots directly.
