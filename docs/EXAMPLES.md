# Rust Crowd Manager — Gameplay Examples

These recipes demonstrate how to build gameplay systems on top of the free crowd simulation core. They are independent examples, not a complete game.

See [Getting Started](GETTING_STARTED.md) for installation and [API Reference](API_REFERENCE.md) for signatures and return values. You can also press **F1** in the Godot editor and search for `RustCrowdManager` to view the built-in class documentation.

For interactive examples, open one of the included demo scenes and press **F6**:

- **Playground:** `res://addons/aleksandrovskoye_crowd/demo/playground/playground.tscn` — crowd movement, obstacles and combat.
- **Unit Management:** `res://addons/aleksandrovskoye_crowd/demo/unit_management/unit_management.tscn` — runtime spawning, different group speeds, individual targets and lifecycle events.

Press **F2** in either demo to toggle its HUD.

## Setup and conventions

Unless otherwise stated, attach the snippets to a Node3D with a child named `RustCrowdManager`, and add this declaration at script scope:

```gdscript
@onready var crowd = $RustCrowdManager
```

Call the functions after `_ready()`. Keep the manager at the world origin with identity transform. Positions and spatial queries use the XZ plane. IDs are manager-local, not MultiMesh indices. Enable Agent Colors and Agent Custom Data in the Inspector before initialization if the example uses those features. For visible colors, use a material that reads vertex colors as albedo. If an example should start with an empty population, set Count to 0; otherwise, the default configuration spawns 500 agents.

## 1. Wave spawner

Set Count to 0 and Initial Capacity and Max Agents to 5000. Call `spawn_wave()` from a repeating Timer, for example once per second.

```gdscript
func spawn_wave(center: Vector3, amount: int) -> PackedInt64Array:
	var positions := PackedVector3Array()
	for i in range(amount):
		var angle: float = randf() * TAU
		var r: float = sqrt(randf()) * 4.0
		positions.append(center + Vector3(cos(angle) * r, 0, sin(angle) * r))

	var spawned: PackedInt64Array = crowd.spawn_agents(positions)
	var valid := PackedInt64Array()
	for id in spawned:
		if id > 0:
			valid.append(id)
	crowd.set_agents_speed(valid, 6.0)
	return valid
```

The returned array from `spawn_agents` contains a zero for each failed spawn. Filtering those entries is important when a wave exceeds the remaining capacity limit.

## 2. Factions and unit types

Use tags for unit categories and masks for query membership. These are independent metadata fields, not physics collision layers.

```gdscript
const ENEMY: int = 1
const ALLY: int = 2
const BOSS: int = 4
const INFANTRY_TAG: int = 10
const BOSS_TAG: int = 20

func configure_enemies(ids: PackedInt64Array) -> void:
	crowd.set_agents_tag(ids, INFANTRY_TAG)
	crowd.set_agents_mask(ids, ENEMY)
	crowd.set_agents_color(ids, Color.RED)

func configure_boss(id: int) -> void:
	crowd.set_agent_tag(id, BOSS_TAG)
	crowd.set_agent_mask(id, ENEMY | BOSS)
	crowd.set_agent_scale(id, 2.0)
	crowd.set_agent_speed(id, 3.0)

func enemies_near(position: Vector3) -> PackedInt64Array:
	return crowd.get_agent_ids_in_radius_filtered(position, 15.0, ENEMY)
```

Mask matching uses any overlapping bit. A boss matches both ENEMY and BOSS queries. A query with mask zero matches nothing. Visual scale does not change separation or collision size.

## 3. RTS squad orders

Store selected IDs rather than instance indices. Assign a shared destination to the selection, or distribute destinations to create a simple formation.

```gdscript
var selected := PackedInt64Array()

func select_area(a: Vector3, b: Vector3) -> void:
	selected = crowd.get_agent_ids_in_box_filtered(a, b, 2)

func move_selection(destination: Vector3) -> void:
	crowd.set_agents_paused(selected, false)
	crowd.set_agents_target(selected, destination)

func move_formation(destination: Vector3) -> void:
	var slot: int = 0
	for id in selected:
		if not crowd.has_agent(id):
			continue
		var offset := Vector3(float(slot % 8) * 2.0, 0, floorf(float(slot) / 8.0) * 2.0)
		crowd.set_agent_paused(id, false)
		crowd.set_agent_target(id, destination + offset)
		slot += 1

func stop_selection() -> void:
	crowd.set_agents_paused(selected, true)

func follow_shared_target() -> void:
	crowd.clear_agents_target(selected)
	crowd.set_agents_paused(selected, false)
```

Formation destinations are individual steering targets, not a formation solver or navigation path. Paused agents remain visible and participate as neighbors in separation.

## 4. Tower defense targeting

Use a filtered nearest query to acquire an enemy. This example removes a target immediately; replace removal with your own damage logic if required.

```gdscript
func fire_turret(origin: Vector3, attack_range: float) -> bool:
	var id: int = crowd.get_nearest_agent_filtered(origin, attack_range, 1)
	if id == 0:
		return false
	return crowd.remove_agent(id)
```

For many towers, distribute target acquisition across physics ticks rather than querying every tower every tick:

```gdscript
var towers: Array[Node3D] = []
var tick: int = 0

func _physics_process(_delta: float) -> void:
	var bucket: int = tick % 10
	for i in range(bucket, towers.size(), 10):
		if is_instance_valid(towers[i]):
			fire_turret(towers[i].global_position, 30.0)
	tick += 1
```

At 60 physics ticks per second each tower is processed six times per second. This illustrates scheduling, not a complete weapon cooldown system. Queries do not test walls or line of sight.

## 5. Area, cone and line attacks

```gdscript
func area_attack(origin: Vector3, radius: float) -> int:
	var ids: PackedInt64Array = crowd.get_agent_ids_in_radius_filtered(origin, radius, 1)
	return crowd.remove_agents(ids)

func cone_attack(origin: Vector3, direction: Vector3) -> int:
	var ids: PackedInt64Array = crowd.get_agent_ids_in_cone_filtered(
		origin, direction, 8.0, deg_to_rad(90.0), 1)
	return crowd.remove_agents(ids)

func piercing_attack(start: Vector3, end: Vector3) -> int:
	var ids: PackedInt64Array = crowd.get_agent_ids_along_segment_filtered(start, end, 0.75, 1)
	return crowd.remove_agents(ids)

func single_hit(start: Vector3, end: Vector3) -> bool:
	var id: int = crowd.raycast_agents_filtered(start, end, 0.4, 1)
	return id > 0 and crowd.remove_agent(id)
```

The cone angle is the full opening angle in radians. Segment queries include all matching agents within the supplied distance of the segment. Agent raycasts return the first matching circle intersection or zero. All these queries are planar; the supplied radius is not derived from the visual mesh. Test environment geometry separately when needed.

## 6. Explosion knockback

An impulse adds temporary XZ velocity without changing the configured movement speed or target.

```gdscript
func knockback(origin: Vector3, radius: float, strength: float) -> void:
	if radius <= 0.0:
		return
	var ids: PackedInt64Array = crowd.get_agent_ids_in_radius(origin, radius)
	var positions: PackedVector3Array = crowd.get_agents_positions(ids)
	for i in range(ids.size()):
		var offset: Vector3 = positions[i] - origin
		offset.y = 0.0
		var distance: float = offset.length()
		var direction: Vector3 = offset.normalized() if distance > 0.001 else Vector3.RIGHT
		var falloff: float = clampf(1.0 - distance / radius, 0.0, 1.0)
		crowd.apply_agent_impulse(ids[i], direction * strength * falloff)
```

Impulses decay automatically and are capped by the core. Paused agents reject impulses. Collision correction is discrete, not continuous collision detection.

## 7. Health and damage outside the core

The core does not implement health, damage, armor or death rules. Keep gameplay data in your own system, keyed by stable IDs.

```gdscript
var health: Dictionary = {}

func _ready() -> void:
	crowd.agents_removed.connect(_on_removed)

func spawn_unit(position: Vector3, hp: float) -> int:
	var id: int = crowd.spawn_agent(position)
	if id > 0:
		health[id] = hp
	return id

func damage(id: int, amount: float) -> void:
	if amount <= 0.0 or not crowd.has_agent(id) or not health.has(id):
		return
	var remaining: float = float(health[id]) - amount
	if remaining <= 0.0:
		crowd.remove_agent(id)
		health.erase(id)
	else:
		health[id] = remaining

func _on_removed(ids: PackedInt64Array) -> void:
	for id in ids:
		health.erase(id)
```

This example assumes Count is zero and units are created through `spawn_unit`. Removal callbacks are deferred; check live existence before applying damage. For large-scale gameplay, profile external dictionaries and per-agent calls separately from the Rust simulation.

## 8. Arrival events and waypoints

```gdscript
var next_waypoint: Dictionary = {}

func _ready() -> void:
	crowd.agents_reached_target.connect(_on_arrived)
	crowd.agents_removed.connect(_on_removed)

func assign_route(ids: PackedInt64Array, first: Vector3, second: Vector3) -> void:
	crowd.set_agents_arrival_radius(ids, 2.0)
	crowd.set_agents_target(ids, first)
	for id in ids:
		if crowd.has_agent(id):
			next_waypoint[id] = second

func _on_arrived(ids: PackedInt64Array) -> void:
	for id in ids:
		if not crowd.has_agent(id) or not crowd.has_agent_reached_target(id):
			continue
		if next_waypoint.has(id):
			var destination: Vector3 = next_waypoint[id]
			next_waypoint.erase(id)
			crowd.set_agent_target(id, destination)

func _on_removed(ids: PackedInt64Array) -> void:
	for id in ids:
		next_waypoint.erase(id)
```

Assign routes before the first arrival transition, or after an agent has left its previous arrival region. Arrival is a physics-tick state transition, not a notification for every target assignment. Exit hysteresis is 1.25 times the entry radius. Arrival radius does not alter steering or stopping distance. Deferred callbacks can describe earlier state; production route controllers should track route revisions if orders can be replaced while events are pending.

## 9. Moving obstacles

Create a runtime obstacle for a moving door or platform. This example assumes a BoxMesh of size 4 x 2 x 1 with unit scale, and a Node3D named Door.

```gdscript
@onready var door: Node3D = $Door
var door_id: int = 0

func _ready() -> void:
	var p: Vector3 = door.global_position
	door_id = crowd.create_box_obstacle(p.x, p.z, 4.0, 1.0, door.global_rotation.y)

func _physics_process(_delta: float) -> void:
	if door_id > 0:
		var p: Vector3 = door.global_position
		crowd.update_box_obstacle(door_id, p.x, p.z, 4.0, 1.0, door.global_rotation.y)

func open_passage() -> void:
	if crowd.remove_obstacle(door_id):
		door_id = 0
```

Box sizes are full XZ dimensions; yaw is in radians. Do not also register the same door in the `crowd_obstacle` group. Managed runtime obstacles survive scene scans and agent cleanup. `clear_obstacles()` removes both managed and legacy obstacles. Obstacle handling provides local collision correction, not global pathfinding.

## 10. Visual state and shader data

Enable Agent Colors and Agent Custom Data before initialization. Use a material that reads the corresponding instance attributes.

```gdscript
func mark_selected(ids: PackedInt64Array) -> void:
	crowd.set_agents_color(ids, Color(0.3, 1.0, 0.3))
	crowd.set_agents_scale(ids, 1.2)
	crowd.set_agents_custom_data(ids, Color(1.0, 0.0, 0.0, 0.0))

func clear_selection_visuals(ids: PackedInt64Array) -> void:
	crowd.reset_agents_color(ids)
	crowd.reset_agents_scale(ids)
	crowd.reset_agents_custom_data(ids)

func face_direction(ids: PackedInt64Array, direction: Vector3) -> void:
	crowd.set_agents_facing(ids, direction)

func restore_auto_facing(ids: PackedInt64Array) -> void:
	crowd.clear_agents_facing(ids)

func slow_animation(ids: PackedInt64Array) -> void:
	crowd.set_agents_animation_speed(ids, 0.5)
```

Custom data is four floating-point channels. For example, a spatial ShaderMaterial can read the first channel in `vertex()` and pass it to `fragment()`:

```glsl
shader_type spatial;
varying float selected;
void vertex() {
	selected = INSTANCE_CUSTOM.r;
}
void fragment() {
	ALBEDO = mix(vec3(0.5), vec3(0.2, 1.0, 0.2), clamp(selected, 0.0, 1.0));
}
```

This illustrative shader replaces the original material appearance. Animation speed controls the built-in procedural animation, not skeletal or VAT clips. Facing overrides apply on a physics tick for unpaused agents. Avoid repeatedly uploading whole-population visual buffers within the same tick.

## 11. Population management and despawning

```gdscript
func prepare_population() -> bool:
	if not crowd.set_agent_limit(35000):
		return false
	return crowd.reserve_capacity(35000)

func despawn_distant(player_position: Vector3) -> int:
	return crowd.remove_agents_outside_radius(player_position, 120.0)
```

Reserve capacity before heavy gameplay when possible. The limit cannot be lowered below the current population. Reserving capacity allocates MultiMesh slots, not agents; capacity does not automatically shrink after removals. The distance-based cleanup example is not automatic world streaming or LOD.

## 12. Event-driven population HUD

```gdscript
@onready var population_label: Label = $PopulationLabel
var total_spawned: int = 0
var total_removed: int = 0

func _ready() -> void:
	crowd.agents_spawned.connect(_on_spawned)
	crowd.agents_removed.connect(_on_removed)
	crowd.agent_count_changed.connect(_on_count_changed)
	crowd.capacity_changed.connect(_on_capacity_changed)
	_refresh()

func _on_spawned(ids: PackedInt64Array) -> void:
	total_spawned += ids.size()
	_refresh()

func _on_removed(ids: PackedInt64Array) -> void:
	total_removed += ids.size()
	_refresh()

func _on_count_changed(_count: int) -> void:
	_refresh()

func _on_capacity_changed(_capacity: int) -> void:
	_refresh()

func _refresh() -> void:
	population_label.text = "Active: %d / Capacity: %d\nSpawned since connection: %d\nRemoved since connection: %d" % [
		crowd.get_active_count(), crowd.get_capacity(), total_spawned, total_removed]
```

Add a Label named PopulationLabel. Counters track notifications received since connection, not necessarily all agents created since manager initialization. Use live getters for current population because signal payloads are deferred snapshots. For heavy event traffic, accumulate counters and refresh the HUD on a timer instead.

## Further reading

- [Getting Started](GETTING_STARTED.md)
- [API Reference](API_REFERENCE.md)
- [Performance](PERFORMANCE.md)
- [Limitations](LIMITATIONS.md)

The examples are illustrative integration recipes for the Gameplay API introduced in v0.2.0 and retained in v0.2.1. Their API names and argument counts were checked against the v0.2.0 Rust source; the snippets have not been independently executed in Godot.
