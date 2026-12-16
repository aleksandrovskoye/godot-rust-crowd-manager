extends Node3D


# Called when the node enters the scene tree for the first time.
func _ready() -> void:
	await get_tree().physics_frame

	var crowd = $RustCrowdManager
	crowd.set_agents_scale(crowd.get_all_agent_ids(), 1)

# Called every frame. 'delta' is the elapsed time since the previous frame.
func _process(delta: float) -> void:
	pass
