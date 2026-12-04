extends Label

@onready var crowd = $"../RustCrowdManager"

func _process(_delta: float) -> void:
	var fps = Engine.get_frames_per_second()
	var active = crowd.get_active_count()
	text = "FPS: %d\nAgents: %d (Rust gdext)" % [fps, active]
