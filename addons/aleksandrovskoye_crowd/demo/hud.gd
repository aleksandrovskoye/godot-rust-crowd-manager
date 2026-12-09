extends Label

@onready var crowd = $"../RustCrowdManager"
@onready var floor_mesh = $"../Floor"

var floor_mat: ShaderMaterial
var tex_assigned := false
var update_timer := 0.5

func _ready() -> void:
	if floor_mesh:
		floor_mat = floor_mesh.material_override as ShaderMaterial

		if floor_mat == null:
			floor_mat = floor_mesh.get_active_material(0) as ShaderMaterial

	if floor_mat:
		floor_mat.set_shader_parameter("shadow_area_size", crowd.shadow_area_size)
		floor_mat.set_shader_parameter("shadow_center", Vector3.ZERO)

func _process(delta: float) -> void:
	if floor_mat and not tex_assigned:
		var tex = crowd.get_crowd_shadow_texture()

		if tex != null:
			floor_mat.set_shader_parameter("crowd_shadow_tex", tex)
			tex_assigned = true

	update_timer += delta

	if update_timer < 0.5:
		return

	update_timer = 0.0

	text = "FPS: %d\nAgents: %d (Rust gdext)" % [
		Engine.get_frames_per_second(),
		crowd.get_active_count()
	]

	if crowd.enable_profiling:
		var p = crowd.get_profile_stats()

		if p.size() >= 7:
			text += "\n\n--- RUST PROFILER ---"
			text += "\nSpatial Grid: %.3f ms" % p[0]
			text += "\nSeparation: %.3f ms" % p[1]
			text += "\nMovement + Animation: %.3f ms" % p[2]
			text += "\nRenderingServer: %.3f ms" % p[3]
			text += "\nCrowd Shadow: %.3f ms" % p[4]
			text += "\nTotal Rust: %.3f ms" % p[5]
			text += "\nPeak Rust: %.3f ms" % p[6]
