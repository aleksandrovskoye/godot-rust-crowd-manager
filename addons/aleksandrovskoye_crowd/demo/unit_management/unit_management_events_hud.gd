
extends RichTextLabel

@export var crowd: Node3D

var total_spawned: int = 0
var total_removed: int = 0

var spawn_events: int = 0
var remove_events: int = 0
var count_events: int = 0
var clear_events: int = 0
var capacity_events: int = 0
var limit_events: int = 0

var active_agents: int = 0
var current_capacity: int = 0

var spawn_rate: int = 0
var remove_rate: int = 0

var spawned_this_second: int = 0
var removed_this_second: int = 0

var last_event: String = "Waiting for events..."
var last_event_color: String = "#FFFFFF"

var elapsed: float = 0.0
var rate_elapsed: float = 0.0


func _ready() -> void:
	add_to_group("rcm_unit_management_hud")
	set_anchors_preset(Control.PRESET_TOP_RIGHT)

	offset_left = -320.0
	offset_right = -20.0
	offset_top = 20.0
	offset_bottom = 600.0

	bbcode_enabled = true
	fit_content = true
	scroll_active = false
	mouse_filter = Control.MOUSE_FILTER_IGNORE

	add_theme_font_size_override("normal_font_size", 22)
	add_theme_font_size_override("bold_font_size", 22)
	add_theme_constant_override("outline_size", 6)
	add_theme_color_override("font_outline_color", Color.BLACK)

	if not is_instance_valid(crowd):
		push_warning("EventsHUD: Crowd Manager is not assigned.")
		return

	active_agents = crowd.get_active_count()
	current_capacity = crowd.get_capacity()

	crowd.agents_spawned.connect(_on_agents_spawned)
	crowd.agents_removed.connect(_on_agents_removed)
	crowd.agent_count_changed.connect(_on_count_changed)
	crowd.agents_cleared.connect(_on_agents_cleared)
	crowd.capacity_changed.connect(_on_capacity_changed)
	crowd.agent_limit_reached.connect(_on_limit_reached)

	update_hud()


func _process(delta: float) -> void:
	elapsed += delta
	rate_elapsed += delta

	if rate_elapsed >= 1.0:
		spawn_rate = roundi(
			float(spawned_this_second) / rate_elapsed
		)

		remove_rate = roundi(
			float(removed_this_second) / rate_elapsed
		)

		spawned_this_second = 0
		removed_this_second = 0
		rate_elapsed = 0.0

	if elapsed >= 0.25:
		elapsed = 0.0
		update_hud()


func _on_agents_spawned(ids: PackedInt64Array) -> void:
	spawn_events += 1
	total_spawned += ids.size()
	spawned_this_second += ids.size()

	last_event = "Spawned %d agents" % ids.size()
	last_event_color = "#86EFAC"


func _on_agents_removed(ids: PackedInt64Array) -> void:
	remove_events += 1
	total_removed += ids.size()
	removed_this_second += ids.size()

	last_event = "Removed %d agents" % ids.size()
	last_event_color = "#FCA5A5"


func _on_count_changed(count: int) -> void:
	count_events += 1
	active_agents = count


func _on_agents_cleared() -> void:
	clear_events += 1

	last_event = "Crowd cleared"
	last_event_color = "#60A5FA"


func _on_capacity_changed(capacity: int) -> void:
	capacity_events += 1
	current_capacity = capacity

	last_event = "Capacity changed: %d" % capacity
	last_event_color = "#C084FC"


func _on_limit_reached() -> void:
	limit_events += 1

	last_event = "Agent limit reached"
	last_event_color = "#FACC15"


func update_hud() -> void:
	if not is_instance_valid(crowd):
		return

	var output := "[b]-- EVENTS & SIGNALS --[/b]\n\n"

	output += "[color=#86EFAC]Total Spawned: %d[/color]\n" % total_spawned
	output += "[color=#FCA5A5]Total Removed: %d[/color]\n" % total_removed

	output += "Active Agents: %d\n" % active_agents
	output += "Capacity: %d\n\n" % current_capacity

	output += "[b]-- AGENT THROUGHPUT --[/b]\n"

	output += "[color=#86EFAC]Spawn Rate: %d/s[/color]\n" % spawn_rate
	output += "[color=#FCA5A5]Remove Rate: %d/s[/color]\n\n" % remove_rate

	output += "[b]-- SIGNAL COUNTERS --[/b]\n"

	output += "Spawn Events: %d\n" % spawn_events
	output += "Remove Events: %d\n" % remove_events
	output += "Count Changes: %d\n" % count_events
	output += "Clear Events: %d\n" % clear_events
	output += "Capacity Changes: %d\n" % capacity_events
	output += "Limit Reached: %d\n\n" % limit_events

	output += "[b]-- LAST EVENT --[/b]\n"

	output += "[color=%s]%s[/color]" % [
		last_event_color,
		last_event
	]

	text = output
