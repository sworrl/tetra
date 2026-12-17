extends Node3D
## Continuous VEGAB mainline track + coupled freight consists, built from the gateway's
## top-level `rail` payload.
##
## Each chunk's `rail` object is:
##   { items: [{kind, x, y, z, yaw_deg, length, consist_id, car_index, car_count}],
##     track_count, train_count, consist_ids }
##   * `rail_track`: world-space centre of a 2.2 m track segment; local +X follows the route
##     tangent, `y` is the sampled rail-bed height. Consecutive centres are 1.9 m apart, so
##     our ballast (2.46 m), sleepers and rails (2.06 m) overlap and form one unbroken line.
##   * `train_loco` / `train_wagon`: world-space car centre, `rotation.y = deg_to_rad(yaw_deg)`,
##     local +X = direction of increasing `car_index`, `length` = body length. Couplers are
##     extended by half the 8.2 m pitch so every car visibly joins its neighbours even when
##     they were streamed from different chunks.
##
## This node only renders what Rust sends; geometry is merged into a handful of ArrayMesh
## surfaces (vertex-coloured rough timber/ballast, steel, painted body, glass, glow), so the
## whole corridor is cheap. Train cars carry a layer-2 StaticBody3D so the player collides
## with them. Old tile-aligned `RailTrackSegment` / `VegabTrainCar` props are ignored by
## world.gd and never built here.

const LAYER_RAIL := 2
const CAR_PITCH := 8.2
const RAIL_GAUGE_HALF := 0.75
const RAIL_TOP_Y := 0.35
const WHEEL_RADIUS := 0.40
const WHEEL_Y := RAIL_TOP_Y + WHEEL_RADIUS
const BALLAST_TOP := 0.05
const BALLAST_BOTTOM := -0.25
const TRACK_BALLAST_HALF_TOP := 1.62
const TRACK_BALLAST_HALF_BOTTOM := 2.02
const TRACK_LIFT_STEP := 0.0035

const C_OLIVE := Color("#66734b")
const C_OLIVE_DARK := Color("#4a5439")
const C_OLIVE_LIGHT := Color("#7e8b59")
const C_GOLD := Color("#d9a94b")
const C_GOLD_LIGHT := Color("#f0c56d")
const C_ROOF := Color("#363d36")
const C_UNDER := Color("#2a3035")
const C_STEEL := Color("#868e96")
const C_STEEL_DARK := Color("#4b5259")
const C_GLASS := Color("#13222c")
const C_LAMP := Color("#ffe6ae")
const C_RED := Color("#ff5a48")
const C_BALLAST := Color("#5e5952")
const C_SLEEPER := Color("#4b3a2a")

const WAGON_BODY_COLORS := [
	Color("#66724a"), Color("#7c5a43"), Color("#526269"), Color("#6e6b4c"),
	Color("#607052"), Color("#826148"),
]

const GLOW_SHADER := """
shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_opaque;
void fragment() {
	ALBEDO = COLOR.rgb * 2.1;
}
"""

var enabled: bool = true
var _mats: Dictionary = {}
var _consists: Dictionary = {}
var _next_car_serial: int = 0
var _stats: Dictionary = {
	"chunks": 0,
	"track_items": 0,
	"track_built": 0,
	"track_meshes": 0,
	"track_triangles": 0,
	"locos": 0,
	"wagons": 0,
	"cars": 0,
	"car_triangles": 0,
	"colliders": 0,
	"unknown_items": 0,
	"legacy_items": 0,
	"items_seen": 0,
}


# ---------------------------------------------------------------------------
# Tiny merged-mesh kit
# ---------------------------------------------------------------------------
class Surf:
	var verts := PackedVector3Array()
	var normals := PackedVector3Array()
	var colors := PackedColorArray()
	var indices := PackedInt32Array()
	var xf := Transform3D.IDENTITY
	var use_xf := false

	func _p(v: Vector3) -> Vector3:
		return xf * v if use_xf else v

	func _n(v: Vector3) -> Vector3:
		return (xf.basis * v).normalized() if use_xf else v

	func add_tri(a: Vector3, b: Vector3, c: Vector3, n: Vector3, color: Color) -> void:
		var base := verts.size()
		verts.append(_p(a))
		verts.append(_p(b))
		verts.append(_p(c))
		var nn := _n(n)
		normals.append(nn)
		normals.append(nn)
		normals.append(nn)
		colors.append(color)
		colors.append(color)
		colors.append(color)
		indices.append(base)
		indices.append(base + 1)
		indices.append(base + 2)

	func add_quad(a: Vector3, b: Vector3, c: Vector3, d: Vector3, n: Vector3, color: Color) -> void:
		var base := verts.size()
		verts.append(_p(a))
		verts.append(_p(b))
		verts.append(_p(c))
		verts.append(_p(d))
		var nn := _n(n)
		normals.append(nn)
		normals.append(nn)
		normals.append(nn)
		normals.append(nn)
		colors.append(color)
		colors.append(color)
		colors.append(color)
		colors.append(color)
		indices.append(base)
		indices.append(base + 1)
		indices.append(base + 2)
		indices.append(base)
		indices.append(base + 2)
		indices.append(base + 3)

	func add_box(center: Vector3, size: Vector3, color: Color, basis: Basis = Basis.IDENTITY) -> void:
		var h := size * 0.5
		var corners: Array[Vector3] = []
		for i in range(8):
			var lp := Vector3(
				h.x if (i & 1) != 0 else -h.x,
				h.y if (i & 2) != 0 else -h.y,
				h.z if (i & 4) != 0 else -h.z
			)
			corners.append(center + basis * lp)
		# (outward normal, 4 corner indices) - cull is disabled on all rail materials.
		var faces := [
			[Vector3(1, 0, 0), [1, 3, 7, 5]],
			[Vector3(-1, 0, 0), [0, 4, 6, 2]],
			[Vector3(0, 1, 0), [2, 6, 7, 3]],
			[Vector3(0, -1, 0), [0, 1, 5, 4]],
			[Vector3(0, 0, 1), [4, 5, 7, 6]],
			[Vector3(0, 0, -1), [0, 2, 3, 1]],
		]
		for f in faces:
			var fi: Array = f[1]
			add_quad(corners[fi[0]], corners[fi[1]], corners[fi[2]], corners[fi[3]], basis * (f[0] as Vector3), color)

	func add_cylinder(center: Vector3, radius: float, length: float, axis: Vector3, color: Color, segments: int = 10, radius_end: float = -1.0) -> void:
		var ax := axis.normalized()
		var r2 := radius if radius_end < 0.0 else radius_end
		var helper := Vector3.UP if absf(ax.y) < 0.9 else Vector3.RIGHT
		var u := ax.cross(helper).normalized()
		var v := ax.cross(u).normalized()
		var half := length * 0.5
		var ring0: Array[Vector3] = []
		var ring1: Array[Vector3] = []
		var rad: Array[Vector3] = []
		for s in range(segments):
			var ang := TAU * float(s) / float(segments)
			var off := u * cos(ang) + v * sin(ang)
			ring0.append(center - ax * half + off * radius)
			ring1.append(center + ax * half + off * r2)
			rad.append(off)
		for s in range(segments):
			var s1 := (s + 1) % segments
			var nrm := (rad[s] + rad[s1]).normalized()
			add_quad(ring0[s], ring0[s1], ring1[s1], ring1[s], nrm, color)
			add_tri(center - ax * half, ring0[s1], ring0[s], -ax, color.darkened(0.15))
			add_tri(center + ax * half, ring1[s], ring1[s1], ax, color.darkened(0.05))

	func add_prism_x(half_len: float, top_y: float, bot_y: float, half_top: float, half_bot: float, color: Color) -> void:
		## Ballast bed: trapezoid cross-section extruded along local X.
		var t00 := Vector3(-half_len, top_y, -half_top)
		var t01 := Vector3(-half_len, top_y, half_top)
		var t10 := Vector3(half_len, top_y, -half_top)
		var t11 := Vector3(half_len, top_y, half_top)
		var b00 := Vector3(-half_len, bot_y, -half_bot)
		var b01 := Vector3(-half_len, bot_y, half_bot)
		var b10 := Vector3(half_len, bot_y, -half_bot)
		var b11 := Vector3(half_len, bot_y, half_bot)
		add_quad(t00, t10, t11, t01, Vector3.UP, color)
		add_quad(b00, b01, b11, b10, Vector3.DOWN, color.darkened(0.3))
		var dz := half_bot - half_top
		var dy := top_y - bot_y
		add_quad(t01, t11, b11, b01, Vector3(0.0, dz, dy).normalized(), color.darkened(0.16))
		add_quad(t10, t00, b00, b10, Vector3(0.0, dz, -dy).normalized(), color.darkened(0.16))
		add_quad(t00, t01, b01, b00, Vector3.LEFT, color.darkened(0.24))
		add_quad(t11, t10, b10, b11, Vector3.RIGHT, color.darkened(0.24))

	func commit(mesh: ArrayMesh, mat: Material) -> void:
		if indices.is_empty():
			return
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = verts
		arrays[Mesh.ARRAY_NORMAL] = normals
		arrays[Mesh.ARRAY_COLOR] = colors
		arrays[Mesh.ARRAY_INDEX] = indices
		var idx := mesh.get_surface_count()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		mesh.surface_set_material(idx, mat)


func _ready() -> void:
	name = "RailNetwork"
	_ensure_materials()


func reset() -> void:
	for c in get_children():
		c.queue_free()
	_consists.clear()
	_next_car_serial = 0
	_stats = {
		"chunks": 0, "track_items": 0, "track_built": 0, "track_meshes": 0,
		"track_triangles": 0, "locos": 0, "wagons": 0, "cars": 0, "car_triangles": 0,
		"colliders": 0, "unknown_items": 0, "legacy_items": 0, "items_seen": 0,
	}


func _ensure_materials() -> void:
	if not _mats.is_empty():
		return
	_mats["rough"] = _std_mat(0.93, 0.0)
	_mats["steel"] = _std_mat(0.30, 0.84)
	_mats["paint"] = _std_mat(0.46, 0.22)
	_mats["glass"] = _std_mat(0.07, 0.62)
	var glow_sh := Shader.new()
	glow_sh.code = GLOW_SHADER
	var glow_mat := ShaderMaterial.new()
	glow_mat.shader = glow_sh
	_mats["glow"] = glow_mat


func _std_mat(roughness: float, metallic: float) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.vertex_color_use_as_albedo = true
	m.vertex_color_is_srgb = true
	m.albedo_color = Color.WHITE
	m.roughness = roughness
	m.metallic = metallic
	m.metallic_specular = 0.55
	m.cull_mode = BaseMaterial3D.CULL_DISABLED
	m.texture_filter = BaseMaterial3D.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS_ANISOTROPIC
	return m


# ---------------------------------------------------------------------------
# Public: consume one chunk's rail payload
# ---------------------------------------------------------------------------

func add_chunk(rail: Dictionary) -> Dictionary:
	if not enabled:
		return {"ok": false, "reason": "disabled"}
	if typeof(rail) != TYPE_DICTIONARY or rail.is_empty():
		return {"ok": false, "reason": "missing"}
	_ensure_materials()
	var items_v: Variant = rail.get("items", [])
	if typeof(items_v) != TYPE_ARRAY:
		return {"ok": false, "reason": "items"}
	var items: Array = items_v
	var track_items: Array = []
	var cars: Array = []
	for it in items:
		if typeof(it) != TYPE_DICTIONARY:
			continue
		var kind := str((it as Dictionary).get("kind", ""))
		match kind:
			"rail_track":
				track_items.append(it)
			"train_loco", "train_wagon":
				cars.append(it)
			_:
				_stats["unknown_items"] = int(_stats["unknown_items"]) + 1
	_stats["chunks"] = int(_stats["chunks"]) + 1
	_stats["items_seen"] = int(_stats["items_seen"]) + items.size()
	if not track_items.is_empty():
		_build_track_mesh(track_items)
	for it in cars:
		_add_car(it)
	return {"ok": true, "track_items": track_items.size(), "cars": cars.size()}


# ---------------------------------------------------------------------------
# Track
# ---------------------------------------------------------------------------

func _build_track_mesh(track_items: Array) -> void:
	var rough := Surf.new()
	var steel := Surf.new()
	var built := 0
	for idx in range(track_items.size()):
		var it: Dictionary = track_items[idx]
		var length := float(it.get("length", 2.2))
		var yaw := deg_to_rad(float(it.get("yaw_deg", 0.0)))
		var xf := Transform3D(Basis(Vector3.UP, yaw), Vector3(float(it.get("x", 0.0)), float(it.get("y", 0.0)), float(it.get("z", 0.0))))
		rough.use_xf = true
		rough.xf = xf
		steel.use_xf = true
		steel.xf = xf
		_add_track_piece(rough, steel, idx, length)
		built += 1
	if built == 0:
		return
	var mesh := ArrayMesh.new()
	rough.commit(mesh, _mats["rough"])
	steel.commit(mesh, _mats["steel"])
	var mi := MeshInstance3D.new()
	mi.name = "Track_%d" % int(_stats["track_meshes"])
	mi.mesh = mesh
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	add_child(mi)
	_stats["track_items"] = int(_stats["track_items"]) + track_items.size()
	_stats["track_built"] = int(_stats["track_built"]) + built
	_stats["track_meshes"] = int(_stats["track_meshes"]) + 1
	_stats["track_triangles"] = int(_stats["track_triangles"]) + int((rough.indices.size() + steel.indices.size()) / 3)


func _add_track_piece(rough: Surf, steel: Surf, idx: int, length: float) -> void:
	## One merged track segment in item-local space (+X along route, +Z across, Y up).
	## Ballast 2.46 m and rails 2.06 m overlap the next 1.9 m-spaced segment so there is
	## never a seam; a tiny per-segment lift keeps overlapping flat faces out of z-fighting.
	var lift := TRACK_LIFT_STEP * float(idx % 3)
	var half_ballast := length * 0.5 + 0.13
	var gravel := C_BALLAST.lerp(Color("#716a60"), 0.3 + 0.25 * sin(float(idx) * 2.17))
	rough.add_prism_x(half_ballast, BALLAST_TOP + lift, BALLAST_BOTTOM, TRACK_BALLAST_HALF_TOP, TRACK_BALLAST_HALF_BOTTOM, gravel)

	# Sleepers (4 per 2.2 m segment: 0.52 m spacing holds across the 1.9 m joint rhythm).
	for si in range(4):
		var sx := -0.78 + float(si) * 0.52
		var wood := C_SLEEPER.lerp(Color("#5d4832"), 0.45 + 0.35 * sin(float(idx * 4 + si) * 1.63))
		rough.add_box(Vector3(sx, 0.10 + lift, 0.0), Vector3(0.25, 0.12, 2.52), wood)
		for side in [-1.0, 1.0]:
			steel.add_box(Vector3(sx, 0.172 + lift, side * RAIL_GAUGE_HALF), Vector3(0.34, 0.035, 0.26), Color("#3c4147"))
			# Spike heads (two per tie plate) catch a little light.
			for dz in [-0.085, 0.085]:
				steel.add_box(Vector3(sx, 0.20 + lift, side * RAIL_GAUGE_HALF + dz), Vector3(0.05, 0.035, 0.05), Color("#888d90"))

	# Two I-beam rails: foot, web and head, 2.06 m long -> 0.16 m overlap at the 1.9 m pitch.
	var rail_len := 2.06
	for side in [-1.0, 1.0]:
		var z: float = side * RAIL_GAUGE_HALF
		steel.add_box(Vector3(0.0, 0.185 + lift, z), Vector3(rail_len, 0.03, 0.18), C_STEEL.darkened(0.22))
		steel.add_box(Vector3(0.0, 0.25 + lift, z), Vector3(rail_len, 0.10, 0.05), C_STEEL.darkened(0.12))
		steel.add_box(Vector3(0.0, 0.32 + lift, z), Vector3(rail_len, 0.06, 0.10), C_STEEL.lightened(0.05))


# ---------------------------------------------------------------------------
# Train cars
# ---------------------------------------------------------------------------

func _add_car(item: Dictionary) -> void:
	var kind := str(item.get("kind", "train_wagon"))
	var length := float(item.get("length", 7.4 if kind == "train_wagon" else 7.8))
	if length < 3.0 or length > 20.0:
		length = 7.4
	var consist_id := str(item.get("consist_id", ""))
	var car_index := int(item.get("car_index", 0))
	var car_count := int(item.get("car_count", 0))
	var root := Node3D.new()
	root.name = "TrainCar_%s_%02d" % ["loco" if kind == "train_loco" else "wagon", _next_car_serial]
	_next_car_serial += 1
	root.position = Vector3(float(item.get("x", 0.0)), float(item.get("y", 0.0)), float(item.get("z", 0.0)))
	root.rotation.y = deg_to_rad(float(item.get("yaw_deg", 0.0)))
	add_child(root)

	var paint := Surf.new()
	var steel := Surf.new()
	var glass := Surf.new()
	var glow := Surf.new()
	if kind == "train_loco":
		_build_loco(paint, steel, glass, glow, length)
		_stats["locos"] = int(_stats["locos"]) + 1
	else:
		_build_wagon(paint, steel, glass, glow, length, car_index, consist_id)
		_stats["wagons"] = int(_stats["wagons"]) + 1
	_stats["cars"] = int(_stats["cars"]) + 1
	_stats["car_triangles"] = int(_stats["car_triangles"]) + _commit_car(root, paint, steel, glass, glow)
	_add_car_collision(root, length)

	if kind == "train_loco":
		_add_loco_trim(root)
	if consist_id != "":
		if not _consists.has(consist_id):
			_consists[consist_id] = {"expected": car_count, "cars": {}}
		var rec: Dictionary = _consists[consist_id]
		rec["expected"] = maxi(int(rec.get("expected", 0)), car_count)
		(rec["cars"] as Dictionary)[car_index] = kind


func _commit_car(root: Node3D, paint: Surf, steel: Surf, glass: Surf, glow: Surf) -> int:
	var mesh := ArrayMesh.new()
	paint.commit(mesh, _mats["paint"])
	steel.commit(mesh, _mats["steel"])
	glass.commit(mesh, _mats["glass"])
	glow.commit(mesh, _mats["glow"])
	var tris := int((paint.indices.size() + steel.indices.size() + glass.indices.size() + glow.indices.size()) / 3)
	if tris == 0:
		return 0
	var mi := MeshInstance3D.new()
	mi.name = "Body"
	mi.mesh = mesh
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	root.add_child(mi)
	return tris


func _add_car_collision(root: Node3D, length: float) -> void:
	var body := StaticBody3D.new()
	body.name = "TrainCollision"
	body.collision_layer = LAYER_RAIL
	body.collision_mask = 0
	var box := BoxShape3D.new()
	box.size = Vector3(length - 0.3, 3.25, 2.72)
	var cs := CollisionShape3D.new()
	cs.name = "TrainBody"
	cs.shape = box
	cs.position = Vector3(0.0, 2.72, 0.0)
	body.add_child(cs)
	root.add_child(body)
	_stats["colliders"] = int(_stats["colliders"]) + 1


func _add_loco_trim(root: Node3D) -> void:
	## Brand lettering on the long hood, plus a warm headlight glow and a soft light pool.
	var ui := preload("res://scripts/ui_kit.gd")
	for side in [1.0, -1.0]:
		var lbl := Label3D.new()
		lbl.name = "VegabLettering_%s" % ("R" if side > 0.0 else "L")
		lbl.text = "VEGAB"
		lbl.font = ui.spaced_font(3, 0.62)
		lbl.font_size = 110
		lbl.pixel_size = 0.0056
		lbl.modulate = Color("#f1d491")
		lbl.outline_modulate = Color("#23261e")
		lbl.outline_size = 7
		lbl.shaded = false
		lbl.double_sided = false
		lbl.no_depth_test = false
		lbl.alpha_cut = Label3D.ALPHA_CUT_DISCARD
		lbl.position = Vector3(1.62, 2.99, side * 1.145)
		if side < 0.0:
			lbl.rotation.y = PI
		root.add_child(lbl)
	var lamp := OmniLight3D.new()
	lamp.name = "Headlamp"
	lamp.position = Vector3(-4.25, 2.93, 0.0)
	lamp.light_color = Color("#ffd89a")
	lamp.light_energy = 1.1
	lamp.omni_range = 8.0
	lamp.omni_attenuation = 1.5
	lamp.shadow_enabled = false
	root.add_child(lamp)


func _wheel_set(steel: Surf, axle_xs: Array, half_len: float) -> void:
	## Bogie wheels, axles, side frames and axle boxes shared by loco and wagons.
	for bx in axle_xs:
		var x := float(bx)
		steel.add_cylinder(Vector3(x, WHEEL_Y, 0.0), 0.065, 1.62, Vector3(0, 0, 1), C_STEEL_DARK, 8)
		for side in [-1.0, 1.0]:
			var z: float = side * RAIL_GAUGE_HALF
			steel.add_cylinder(Vector3(x, WHEEL_Y, z), WHEEL_RADIUS, 0.19, Vector3(0, 0, 1), C_STEEL_DARK.lightened(0.02), 16)
			# Flange (inner disc) and bright hub make the wheels read as railway wheels.
			steel.add_cylinder(Vector3(x, WHEEL_Y, z - side * 0.105), WHEEL_RADIUS + 0.045, 0.035, Vector3(0, 0, 1), C_STEEL.darkened(0.25), 16)
			steel.add_cylinder(Vector3(x, WHEEL_Y, z + side * 0.11), 0.17, 0.06, Vector3(0, 0, 1), C_STEEL.lightened(0.1), 10)
			# Axle box / journal
			steel.add_box(Vector3(x, WHEEL_Y, side * 1.02), Vector3(0.34, 0.32, 0.24), C_UNDER)
	# Bogie side frames (two bogies, each spanning its two axles)
	if axle_xs.size() >= 4:
		for bogie in range(2):
			var a := float(axle_xs[bogie * 2])
			var b := float(axle_xs[bogie * 2 + 1])
			var cx := (a + b) * 0.5
			var span := absf(b - a) + 0.72
			for side in [-1.0, 1.0]:
				steel.add_box(Vector3(cx, 0.82, side * 0.98), Vector3(span, 0.26, 0.14), C_UNDER)
				steel.add_box(Vector3(cx, 0.66, side * 1.03), Vector3(span * 0.55, 0.12, 0.10), C_STEEL_DARK)
				for bx in [a, b]:
					steel.add_cylinder(Vector3(float(bx), 0.92, side * 1.0), 0.085, 0.28, Vector3.UP, C_STEEL_DARK.lightened(0.06), 8)


func _buffers_and_couplers(paint: Surf, steel: Surf, half: float) -> void:
	## Buffer beam + buffers at both ends and a drawbar + knuckle that reaches across the
	## 8.2 m car pitch, so the consist stays visibly coupled even across chunk seams.
	for side in [-1.0, 1.0]:
		var end_x: float = side * half
		# Buffer beam with a VEGAB gold warning band.
		paint.add_box(Vector3(end_x + side * 0.09, 1.36, 0.0), Vector3(0.18, 0.36, 2.56), C_STEEL_DARK)
		paint.add_box(Vector3(end_x + side * 0.19, 1.36, 0.0), Vector3(0.03, 0.11, 2.2), C_GOLD)
		for bz in [-0.95, 0.95]:
			steel.add_cylinder(Vector3(end_x + side * 0.25, 1.36, bz), 0.125, 0.26, Vector3(1, 0, 0), C_STEEL, 12)
			steel.add_cylinder(Vector3(end_x + side * 0.13, 1.36, bz), 0.17, 0.07, Vector3(1, 0, 0), C_STEEL_DARK, 12)
		# Drawbar + knuckle reaching to just past the half-pitch midpoint.
		var ext := (CAR_PITCH - half * 2.0) * 0.5 + 0.16
		steel.add_box(Vector3(end_x + side * ext * 0.5, 1.10, 0.0), Vector3(ext, 0.15, 0.17), C_STEEL_DARK)
		steel.add_box(Vector3(end_x + side * (ext - 0.11), 1.10, 0.0), Vector3(0.24, 0.26, 0.34), C_STEEL.darkened(0.1))
		steel.add_box(Vector3(end_x + side * (ext - 0.11), 1.10, 0.0), Vector3(0.10, 0.34, 0.20), C_STEEL)
		# Brake hose loop.
		steel.add_cylinder(Vector3(end_x + side * 0.22, 1.05, 0.55), 0.035, 0.42, Vector3(0.35, -1.0, 0.0), C_UNDER, 6)


func _build_loco(paint: Surf, steel: Surf, glass: Surf, glow: Surf, length: float) -> void:
	var half := length * 0.5
	# --- running gear ---------------------------------------------------------------
	_wheel_set(steel, [-2.92, -1.68, 1.68, 2.92], half)
	# Underframe, fuel tank, air reservoirs.
	steel.add_box(Vector3(0.0, 1.16, 0.0), Vector3(length - 0.28, 0.40, 2.42), C_UNDER)
	steel.add_box(Vector3(0.0, 0.82, 0.0), Vector3(2.7, 0.56, 1.55), C_UNDER.lightened(0.07))
	steel.add_box(Vector3(0.0, 0.82, 0.0), Vector3(2.74, 0.08, 1.59), C_OLIVE_DARK)
	for z in [-0.63, 0.63]:
		steel.add_cylinder(Vector3(0.15, 0.62, z), 0.17, 1.7, Vector3(1, 0, 0), C_STEEL_DARK.lightened(0.08), 10)
	# Deck / walkway with gold edge line.
	paint.add_box(Vector3(0.0, 1.46, 0.0), Vector3(length, 0.10, 2.86), Color("#30352f"))
	for side in [-1.0, 1.0]:
		paint.add_box(Vector3(-0.9, 1.50, side * 1.40), Vector3(length - 0.75, 0.045, 0.08), C_GOLD)

	# --- cab (front / -X end) --------------------------------------------------------
	var cab_x := -1.65
	paint.add_box(Vector3(cab_x, 2.74, 0.0), Vector3(1.92, 2.46, 2.68), C_OLIVE)
	paint.add_box(Vector3(cab_x, 2.47, 0.0), Vector3(1.96, 0.30, 2.72), C_GOLD)
	# cab roof with overhanging lip
	paint.add_box(Vector3(cab_x + 0.02, 4.01, 0.0), Vector3(2.16, 0.16, 2.86), C_ROOF)
	paint.add_box(Vector3(-2.68, 3.95, 0.0), Vector3(0.26, 0.08, 2.86), C_ROOF.lightened(0.08))
	paint.add_box(Vector3(-1.35, 4.125, 0.0), Vector3(0.9, 0.07, 1.9), C_ROOF.lightened(0.05))
	# horn / antenna on cab roof
	steel.add_cylinder(Vector3(-2.1, 4.14, -0.35), 0.035, 0.4, Vector3(0.3, 1.0, 0.0), C_STEEL_DARK, 6)
	steel.add_cylinder(Vector3(-1.82, 4.14, 0.3), 0.028, 0.62, Vector3.UP, C_STEEL_DARK, 6)
	# side cab windows
	for side in [-1.0, 1.0]:
		for wx in [-2.12, -1.14]:
			steel.add_box(Vector3(wx, 3.27, side * 1.345), Vector3(0.84, 0.74, 0.045), C_STEEL_DARK)
			glass.add_box(Vector3(wx, 3.27, side * 1.375), Vector3(0.68, 0.58, 0.045), C_GLASS)
			# gold sill under the window
			paint.add_box(Vector3(wx, 2.86, side * 1.37), Vector3(0.84, 0.06, 0.05), C_GOLD_LIGHT)
	# doors on the cab sides with recessed dark panels + gold handles
	for side in [-1.0, 1.0]:
		paint.add_box(Vector3(-0.71, 2.68, side * 1.335), Vector3(0.08, 2.0, 0.62), C_OLIVE_DARK)
		steel.add_box(Vector3(-0.71, 3.27, side * 1.375), Vector3(0.06, 0.52, 0.4), C_STEEL_DARK)
		glass.add_box(Vector3(-0.71, 3.27, side * 1.39), Vector3(0.045, 0.4, 0.3), C_GLASS)
		steel.add_box(Vector3(-0.71, 2.56, side * 1.385), Vector3(0.05, 0.34, 0.07), C_GOLD_LIGHT)
		# cab handrails
		steel.add_box(Vector3(-2.44, 2.72, side * 1.395), Vector3(0.05, 1.9, 0.05), C_STEEL)
		steel.add_box(Vector3(-0.93, 2.72, side * 1.395), Vector3(0.05, 1.9, 0.05), C_STEEL)
	# front windshield facing -X
	for wz in [-0.56, 0.56]:
		steel.add_box(Vector3(-2.62, 3.30, wz), Vector3(0.06, 0.72, 1.0), C_STEEL_DARK)
		glass.add_box(Vector3(-2.66, 3.30, wz), Vector3(0.045, 0.56, 0.84), C_GLASS)
	# destination / number board above the windshield
	paint.add_box(Vector3(-2.63, 3.86, 0.0), Vector3(0.06, 0.24, 1.05), C_GOLD)
	paint.add_box(Vector3(-2.665, 3.86, 0.0), Vector3(0.035, 0.14, 0.86), Color("#2b2c24"))
	paint.add_box(Vector3(-2.69, 3.86, 0.0), Vector3(0.02, 0.08, 0.62), C_GOLD_LIGHT)

	# --- short nose (in front of the cab) --------------------------------------------
	paint.add_box(Vector3(-3.16, 1.99, 0.0), Vector3(1.16, 0.96, 2.42), C_OLIVE)
	paint.add_box(Vector3(-3.20, 2.63, 0.0), Vector3(0.96, 0.40, 2.26), C_OLIVE)
	paint.add_box(Vector3(-3.20, 2.86, 0.0), Vector3(0.9, 0.08, 2.28), C_OLIVE_LIGHT)
	# nose grille: gold frame, dark panel and bright slats
	paint.add_box(Vector3(-3.70, 2.03, 0.0), Vector3(0.07, 0.80, 1.56), C_GOLD)
	steel.add_box(Vector3(-3.735, 2.03, 0.0), Vector3(0.06, 0.66, 1.40), C_STEEL_DARK)
	for gz in [-0.5, -0.3, -0.1, 0.1, 0.3, 0.5]:
		steel.add_box(Vector3(-3.765, 2.03, gz), Vector3(0.05, 0.56, 0.085), C_STEEL.darkened(0.05))
	# nose handrails
	for side in [-1.0, 1.0]:
		steel.add_box(Vector3(-3.28, 2.62, side * 1.23), Vector3(0.78, 0.05, 0.05), C_STEEL)
	# headlight, marker lamps and number plate
	steel.add_box(Vector3(-3.68, 2.96, 0.0), Vector3(0.14, 0.36, 0.66), C_STEEL_DARK)
	glow.add_box(Vector3(-3.77, 2.96, 0.0), Vector3(0.06, 0.25, 0.48), C_LAMP)
	for mz in [-0.96, 0.96]:
		steel.add_box(Vector3(-3.68, 2.42, mz), Vector3(0.12, 0.18, 0.22), C_UNDER)
		glow.add_box(Vector3(-3.75, 2.42, mz), Vector3(0.05, 0.10, 0.14), C_LAMP)
	# front pilot / snowplow and footboards
	paint.add_box(Vector3(-3.80, 1.30, 0.0), Vector3(0.24, 0.34, 2.74), C_STEEL_DARK)
	steel.add_box(Vector3(-3.86, 1.03, 0.0), Vector3(0.34, 0.26, 2.86), C_UNDER)
	paint.add_box(Vector3(-3.86, 1.36, 0.0), Vector3(0.025, 0.10, 2.2), C_GOLD)

	# --- long hood (behind the cab, toward +X) --------------------------------------
	var hood_cx := 1.46
	paint.add_box(Vector3(hood_cx, 2.50, 0.0), Vector3(4.22, 1.98, 2.26), C_OLIVE)
	paint.add_box(Vector3(hood_cx, 2.47, 0.0), Vector3(4.26, 0.30, 2.32), C_GOLD)
	paint.add_box(Vector3(hood_cx, 3.53, 0.0), Vector3(4.26, 0.10, 2.34), C_OLIVE_LIGHT)
	paint.add_box(Vector3(hood_cx, 3.565, 0.0), Vector3(4.18, 0.07, 2.08), C_ROOF)
	# hood side louvre panels
	for side in [-1.0, 1.0]:
		for px in [0.05, 0.9, 1.75, 2.6]:
			paint.add_box(Vector3(px, 3.05, side * 1.14), Vector3(0.66, 0.62, 0.05), C_OLIVE_DARK)
			for sy in [2.84, 2.96, 3.08, 3.20]:
				steel.add_box(Vector3(px, sy, side * 1.17), Vector3(0.5, 0.045, 0.035), C_STEEL_DARK)
		# lower equipment access doors
		for px in [0.3, 1.35, 2.4, 3.2]:
			paint.add_box(Vector3(px, 2.02, side * 1.145), Vector3(0.78, 0.66, 0.04), C_OLIVE_DARK)
			steel.add_box(Vector3(px - 0.27, 2.02, side * 1.17), Vector3(0.055, 0.2, 0.03), C_STEEL)
		# hood handrail
		steel.add_box(Vector3(1.42, 3.68, side * 1.12), Vector3(4.0, 0.05, 0.05), C_STEEL)
		for rx in [-0.55, 0.65, 1.85, 3.05]:
			steel.add_box(Vector3(rx, 3.62, side * 1.12), Vector3(0.05, 0.16, 0.05), C_STEEL)
	# rear radiator grille (+X end)
	paint.add_box(Vector3(3.63, 2.70, 0.0), Vector3(0.07, 1.42, 1.86), C_GOLD)
	steel.add_box(Vector3(3.665, 2.70, 0.0), Vector3(0.06, 1.26, 1.68), C_STEEL_DARK)
	for gy in [2.16, 2.34, 2.52, 2.70, 2.88, 3.06, 3.24]:
		steel.add_box(Vector3(3.70, gy, 0.0), Vector3(0.05, 0.075, 1.55), C_STEEL.darkened(0.04))
	# tail lamps
	for tz in [-0.94, 0.94]:
		steel.add_box(Vector3(3.73, 1.86, tz), Vector3(0.10, 0.18, 0.22), C_UNDER)
		glow.add_box(Vector3(3.79, 1.86, tz), Vector3(0.05, 0.10, 0.14), C_RED)
	# exhaust stacks, fan housing, rooftop vents
	for sz in [-0.34, 0.34]:
		steel.add_cylinder(Vector3(1.12, 3.92, sz), 0.10, 0.52, Vector3.UP, C_STEEL_DARK, 10)
		steel.add_cylinder(Vector3(1.12, 3.67, sz), 0.16, 0.12, Vector3.UP, C_STEEL_DARK.lightened(0.08), 10)
	steel.add_cylinder(Vector3(2.78, 3.67, 0.0), 0.48, 0.14, Vector3.UP, C_STEEL_DARK, 16)
	steel.add_cylinder(Vector3(2.78, 3.75, 0.0), 0.14, 0.08, Vector3.UP, C_STEEL, 10)
	steel.add_box(Vector3(2.78, 3.72, 0.0), Vector3(0.86, 0.035, 0.09), C_STEEL_DARK)
	steel.add_box(Vector3(2.78, 3.72, 0.0), Vector3(0.09, 0.035, 0.86), C_STEEL_DARK)
	paint.add_box(Vector3(3.2, 3.64, 0.0), Vector3(0.5, 0.08, 1.2), C_OLIVE_DARK)

	_buffers_and_couplers(paint, steel, half)


func _build_wagon(paint: Surf, steel: Surf, glass: Surf, glow: Surf, length: float, car_index: int, consist_id: String) -> void:
	var half := length * 0.5
	var variant := posmod(car_index - 1 + absi(hash(consist_id)) % 3, WAGON_BODY_COLORS.size())
	var body: Color = WAGON_BODY_COLORS[variant]
	var body_dark := body.darkened(0.14)
	var body_light := body.lightened(0.08)

	# --- running gear ----------------------------------------------------------------
	_wheel_set(steel, [-2.87, -1.63, 1.63, 2.87], half)
	steel.add_box(Vector3(0.0, 1.15, 0.0), Vector3(length - 0.26, 0.36, 2.38), C_UNDER)
	steel.add_box(Vector3(0.55, 0.82, 0.58), Vector3(1.7, 0.36, 0.56), C_STEEL_DARK)
	steel.add_box(Vector3(0.55, 0.82, -0.58), Vector3(1.1, 0.42, 0.52), C_UNDER.lightened(0.08))

	# --- freight body: boxy steel/olive with gold VEGAB stripe -----------------------
	paint.add_box(Vector3(0.0, 1.43, 0.0), Vector3(length, 0.10, 2.86), C_OLIVE_DARK)
	paint.add_box(Vector3(0.0, 2.68, 0.0), Vector3(length - 0.32, 2.40, 2.62), body)
	# belt rail / gold stripe (raised slightly so it sits proud of the panels)
	paint.add_box(Vector3(0.0, 2.20, 0.0), Vector3(length - 0.30, 0.30, 2.69), C_GOLD)
	paint.add_box(Vector3(0.0, 2.32, 0.0), Vector3(length - 0.30, 0.035, 2.70), C_GOLD_LIGHT)
	# top and bottom side rails
	for side in [-1.0, 1.0]:
		paint.add_box(Vector3(0.0, 3.78, side * 1.345), Vector3(length - 0.34, 0.12, 0.10), body_dark)
		paint.add_box(Vector3(0.0, 1.60, side * 1.345), Vector3(length - 0.34, 0.10, 0.10), body_dark)
		# vertical ribs above and below the gold stripe
		for rx in [-3.04, -2.20, -1.36, -0.52, 0.32, 1.16, 2.0, 2.84]:
			paint.add_box(Vector3(rx, 3.06, side * 1.345), Vector3(0.10, 1.36, 0.075), body_dark)
			paint.add_box(Vector3(rx, 1.83, side * 1.345), Vector3(0.10, 0.38, 0.075), body_dark)
		# sliding door panel above the stripe with rail and latch rod
		paint.add_box(Vector3(0.12, 2.98, side * 1.335), Vector3(1.92, 1.30, 0.07), body_dark.lightened(0.03))
		paint.add_box(Vector3(0.12, 3.66, side * 1.36), Vector3(2.16, 0.07, 0.10), C_STEEL_DARK)
		steel.add_box(Vector3(0.94, 2.98, side * 1.385), Vector3(0.075, 1.26, 0.055), C_STEEL)
		for hy in [2.64, 2.98, 3.32]:
			steel.add_box(Vector3(0.94, hy, side * 1.40), Vector3(0.14, 0.07, 0.06), C_STEEL_DARK)
		# small gold plate on the door
		paint.add_box(Vector3(-0.5, 3.25, side * 1.382), Vector3(0.72, 0.26, 0.03), C_GOLD_LIGHT)
		paint.add_box(Vector3(-0.5, 3.25, side * 1.40), Vector3(0.52, 0.10, 0.02), Color("#2b2c24"))

	# --- roof with ribs --------------------------------------------------------------
	paint.add_box(Vector3(0.0, 3.93, 0.0), Vector3(length - 0.20, 0.14, 2.76), C_ROOF)
	paint.add_box(Vector3(0.0, 4.04, 0.0), Vector3(length - 0.7, 0.10, 2.12), C_ROOF.lightened(0.07))
	for rx in [-2.8, -1.4, 0.0, 1.4, 2.8]:
		paint.add_box(Vector3(rx, 4.02, 0.0), Vector3(0.10, 0.07, 2.64), C_ROOF.darkened(0.18))
	# end walls: vertical ribs + gold stripe continuation
	for side in [-1.0, 1.0]:
		paint.add_box(Vector3(side * (half - 0.16), 2.20, 0.0), Vector3(0.10, 0.30, 2.65), C_GOLD)
		for ez in [-0.82, 0.0, 0.82]:
			paint.add_box(Vector3(side * (half - 0.155), 2.90, ez), Vector3(0.07, 1.62, 0.12), body_dark)
	# brake wheel + ladder at the +X end corner
	steel.add_box(Vector3(half - 0.135, 1.95, 1.1), Vector3(0.06, 2.35, 0.06), C_STEEL.darkened(0.1))
	steel.add_box(Vector3(half - 0.135, 1.95, 0.78), Vector3(0.06, 2.35, 0.06), C_STEEL.darkened(0.1))
	for ry in [1.15, 1.5, 1.85, 2.2, 2.55, 2.9]:
		steel.add_box(Vector3(half - 0.14, ry, 0.94), Vector3(0.06, 0.055, 0.38), C_STEEL.darkened(0.15))
	steel.add_cylinder(Vector3(half - 0.10, 1.42, -0.95), 0.24, 0.06, Vector3(1, 0, 0), C_STEEL.darkened(0.1), 14)
	steel.add_cylinder(Vector3(half - 0.055, 1.42, -0.95), 0.08, 0.1, Vector3(1, 0, 0), C_STEEL, 8)

	# --- buffers, drawbars and knuckles -------------------------------------------------
	_buffers_and_couplers(paint, steel, half)


# ---------------------------------------------------------------------------
# Stats
# ---------------------------------------------------------------------------

func get_stats() -> Dictionary:
	var out := _stats.duplicate()
	var cs: Array = []
	var complete := 0
	var loaded_cars := 0
	for id in _consists.keys():
		var rec: Dictionary = _consists[id]
		var idxs: Array = (rec.get("cars", {}) as Dictionary).keys()
		idxs.sort()
		var expected := int(rec.get("expected", 0))
		loaded_cars += idxs.size()
		var done := expected > 0 and idxs.size() >= expected
		if done:
			complete += 1
		cs.append({"id": str(id), "loaded": idxs.size(), "expected": expected, "indices": idxs, "complete": done})
	out["consists"] = cs
	out["consist_count"] = cs.size()
	out["consists_complete"] = complete
	return out


func describe_consists() -> String:
	var parts: Array[String] = []
	for id in _consists.keys():
		var rec: Dictionary = _consists[id]
		var n := (rec.get("cars", {}) as Dictionary).size()
		var expected := int(rec.get("expected", 0))
		parts.append("%s=%d/%d" % [str(id), n, expected])
	return ", ".join(parts)
