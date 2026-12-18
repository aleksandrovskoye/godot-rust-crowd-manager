shader_type spatial;

uniform sampler2D crowd_shadow_tex : filter_linear, repeat_disable;

uniform float shadow_area_size = 160.0;
uniform vec3 shadow_center = vec3(0.0);

uniform vec3 floor_color : source_color = vec3(0.36, 0.38, 0.42);
uniform float shadow_strength : hint_range(0.0, 1.0) = 0.85;
uniform vec2 shadow_offset_world = vec2(0.0);

varying vec3 world_pos;

void vertex() {
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 rel_pos = world_pos.xz - shadow_center.xz;
	vec2 uv = (rel_pos - shadow_offset_world)
		/ shadow_area_size + vec2(0.5);

	vec2 edge = min(uv, vec2(1.0) - uv);
	float bounds = smoothstep(0.0, 0.03, min(edge.x, edge.y));

	float density = texture(crowd_shadow_tex, clamp(uv, 0.0, 1.0)).r;
	float shadow = sqrt(smoothstep(0.002, 0.12, density));

	ALBEDO = floor_color * (1.0 - shadow * shadow_strength * bounds);
	ROUGHNESS = 0.9;
}