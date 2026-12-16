
extends Node

@export var crowd: Node3D
@export var spawner_slow: Marker3D
@export var spawner_normal: Marker3D
@export var spawner_fast: Marker3D

var hud_visible := true


func _input(event: InputEvent) -> void:
	if not event is InputEventKey:
		return

	if not event.pressed or event.echo:
		return

	match event.keycode:
		KEY_3:
			toggle_spawner(spawner_slow)

		KEY_4:
			toggle_spawner(spawner_normal)

		KEY_5:
			toggle_spawner(spawner_fast)

		KEY_6:
			toggle_all_spawners()

		KEY_C:
			clear_crowd()

		KEY_F2:
			toggle_hud()
			get_viewport().set_input_as_handled()


func toggle_hud() -> void:
	hud_visible = not hud_visible
	get_tree().call_group("rcm_unit_management_hud", "show" if hud_visible else "hide")


func toggle_spawner(spawner: Marker3D) -> void:
	if not is_instance_valid(spawner):
		return

	spawner.spawning_enabled = not spawner.spawning_enabled
	spawner.elapsed = 0.0

	print(spawner.name, ": ",
		"ON" if spawner.spawning_enabled else "OFF")


func toggle_all_spawners() -> void:
	var spawners := [
		spawner_slow,
		spawner_normal,
		spawner_fast
	]

	var any_enabled := false

	for spawner in spawners:
		if is_instance_valid(spawner):
			if spawner.spawning_enabled:
				any_enabled = true

	var new_state := not any_enabled

	for spawner in spawners:
		if is_instance_valid(spawner):
			spawner.spawning_enabled = new_state
			spawner.elapsed = 0.0

	print("All spawners: ", "ON" if new_state else "OFF")


func clear_crowd() -> void:
	if not is_instance_valid(crowd):
		return

	crowd.clear_agents()

	for spawner in [spawner_slow, spawner_normal, spawner_fast]:
		if is_instance_valid(spawner):
			spawner.agent_ids.clear()

	print("Crowd cleared")
