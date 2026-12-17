extends Node3D
## Presentation of the Rust-authored world.
##
## World data comes from the Rust gateway (heights / ground kinds / props) and is never
## generated here. This node owns:
##   - sky, sun, fog and shadows (driven by the server's clock + weather)
##   - terrain meshing + concave collision for each streamed chunk
##   - stylised low-poly rendering of worldgen props (via props.gd)
##   - gravity-driven hydrology surfaces (top-level `water`, via hydrology.gd)
##   - continuous VEGAB mainline track + coupled trains (top-level `rail`, via rail_network.gd)
##   - the RecloySo Quarter (manifest.json + layouts/quarter.json -> GLB instances + AABB collision)
##   - the Tetra Walk-In Kit enterables (manifest.json + layouts/enterables.json -> real trimesh
##     collision, hinged doors, interiors, terrace/apron foundations, via enterables.gd)
##   - interpolated avatars and name labels for remote players and NPCs

const UiKit = preload("res://scripts/ui_kit.gd")
const PropsFactory = preload("res://scripts/props.gd")
const Hydrology = preload("res://scripts/hydrology.gd")
const RailNetwork = preload("res://scripts/rail_network.gd")
const Enterables = preload("res://scripts/enterables.gd")

const QUARTER_DIR := "res://assets/models/buildings/recloyso/"
const MANIFEST_FILE := "manifest.json"
const LAYOUT_FILE := "layouts/quarter.json"

const TERRAIN_LAYER := 1
const BUILDING_LAYER := 2
const FEET_OFFSET := 0.96
const MAX_LIGHTS := 26

const GROUND_COLORS := {
	"GrassValley": Color("#6c7b42"),
	"DryRoad": Color("#9a8a6b"),
	"Cobble": Color("#979083"),
	"SlumMud": Color("#6f6450"),
	"MountainRock": Color("#85898e"),
	"ChasmaShale": Color("#aa5d43"),
	"RailBed": Color("#5a544e"),
	"Water": Color("#214653"),
}
const GROUND_FALLBACK := Color("#6f6a5c")
const SLOPE_ROCK := Color("#827a6e")

const PLAYER_PALETTE: Array[Color] = [
	Color("#c99a52"), Color("#63c4b0"), Color("#bf7359"), Color("#9786bd"),
	Color("#94a85e"), Color("#6a9bcb"), Color("#c9757f"), Color("#d3c198"),
]
const NPC_COLORS := {
	"MolstadtCitizen": Color("#7d816f"),
	"Shopkeeper": Color("#a17e4d"),
	"FornFemCleric": Color("#c9b68f"),
	"SlumScavenger": Color("#77644a"),
	"VegabWarden": Color("#556f8c"),
	"ChasmaMiner": Color("#8e543b"),
	"FjellvikHoldout": Color("#63705b"),
	"VaagiDrifter": Color("#746a8c"),
}
const SPAWN_CLEAR_RADIUS := {
	"OldHouse": 4.0, "EuroTenement": 4.9, "BrutalistBlock": 5.8, "AsterholmVilla": 4.6,
	"SlumShanty": 3.4, "FornFemChurch": 7.6, "TtvTower": 4.4, "VegabBarracks": 5.0,
}
const SKIN_TONES: Array[Color] = [
	Color("#e7c39f"), Color("#d9ac83"), Color("#bf9169"), Color("#99704d"), Color("#725238"),
]
const WEATHER_SUN_MULT := {
	"BlisteringClear": 1.15, "SmogBreak": 0.48, "DryStorm": 0.55, "WildfireHaze": 0.72,
	"DeadCalmDark": 0.0, "ColdMist": 0.0, "ChasmaDust": 0.0, "MountainSnow": 0.0,
}
const WEATHER_FOG := {
	"BlisteringClear": 0.008, "SmogBreak": 0.022, "DryStorm": 0.026, "WildfireHaze": 0.036,
	"DeadCalmDark": 0.018, "ColdMist": 0.045, "ChasmaDust": 0.040, "MountainSnow": 0.038,
}

var world_env: WorldEnvironment
var sun: DirectionalLight3D
var terrain_root: Node3D
var buildings_root: Node3D
var avatars_root: Node3D
var markers_root: Node3D
var _rail: Node3D
var _hydrology: RefCounted

var chunk_size: int = 16
var tile_size: float = 2.0
var chunk_world_size: float = 32.0
var tick_hz: int = 10
var world_seed: int = 0
var faces: Array = []
var active_face: String = "Innangaard"
## Where manifest.json / layouts / GLBs live. Overridable for QA with --quarter-dir.
var quarter_dir: String = QUARTER_DIR
## Optional QA switches (set by main.gd from --no-water / --no-rail / --freeze-water).
var water_enabled: bool = true
var rail_enabled: bool = true
var freeze_water: bool = false
var enterables_enabled: bool = true

var terrain_material: StandardMaterial3D
var _env_res: Environment
var _sky_mat: ProceduralSkyMaterial
var _prop_factory: RefCounted
var _chunks: Dictionary = {}
var _chunk_nodes: Dictionary = {}
var _avatars: Dictionary = {}
var _mesh_cache: Dictionary = {}
var _mat_cache: Dictionary = {}
var _glb_cache: Dictionary = {}
var _spawn_xz: Vector2 = Vector2.ZERO
var _last_weather: String = ""
var _height_min: float = INF
var _height_max: float = -INF
var _total_props: int = 0
var _total_terrain_tris: int = 0
var _props_skipped: int = 0
var _legacy_rail_props_skipped: int = 0
var _hydrology_summary: Dictionary = {}
var _water_sample_verts: int = 0

# RecloySo quarter state
var _manifest: Dictionary = {}
var _layout: Dictionary = {}
var _asset_index: Dictionary = {}
var _asset_placed: Dictionary = {}
var _asset_errors: Dictionary = {}
var _enterables: Node3D
var _enterables_info: Dictionary = {}
var _quarter_meta_ok: bool = false
var _quarter_available: bool = false
var _quarter_manifest_found: bool = false
var _quarter_layout_found: bool = false
var _quarter_reason: String = ""
var _quarter_face: String = "Innangaard"
var _quarter_anchor: Vector2 = Vector2.ZERO
var _quarter_center: Vector2 = Vector2.ZERO
var _quarter_extent: float = 0.0
var _quarter_clear_radius: float = 0.0
var _quarter_bounds: Rect2 = Rect2()
var _quarter_footprint_estimates: Array = []
var _quarter_placed: int = 0
var _quarter_tris: int = 0
var _quarter_missing: Array = []
var _quarter_failed: Array = []
var _quarter_no_terrain: Array = []
var _quarter_other_face: int = 0
var _quarter_top_y: float = 0.0
var _quarter_footprints: Array = []


func _ready() -> void:
	name = "World"
	_hydrology = Hydrology.new()
	_hydrology.enabled = water_enabled
	_hydrology.set_frozen(freeze_water)
	_build_roots()
	_rail = RailNetwork.new()
	_rail.name = "RailNetwork"
	_rail.enabled = rail_enabled
	add_child(_rail)
	_enterables = Enterables.new()
	_enterables.name = "Enterables"
	_enterables.enabled = enterables_enabled
	_enterables.event.connect(_on_enterable_event)
	add_child(_enterables)
	_build_environment()
	_build_sun()
	_prop_factory = PropsFactory.new()
	_setup_terrain_material()
	set_process(true)


func _on_enterable_event(text: String) -> void:
	## Forwarded to main.gd through the `enterable_event` signal (declared below).
	enterable_event.emit(text)


signal enterable_event(text: String)


func prepare_enterables() -> Dictionary:
	## Reads the enterables manifest + authored layout. Must run before chunks are requested:
	## footprint queries (prop skip / spawn clearance / extra chunks) use the layout metadata.
	if _enterables == null:
		return {}
	_enterables.enabled = enterables_enabled
	_enterables_info = _enterables.prepare(self)
	return _enterables_info


func build_enterables() -> Dictionary:
	## Instantiates placements at terrain height, builds trimesh collision + hinged doors.
	if _enterables == null:
		return {}
	_enterables.enabled = enterables_enabled
	_enterables_info = _enterables.build(self)
	return _enterables_info


func get_enterables() -> Node3D:
	return _enterables


func get_enterables_info() -> Dictionary:
	if _enterables != null and _enterables_info.is_empty():
		return _enterables.get_info()
	return _enterables_info


func _build_roots() -> void:
	terrain_root = Node3D.new()
	terrain_root.name = "Terrain"
	add_child(terrain_root)
	buildings_root = Node3D.new()
	buildings_root.name = "RecloySoQuarter"
	add_child(buildings_root)
	avatars_root = Node3D.new()
	avatars_root.name = "Avatars"
	add_child(avatars_root)
	markers_root = Node3D.new()
	markers_root.name = "Markers"
	add_child(markers_root)


func _build_environment() -> void:
	var sky := Sky.new()
	_sky_mat = ProceduralSkyMaterial.new()
	_sky_mat.sky_top_color = Color("#2c5386")
	_sky_mat.sky_horizon_color = Color("#f2c992")
	_sky_mat.sky_curve = 0.065
	_sky_mat.sky_energy_multiplier = 1.12
	_sky_mat.ground_bottom_color = Color("#35302a")
	_sky_mat.ground_horizon_color = Color("#d6a87a")
	_sky_mat.ground_curve = 0.08
	_sky_mat.sun_angle_max = 28.0
	_sky_mat.sun_curve = 0.08
	_sky_mat.use_debanding = true
	sky.sky_material = _sky_mat

	_env_res = Environment.new()
	_env_res.background_mode = Environment.BG_SKY
	_env_res.sky = sky
	_env_res.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	_env_res.ambient_light_sky_contribution = 1.0
	_env_res.ambient_light_energy = 0.72
	_env_res.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	_env_res.tonemap_mode = Environment.TONE_MAPPER_ACES
	_env_res.tonemap_exposure = 0.94
	_env_res.tonemap_white = 6.0
	_env_res.glow_enabled = true
	_env_res.glow_intensity = 0.45
	_env_res.glow_strength = 1.0
	_env_res.glow_bloom = 0.03
	_env_res.glow_hdr_threshold = 1.05
	_env_res.ssao_enabled = true
	_env_res.ssao_radius = 1.3
	_env_res.ssao_intensity = 2.2
	_env_res.ssao_power = 1.5
	_env_res.ssao_light_affect = 0.12
	_env_res.fog_enabled = true
	_env_res.fog_light_color = Color("#d8b68c")
	_env_res.fog_light_energy = 1.0
	_env_res.fog_sun_scatter = 0.16
	_env_res.fog_density = 0.0039
	_env_res.fog_sky_affect = 0.22
	_env_res.fog_aerial_perspective = 0.35
	_env_res.adjustment_enabled = true
	_env_res.adjustment_brightness = 1.0
	_env_res.adjustment_contrast = 1.12
	_env_res.adjustment_saturation = 1.24
	_env_res.sdfgi_enabled = false
	_env_res.ssr_enabled = false
	_env_res.volumetric_fog_enabled = false

	world_env = WorldEnvironment.new()
	world_env.name = "WorldEnvironment"
	world_env.environment = _env_res
	add_child(world_env)


func _build_sun() -> void:
	sun = DirectionalLight3D.new()
	sun.name = "Sun"
	sun.rotation_degrees = Vector3(-24.0, 44.0, 0.0)
	sun.light_color = Color(1.0, 0.93, 0.82)
	sun.light_energy = 1.5
	sun.light_specular = 0.55
	sun.light_angular_distance = 1.0
	sun.shadow_enabled = true
	sun.shadow_bias = 0.035
	sun.shadow_normal_bias = 1.6
	sun.shadow_blur = 1.3
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS
	sun.directional_shadow_split_1 = 0.08
	sun.directional_shadow_split_2 = 0.22
	sun.directional_shadow_split_3 = 0.52
	sun.directional_shadow_blend_splits = true
	sun.directional_shadow_max_distance = 150.0
	add_child(sun)


func _setup_terrain_material() -> void:
	terrain_material = StandardMaterial3D.new()
	terrain_material.vertex_color_use_as_albedo = true
	terrain_material.vertex_color_is_srgb = true
	terrain_material.albedo_color = Color(1.0, 1.0, 1.0, 1.0)
	terrain_material.roughness = 0.94
	terrain_material.metallic = 0.0
	terrain_material.metallic_specular = 0.22
	terrain_material.cull_mode = BaseMaterial3D.CULL_DISABLED
	terrain_material.shading_mode = BaseMaterial3D.SHADING_MODE_PER_PIXEL
	# A small tiling grain texture breaks up the flat per-tile vertex colours without
	# changing the ground classification the Rust server sends.
	terrain_material.albedo_texture = _make_terrain_grain()
	terrain_material.uv1_triplanar = true
	terrain_material.uv1_scale = Vector3(0.24, 0.24, 0.24)
	terrain_material.texture_filter = BaseMaterial3D.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS_ANISOTROPIC


func _make_terrain_grain() -> ImageTexture:
	var fn := FastNoiseLite.new()
	fn.seed = 7331
	fn.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
	fn.frequency = 0.05
	fn.fractal_type = FastNoiseLite.FRACTAL_FBM
	fn.fractal_octaves = 4
	fn.fractal_gain = 0.55
	var size := 192
	var img := Image.create(size, size, false, Image.FORMAT_RGB8)
	for y in range(size):
		for x in range(size):
			var n := fn.get_noise_2d(float(x), float(y))  # roughly -1..1
			var fine := fn.get_noise_2d(float(x) * 3.0 + 71.0, float(y) * 3.0 - 19.0)
			var v := clampf(0.965 + n * 0.12 + fine * 0.035, 0.7, 1.12)
			img.set_pixel(x, y, Color(v, v * 0.995, v * 0.985))
	img.generate_mipmaps()
	return ImageTexture.create_from_image(img)


# ---------------------------------------------------------------------------
# Configuration & clock/weather driven lighting
# ---------------------------------------------------------------------------

func configure(bootstrap: Dictionary) -> void:
	var cs := int(bootstrap.get("chunk_size", 16))
	var ts := float(bootstrap.get("tile_size", 2.0))
	var cws := float(bootstrap.get("chunk_world_size", 32.0))
	if cs >= 4 and cs <= 64 and ts > 0.1 and cws > 0.5:
		chunk_size = cs
		tile_size = ts
		chunk_world_size = cws
	tick_hz = int(bootstrap.get("tick_hz", 10))
	world_seed = int(bootstrap.get("world_seed", 0))
	var f: Variant = bootstrap.get("faces", [])
	if typeof(f) == TYPE_ARRAY:
		faces = f
	var hyd: Variant = bootstrap.get("hydrology", {})
	_hydrology_summary = hyd if typeof(hyd) == TYPE_DICTIONARY else {}


func set_active_face(face_name: String) -> void:
	active_face = face_name


func set_spawn(face_name: String, x: float, z: float) -> void:
	active_face = face_name
	_spawn_xz = Vector2(x, z)


func apply_clock_weather(clock: Dictionary, weather: Dictionary) -> void:
	## Stylised lighting: the server clock chooses sun elevation/azimuth and season; the
	## server weather chooses sun strength, fog and sky tint. We never decide weather here.
	var elapsed := float(clock.get("elapsed_sim_seconds", 21600.0))
	var cfg: Dictionary = clock.get("config", {}) if typeof(clock.get("config", {})) == TYPE_DICTIONARY else {}
	var bloom := maxf(float(cfg.get("bloom_days", 365)), 1.0)
	var morker := maxf(float(cfg.get("morker_days", 730)), 1.0)
	var total_days := bloom + morker
	var day := floorf(elapsed / 86400.0)
	var doy := fposmod(day, total_days)
	var season := "Bloom" if doy < bloom else "Morker"
	var override: Variant = clock.get("dev_season_override", null)
	if override != null:
		season = str(override)
	var tod := fposmod(elapsed, 86400.0) / 86400.0

	var wk := "BlisteringClear"
	var w_override: Variant = weather.get("dev_override", null)
	if w_override != null:
		wk = str(w_override)
	else:
		wk = str(weather.get("kind", "BlisteringClear"))
	var mult := float(WEATHER_SUN_MULT.get(wk, 1.0))
	var wfog := float(WEATHER_FOG.get(wk, 0.012))
	var night := tod < 0.21 or tod > 0.815
	var dark := season == "Morker" or night or mult < 0.08
	var overcast := mult < 0.95 and not dark

	var sun_progress := clampf((tod - 0.25) / 0.5, 0.0, 1.0)
	var elev := 22.0 + 26.0 * maxf(sin((tod - 0.25) * TAU), 0.0)
	# Stylised arc: morning sun sits south-west (behind the hero sightline from the Lower
	# Third spawn looking east), crossing south at noon and south-east at dusk. This keeps
	# the plaza front-lit and the eastern sky clear of glare for the landing vista.
	var azim := lerpf(-56.0, 56.0, sun_progress)
	sun.rotation_degrees = Vector3(-elev, azim, 0.0)

	var day_top := Color("#2c5386")
	var day_horizon := Color("#f2c992")
	var over_top := Color("#5e6b77")
	var over_horizon := Color("#cdbaa3")
	var dark_top := Color("#0c1524")
	var dark_horizon := Color("#6d4f4c")
	var sky_top := day_top
	var sky_horizon := day_horizon
	var ambient := 0.72
	var sun_energy := clampf(0.35 + 1.0 * clampf(mult, 0.0, 1.2), 0.35, 1.55)
	var sun_color := Color(1.0, 0.94, 0.85)
	var fog_color := Color("#d8b68c")
	if overcast:
		sky_top = day_top.lerp(over_top, 0.75)
		sky_horizon = day_horizon.lerp(over_horizon, 0.8)
		ambient = 0.62
		sun_color = Color(0.92, 0.92, 0.93)
		sun_energy = clampf(0.35 + 0.9 * mult, 0.35, 1.1)
		fog_color = Color("#b3aaa0")
	if dark:
		sky_top = dark_top
		sky_horizon = dark_horizon
		ambient = 0.5
		sun_color = Color(0.6, 0.68, 0.86)
		sun_energy = 0.22
		fog_color = Color("#4b4f5f")
	if season == "Morker" and not overcast:
		sky_top = sky_top.lerp(dark_top, 0.55)
		sky_horizon = sky_horizon.lerp(dark_horizon, 0.6)
		ambient = minf(ambient, 0.55)
		sun_energy = minf(sun_energy, 0.5)
		fog_color = fog_color.lerp(Color("#555a6a"), 0.6)

	_sky_mat.sky_top_color = sky_top
	_sky_mat.sky_horizon_color = sky_horizon
	_sky_mat.ground_horizon_color = sky_horizon.lerp(Color("#6f5a48"), 0.4)
	_sky_mat.ground_bottom_color = sky_top.darkened(0.55)
	sun.light_energy = sun_energy
	sun.light_color = sun_color
	_env_res.ambient_light_energy = ambient
	_env_res.fog_light_color = fog_color
	_env_res.fog_light_energy = 0.9 if dark else 1.0
	_env_res.fog_density = clampf(0.0034 + wfog * 0.066, 0.0034, 0.011)
	_env_res.fog_sky_affect = 0.34 if dark else 0.26
	_last_weather = wk


# ---------------------------------------------------------------------------
# Terrain chunks
# ---------------------------------------------------------------------------

func _chunk_key(face: String, cx: int, cy: int) -> String:
	return "%s|%d|%d" % [face, cx, cy]


func add_chunk(terrain: Dictionary, delta: Dictionary = {}, water: Dictionary = {}, rail: Dictionary = {}) -> bool:
	## `terrain` + `delta` are required for the world; top-level `water` and `rail` objects are
	## additive and optional (an older gateway that omits them still renders terrain + props).
	var coord: Dictionary = terrain.get("coord", {}) if typeof(terrain.get("coord", {})) == TYPE_DICTIONARY else {}
	var face := str(coord.get("face", ""))
	if face == "":
		return false
	if face != active_face:
		return false
	var cx := int(coord.get("cx", 0))
	var cy := int(coord.get("cy", 0))
	var key := _chunk_key(face, cx, cy)
	if _chunks.has(key):
		return true
	var n := chunk_size
	var stride := n + 1
	var h_variant: Variant = terrain.get("heights", [])
	var g_variant: Variant = terrain.get("ground", [])
	if typeof(h_variant) != TYPE_ARRAY or typeof(g_variant) != TYPE_ARRAY:
		push_warning("Tetra: chunk %s has invalid terrain arrays" % key)
		return false
	var h_arr: Array = h_variant
	var g_arr: Array = g_variant
	if h_arr.size() != stride * stride or g_arr.size() != n * n:
		push_warning("Tetra: chunk %s count mismatch heights=%d ground=%d (expected %d/%d)" % [key, h_arr.size(), g_arr.size(), stride * stride, n * n])
		return false
	var heights := PackedFloat32Array()
	heights.resize(stride * stride)
	for i in range(stride * stride):
		heights[i] = float(h_arr[i])

	var ox := float(cx) * chunk_world_size
	var oz := float(cy) * chunk_world_size

	# Smooth grid normals from the heightfield.
	var gnormals: Array = []
	gnormals.resize(stride * stride)
	for vz in range(stride):
		for vx in range(stride):
			var hl: float = heights[vz * stride + maxi(vx - 1, 0)]
			var hr: float = heights[vz * stride + mini(vx + 1, n)]
			var hd: float = heights[maxi(vz - 1, 0) * stride + vx]
			var hu: float = heights[mini(vz + 1, n) * stride + vx]
			var hx := (hr - hl) / (2.0 * tile_size)
			var hz := (hu - hd) / (2.0 * tile_size)
			gnormals[vz * stride + vx] = Vector3(-hx, 1.0, -hz).normalized()

	var verts := PackedVector3Array()
	var normals := PackedVector3Array()
	var colors := PackedColorArray()
	var indices := PackedInt32Array()
	var col_faces := PackedVector3Array()
	var vcount := 0
	var hmin := INF
	var hmax := -INF
	for lz in range(n):
		for lx in range(n):
			var i00 := lz * stride + lx
			var i10 := i00 + 1
			var i01 := (lz + 1) * stride + lx
			var i11 := i01 + 1
			var h00: float = heights[i00]
			var h10: float = heights[i10]
			var h01: float = heights[i01]
			var h11: float = heights[i11]
			hmin = minf(hmin, minf(minf(h00, h10), minf(h01, h11)))
			hmax = maxf(hmax, maxf(maxf(h00, h10), maxf(h01, h11)))
			var gk := str(g_arr[lz * n + lx])
			var base: Color = GROUND_COLORS.get(gk, GROUND_FALLBACK)
			var wx_t := ox + float(lx) * tile_size
			var wz_t := oz + float(lz) * tile_size
			var wave := 0.5 + 0.5 * sin(wx_t * 0.23 + 1.3) * cos(wz_t * 0.19 - 0.7)
			var variation := 0.94 + 0.075 * wave + 0.04 * (_hash01(wx_t, wz_t) - 0.5)
			var hmean := (h00 + h10 + h01 + h11) * 0.25
			var c := Color(
				clampf(base.r * variation * (1.0 + hmean * 0.004), 0.0, 1.0),
				clampf(base.g * variation * (1.0 + hmean * 0.004), 0.0, 1.0),
				clampf(base.b * variation * (1.0 + hmean * 0.003), 0.0, 1.0),
				1.0
			)
			# Steep tiles blend toward rock so hills read as terrain rather than flat paint.
			var n00: Vector3 = gnormals[i00]
			var n10: Vector3 = gnormals[i10]
			var n01: Vector3 = gnormals[i01]
			var n11: Vector3 = gnormals[i11]
			var avg_ny := (n00.y + n10.y + n01.y + n11.y) * 0.25
			if avg_ny < 0.9:
				var rock_mix := clampf((0.9 - avg_ny) * 2.4, 0.0, 0.62) * (0.0 if gk == "Water" else 1.0)
				c = c.lerp(Color(SLOPE_ROCK.r * variation, SLOPE_ROCK.g * variation, SLOPE_ROCK.b * variation, 1.0), rock_mix)
			if gk == "Water":
				c = c.lerp(Color("#2f6474"), 0.35)
				c.a = 1.0

			var p00 := Vector3(float(lx) * tile_size, h00, float(lz) * tile_size)
			var p10 := Vector3(float(lx + 1) * tile_size, h10, float(lz) * tile_size)
			var p11 := Vector3(float(lx + 1) * tile_size, h11, float(lz + 1) * tile_size)
			var p01 := Vector3(float(lx) * tile_size, h01, float(lz + 1) * tile_size)
			verts.append(p00)
			verts.append(p10)
			verts.append(p11)
			verts.append(p01)
			normals.append(n00)
			normals.append(n10)
			normals.append(n11)
			normals.append(n01)
			colors.append(c)
			colors.append(c)
			colors.append(c)
			colors.append(c)
			indices.append(vcount)
			indices.append(vcount + 1)
			indices.append(vcount + 2)
			indices.append(vcount)
			indices.append(vcount + 2)
			indices.append(vcount + 3)
			vcount += 4
			col_faces.append(p00)
			col_faces.append(p10)
			col_faces.append(p11)
			col_faces.append(p00)
			col_faces.append(p11)
			col_faces.append(p01)

	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = verts
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_COLOR] = colors
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)

	var chunk_node := Node3D.new()
	chunk_node.name = "Chunk_%d_%d" % [cx, cy]
	chunk_node.position = Vector3(ox, 0.0, oz)
	terrain_root.add_child(chunk_node)

	var mi := MeshInstance3D.new()
	mi.name = "Terrain"
	mi.mesh = mesh
	mi.material_override = terrain_material
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	chunk_node.add_child(mi)

	var body := StaticBody3D.new()
	body.name = "TerrainBody"
	body.collision_layer = TERRAIN_LAYER
	body.collision_mask = 0
	var shape := ConcavePolygonShape3D.new()
	shape.set_faces(col_faces)
	shape.backface_collision = true
	var cs := CollisionShape3D.new()
	cs.shape = shape
	body.add_child(cs)
	chunk_node.add_child(body)

	# Worldgen props (deterministic list from Rust).
	var edits: Array = delta.get("edits", []) if typeof(delta.get("edits", [])) == TYPE_ARRAY else []
	var mined_tiles := {}
	for e in edits:
		if typeof(e) != TYPE_DICTIONARY:
			continue
		var ek: Variant = e.get("kind", "")
		var ekind := ""
		if typeof(ek) == TYPE_DICTIONARY and not (ek as Dictionary).is_empty():
			ekind = str((ek as Dictionary).keys()[0])
		else:
			ekind = str(ek)
		if ekind == "MinedVilhaelmite":
			mined_tiles["%d|%d" % [int(e.get("lx", 0)), int(e.get("lz", 0))]] = true
	var props_variant: Variant = terrain.get("props", [])
	var props_arr: Array = props_variant if typeof(props_variant) == TYPE_ARRAY else []
	for p in props_arr:
		if typeof(p) != TYPE_DICTIONARY:
			continue
		var pd: Dictionary = p
		var kind := str(pd.get("kind", ""))
		# Legacy tile-quantised rail/train props are superseded by the top-level `rail`
		# payload (continuous track + coupled consists). Ignore them if an older server
		# still emits them; never draw both.
		if kind in _prop_factory.LEGACY_RAIL_KINDS:
			_legacy_rail_props_skipped += 1
			continue
		if mined_tiles.has("%d|%d" % [int(pd.get("lx", 0)), int(pd.get("lz", 0))]) and kind == "VilhaelmiteNode":
			continue
		var pxw := ox + (float(pd.get("lx", 0)) + 0.5) * tile_size + float(pd.get("offset_x", 0.0))
		var pzw := oz + (float(pd.get("lz", 0)) + 0.5) * tile_size + float(pd.get("offset_z", 0.0))
		if _should_skip_prop(kind, pxw, pzw):
			_props_skipped += 1
			continue
		var allow_light := _allow_prop_light(pxw, pzw)
		var h := absi(hash("%d|%d|%s|%d" % [int(round(pxw * 10.0)), int(round(pzw * 10.0)), kind, world_seed % 100003]))
		_prop_factory.build(chunk_node, pd, tile_size, allow_light, h)
		_total_props += 1

	# Hydrology surface: per-chunk mesh from the gateway's 17x17 depth/flow fields.
	_hydrology.enabled = water_enabled
	_hydrology.set_frozen(freeze_water)
	var wstat: Dictionary = {}
	if water_enabled:
		wstat = _hydrology.build_chunk(chunk_node, water, heights, ox, oz, tile_size, n)

	# Rail/train scene: continuous track + coupled consists from the gateway's world-space items.
	_rail.enabled = rail_enabled
	var rstat: Dictionary = {}
	if rail_enabled:
		rstat = _rail.add_chunk(rail)

	_chunks[key] = {
		"heights": heights,
		"ox": ox,
		"oz": oz,
		"cx": cx,
		"cy": cy,
		"face": face,
		"version": int(delta.get("version", 0)),
		"edits": edits.size(),
		"water": {"depth": wstat.get("depth", PackedFloat32Array()), "speed": wstat.get("speed", PackedFloat32Array())} if bool(wstat.get("ok", false)) else {},
		"water_wet": int(wstat.get("wet_vertices", 0)),
		"rail_items": int(rstat.get("track_items", 0)) + int(rstat.get("cars", 0)),
	}
	_chunk_nodes[key] = chunk_node
	_height_min = minf(_height_min, hmin)
	_height_max = maxf(_height_max, hmax)
	_total_terrain_tris += n * n * 2
	return true


func _should_skip_prop(kind: String, wx: float, wz: float) -> bool:
	# Keep the RecloySo town square clear of procedural worldgen houses that would overlap
	# the authored quarter; trees, lamps and utilities are kept.
	if _quarter_clear_radius > 0.0 and kind in _prop_factory.BUILDING_KINDS:
		if Vector2(wx, wz).distance_to(_quarter_anchor) < _quarter_clear_radius:
			return true
	# Keep worldgen props (including trees / pumps / lamps) out of the walk-in buildings'
	# terraces, aprons and door approaches.
	if _enterables != null and _enterables.is_point_blocked(wx, wz, 1.6):
		return true
	# The server's rolled character spawns at their "home" tile, which worldgen fills with a
	# procedural home house. The quarter is the authored town for this slice, so the home
	# building at the player's spawn is omitted to leave the landing spot open and visible.
	var d_spawn := Vector2(wx, wz).distance_to(_spawn_xz)
	if kind in _prop_factory.BUILDING_KINDS and d_spawn < float(SPAWN_CLEAR_RADIUS.get(kind, 4.0)):
		return true
	if d_spawn < 1.8 and kind != "RailTrackSegment":
		return true
	return false


func _allow_prop_light(wx: float, wz: float) -> bool:
	return Vector2(wx, wz).distance_to(_spawn_xz) < 70.0 and _prop_factory._lights_added < MAX_LIGHTS


func _hash01(a: float, b: float) -> float:
	var ia := int(round(a * 7.0))
	var ib := int(round(b * 11.0))
	var h := (ia * 73856093) ^ (ib * 19349663) ^ 0x5bd1e995
	return float(absi(h) % 10000) / 10000.0


func sample_height(face: String, x: float, z: float) -> float:
	## Bilinear terrain height from loaded Rust heightfields; NAN when the chunk is absent.
	var cx := int(floor(x / chunk_world_size))
	var cy := int(floor(z / chunk_world_size))
	var key := _chunk_key(face, cx, cy)
	if not _chunks.has(key):
		return NAN
	var c: Dictionary = _chunks[key]
	var hs: PackedFloat32Array = c.heights
	var ox := float(c.ox)
	var oz := float(c.oz)
	var n := chunk_size
	var stride := n + 1
	var fx := clampf((x - ox) / tile_size, 0.0, float(n))
	var fz := clampf((z - oz) / tile_size, 0.0, float(n))
	var ix := mini(int(floor(fx)), n - 1)
	var iz := mini(int(floor(fz)), n - 1)
	var tx := clampf(fx - float(ix), 0.0, 1.0)
	var tz := clampf(fz - float(iz), 0.0, 1.0)
	var h00 := hs[iz * stride + ix]
	var h10 := hs[iz * stride + ix + 1]
	var h01 := hs[(iz + 1) * stride + ix]
	var h11 := hs[(iz + 1) * stride + ix + 1]
	return lerpf(lerpf(h00, h10, tx), lerpf(h01, h11, tx), tz)


func chunk_count() -> int:
	return _chunks.size()


func get_stats() -> Dictionary:
	return {
		"chunks": _chunks.size(),
		"terrain_triangles": _total_terrain_tris,
		"props": _total_props,
		"props_skipped": _props_skipped,
		"legacy_rail_props_skipped": _legacy_rail_props_skipped,
		"height_min": _height_min,
		"height_max": _height_max,
		"world_seed": world_seed,
		"tick_hz": tick_hz,
		"water_wet_vertices": _hydrology.wet_vertices if _hydrology != null else 0,
		"water_triangles": _hydrology.triangles if _hydrology != null else 0,
		"rail": _rail.get_stats() if _rail != null else {},
	}


func get_rail_stats() -> Dictionary:
	return _rail.get_stats() if _rail != null else {}


func get_hydrology_bootstrap() -> Dictionary:
	return _hydrology_summary


func summarize_hydrology() -> Dictionary:
	## World-level hydrology summary gathered from the streamed chunk fields: wet sample
	## count, wet-cell area and connected water bodies (flowing vs still, large vs small).
	## Cells are 2 m terrain tiles; a tile counts as wet when any of its four corners has
	## depth above the 0.04 m wet threshold. Bodies connect across chunk seams (8-neighbour)
	## so a river/lake is not split at a chunk border.
	if _hydrology_summary.is_empty():
		_hydrology_summary = {}
	var n := chunk_size
	var tile_area := tile_size * tile_size
	var wet_cells := {}
	for key in _chunks.keys():
		var c: Dictionary = _chunks[key]
		var w: Dictionary = c.get("water", {})
		if w.is_empty():
			continue
		var depth: PackedFloat32Array = w.get("depth", PackedFloat32Array())
		var speed: PackedFloat32Array = w.get("speed", PackedFloat32Array())
		if depth.size() != (n + 1) * (n + 1):
			continue
		var gx0 := int(c.get("cx", 0)) * n
		var gz0 := int(c.get("cy", 0)) * n
		for lz in range(n):
			for lx in range(n):
				var i00 := lz * (n + 1) + lx
				var i10 := i00 + 1
				var i01 := i00 + n + 1
				var i11 := i01 + 1
				var md := maxf(maxf(depth[i00], depth[i10]), maxf(depth[i01], depth[i11]))
				if md <= 0.04:
					continue
				var ms := maxf(maxf(speed[i00], speed[i10]), maxf(speed[i01], speed[i11]))
				wet_cells[Vector2i(gx0 + lx, gz0 + lz)] = ms
	if wet_cells.is_empty():
		return {
			"wet_vertices": _hydrology.wet_vertices,
			"wet_cells": 0, "area_m2": 0.0, "bodies": 0, "flowing_bodies": 0,
			"still_bodies": 0, "large_bodies": 0, "largest_area_m2": 0.0,
			"largest_kind": "-", "water_triangles": _hydrology.triangles,
			"water_meshes": _hydrology.meshes,
		}
	# Flood fill connected wet tiles (8-neighbour) to count distinct bodies.
	var visited := {}
	var bodies := 0
	var flowing := 0
	var still := 0
	var large := 0
	var largest_area := 0.0
	var largest_kind := "-"
	var area_total := 0.0
	for start in wet_cells.keys():
		if visited.has(start):
			continue
		bodies += 1
		var stack: Array[Vector2i] = [start]
		visited[start] = true
		var cells := 0
		var max_speed := 0.0
		while not stack.is_empty():
			var cur: Vector2i = stack.pop_back()
			cells += 1
			max_speed = maxf(max_speed, float(wet_cells.get(cur, 0.0)))
			for dz in range(-1, 2):
				for dx in range(-1, 2):
					if dx == 0 and dz == 0:
						continue
					var nb := Vector2i(cur.x + dx, cur.y + dz)
					if wet_cells.has(nb) and not visited.has(nb):
						visited[nb] = true
						stack.append(nb)
		var area := float(cells) * tile_area
		area_total += area
		var kind := "flowing" if max_speed > 0.05 else "still"
		if kind == "flowing":
			flowing += 1
		else:
			still += 1
		if area >= 400.0:
			large += 1
		if area > largest_area:
			largest_area = area
			largest_kind = kind
	return {
		"wet_vertices": _hydrology.wet_vertices,
		"wet_cells": wet_cells.size(),
		"area_m2": area_total,
		"bodies": bodies,
		"flowing_bodies": flowing,
		"still_bodies": still,
		"large_bodies": large,
		"largest_area_m2": largest_area,
		"largest_kind": largest_kind,
		"water_triangles": _hydrology.triangles,
		"water_meshes": _hydrology.meshes,
		"chunks_with_water": _hydrology.chunks_with_water,
	}

func get_terrain_height_range() -> Vector2:
	return Vector2(_height_min, _height_max)


# ---------------------------------------------------------------------------
# RecloySo Quarter: manifest + layout + GLB instances
# ---------------------------------------------------------------------------

func prepare_quarter() -> Dictionary:
	## Reads manifest.json / layouts/quarter.json metadata. Safe to call when absent.
	_manifest = {}
	_layout = {}
	_asset_index = {}
	_asset_errors = {}
	_quarter_meta_ok = false
	_quarter_available = false
	_quarter_reason = ""
	_quarter_face = "Innangaard"
	_quarter_anchor = Vector2.ZERO
	_quarter_center = Vector2.ZERO
	_quarter_extent = 0.0
	_quarter_clear_radius = 0.0
	_quarter_bounds = Rect2()
	_quarter_footprint_estimates = []
	var notes: Array[String] = []
	var m_path := _quarter_path(MANIFEST_FILE)
	var l_path := _quarter_path(LAYOUT_FILE)
	_quarter_manifest_found = FileAccess.file_exists(m_path)
	_quarter_layout_found = FileAccess.file_exists(l_path)
	if not _quarter_manifest_found:
		notes.append("manifest.json not found")
	if not _quarter_layout_found:
		notes.append("layouts/quarter.json not found")
	if _quarter_manifest_found:
		var mv: Variant = JSON.parse_string(FileAccess.get_file_as_string(m_path))
		if typeof(mv) == TYPE_DICTIONARY:
			_manifest = mv
			var arr: Variant = _manifest.get("assets", [])
			if typeof(arr) == TYPE_ARRAY:
				for item in arr:
					if typeof(item) != TYPE_DICTIONARY:
						continue
					var e: Dictionary = item
					var id := str(e.get("id", ""))
					if id == "":
						continue
					_asset_index[id] = e
		else:
			notes.append("manifest.json is not valid JSON")
	if _quarter_layout_found:
		var lv: Variant = JSON.parse_string(FileAccess.get_file_as_string(l_path))
		if typeof(lv) == TYPE_DICTIONARY:
			_layout = lv
			var anchor_v: Variant = _layout.get("anchor", {})
			var anchor: Dictionary = anchor_v if typeof(anchor_v) == TYPE_DICTIONARY else {}
			_quarter_anchor = Vector2(float(anchor.get("x", 0.0)), float(anchor.get("z", 0.0)))
			_quarter_face = str(anchor.get("face", "Innangaard"))
			var pl_v: Variant = _layout.get("placements", [])
			var placements: Array = pl_v if typeof(pl_v) == TYPE_ARRAY else []
			var sx := 0.0
			var sz := 0.0
			var cnt := 0
			var maxd := 0.0
			for p in placements:
				if typeof(p) != TYPE_DICTIONARY:
					continue
				var pd: Dictionary = p
				var x := float(pd.get("x", 0.0))
				var z := float(pd.get("z", 0.0))
				sx += x
				sz += z
				cnt += 1
				maxd = maxf(maxd, Vector2(x, z).distance_to(_quarter_anchor))
			if cnt > 0:
				_quarter_center = Vector2(sx / float(cnt), sz / float(cnt))
				# Conservative radius covering every building footprint, used to clear
				# procedural worldgen houses out of the authored quarter and to pick a
				# safe approach viewpoint for the initial camera.
				var extent := 0.0
				for p in placements:
					if typeof(p) != TYPE_DICTIONARY:
						continue
					var pd2: Dictionary = p
					var scale_v := float(pd2.get("scale", 1.0))
					if scale_v <= 0.01 or scale_v > 20.0:
						scale_v = 1.0
					var half := _placement_half_diagonal(str(pd2.get("asset_id", "")), scale_v)
					var d_c := Vector2(float(pd2.get("x", 0.0)), float(pd2.get("z", 0.0))).distance_to(_quarter_center)
					extent = maxf(extent, d_c + half)
				_quarter_extent = maxf(extent, 6.0)
				_quarter_clear_radius = maxf(maxd + 7.0, _quarter_extent + 5.0)
				# Axis-aligned footprint bounds of every placement (asset bounds rotated by yaw)
				# so the client can pick a close, clear approach viewpoint south of the square.
				var bminx := INF
				var bminz := INF
				var bmaxx := -INF
				var bmaxz := -INF
				var estimates: Array = []
				for p in placements:
					if typeof(p) != TYPE_DICTIONARY:
						continue
					var pd3: Dictionary = p
					var hx := 4.0
					var hz := 4.0
					var aid := str(pd3.get("asset_id", ""))
					if _asset_index.has(aid):
						var b_v: Variant = (_asset_index[aid] as Dictionary).get("bounds", {})
						if typeof(b_v) == TYPE_DICTIONARY:
							var size_v: Variant = (b_v as Dictionary).get("size", [])
							if typeof(size_v) == TYPE_ARRAY and (size_v as Array).size() >= 3:
								var s_arr: Array = size_v
								var sc := float(pd3.get("scale", 1.0))
								if sc <= 0.01 or sc > 20.0:
									sc = 1.0
								var ww := absf(float(s_arr[0])) * sc
								var dd := absf(float(s_arr[2])) * sc
								if ww > 0.0 and dd > 0.0:
									hx = ww * 0.5
									hz = dd * 0.5
					var yaw_r := deg_to_rad(float(pd3.get("yaw_deg", 0.0)))
					var cyw := absf(cos(yaw_r))
					var syw := absf(sin(yaw_r))
					var ex := hx * cyw + hz * syw
					var ez := hx * syw + hz * cyw
					var bx := float(pd3.get("x", 0.0))
					var bz := float(pd3.get("z", 0.0))
					bminx = minf(bminx, bx - ex)
					bmaxx = maxf(bmaxx, bx + ex)
					bminz = minf(bminz, bz - ez)
					bmaxz = maxf(bmaxz, bz + ez)
					estimates.append({"min_x": bx - ex, "max_x": bx + ex, "min_z": bz - ez, "max_z": bz + ez, "asset_id": aid})
				_quarter_footprint_estimates = estimates
				if bmaxx > bminx and bmaxz > bminz:
					_quarter_bounds = Rect2(bminx, bminz, bmaxx - bminx, bmaxz - bminz)
					var corner_max := 0.0
					for corner in [Vector2(bminx, bminz), Vector2(bmaxx, bminz), Vector2(bminx, bmaxz), Vector2(bmaxx, bmaxz)]:
						corner_max = maxf(corner_max, (corner as Vector2).distance_to(_quarter_center))
					_quarter_extent = maxf(_quarter_extent, corner_max)
					_quarter_clear_radius = maxf(maxd + 7.0, _quarter_extent + 5.0)
		else:
			notes.append("layouts/quarter.json is not valid JSON")
	_quarter_reason = "; ".join(notes)
	if _asset_index.is_empty() and _quarter_reason == "":
		_quarter_reason = "manifest lists no assets"
	_quarter_meta_ok = _asset_index.size() > 0 and not _layout.is_empty() and _quarter_layout_found
	_quarter_available = _quarter_meta_ok
	if _quarter_available:
		_quarter_reason = ""
	return get_quarter_info()


func get_quarter_info() -> Dictionary:
	var assets_out: Array = []
	for id in _asset_index.keys():
		var e: Dictionary = _asset_index[id]
		assets_out.append({
			"id": str(id),
			"name": str(e.get("name", id)),
			"file": str(e.get("file", "")),
			"category": str(e.get("category", "")),
			"triangles": int(e.get("triangles", 0)),
			"placed": int(_asset_placed.get(id, 0)),
			"error": str(_asset_errors.get(id, "")),
		})
	assets_out.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return str(a.name) < str(b.name))
	var placements_total := 0
	var pl_v: Variant = _layout.get("placements", [])
	if typeof(pl_v) == TYPE_ARRAY:
		placements_total = (pl_v as Array).size()
	var recommended_yaw: Variant = null
	var view_v: Variant = _layout.get("view", {})
	if typeof(view_v) == TYPE_DICTIONARY:
		var rec_v: Variant = (view_v as Dictionary).get("recommended_spawn_yaw_deg", null)
		if rec_v != null and (typeof(rec_v) == TYPE_FLOAT or typeof(rec_v) == TYPE_INT):
			recommended_yaw = float(rec_v)
	return {
		"available": _quarter_available,
		"meta_ok": _quarter_meta_ok,
		"manifest_found": _quarter_manifest_found,
		"layout_found": _quarter_layout_found,
		"reason": _quarter_reason,
		"name": str(_layout.get("name", "RecloySo Quarter")),
		"face": _quarter_face,
		"anchor": _quarter_anchor,
		"centroid": _quarter_center,
		"extent": _quarter_extent,
		"bounds": _quarter_bounds,
		"footprint_estimates": _quarter_footprint_estimates,
		"placements": placements_total,
		"placed": _quarter_placed,
		"assets": assets_out,
		"triangles_placed": _quarter_tris,
		"missing_assets": _quarter_missing.duplicate(),
		"failed_files": _quarter_failed.duplicate(),
		"no_terrain": _quarter_no_terrain.duplicate(),
		"other_face": _quarter_other_face,
		"top_y": _quarter_top_y,
		"recommended_yaw_deg": recommended_yaw,
	}


func _placement_half_diagonal(asset_id: String, scale_v: float) -> float:
	## Half of the XZ diagonal of a manifest asset's bounds (conservative building radius).
	if not _asset_index.has(asset_id):
		return 5.0
	var e: Dictionary = _asset_index[asset_id]
	var b_v: Variant = e.get("bounds", {})
	if typeof(b_v) != TYPE_DICTIONARY:
		return 5.0
	var b: Dictionary = b_v
	var size_v: Variant = b.get("size", [])
	if typeof(size_v) != TYPE_ARRAY or (size_v as Array).size() < 3:
		return 5.0
	var arr: Array = size_v
	var w := absf(float(arr[0])) * scale_v
	var d := absf(float(arr[2])) * scale_v
	if w <= 0.0 or d <= 0.0:
		return 5.0
	return sqrt(w * w + d * d) * 0.5


func get_required_chunk_coords() -> Array:
	## Chunks needed to snap every quarter placement onto real terrain (in addition to the
	## spawn-centred streaming radius). Keeps building placement honest for spread layouts.
	var out: Array = []
	if _quarter_meta_ok:
		var pl_v: Variant = _layout.get("placements", [])
		if typeof(pl_v) == TYPE_ARRAY:
			for p in (pl_v as Array):
				if typeof(p) != TYPE_DICTIONARY:
					continue
				var pd: Dictionary = p
				var face := str(pd.get("face", _quarter_face))
				if face != active_face:
					continue
				var x := float(pd.get("x", 0.0))
				var z := float(pd.get("z", 0.0))
				var c := Vector2i(int(floor(x / chunk_world_size)), int(floor(z / chunk_world_size)))
				if not out.has(c):
					out.append(c)
	# Streamed terrain under the walk-in placements (terrace height sampling).
	if _enterables != null:
		for c2 in _enterables.get_required_chunk_coords(chunk_world_size):
			if not out.has(c2):
				out.append(c2)
	return out


func is_spawn_blocked(x: float, z: float, clearance: float = 0.75) -> bool:
	## True when (x, z) falls inside (or just beside) a placed RecloySo building footprint.
	for f in _quarter_footprints:
		if x >= float(f["min_x"]) - clearance and x <= float(f["max_x"]) + clearance and z >= float(f["min_z"]) - clearance and z <= float(f["max_z"]) + clearance:
			return true
	if _enterables != null and _enterables.is_point_blocked(x, z, clearance + 0.6):
		return true
	return false


func find_free_spawn(x: float, z: float, clearance: float = 0.75) -> Vector2:
	## If the rolled spawn lands inside a quarter building, spiral out to the nearest free
	## ground tile that has streamed terrain. Returns the original point when already clear.
	if not is_spawn_blocked(x, z, clearance):
		return Vector2(x, z)
	for ring in range(2, 24):
		var rad := float(ring)
		for k in range(24):
			var ang := TAU * float(k) / 24.0
			var cx := x + cos(ang) * rad
			var cz := z + sin(ang) * rad
			if is_spawn_blocked(cx, cz, clearance):
				continue
			if is_nan(sample_height(active_face, cx, cz)):
				continue
			return Vector2(cx, cz)
	return Vector2(x, z)


func build_quarter() -> Dictionary:
	## Instantiates the layout placements as GLB scenes at terrain height, with AABB collision.
	_asset_placed = {}
	_quarter_placed = 0
	_quarter_tris = 0
	_quarter_missing = []
	_quarter_failed = []
	_quarter_no_terrain = []
	_quarter_other_face = 0
	_quarter_top_y = 0.0
	_quarter_footprints = []
	if not _quarter_meta_ok:
		return get_quarter_info()
	var pl_v: Variant = _layout.get("placements", [])
	var placements: Array = pl_v if typeof(pl_v) == TYPE_ARRAY else []
	var idx := 0
	var cx_sum := 0.0
	var cz_sum := 0.0
	var cy_sum := 0.0
	var max_top := -INF
	for p in placements:
		if typeof(p) != TYPE_DICTIONARY:
			continue
		var pd: Dictionary = p
		var asset_id := str(pd.get("asset_id", ""))
		if not _asset_index.has(asset_id):
			if not _quarter_missing.has(asset_id):
				_quarter_missing.append(asset_id)
			continue
		var entry: Dictionary = _asset_index[asset_id]
		var face := str(pd.get("face", _quarter_face))
		if face != active_face:
			_quarter_other_face += 1
			continue
		var x := float(pd.get("x", 0.0))
		var z := float(pd.get("z", 0.0))
		var y := sample_height(face, x, z)
		if is_nan(y):
			_quarter_no_terrain.append(asset_id)
			continue
		var rel := str(entry.get("file", ""))
		var inst := _instantiate_asset(rel)
		if inst == null:
			if not _quarter_failed.has(rel):
				_quarter_failed.append(rel)
			continue
		var yaw_deg := float(pd.get("yaw_deg", 0.0))
		var scale_v := float(pd.get("scale", 1.0))
		if scale_v <= 0.01 or scale_v > 20.0:
			scale_v = 1.0
		var root := Node3D.new()
		root.name = "RecloySo_%s_%d" % [asset_id, idx]
		root.position = Vector3(x, y - 0.12, z)
		root.rotation.y = deg_to_rad(yaw_deg)
		root.scale = Vector3.ONE * scale_v
		root.add_child(inst)
		buildings_root.add_child(root)

		var aabb := _combined_local_aabb(inst, root)
		if aabb.size.length() > 0.05:
			var body := StaticBody3D.new()
			body.name = "BuildingCollision"
			body.collision_layer = BUILDING_LAYER
			body.collision_mask = 0
			var box := BoxShape3D.new()
			box.size = Vector3(maxf(aabb.size.x, 0.5), maxf(aabb.size.y, 0.5), maxf(aabb.size.z, 0.5))
			var cs := CollisionShape3D.new()
			cs.shape = box
			cs.position = aabb.get_center()
			body.add_child(cs)
			root.add_child(body)
			max_top = maxf(max_top, root.position.y + (aabb.position.y + aabb.size.y) * scale_v)
			# World-space footprint for spawn clearance checks.
			var fxform: Transform3D = root.global_transform
			var fmin := Vector3(INF, INF, INF)
			var fmax := Vector3(-INF, -INF, -INF)
			for ci in range(8):
				var lp := aabb.position + Vector3(aabb.size.x * float(ci & 1), aabb.size.y * float((ci >> 1) & 1), aabb.size.z * float((ci >> 2) & 1))
				var wpt: Vector3 = fxform * lp
				fmin = Vector3(minf(fmin.x, wpt.x), minf(fmin.y, wpt.y), minf(fmin.z, wpt.z))
				fmax = Vector3(maxf(fmax.x, wpt.x), maxf(fmax.y, wpt.y), maxf(fmax.z, wpt.z))
			_quarter_footprints.append({"min_x": fmin.x, "max_x": fmax.x, "min_z": fmin.z, "max_z": fmax.z})

		_quarter_placed += 1
		_asset_placed[asset_id] = int(_asset_placed.get(asset_id, 0)) + 1
		_quarter_tris += int(entry.get("triangles", 0))
		cx_sum += x
		cz_sum += z
		cy_sum += y
		idx += 1

	if idx > 0:
		_quarter_center = Vector2(cx_sum / float(idx), cz_sum / float(idx))
		_quarter_top_y = max_top
		_create_quarter_marker(cx_sum / float(idx), cz_sum / float(idx), cy_sum / float(idx), max_top, _quarter_anchor)
	return get_quarter_info()


func _instantiate_asset(rel_file: String) -> Node3D:
	if rel_file == "":
		return null
	var clean := rel_file
	while clean.begins_with("/") or clean.begins_with("./"):
		if clean.begins_with("./"):
			clean = clean.substr(2)
		else:
			clean = clean.substr(1)
	if not _glb_cache.has(clean):
		_glb_cache[clean] = _prepare_glb(clean)
	var entry: Dictionary = _glb_cache[clean]
	if entry.has("packed"):
		var packed: PackedScene = entry.packed
		var n: Node = packed.instantiate()
		if n is Node3D:
			return n as Node3D
		if n != null:
			n.queue_free()
		return null
	if entry.has("template") and entry.template != null:
		var dup: Variant = entry.template.duplicate()
		if dup is Node3D:
			return dup as Node3D
	return null


func _prepare_glb(rel_file: String) -> Dictionary:
	## Prefer Godot's imported PackedScene; fall back to runtime glTF parsing so the client
	## still shows the quarter even before `--import` has been run.
	var res_path := _quarter_path(rel_file)
	if res_path.begins_with("res://") and ResourceLoader.exists(res_path):
		var res: Variant = load(res_path)
		if res is PackedScene:
			return {"packed": res}
	var fs_path := ProjectSettings.globalize_path(res_path) if res_path.begins_with("res://") else res_path
	if not FileAccess.file_exists(fs_path):
		var msg := "missing file: %s" % rel_file
		_asset_errors[rel_file] = msg
		return {"error": msg}
	var doc := GLTFDocument.new()
	var state := GLTFState.new()
	var err := doc.append_from_file(fs_path, state)
	if err != OK:
		var msg2 := "glTF parse failed (%d): %s" % [err, rel_file]
		_asset_errors[rel_file] = msg2
		return {"error": msg2}
	var scene: Variant = doc.generate_scene(state)
	if scene is Node3D:
		return {"template": scene}
	if scene != null:
		(scene as Node).queue_free()
	_asset_errors[rel_file] = "glTF scene was empty: %s" % rel_file
	return {"error": "empty glTF scene"}


func _quarter_path(rel: String) -> String:
	var base := quarter_dir
	while base.ends_with("/") or base.ends_with("\\"):
		base = base.substr(0, base.length() - 1)
	return base.path_join(rel)


func _combined_local_aabb(model_root: Node3D, frame_root: Node3D) -> AABB:
	## Combined AABB of all MeshInstance3D under model_root, expressed in frame_root space.
	var inv := frame_root.global_transform.affine_inverse()
	var result := AABB()
	var has_any := false
	var stack: Array[Node] = [model_root]
	while not stack.is_empty():
		var node: Node = stack.pop_back()
		for child in node.get_children():
			stack.append(child)
		if node is MeshInstance3D:
			var mi := node as MeshInstance3D
			var a := mi.get_aabb()
			if a.size.length() <= 0.0001:
				continue
			var xf := inv * mi.global_transform
			for i in range(8):
				var corner := a.position + Vector3(
					a.size.x * float(i & 1),
					a.size.y * float((i >> 1) & 1),
					a.size.z * float((i >> 2) & 1)
				)
				var wp := xf * corner
				if not has_any:
					result = AABB(wp, Vector3.ZERO)
					has_any = true
				else:
					result = result.expand(wp)
	return result


func _create_quarter_marker(cx: float, cz: float, cy: float, max_top: float, anchor: Vector2) -> void:
	for c in markers_root.get_children():
		c.queue_free()
	# Float the landmark name over the square rather than above the tallest spire, so it
	# stays readable (and clear of the HUD top bar) from a close approach viewpoint.
	var top_y := cy + 11.5
	if max_top > -INF:
		top_y = clampf(max_top + 1.2, cy + 9.0, cy + 14.0)
	var title := Label3D.new()
	title.name = "QuarterTitle"
	title.text = str(_layout.get("name", "RecloySo Quarter")).to_upper()
	title.font = UiKit.spaced_font(3, 0.55)
	title.font_size = 96
	title.pixel_size = 0.024
	title.modulate = UiKit.COLOR_GOLD_PALE
	title.outline_modulate = Color(0.025, 0.03, 0.04, 0.96)
	title.outline_size = 26
	title.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	title.shaded = false
	title.double_sided = true
	title.no_depth_test = true
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title.position = Vector3(cx, top_y + 1.6, cz)
	markers_root.add_child(title)

	var sub := Label3D.new()
	sub.name = "QuarterSubtitle"
	var face_label := str(active_face)
	sub.text = "%s  ·  %s" % [UiKit.region_label("LowerThird" if _quarter_face == "Innangaard" else "ChasmaFrontier").to_upper(), face_label.to_upper()]
	sub.font = UiKit.spaced_font(4, 0.35)
	sub.font_size = 48
	sub.pixel_size = 0.024
	sub.modulate = Color("#f4e3c2")
	sub.outline_modulate = Color(0.025, 0.03, 0.04, 0.96)
	sub.outline_size = 20
	sub.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	sub.shaded = false
	sub.double_sided = true
	sub.no_depth_test = true
	sub.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	sub.position = Vector3(cx, top_y + 0.3, cz)
	markers_root.add_child(sub)

	# Warm waypoint beacon at the heart of the square, alongside the landmark label.
	var bx := cx
	var bz := cz
	var ay := sample_height(active_face, bx, bz)
	if not is_nan(ay):
		var beam_mesh := CylinderMesh.new()
		beam_mesh.top_radius = 0.18
		beam_mesh.bottom_radius = 0.42
		beam_mesh.height = 13.0
		beam_mesh.radial_segments = 10
		beam_mesh.rings = 1
		var beam_mat := StandardMaterial3D.new()
		beam_mat.albedo_color = Color(1.0, 0.8, 0.45, 0.38)
		beam_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		beam_mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		beam_mat.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
		beam_mat.cull_mode = BaseMaterial3D.CULL_DISABLED
		beam_mat.disable_receive_shadows = true
		var beam := MeshInstance3D.new()
		beam.name = "QuarterBeacon"
		beam.mesh = beam_mesh
		beam.material_override = beam_mat
		beam.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		beam.position = Vector3(bx, ay + 6.5, bz)
		markers_root.add_child(beam)
		var glow := OmniLight3D.new()
		glow.name = "QuarterBeaconLight"
		glow.position = Vector3(bx, ay + 3.2, bz)
		glow.light_color = Color("#ffd08a")
		glow.light_energy = 2.2
		glow.omni_range = 16.0
		glow.omni_attenuation = 1.2
		glow.shadow_enabled = false
		markers_root.add_child(glow)


# ---------------------------------------------------------------------------
# Remote players & NPCs
# ---------------------------------------------------------------------------

func sync_players(players: Array, local_id: String) -> void:
	var seen := {}
	for item in players:
		if typeof(item) != TYPE_DICTIONARY:
			continue
		var p: Dictionary = item
		var pid := str(p.get("id", ""))
		if pid == "" or pid == local_id:
			continue
		var pos_v: Variant = p.get("pos", {})
		var pos: Dictionary = pos_v if typeof(pos_v) == TYPE_DICTIONARY else {}
		if str(pos.get("face", "")) != active_face:
			continue
		var key := "p:" + pid
		seen[key] = true
		var target := Vector3(float(pos.get("x", 0.0)), float(pos.get("y", 0.0)) - FEET_OFFSET, float(pos.get("z", 0.0)))
		var target_yaw := float(p.get("yaw", 0.0))
		var rec: Dictionary = _avatars.get(key, {})
		if rec.is_empty():
			rec = _create_avatar(key, true, str(p.get("name", "Traveler")), "", _player_color(pid))
			_avatars[key] = rec
			rec.root.position = target
			rec.root.rotation.y = target_yaw
		rec.target = target
		rec.target_yaw = target_yaw
		var sub_parts: Array[String] = []
		if p.has("social_class"):
			var cl := UiKit.class_label(str(p.get("social_class", "")))
			if cl != "":
				sub_parts.append(cl)
		if p.has("saint"):
			var st := UiKit.saint_short(str(p.get("saint", "")))
			if st != "":
				sub_parts.append(st)
		rec.label_name.text = str(p.get("name", "Traveler"))
		rec.label_sub.text = "  ·  ".join(sub_parts)
		rec.label_name.modulate = Color("#f3e6cd") if bool(p.get("alive", true)) else Color("#c9a29a")
	_prune_avatars(seen)


func sync_npcs(npcs: Array) -> void:
	var seen := {}
	for item in npcs:
		if typeof(item) != TYPE_DICTIONARY:
			continue
		var n: Dictionary = item
		var nid := str(n.get("id", ""))
		if nid == "":
			continue
		var pos_v: Variant = n.get("pos", {})
		var pos: Dictionary = pos_v if typeof(pos_v) == TYPE_DICTIONARY else {}
		if str(pos.get("face", "")) != active_face:
			continue
		var key := "n:" + nid
		seen[key] = true
		var target := Vector3(float(pos.get("x", 0.0)), float(pos.get("y", 0.0)) - FEET_OFFSET, float(pos.get("z", 0.0)))
		var target_yaw := float(n.get("yaw", 0.0))
		var rec: Dictionary = _avatars.get(key, {})
		if rec.is_empty():
			var role_key := str(n.get("role", ""))
			rec = _create_avatar(key, false, str(n.get("name", "Citizen")), UiKit.npc_role_label(role_key), _npc_color(role_key))
			_avatars[key] = rec
			rec.root.position = target
			rec.root.rotation.y = target_yaw
		rec.target = target
		rec.target_yaw = target_yaw
		rec.label_name.text = str(n.get("name", "Citizen"))
		rec.label_sub.text = UiKit.npc_role_label(str(n.get("role", "")))
		var lantern_on := bool(n.get("lantern_on", false))
		rec.lantern.visible = lantern_on
		rec.lantern_light.visible = lantern_on
		var hostile := bool(n.get("hostile", false))
		rec.label_name.modulate = Color("#ffb6a8") if hostile else Color("#f3e1bc")
	_prune_avatars(seen)


func _prune_avatars(seen: Dictionary) -> void:
	for key in _avatars.keys():
		if not seen.has(key):
			var rec: Dictionary = _avatars[key]
			if rec.has("root") and is_instance_valid(rec.root):
				rec.root.queue_free()
			_avatars.erase(key)


func clear_avatars() -> void:
	for key in _avatars.keys():
		var rec: Dictionary = _avatars[key]
		if rec.has("root") and is_instance_valid(rec.root):
			rec.root.queue_free()
	_avatars.clear()


func avatar_count() -> int:
	var n := 0
	for key in _avatars.keys():
		if str(key).begins_with("n:"):
			n += 1
	return n


func _player_color(id: String) -> Color:
	return PLAYER_PALETTE[absi(hash(id)) % PLAYER_PALETTE.size()]


func _npc_color(role_key: String) -> Color:
	return NPC_COLORS.get(role_key, Color("#727a85"))


func _create_avatar(key: String, is_player: bool, name_text: String, sub_text: String, coat_color: Color) -> Dictionary:
	var root := Node3D.new()
	root.name = "Avatar_" + key.replace(":", "_")
	avatars_root.add_child(root)
	var coat := _avatar_mat(coat_color, 0.84)
	var coat_dark := _avatar_mat(coat_color.darkened(0.18), 0.9)
	var trouser := _avatar_mat(Color("#252a31"), 0.92)
	var boots := _avatar_mat(Color("#181b20"), 0.82)
	var skin := _avatar_mat(SKIN_TONES[absi(hash(key)) % SKIN_TONES.size()], 0.72)
	var accent := _avatar_mat(UiKit.COLOR_GOLD_LIGHT if is_player else Color("#3a4048"), 0.55, 0.25)

	_avatar_mesh(root, _prim("capsule", [0.31, 1.16, 8, 4]), coat, Vector3(0.0, 1.0, 0.0))
	_avatar_mesh(root, _prim("cyl", [0.3, 0.43, 0.4, 8]), coat_dark, Vector3(0.0, 0.66, 0.0))
	_avatar_mesh(root, _prim("sphere", [0.2, 0.42, 10, 6]), skin, Vector3(0.0, 1.77, 0.0))
	_avatar_mesh(root, _prim("cyl", [0.09, 0.31, 0.24, 8]), accent, Vector3(0.0, 1.98, 0.0))
	for x in [-0.15, 0.15]:
		_avatar_mesh(root, _prim("cyl", [0.1, 0.12, 0.62, 6]), trouser, Vector3(x, 0.32, 0.0))
		_avatar_mesh(root, _prim("box", [Vector3(0.23, 0.14, 0.36)]), boots, Vector3(x, 0.07, 0.04))
	for x in [-0.42, 0.42]:
		_avatar_mesh(root, _prim("cyl", [0.08, 0.11, 0.66, 6]), coat, Vector3(x, 1.02, 0.0))
	if is_player:
		_avatar_mesh(root, _prim("cyl", [0.328, 0.328, 0.1, 8]), accent, Vector3(0.0, 1.16, 0.0))
	else:
		# A small shoulder cape gives NPCs a distinct silhouette.
		_avatar_mesh(root, _prim("cyl", [0.2, 0.46, 0.36, 8]), coat_dark, Vector3(0.0, 1.34, 0.0))

	var lantern := _avatar_mesh(root, _prim("sphere", [0.085, 0.19, 8, 4]), _avatar_mat(Color("#ffd28f"), 0.35, 0.0, Color("#ffd28f"), 3.2), Vector3(0.5, 0.96, 0.16))
	lantern.visible = false
	var lantern_light := OmniLight3D.new()
	lantern_light.position = Vector3(0.5, 1.05, 0.16)
	lantern_light.light_color = Color("#ffc878")
	lantern_light.light_energy = 1.25
	lantern_light.omni_range = 6.0
	lantern_light.omni_attenuation = 1.4
	lantern_light.shadow_enabled = false
	lantern_light.visible = false
	root.add_child(lantern_light)

	var name_l := Label3D.new()
	name_l.name = "NameLabel"
	name_l.text = name_text
	name_l.font = UiKit.spaced_font(1, 0.45)
	name_l.font_size = 54
	name_l.pixel_size = 0.0042
	name_l.outline_size = 20
	name_l.modulate = Color("#f3e6cd") if is_player else Color("#f3e1bc")
	name_l.outline_modulate = Color(0.015, 0.02, 0.028, 0.96)
	name_l.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	name_l.shaded = false
	name_l.double_sided = true
	name_l.no_depth_test = true
	name_l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	name_l.position = Vector3(0.0, 2.72, 0.0)
	root.add_child(name_l)

	var sub_l := Label3D.new()
	sub_l.name = "RoleLabel"
	sub_l.text = sub_text
	sub_l.font = UiKit.spaced_font(1, 0.2)
	sub_l.font_size = 34
	sub_l.pixel_size = 0.0042
	sub_l.outline_size = 16
	sub_l.modulate = Color("#e8c68a") if is_player else Color("#bfc7ce")
	sub_l.outline_modulate = Color(0.015, 0.02, 0.028, 0.96)
	sub_l.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	sub_l.shaded = false
	sub_l.double_sided = true
	sub_l.no_depth_test = true
	sub_l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	sub_l.position = Vector3(0.0, 2.46, 0.0)
	root.add_child(sub_l)

	return {
		"root": root,
		"label_name": name_l,
		"label_sub": sub_l,
		"lantern": lantern,
		"lantern_light": lantern_light,
		"target": root.position,
		"target_yaw": 0.0,
		"is_player": is_player,
	}


func _avatar_mesh(parent: Node3D, mesh: PrimitiveMesh, material: Material, pos: Vector3) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	mi.mesh = mesh
	mi.material_override = material
	mi.position = pos
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	parent.add_child(mi)
	return mi


func _prim(kind: String, params: Array) -> PrimitiveMesh:
	var key := kind + "|" + str(params)
	if _mesh_cache.has(key):
		return _mesh_cache[key]
	var m: PrimitiveMesh
	match kind:
		"box":
			var b := BoxMesh.new()
			b.size = params[0]
			m = b
		"cyl":
			var c := CylinderMesh.new()
			c.top_radius = float(params[0])
			c.bottom_radius = float(params[1])
			c.height = float(params[2])
			c.radial_segments = int(params[3]) if params.size() > 3 else 8
			c.rings = 1
			m = c
		"sphere":
			var s := SphereMesh.new()
			s.radius = float(params[0])
			s.height = float(params[1])
			s.radial_segments = int(params[2]) if params.size() > 2 else 10
			s.rings = int(params[3]) if params.size() > 3 else 6
			m = s
		"capsule":
			var cap := CapsuleMesh.new()
			cap.radius = float(params[0])
			cap.height = float(params[1])
			cap.radial_segments = int(params[2]) if params.size() > 2 else 8
			cap.rings = int(params[3]) if params.size() > 3 else 4
			m = cap
		_:
			m = BoxMesh.new()
	_mesh_cache[key] = m
	return m


func _avatar_mat(color: Color, roughness: float = 0.85, metallic: float = 0.0, emission: Color = Color(0, 0, 0), emission_energy: float = 0.0) -> StandardMaterial3D:
	var key := "%s|%.2f|%.2f|%s|%.2f" % [color.to_html(), roughness, metallic, emission.to_html(), emission_energy]
	if _mat_cache.has(key):
		return _mat_cache[key]
	var m := StandardMaterial3D.new()
	m.albedo_color = color
	m.roughness = roughness
	m.metallic = metallic
	if emission_energy > 0.0:
		m.emission_enabled = true
		m.emission = emission
		m.emission_energy_multiplier = emission_energy
	_mat_cache[key] = m
	return m


func _process(delta: float) -> void:
	var t := 1.0 - exp(-10.5 * delta)
	for key in _avatars.keys():
		var rec: Dictionary = _avatars[key]
		var root: Node3D = rec.root
		if not is_instance_valid(root):
			continue
		var target: Vector3 = rec.target
		if root.position.distance_squared_to(target) > 900.0:
			root.position = target
		else:
			root.position = root.position.lerp(target, t)
		root.rotation.y = lerp_angle(root.rotation.y, float(rec.target_yaw), t)


# ---------------------------------------------------------------------------
# Reset between sessions
# ---------------------------------------------------------------------------

func reset_world() -> void:
	for root in [terrain_root, buildings_root, avatars_root, markers_root]:
		if root == null:
			continue
		for child in root.get_children():
			child.queue_free()
	_chunks.clear()
	_chunk_nodes.clear()
	_avatars.clear()
	_asset_placed = {}
	_asset_errors = {}
	_quarter_placed = 0
	_quarter_tris = 0
	_quarter_missing = []
	_quarter_failed = []
	_quarter_no_terrain = []
	_quarter_other_face = 0
	_quarter_top_y = 0.0
	_quarter_footprints = []
	_quarter_meta_ok = false
	_quarter_available = false
	_quarter_manifest_found = false
	_quarter_layout_found = false
	_quarter_reason = ""
	_quarter_face = "Innangaard"
	_quarter_anchor = Vector2.ZERO
	_quarter_center = Vector2.ZERO
	_quarter_extent = 0.0
	_quarter_clear_radius = 0.0
	_quarter_bounds = Rect2()
	_quarter_footprint_estimates = []
	_manifest = {}
	_layout = {}
	_asset_index = {}
	_total_props = 0
	_total_terrain_tris = 0
	_props_skipped = 0
	_legacy_rail_props_skipped = 0
	_water_sample_verts = 0
	_hydrology_summary = {}
	_height_min = INF
	_height_max = -INF
	if _rail != null:
		_rail.reset()
	if _hydrology != null:
		_hydrology.reset()
	if _prop_factory != null:
		_prop_factory.reset_limits()
	if _enterables != null:
		_enterables.reset()
	_enterables_info = {}
