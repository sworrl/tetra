extends RefCounted
## Gravity-driven hydrology presentation for the Godot world.
##
## The Rust gateway sends a top-level `water` object per chunk:
##   { model, resolution: 17, depth[289], flow_x[289], flow_z[289], speed[289] }
## arrays aligned to the 17x17 terrain vertex grid (`vz * 17 + vx`), depth and flow in
## metres / metres-per-second. Surface height is `terrain_y + depth`; flow is the horizontal
## surface velocity (0 in lakes and dry samples). This builder turns those fields into a
## smooth, semi-transparent shader surface:
##   * wet vertices sit at terrain_y + depth (+ a 2 cm lift to keep clear of the terrain),
##     dry corner vertices are tucked ~9 cm under the terrain so the sheet meets the bank
##     instead of floating above it; cells with no wet corner are never emitted;
##   * vertex colour R = depth (0..2.5 m), G = speed (0..2.6 m/s), B = shoreline alpha;
##     UV = world XZ (continuous wave field across chunk seams), UV2 = world flow vector;
##   * the fragment shader advects two noise layers along `flow * time` for rivers/streams,
##     stretches streaks downstream, adds foam rapids where speed is high, colours by depth,
##     and keeps zero-flow lakes glassy (no directional drift).
##
## The client never invents water: a vertex is wet only when the Rust `depth` is above the
## 0.04 m wet threshold. Chunk meshes are built independently from identical seam values, so
## neighbouring sheets share heights, flow and world-space wave coordinates.

const WET_DEPTH := 0.045
const SURFACE_LIFT := 0.02
const DRY_SINK := 0.09
const DEPTH_SCALE := 2.5
const SPEED_SCALE := 2.6

var enabled: bool = true
var material: ShaderMaterial
var _shader: Shader
var _frozen: bool = false

# Aggregate stats across the current session (reset by reset()).
var wet_vertices: int = 0
var wet_cells: int = 0
var triangles: int = 0
var meshes: int = 0
var chunks_with_water: int = 0
var chunks_empty: int = 0
var chunks_disabled: int = 0


func _init() -> void:
	_shader = Shader.new()
	_shader.code = WATER_SHADER
	material = ShaderMaterial.new()
	material.shader = _shader
	material.set_shader_parameter("freeze_time", -1.0)


func reset() -> void:
	wet_vertices = 0
	wet_cells = 0
	triangles = 0
	meshes = 0
	chunks_with_water = 0
	chunks_empty = 0
	chunks_disabled = 0
	set_frozen(_frozen)


func set_frozen(frozen: bool) -> void:
	_frozen = frozen
	if material != null:
		material.set_shader_parameter("freeze_time", 0.0 if frozen else -1.0)


func is_frozen() -> bool:
	return _frozen


func _read_array(src: Variant, count: int, fallback: PackedFloat32Array) -> PackedFloat32Array:
	## Copies a JSON numeric array into a PackedFloat32Array; returns `fallback` on any mismatch.
	if typeof(src) != TYPE_ARRAY:
		return fallback
	var arr: Array = src
	if arr.size() != count:
		return fallback
	var out := PackedFloat32Array()
	out.resize(count)
	for i in range(count):
		var v: Variant = arr[i]
		if typeof(v) != TYPE_FLOAT and typeof(v) != TYPE_INT:
			return fallback
		out[i] = float(v)
	return out


func build_chunk(parent: Node3D, water: Dictionary, heights: PackedFloat32Array, ox: float, oz: float, tile_size: float, n: int) -> Dictionary:
	## Builds the water surface for one chunk under `parent` (the chunk's Node3D at (ox,0,oz)).
	## Returns stats plus the parsed `depth`/`speed` fields for world-level body analysis.
	var stride := n + 1
	var count := stride * stride
	if not enabled:
		chunks_disabled += 1
		return {"ok": false, "reason": "disabled"}
	if typeof(water) != TYPE_DICTIONARY or water.is_empty():
		chunks_empty += 1
		return {"ok": false, "reason": "missing"}
	var wd: Dictionary = water
	var res := int(wd.get("resolution", 0))
	if res != stride:
		push_warning("Tetra water: chunk grid resolution %d != %d; water skipped" % [res, stride])
		chunks_empty += 1
		return {"ok": false, "reason": "resolution"}
	var empty := PackedFloat32Array()
	empty.resize(count)
	var depth := _read_array(wd.get("depth", null), count, empty)
	var flow_x := _read_array(wd.get("flow_x", null), count, empty)
	var flow_z := _read_array(wd.get("flow_z", null), count, empty)
	var speed := _read_array(wd.get("speed", null), count, empty)
	if depth.is_empty() or flow_x.is_empty() or flow_z.is_empty() or speed.is_empty():
		push_warning("Tetra water: malformed arrays (expected %d samples); water skipped" % count)
		chunks_empty += 1
		return {"ok": false, "reason": "arrays"}

	# --- Classify vertices + compute the rendered surface height -------------------------
	var wet := PackedByteArray()
	wet.resize(count)
	var surf := PackedFloat32Array()
	surf.resize(count)
	var wet_count := 0
	for i in range(count):
		var d := depth[i]
		var wet_here := d > WET_DEPTH and is_finite(d)
		wet[i] = 1 if wet_here else 0
		if wet_here:
			wet_count += 1
			surf[i] = heights[i] + d + SURFACE_LIFT
		else:
			surf[i] = heights[i]
	if wet_count == 0:
		chunks_empty += 1
		return {"ok": false, "reason": "dry"}

	# --- Clamp dry shoreline corners to the adjacent water level -------------------------
	# A dry corner that shares a cell with wet water is placed at the local water-surface
	# height (never above its own ground, where it is sunk 2 cm). The terrain mesh then clips
	# the sheet along the natural bank contour, instead of a tilted dry-corner triangle
	# sticking out of the hillside as a shelf. Only dry corners with no wet neighbour use a
	# deeper sink, and those are never referenced by an emitted cell.
	var dry_y := PackedFloat32Array()
	dry_y.resize(count)
	for vz in range(stride):
		for vx in range(stride):
			var i := vz * stride + vx
			if wet[i] == 1:
				dry_y[i] = surf[i]
				continue
			var sum := 0.0
			var cnt := 0
			for dz in range(-1, 2):
				for dx in range(-1, 2):
					if dx == 0 and dz == 0:
						continue
					var nx := vx + dx
					var nz := vz + dz
					if nx < 0 or nx > n or nz < 0 or nz > n:
						continue
					var ni := nz * stride + nx
					if wet[ni] == 1:
						sum += surf[ni]
						cnt += 1
			if cnt > 0:
				# Continue the local water plane just under the mean wet surface so the
				# faceted terrain clips it cleanly; alpha fades to zero at these corners.
				dry_y[i] = sum / float(cnt) - 0.012
			else:
				dry_y[i] = heights[i] - DRY_SINK
	for i in range(count):
		surf[i] = dry_y[i]

	# --- Smooth normals from the water surface heightfield -------------------------------
	var normals := PackedVector3Array()
	normals.resize(count)
	for vz in range(stride):
		for vx in range(stride):
			var i := vz * stride + vx
			var hl := surf[vz * stride + maxi(vx - 1, 0)]
			var hr := surf[vz * stride + mini(vx + 1, n)]
			var hd := surf[maxi(vz - 1, 0) * stride + vx]
			var hu := surf[mini(vz + 1, n) * stride + vx]
			var hx := (hr - hl) / (2.0 * tile_size)
			var hz := (hu - hd) / (2.0 * tile_size)
			normals[i] = Vector3(-hx, 1.0, -hz).normalized()

	# --- Vertex buffer (all grid corners; dry ones sit at the clamped shoreline level) ---
	var verts := PackedVector3Array()
	verts.resize(count)
	var colors := PackedColorArray()
	colors.resize(count)
	var uvs := PackedVector2Array()
	uvs.resize(count)
	var uv2s := PackedVector2Array()
	uv2s.resize(count)
	for vz in range(stride):
		for vx in range(stride):
			var i := vz * stride + vx
			var wx := ox + float(vx) * tile_size
			var wz := oz + float(vz) * tile_size
			if wet[i] == 1:
				verts[i] = Vector3(float(vx) * tile_size, surf[i], float(vz) * tile_size)
				var d01 := clampf(depth[i] / DEPTH_SCALE, 0.0, 1.0)
				var s01 := clampf(speed[i] / SPEED_SCALE, 0.0, 1.0)
				# Fade the outermost ring of wet vertices (next to dry corners) so the faceted
				# terrain/water intersection reads as a soft shoreline instead of a sawtooth.
				var dry_nb := 0
				for dz in range(-1, 2):
					for dx in range(-1, 2):
						if dx == 0 and dz == 0:
							continue
						var nx := vx + dx
						var nz := vz + dz
						if nx < 0 or nx > n or nz < 0 or nz > n:
							continue
						if wet[nz * stride + nx] == 0:
							dry_nb += 1
				var ring := 1.0 if dry_nb == 0 else 0.28
				var shore := smoothstep(WET_DEPTH, 0.30, depth[i]) * ring
				colors[i] = Color(d01, s01, shore, 1.0)
				uv2s[i] = Vector2(flow_x[i], flow_z[i])
			else:
				verts[i] = Vector3(float(vx) * tile_size, dry_y[i], float(vz) * tile_size)
				colors[i] = Color(0.0, 0.0, 0.0, 1.0)
				uv2s[i] = Vector2.ZERO
			uvs[i] = Vector2(wx, wz)

	# --- Index buffer: only cells with at least one wet corner ---------------------------
	var indices := PackedInt32Array()
	var tri_cells := 0
	for lz in range(n):
		for lx in range(n):
			var i00 := lz * stride + lx
			var i10 := i00 + 1
			var i01 := i00 + stride
			var i11 := i01 + 1
			if wet[i00] == 0 and wet[i10] == 0 and wet[i01] == 0 and wet[i11] == 0:
				continue
			indices.append(i00)
			indices.append(i10)
			indices.append(i11)
			indices.append(i00)
			indices.append(i11)
			indices.append(i01)
			tri_cells += 1

	if tri_cells == 0:
		chunks_empty += 1
		return {"ok": false, "reason": "no-cells"}

	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = verts
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_COLOR] = colors
	arrays[Mesh.ARRAY_TEX_UV] = uvs
	arrays[Mesh.ARRAY_TEX_UV2] = uv2s
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)

	var mi := MeshInstance3D.new()
	mi.name = "Water"
	mi.mesh = mesh
	mi.material_override = material
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	mi.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
	parent.add_child(mi)

	chunks_with_water += 1
	wet_vertices += wet_count
	wet_cells += tri_cells
	triangles += tri_cells * 2
	meshes += 1
	return {
		"ok": true,
		"wet_vertices": wet_count,
		"wet_cells": tri_cells,
		"triangles": tri_cells * 2,
		"depth": depth,
		"speed": speed,
	}


# ---------------------------------------------------------------------------
# Shader: depth-coloured, Fresnel/sky-reflective, flow-advected water
# ---------------------------------------------------------------------------
const WATER_SHADER := """
shader_type spatial;
render_mode blend_mix, depth_draw_always, cull_disabled, diffuse_burley, specular_schlick_ggx;

uniform vec3 shallow_color : source_color = vec3(0.10, 0.39, 0.41);
uniform vec3 deep_color : source_color = vec3(0.012, 0.062, 0.10);
uniform vec3 foam_color : source_color = vec3(0.78, 0.88, 0.87);
uniform float opacity_min = 0.58;
uniform float opacity_max = 0.93;
uniform float flow_scale = 1.9;
uniform float wave_amp = 0.42;
uniform float foam_amount = 0.44;
uniform float freeze_time = -1.0;

varying vec4 v_data;
varying vec2 v_flow;
varying vec2 v_world;
varying vec3 v_wpos;
varying vec3 v_wnormal;

float hash21(vec2 p) {
	p = fract(p * vec2(123.34, 456.21));
	p += dot(p, p + 45.32);
	return fract(p.x * p.y);
}

float vnoise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
	return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
			mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x), u.y);
}

float fbm3(vec2 p) {
	float a = 0.5;
	float s = 0.0;
	float n = 0.0;
	for (int i = 0; i < 3; i++) {
		s += a * vnoise(p);
		n += a;
		p = p * 2.07 + vec2(13.7, 7.3);
		a *= 0.5;
	}
	return s / n;
}

// Wave height field. Large, soft swells (wavelength ~4-8 m) give broad specular lobes;
// for flowing water the whole field is advected along the Rust flow vector (world m/s) and
// two stretched streak layers ride downstream. Static lakes only breathe in place, gently.
float wave_height(vec2 p, vec2 flow, float spd, float t) {
	float h = 0.0;
	vec2 adv = p - flow * t * flow_scale;
	h += 0.58 * fbm3(adv * 0.34 + vec2(3.1, 7.7));
	if (spd > 0.03) {
		vec2 dir = flow / spd;
		vec2 q = vec2(-dir.y, dir.x);
		float along = dot(p, dir) - spd * t * flow_scale;
		float across = dot(p, q);
		// Streaks stretched downstream, plus shorter riding ripples.
		h += 0.34 * fbm3(vec2(across * 0.72 + 2.0, along * 0.24 + 11.0));
		h += 0.14 * fbm3(vec2(across * 1.6 + 5.0, along * 0.50 - spd * t * flow_scale * 1.15));
	}
	// Slow, non-directional ambient breathing (kept tiny so lakes stay glassy).
	h += 0.05 * fbm3(p * 0.62 + vec2(t * 0.045, -t * 0.035));
	h += 0.016 * vnoise(p * 2.0 + vec2(-t * 0.07, t * 0.05));
	return h;
}

void vertex() {
	v_data = COLOR;
	v_flow = UV2;
	v_world = UV;
	v_wpos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_wnormal = normalize(mat3(MODEL_MATRIX) * NORMAL);
}

void fragment() {
	float t = freeze_time >= 0.0 ? freeze_time : TIME;
	vec2 p = v_wpos.xz;
	vec2 flow = v_flow;
	float spd = length(flow);
	float depth01 = clamp(v_data.r, 0.0, 1.0);
	float shore = clamp(v_data.b, 0.0, 1.0);
	float speed01 = clamp(spd / 2.4, 0.0, 1.0);

	float eps = 0.22;
	float h0 = wave_height(p, flow, spd, t);
	float hx = wave_height(p + vec2(eps, 0.0), flow, spd, t);
	float hz = wave_height(p + vec2(0.0, eps), flow, spd, t);
	float amp = mix(0.06, wave_amp, smoothstep(0.03, 1.3, spd));
	vec3 wn = normalize(v_wnormal + vec3(-(hx - h0) / eps, 0.0, -(hz - h0) / eps) * amp);
	NORMAL = normalize((VIEW_MATRIX * vec4(wn, 0.0)).xyz);

	vec3 vdir = normalize(-VERTEX);
	float ndv = clamp(dot(normalize(NORMAL), vdir), 0.0, 1.0);
	float fres = pow(1.0 - ndv, 5.0);

	// Depth colouring: clear teal shoals to deep blue-green.
	vec3 body = mix(shallow_color, deep_color, smoothstep(0.03, 0.82, depth01));
	body = mix(body, body * vec3(1.12, 1.17, 1.10) + vec3(0.008, 0.02, 0.018), speed01 * 0.45);

	// Animated foam: only on flow. Two advected streak noises plus a touch of rapid swell.
	float foam = 0.0;
	if (spd > 0.04) {
		vec2 dir = flow / spd;
		vec2 q = vec2(-dir.y, dir.x);
		float along = dot(p, dir) - spd * t * flow_scale;
		float across = dot(p, q);
		float s1 = fbm3(vec2(across * 0.85 + 3.0, along * 0.30 + 9.0));
		float s2 = fbm3(vec2(across * 2.0 + 13.0, along * 0.85 - 4.0));
		float lane = s1 * 0.68 + s2 * 0.32;
		float rapid = smoothstep(0.60, 0.85, lane + speed01 * 0.13);
		foam = rapid * foam_amount * smoothstep(0.30, 1.05, spd) * smoothstep(0.04, 0.24, depth01);
	}
	// Faint pale wash where the water is very shallow (shoreline contact).
	float edge = (1.0 - smoothstep(0.01, 0.11, depth01)) * smoothstep(0.15, 0.9, shore);

	vec3 col = mix(body, foam_color, clamp(foam * 0.66 + edge * 0.12, 0.0, 0.85));
	// A little sky tint in the fresnel sheen keeps grazing lakes bright rather than navy.
	float alpha = shore * mix(opacity_min, opacity_max, smoothstep(0.02, 0.42, depth01));
	float shallow_fade = smoothstep(0.006, 0.075, depth01);
	alpha = clamp((alpha + fres * 0.20 + foam * 0.15) * shallow_fade, 0.0, 0.975);
	ALBEDO = col;
	ALPHA = alpha;
	ROUGHNESS = clamp(mix(0.055, 0.15, speed01) + foam * 0.34 + (1.0 - shore) * 0.16, 0.04, 0.95);
	METALLIC = 0.0;
	SPECULAR = 0.70;
	EMISSION = col * 0.03 + foam_color * foam * 0.045;
}
"""
