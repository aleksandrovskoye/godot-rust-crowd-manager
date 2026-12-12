
extends Marker3D

@export var crowd: Node3D
@export var spawn_interval: float = 1.0
@export var agents_per_wave: int = 20
@export var agent_speed: float = 6.0
@export var spawn_radius: float = 4.0
@export var spawning_enabled: bool = true
@export var individual_target: Marker3D

@export_group("Agent Visuals")
@export var agent_color: Color = Color.WHITE
@export_range(0.01, 100.0, 0.01)
var agent_scale: float = 1.0

var elapsed: float = 0.0
var agent_ids := PackedInt64Array()
var use_individual_target: bool = false


func _process(delta: float) -> void:
	if not spawning_enabled:
		return

	if not is_instance_valid(crowd):
		return

	elapsed += delta

	if elapsed >= spawn_interval:
		elapsed = 0.0
		spawn_wave()


func _input(event: InputEvent) -> void:
	if event is InputEventKey:
		if event.pressed and not event.echo:
			match event.keycode:
				KEY_1:
					set_target_mode(false)
				KEY_2:
					set_target_mode(true)


func spawn_wave() -> void:
	var positions := PackedVector3Array()

	for i in range(agents_per_wave):
		var angle := randf() * TAU
		var radius := sqrt(randf()) * spawn_radius

		var offset := Vector3(
			cos(angle) * radius,
			0.0,
			sin(angle) * radius
		)

		positions.append(global_position + offset)

	var ids = crowd.spawn_agents(positions)

	cleanup_agent_ids()

	var valid_ids := PackedInt64Array()

	for id in ids:
		if id > 0:
			valid_ids.append(id)

	if valid_ids.is_empty():
		return

	agent_ids.append_array(valid_ids)

	crowd.set_agents_speed(valid_ids, agent_speed)
	crowd.set_agents_color(valid_ids, agent_color)
	crowd.set_agents_scale(valid_ids, agent_scale)

	if use_individual_target:
		if is_instance_valid(individual_target):
			crowd.set_agents_target(
				valid_ids,
				individual_target.global_position
			)


func set_target_mode(enabled: bool) -> void:
	if not is_instance_valid(crowd):
		return

	if enabled and not is_instance_valid(individual_target):
		return

	use_individual_target = enabled

	cleanup_agent_ids()

	if use_individual_target:
		crowd.set_agents_target(
			agent_ids,
			individual_target.global_position
		)
	else:
		crowd.clear_agents_target(agent_ids)


func cleanup_agent_ids() -> void:
	var valid_ids := PackedInt64Array()

	for id in agent_ids:
		if crowd.has_agent(id):
			valid_ids.append(id)

	agent_ids = valid_ids
