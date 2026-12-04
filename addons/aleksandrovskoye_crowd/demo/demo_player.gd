extends CharacterBody3D

@onready var crowd = $"../RustCrowdManager"
@onready var camera = $"../Camera3D"

@export var hp: float = 100.0
@export var attackers_count: int = 0
@export var move_speed: float = 10.0
@export var melee_radius: float = 4.0
@export var ranged_radius: float = 5.0

func _physics_process(delta: float) -> void:
	var move_x = Input.get_axis("ui_left", "ui_right")
	var move_z = Input.get_axis("ui_up", "ui_down")
	if Input.is_key_pressed(KEY_A): move_x -= 1.0
	if Input.is_key_pressed(KEY_D): move_x += 1.0
	if Input.is_key_pressed(KEY_W): move_z -= 1.0
	if Input.is_key_pressed(KEY_S): move_z += 1.0

	var dir = Vector3(move_x, 0, move_z).normalized()
	velocity = dir * move_speed
	move_and_slide()

	var attackers = crowd.get_agents_in_radius(global_position, crowd.target_radius + 0.8)
	attackers_count = attackers.size()
	if attackers_count > 0:
		hp = max(0.0, hp - attackers_count * 10.0 * delta)

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_LEFT:
			crowd.kill_agents_in_radius(global_position, melee_radius)
		elif event.button_index == MOUSE_BUTTON_RIGHT:
			var mouse_pos = get_viewport().get_mouse_position()
			var ray_origin = camera.project_ray_origin(mouse_pos)
			var ray_dir = camera.project_ray_normal(mouse_pos)
			if abs(ray_dir.y) > 0.001:
				var t = -ray_origin.y / ray_dir.y
				if t > 0:
					var hit_point = ray_origin + ray_dir * t
					crowd.kill_agents_in_radius(hit_point, ranged_radius)

	elif event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_R:
			crowd.spawn_crowd()
			hp = 100.0
