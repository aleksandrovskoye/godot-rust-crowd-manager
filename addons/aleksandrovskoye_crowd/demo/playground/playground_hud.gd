extends RichTextLabel

@onready var crowd = $"../RustCrowdManager"
@onready var floor_mesh = $"../Obstacles/Floor"

var floor_mat: ShaderMaterial
var tex_assigned := false
var update_timer := 0.5


func _ready() -> void:
	bbcode_enabled = true
	fit_content = true
	scroll_active = false
	mouse_filter = Control.MOUSE_FILTER_IGNORE

	if floor_mesh:
		floor_mat = floor_mesh.material_override as ShaderMaterial

		if floor_mat == null:
			floor_mat = floor_mesh.get_active_material(0) as ShaderMaterial

	if floor_mat:
		floor_mat.set_shader_parameter("shadow_area_size", crowd.shadow_area_size)
		floor_mat.set_shader_parameter("shadow_center", Vector3.ZERO)


func _input(event: InputEvent) -> void:
	if event is InputEventKey:
		if event.pressed and not event.echo and event.keycode == KEY_F2:
			visible = not visible
			get_viewport().set_input_as_handled()

			if visible and is_instance_valid(crowd):
				update_hud()


func _process(delta: float) -> void:
	if not is_instance_valid(crowd):
		return

	if floor_mat and not tex_assigned:
		var tex = crowd.get_crowd_shadow_texture()

		if tex != null:
			floor_mat.set_shader_parameter("crowd_shadow_tex", tex)
			tex_assigned = true

	if not visible:
		return

	update_timer += delta

	if update_timer < 0.5:
		return

	update_timer = 0.0

	update_hud()


func update_hud() -> void:
	var resolution := get_window().size
	var active: int = crowd.get_active_count()
	var capacity: int = crowd.get_capacity()
	var max_agents: int = crowd.max_agents
	var limit_text := str(max_agents) if max_agents > 0 else "Unlimited"

	var hud := "FPS: %d" % Engine.get_frames_per_second()
	hud += "\nResolution: %dx%d" % [resolution.x, resolution.y]
	hud += "\nAgents: %d / %s" % [active, limit_text]
	hud += "\nCapacity: %d" % capacity

	hud += "\n\n[b]--- CONTROLS ---[/b]"
	hud += "\n[WASD / Arrows] Move"
	hud += "\n[LMB] Melee Attack"
	hud += "\n[RMB] Explosion"
	hud += "\n[R] Respawn Crowd"
	hud += "\n[F2] Toggle HUD"

	if crowd.enable_profiling:
		var p = crowd.get_profile_stats()

		if p.size() >= 7:
			hud += "\n\n[b]--- RUST PROFILER ---[/b]"
			hud += "\nSpatial Grid: %.3f ms" % p[0]
			hud += "\nSeparation: %.3f ms" % p[1]
			hud += "\nMovement + Animation: %.3f ms" % p[2]
			hud += "\nRenderingServer: %.3f ms" % p[3]
			hud += "\nCrowd Shadow: %.3f ms" % p[4]
			hud += "\nTotal Rust: %.3f ms" % p[5]
			hud += "\nPeak Rust: %.3f ms" % p[6]

	text = hud
