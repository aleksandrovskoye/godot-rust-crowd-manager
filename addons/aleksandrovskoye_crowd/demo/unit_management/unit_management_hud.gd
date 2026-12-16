
extends RichTextLabel

@export var crowd: Node3D
@export var floor_mesh: MeshInstance3D

@export var spawner_slow: Marker3D
@export var spawner_normal: Marker3D
@export var spawner_fast: Marker3D

var floor_mat: ShaderMaterial
var tex_assigned := false
var update_timer := 0.5


func _ready() -> void:
	add_to_group("rcm_unit_management_hud")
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


func _process(delta: float) -> void:
	if not is_instance_valid(crowd):
		return

	if floor_mat and not tex_assigned:
		var tex = crowd.get_crowd_shadow_texture()

		if tex != null:
			floor_mat.set_shader_parameter("crowd_shadow_tex", tex)
			tex_assigned = true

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

	hud += "\n\n[b]--- UNIT MANAGEMENT ---[/b]"

	if spawner_slow.use_individual_target:
		hud += "\nMode: [color=#60A5FA]Individual Targets[/color]"
	else:
		hud += "\nMode: [color=#60A5FA]Follow Player[/color]"

	hud += "\n"
	hud += "\n" + get_spawner_line(spawner_slow, 3, "Slow", "#22C55E")
	hud += "\n" + get_spawner_line(spawner_normal, 4, "Normal", "#EAB308")
	hud += "\n" + get_spawner_line(spawner_fast, 5, "Fast", "#EF4444")

	hud += "\n\n[b]--- CONTROLS ---[/b]"
	hud += "\n[1] Follow Player"
	hud += "\n[2] Individual Targets"
	hud += "\n[6] Toggle All Spawners"
	hud += "\n[C] Clear All Agents"
	hud += "\n[LMB] Melee Attack"
	hud += "\n[RMB] Explosion"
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


func get_spawner_line(
	spawner: Marker3D,
	key: int,
	title: String,
	color: String
) -> String:
	if not is_instance_valid(spawner):
		return "%s: N/A" % title

	var status: String

	if spawner.spawning_enabled:
		status = "[color=#22C55E]ON[/color]"
	else:
		status = "[color=#EF4444]OFF[/color]"

	return "[color=%s][%d] %s — %.1f m/s[/color]: %s" % [
		color,
		key,
		title,
		spawner.agent_speed,
		status
	]
