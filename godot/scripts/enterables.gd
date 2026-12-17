extends Node3D
## Tetra Walk-In Kit integration (INTERIM generated enterables, CC0).
##
## Reads:
##   res://assets/models/buildings/enterables/manifest.json          (authoritative assets/doors)
##   res://assets/models/buildings/enterables/layouts/enterables.json (this client's placements)
##
## For every placement this node:
##   * instantiates the imported GLB (PackedScene; runtime GLTF fallback) and snaps it to the
##     Rust terrain: the building sits on a levelled stone terrace whose top (local y = 0) is
##     `max terrain under the footprint + 0.03`; a stone entry apron bridges the remaining
##     drop to the door-side terrain. No terrain vertex can poke through the interior floor.
##   * builds static layer-2 ConcavePolygonShape3D collision for Structure / Roof / Furniture /
##     Decor (backface collision on; the floor/ramp/walls/furniture are real geometry, NOT an
##     AABB box).
##   * detaches every Door_* leaf as a hinge-origin animated MeshInstance3D (enterable_door.gd)
##     with its own thin layer-2 collider while closed (disabled once open >= 50 %).
##   * adds warm interior lights + a porch lantern light so the furnished rooms read in any
##     server weather, and exposes camera-ray / nearest-door targeting + prompt data for the
##     F interaction handled by main.gd.
##
## Purely local presentation + physics; nothing here syncs door state to the server.

signal event(text: String)

const MANIFEST_PATH := "res://assets/models/buildings/enterables/manifest.json"
const LAYOUT_PATH := "res://assets/models/buildings/enterables/layouts/enterables.json"
const MODEL_BASE := "res://assets/models/buildings/enterables/"
const DoorScript = preload("res://scripts/enterable_door.gd")

const BUILDING_LAYER := 2
const RAY_RANGE := 3.7
const USE_RANGE := 3.5
const NEAR_FACE_RANGE := 1.3
const STATIC_NODES: Array[String] = ["Structure", "Roof", "Furniture", "Decor"]
const DEFAULT_DOOR_LABELS := {"Door_Front": "front door", "Door_Interior": "bedroom door"}
const TERRACE_MARGIN := 0.35
const TERRACE_SINK := 0.03
const APRON_WIDTH := 2.6
const APRON_THICKNESS := 0.24

var enabled: bool = true
var manifest_path: String = MANIFEST_PATH
var layout_path: String = LAYOUT_PATH

var manifest: Dictionary = {}
var layout: Dictionary = {}
var manifest_index: Dictionary = {}
var placements_meta: Array = []
var placements: Array = []
var doors: Array = []
var current_target: MeshInstance3D = null
var current_target_distance: float = 0.0
var current_target_source: String = ""

var _prepared: bool = false
var _built: bool = false
var _reason: String = ""
var _world: Node3D = null
var _stone_tex: Texture2D = null
var _stone_mat: StandardMaterial3D = null
var _glb_cache: Dictionary = {}
var _missing_assets: Array = []
var _failed: Array = []
var _no_terrain: Array = []
var _missing_nodes: Array = []
var _placed: int = 0
var _tris: int = 0
var _collision_tris: int = 0
var _door_count: int = 0
var _interior_lights: int = 0
var _props_ok: bool = true


# ---------------------------------------------------------------------------
# Prepare (metadata only - safe to call before terrain chunks are streamed)
# ---------------------------------------------------------------------------

func prepare(world_ref: Node3D) -> Dictionary:
	_world = world_ref
	_prepared = false
	_built = false
	_reason = ""
	manifest = {}
	layout = {}
	manifest_index = {}
	placements_meta = []
	placements = []
	doors = []
	current_target = null
	current_target_distance = 0.0
	current_target_source = ""
	_missing_assets = []
	_failed = []
	_no_terrain = []
	_missing_nodes = []
	_placed = 0
	_tris = 0
	_collision_tris = 0
	_door_count = 0
	_interior_lights = 0
	if not enabled:
		_reason = "disabled (--no-enterables)"
		return get_info()
	manifest = _read_json(manifest_path)
	layout = _read_json(layout_path)
	if manifest.is_empty():
		_reason = "manifest not found or invalid: %s" % manifest_path
		return get_info()
	if layout.is_empty():
		_reason = "layout not found or invalid: %s" % layout_path
		return get_info()
	var arr_v: Variant = manifest.get("assets", [])
	if typeof(arr_v) == TYPE_ARRAY:
		for item in arr_v:
			if typeof(item) != TYPE_DICTIONARY:
				continue
			var e: Dictionary = item
			var id := str(e.get("id", ""))
			if id != "":
				manifest_index[id] = e
	var pl_v: Variant = layout.get("placements", [])
	var pls: Array = pl_v if typeof(pl_v) == TYPE_ARRAY else []
	var face := str(layout.get("face", "Innangaard"))
	for i in range(pls.size()):
		if typeof(pls[i]) != TYPE_DICTIONARY:
			continue
		var p: Dictionary = pls[i]
		var aid := str(p.get("asset_id", ""))
		if not manifest_index.has(aid):
			if not _missing_assets.has(aid):
				_missing_assets.append(aid)
			continue
		var entry: Dictionary = manifest_index[aid]
		if str(entry.get("category", "")) != "enterable_building":
			continue
		var bmin := _vec3_from(entry.get("bounds", {}).get("min", []), Vector3(-4.0, 0.0, -3.0))
		var bmax := _vec3_from(entry.get("bounds", {}).get("max", []), Vector3(4.0, 5.0, 4.0))
		var x := float(p.get("x", 0.0))
		var z := float(p.get("z", 0.0))
		var yaw_deg := float(p.get("yaw_deg", 0.0))
		var yaw := deg_to_rad(yaw_deg)
		var ex := (bmax.x - bmin.x) * 0.5 * absf(cos(yaw)) + (bmax.z - bmin.z) * 0.5 * absf(sin(yaw))
		var ez := (bmax.x - bmin.x) * 0.5 * absf(sin(yaw)) + (bmax.z - bmin.z) * 0.5 * absf(cos(yaw))
		# AABB of the rotated asset-bounds rectangle (conservative footprint for early
		# spawn-clearance and worldgen-prop skipping before terrain is streamed).
		var min_x := INF
		var max_x := -INF
		var min_z := INF
		var max_z := -INF
		for corner in [Vector2(bmin.x, bmin.z), Vector2(bmax.x, bmin.z), Vector2(bmax.x, bmax.z), Vector2(bmin.x, bmax.z)]:
			var wpt2 := _local_to_world(x, 0.0, z, yaw, (corner as Vector2).x, 0.0, (corner as Vector2).y)
			min_x = minf(min_x, wpt2.x)
			max_x = maxf(max_x, wpt2.x)
			min_z = minf(min_z, wpt2.z)
			max_z = maxf(max_z, wpt2.z)
		var labels: Dictionary = p.get("door_labels", {}) if typeof(p.get("door_labels", {})) == TYPE_DICTIONARY else {}
		var rooms: Dictionary = p.get("door_rooms", {}) if typeof(p.get("door_rooms", {})) == TYPE_DICTIONARY else {}
		placements_meta.append({
			"index": i,
			"id": str(p.get("id", "%s_%d" % [aid, i])),
			"asset_id": aid,
			"name": str(p.get("name", entry.get("name", aid))),
			"x": x,
			"z": z,
			"yaw_deg": yaw_deg,
			"scale": 1.0,
			"face": str(p.get("face", face)),
			"bmin": bmin,
			"bmax": bmax,
			"aabb": {"min_x": min_x, "max_x": max_x, "min_z": min_z, "max_z": max_z},
			"manifest": entry,
			"layout": p,
			"door_labels": labels,
			"door_rooms": rooms,
		})
	_prepared = true
	return get_info()


func _read_json(path: String) -> Dictionary:
	if not FileAccess.file_exists(path):
		return {}
	var v: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
	if typeof(v) == TYPE_DICTIONARY:
		return v
	return {}


func _vec3_from(v: Variant, fallback: Vector3) -> Vector3:
	if typeof(v) == TYPE_ARRAY and (v as Array).size() >= 3:
		var a: Array = v
		if (a[0] is float or a[0] is int) and (a[1] is float or a[1] is int) and (a[2] is float or a[2] is int):
			return Vector3(float(a[0]), float(a[1]), float(a[2]))
	return fallback


func _local_to_world(px: float, py: float, pz: float, yaw: float, lx: float, ly: float, lz: float) -> Vector3:
	var c := cos(yaw)
	var s := sin(yaw)
	return Vector3(px + lx * c + lz * s, py + ly, pz - lx * s + lz * c)


# ---------------------------------------------------------------------------
# Pre-build footprint queries (worldgen props / spawn clearance / chunk extras)
# ---------------------------------------------------------------------------

func is_point_blocked(x: float, z: float, clearance: float = 0.0) -> bool:
	for m in placements_meta:
		var a: Dictionary = m.aabb
		if x >= float(a.min_x) - clearance and x <= float(a.max_x) + clearance and z >= float(a.min_z) - clearance and z <= float(a.max_z) + clearance:
			return true
	return false


func get_required_chunk_coords(chunk_world_size: float) -> Array:
	var out: Array = []
	if not _prepared or chunk_world_size <= 0.5:
		return out
	for m in placements_meta:
		var c := Vector2i(int(floor(float(m.x) / chunk_world_size)), int(floor(float(m.z) / chunk_world_size)))
		if not out.has(c):
			out.append(c)
	return out


func get_layout_summary() -> Array:
	var out: Array = []
	for m in placements_meta:
		var entry: Dictionary = m.manifest
		var door_names: Array = []
		var dv: Variant = entry.get("doors", [])
		if typeof(dv) == TYPE_ARRAY:
			for d in dv:
				if typeof(d) == TYPE_DICTIONARY:
					door_names.append(str((d as Dictionary).get("node", "")))
		out.append({
			"id": m.id,
			"asset_id": m.asset_id,
			"name": m.name,
			"x": m.x,
			"z": m.z,
			"yaw_deg": m.yaw_deg,
			"doors": door_names,
			"rooms": entry.get("rooms", []),
		})
	return out


# ---------------------------------------------------------------------------
# Build (called after all terrain chunks are streamed)
# ---------------------------------------------------------------------------

func build(world_ref: Node3D) -> Dictionary:
	_world = world_ref
	_built = false
	doors = []
	placements = []
	_placed = 0
	_tris = 0
	_collision_tris = 0
	_door_count = 0
	_interior_lights = 0
	_failed = []
	_no_terrain = []
	_missing_nodes = []
	_props_ok = true
	current_target = null
	for c in get_children():
		c.queue_free()
	if not _prepared:
		return get_info()
	var defaults: Dictionary = layout.get("defaults", {}) if typeof(layout.get("defaults", {})) == TYPE_DICTIONARY else {}
	var swing_s := float(defaults.get("swing_seconds", 0.36))
	var threshold := float(defaults.get("open_collision_threshold", 0.5))
	for meta in placements_meta:
		var ok := _build_one(meta, swing_s, threshold)
		if not ok:
			continue
	_built = _placed > 0
	if _built:
		_reason = ""
	return get_info()


func _build_one(meta: Dictionary, swing_s: float, threshold: float) -> bool:
	var entry: Dictionary = meta.manifest
	var aid := str(meta.asset_id)
	var id := str(meta.id)
	var bname := str(meta.name)
	var face := str(meta.face)
	var px := float(meta.x)
	var pz := float(meta.z)
	var yaw := deg_to_rad(float(meta.yaw_deg))
	var bmin: Vector3 = meta.bmin
	var bmax: Vector3 = meta.bmax
	var rel := str(entry.get("file", ""))
	if rel == "":
		_failed.append("%s: no file" % aid)
		return false
	var glb_path := MODEL_BASE + rel

	# --- Levelled terrace: top at base_y = max terrain under (bounds + margin) + 0.03 --------
	var tx0 := bmin.x - TERRACE_MARGIN
	var tx1 := bmax.x + TERRACE_MARGIN
	var tz0 := bmin.z - TERRACE_MARGIN
	var tz1 := bmax.z + TERRACE_MARGIN
	var tmax := -INF
	var tmin := INF
	var has_nan := false
	var steps := 14
	for iz in range(steps + 1):
		for ix in range(steps + 1):
			var lx := lerpf(tx0, tx1, float(ix) / float(steps))
			var lz := lerpf(tz0, tz1, float(iz) / float(steps))
			var wp := _local_to_world(px, 0.0, pz, yaw, lx, 0.0, lz)
			var h := _sample(face, wp.x, wp.z)
			if is_nan(h):
				has_nan = true
				break
			tmax = maxf(tmax, h)
			tmin = minf(tmin, h)
		if has_nan:
			break
	if has_nan:
		_no_terrain.append(id)
		return false
	var base_y := tmax + TERRACE_SINK

	# --- Entry apron: a short stone ramp from the terrace front edge down to the door-side
	# terrain. Iterated to a fixed point so the foot lands on (or just below) the terrain.
	var ent: Dictionary = entry.get("entrance", {}) if typeof(entry.get("entrance", {})) == TYPE_DICTIONARY else {}
	var door_x := (float(ent.get("opening_from", -0.6)) + float(ent.get("opening_to", 0.6))) * 0.5
	var edge := tz1
	var run := 1.3
	var drop := 0.2
	for it in range(6):
		var he := _min_terrain_line(face, px, pz, yaw, door_x - 1.15, door_x + 1.15, edge + run)
		if is_nan(he):
			he = base_y - 0.2
		drop = clampf(base_y - he, 0.03, 1.5)
		run = clampf(0.65 + drop / 0.17, 0.95, 4.2)
	var he2 := _min_terrain_line(face, px, pz, yaw, door_x - 1.15, door_x + 1.15, edge + run)
	if not is_nan(he2):
		drop = clampf(base_y - he2, 0.03, 1.5)
	var approach_dist := run + 1.05
	var approach_h := _sample(face, _local_to_world(px, 0.0, pz, yaw, door_x, 0.0, edge + approach_dist).x, _local_to_world(px, 0.0, pz, yaw, door_x, 0.0, edge + approach_dist).z)
	if not is_nan(approach_h) and approach_h > base_y + 0.6:
		# Terrain rises steeply right in front of the terrace; push the QA approach point out
		# until it is on walkable ground (the player still walks over the apron / terrain).
		for extra in [0.6, 1.2, 1.8, 2.4]:
			var ax := _local_to_world(px, 0.0, pz, yaw, door_x, 0.0, edge + approach_dist + extra)
			var ah := _sample(face, ax.x, ax.z)
			if not is_nan(ah):
				approach_dist += extra
				break
	var approach_xz := _local_to_world(px, 0.0, pz, yaw, door_x, 0.0, edge + approach_dist)

	# --- Instantiate the imported GLB -------------------------------------------------------
	var inst := _instantiate_glb(glb_path)
	if inst == null:
		_failed.append(rel)
		return false
	var root := Node3D.new()
	root.name = "Enterable_%s" % id
	root.position = Vector3(px, base_y, pz)
	root.rotation.y = yaw
	root.set_meta("enterable_id", id)
	inst.name = "Model"
	root.add_child(inst)
	add_child(root)

	var mesh_nodes := {}
	_collect_meshes(inst, mesh_nodes)
	var tris := 0
	var coll_tris := 0

	# --- Static collision: Structure + Roof + Furniture + Decor (real trimesh, not an AABB) --
	var static_bodies := 0
	for nm in STATIC_NODES:
		if not mesh_nodes.has(nm):
			_missing_nodes.append("%s/%s" % [id, nm])
			continue
		var mi_v: Variant = mesh_nodes[nm]
		if not (mi_v is MeshInstance3D):
			_missing_nodes.append("%s/%s(not mesh)" % [id, nm])
			continue
		var mi: MeshInstance3D = mi_v
		var mesh: Mesh = mi.mesh
		if mesh == null:
			_missing_nodes.append("%s/%s(no mesh)" % [id, nm])
			continue
		tris += _mesh_tri_count(mesh)
		var shape: ConcavePolygonShape3D = mesh.create_trimesh_shape()
		if shape == null:
			_missing_nodes.append("%s/%s(no shape)" % [id, nm])
			continue
		shape.backface_collision = true
		coll_tris += int(shape.get_faces().size() / 3)
		var body := StaticBody3D.new()
		body.name = "Collision_%s" % nm
		body.collision_layer = BUILDING_LAYER
		body.collision_mask = 0
		body.set_meta("enterable_id", id)
		body.set_meta("enterable_part", nm)
		var cs := CollisionShape3D.new()
		cs.name = "Shape"
		cs.shape = shape
		body.add_child(cs)
		mi.add_child(body)
		static_bodies += 1

	# --- Foundation: stone terrace slab + block collision under the whole footprint ----------
	var foundation := _build_foundation(root, meta, base_y, tmin, yaw, tx0, tx1, tz0, tz1, edge, door_x, run, drop)
	coll_tris += 2
	_props_ok = _props_ok and bool(foundation.get("ok", false))

	# --- Doors: hinge-origin MeshInstance3D with script + own collider ------------------------
	var dmeta := {}
	var dv: Variant = entry.get("doors", [])
	if typeof(dv) == TYPE_ARRAY:
		for dd in dv:
			if typeof(dd) == TYPE_DICTIONARY:
				dmeta[str((dd as Dictionary).get("node", ""))] = dd
	var door_labels: Dictionary = meta.door_labels
	var door_rooms: Dictionary = meta.door_rooms
	var p_doors := {}
	for nm2 in mesh_nodes.keys():
		if not str(nm2).begins_with("Door_"):
			continue
		var dv2: Variant = mesh_nodes[nm2]
		if not (dv2 is MeshInstance3D):
			continue
		var d: Variant = dv2
		var dd2: Dictionary = dmeta.get(str(nm2), {})
		if dd2.is_empty():
			_missing_nodes.append("%s/%s(no manifest door)" % [id, str(nm2)])
			continue
		# Attach the hinge/door script first so its public fields exist before we populate them.
		d.set_script(DoorScript)
		d.building_id = aid
		d.building_name = bname
		d.placement_id = id
		d.door_node = str(nm2)
		d.door_label = str(door_labels.get(str(nm2), DEFAULT_DOOR_LABELS.get(str(nm2), str(nm2).replace("Door_", "").replace("_", " ").to_lower())))
		d.room_label = str(door_rooms.get(str(nm2), ""))
		d.swing_seconds = float(meta.layout.get("swing_seconds", swing_s))
		d.open_threshold = threshold
		# thin leaf collider only for this Door_* node; excluded from the static set above.
		var dmi: MeshInstance3D = d
		var dbody := StaticBody3D.new()
		dbody.name = "DoorCollision"
		dbody.collision_layer = BUILDING_LAYER
		dbody.collision_mask = 0
		dbody.set_meta("enterable_id", id)
		dbody.set_meta("enterable_part", str(nm2))
		dbody.set_meta("tetra_door", d)
		var dcs := CollisionShape3D.new()
		dcs.name = "DoorLeafShape"
		var dshape: ConcavePolygonShape3D = dmi.mesh.create_trimesh_shape()
		dshape.backface_collision = true
		dcs.shape = dshape
		dbody.add_child(dcs)
		dmi.add_child(dbody)
		d.configure(dd2, dbody, dcs)
		d.opened.connect(_on_door_opened)
		d.closed.connect(_on_door_closed)
		d.collision_changed.connect(_on_door_collision_changed)
		d.settled.connect(_on_door_settled)
		doors.append(d)
		p_doors[str(nm2)] = d
		_door_count += 1
		tris += _mesh_tri_count(dmi.mesh)

	# --- Interior lights + porch lantern ------------------------------------------------------
	var lights_v: Variant = meta.layout.get("lights", [])
	var lights_added := 0
	if typeof(lights_v) == TYPE_ARRAY:
		for lv in lights_v:
			if typeof(lv) != TYPE_DICTIONARY:
				continue
			var ld: Dictionary = lv
			var col := _color_from(ld.get("color", []), Color(1.0, 0.80, 0.56))
			var light := OmniLight3D.new()
			light.name = "InteriorLight_%d" % lights_added
			light.position = Vector3(float(ld.get("x", 0.0)), float(ld.get("y", 2.3)), float(ld.get("z", 0.0)))
			light.light_color = col
			light.light_energy = float(ld.get("energy", 1.2))
			light.omni_range = float(ld.get("range", 6.0))
			light.omni_attenuation = 1.15
			light.light_specular = 0.25
			light.shadow_enabled = bool(ld.get("shadow", false))
			if light.shadow_enabled:
				# Dual-paraboloid shadows keep the interior light from leaking through the
				# walls/roof onto the facade and give the furniture contact shadows.
				light.omni_shadow_mode = OmniLight3D.SHADOW_DUAL_PARABOLOID
				light.shadow_bias = 0.06
				light.shadow_normal_bias = 1.4
				light.shadow_blur = 1.6
			light.visible = true
			root.add_child(light)
			lights_added += 1
			if bool(ld.get("porch", false)):
				root.set_meta("has_porch_light", true)
	if not bool(root.get_meta("has_porch_light", false)):
		# small warm porch lantern by the front door, derived from the door hinge
		var pdoor: Variant = p_doors.get("Door_Front", null)
		if pdoor != null:
			var p_light := OmniLight3D.new()
			p_light.name = "PorchLantern"
			var hinge_l: Vector3 = pdoor.hinge_local
			p_light.position = Vector3(hinge_l.x - 0.55, 2.12, hinge_l.z + 0.62)
			p_light.light_color = Color(1.0, 0.85, 0.64)
			p_light.light_energy = float(meta.layout.get("porch_light_energy", 0.62))
			p_light.omni_range = 4.6
			p_light.omni_attenuation = 1.35
			p_light.light_specular = 0.25
			p_light.shadow_enabled = false
			root.add_child(p_light)
			lights_added += 1
	_interior_lights += lights_added

	# --- Waypoints + QA anchors (building-local, from the manifest clearance block) -----------
	var wps := {}
	var cl: Dictionary = entry.get("clearance", {}) if typeof(entry.get("clearance", {})) == TYPE_DICTIONARY else {}
	var wv: Variant = cl.get("waypoints", [])
	if typeof(wv) == TYPE_ARRAY:
		for w in wv:
			if typeof(w) == TYPE_DICTIONARY:
				var wd: Dictionary = w
				wps[str(wd.get("name", ""))] = Vector2(float(wd.get("x", 0.0)), float(wd.get("z", 0.0)))
	var hinge_z := bmax.z
	var front_door: Variant = p_doors.get("Door_Front", null)
	if front_door != null:
		hinge_z = front_door.hinge_local.z
	var inside_local := Vector2(door_x, hinge_z - 0.72)
	var porch_local := Vector2(door_x, edge - 0.35)
	var viewpoint_local := Vector2(door_x, hinge_z + 3.2)

	var pl := {
		"id": id,
		"asset_id": aid,
		"name": bname,
		"face": face,
		"x": px,
		"z": pz,
		"yaw_deg": float(meta.yaw_deg),
		"yaw": yaw,
		"base_y": base_y,
		"terrain_min": tmin,
		"terrain_max": tmax,
		"relief": tmax - tmin,
		"root": root,
		"doors": p_doors,
		"manifest": entry,
		"layout": meta.layout,
		"bounds_min": bmin,
		"bounds_max": bmax,
		"terrace_local": {"x0": tx0, "x1": tx1, "z0": tz0, "z1": tz1},
		"terrace_z1": tz1,
		"door_x": door_x,
		"apron": {"run": run, "drop": drop, "width": APRON_WIDTH, "edge_z": edge},
		"approach_local": Vector2(door_x, edge + approach_dist),
		"approach_world": Vector2(approach_xz.x, approach_xz.z),
		"approach_terrain_y": approach_h,
		"porch_local": porch_local,
		"inside_local": inside_local,
		"viewpoint_local": viewpoint_local,
		"waypoints": wps,
		"tris": tris,
		"static_bodies": static_bodies,
		"static_collision_tris": coll_tris,
		"lights": lights_added,
	}
	placements.append(pl)
	_placed += 1
	_tris += tris
	_collision_tris += coll_tris
	return true


func _build_foundation(root: Node3D, meta: Dictionary, base_y: float, tmin: float, yaw: float, tx0: float, tx1: float, tz0: float, tz1: float, edge: float, door_x: float, run: float, drop: float) -> Dictionary:
	## Stone terrace slab (top at local y = 0, i.e. base_y in the world) + a sloped stone entry
	## apron in front of the door. Both are visual meshes with matching box colliders; they
	## fill the gap under the walls on the downhill side and let the capsule walk from the
	## terrain up to the kit's own entry ramp without a step.
	if _stone_mat == null:
		_stone_mat = _make_stone_material()
	var result := {"ok": true}

	# --- Terrace slab ---
	var slab_h := (base_y - tmin) + 0.75
	var slab_w := tx1 - tx0
	var slab_d := tz1 - tz0
	var slab_x := (tx0 + tx1) * 0.5
	var slab_z := (tz0 + tz1) * 0.5
	var slab_y := -slab_h * 0.5
	var slab := MeshInstance3D.new()
	slab.name = "TerraceSlab"
	var slab_mesh := BoxMesh.new()
	slab_mesh.size = Vector3(slab_w, slab_h, slab_d)
	slab.mesh = slab_mesh
	slab.material_override = _stone_mat
	slab.position = Vector3(slab_x, slab_y, slab_z)
	slab.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	root.add_child(slab)
	var slab_body := StaticBody3D.new()
	slab_body.name = "FoundationCollision"
	slab_body.collision_layer = BUILDING_LAYER
	slab_body.collision_mask = 0
	slab_body.position = slab.position
	slab_body.set_meta("enterable_part", "Terrace")
	var slab_shape := CollisionShape3D.new()
	slab_shape.name = "Shape"
	var slab_box := BoxShape3D.new()
	slab_box.size = Vector3(slab_w, slab_h, slab_d)
	slab_shape.shape = slab_box
	slab_body.add_child(slab_shape)
	root.add_child(slab_body)

	# --- Entry apron (sloped stone ramp) ---
	var angle := atan2(drop, run)
	var length := sqrt(run * run + drop * drop)
	var apron := MeshInstance3D.new()
	apron.name = "EntryApron"
	var apron_mesh := BoxMesh.new()
	apron_mesh.size = Vector3(APRON_WIDTH, APRON_THICKNESS, length)
	apron.mesh = apron_mesh
	apron.material_override = _stone_mat
	apron.position = Vector3(
		door_x,
		-drop * 0.5 - APRON_THICKNESS * 0.5 * cos(angle),
		edge + run * 0.5 - APRON_THICKNESS * 0.5 * sin(angle)
	)
	apron.rotation.x = angle
	apron.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	root.add_child(apron)
	var apron_body := StaticBody3D.new()
	apron_body.name = "ApronCollision"
	apron_body.collision_layer = BUILDING_LAYER
	apron_body.collision_mask = 0
	apron_body.position = apron.position
	apron_body.rotation.x = angle
	apron_body.set_meta("enterable_part", "EntryApron")
	var apron_shape := CollisionShape3D.new()
	apron_shape.name = "Shape"
	var apron_box := BoxShape3D.new()
	apron_box.size = Vector3(APRON_WIDTH, APRON_THICKNESS, length)
	apron_shape.shape = apron_box
	apron_body.add_child(apron_shape)
	root.add_child(apron_body)

	result["slab"] = slab
	result["apron"] = apron
	return result


func _make_stone_material() -> StandardMaterial3D:
	if _stone_tex == null:
		var candidates := [
			MODEL_BASE + "models/walkin-cottage_stone_base.jpg",
			MODEL_BASE + "models/walkin-tenement_stone_base.jpg",
		]
		for p in candidates:
			if ResourceLoader.exists(p):
				var res: Variant = load(p)
				if res is Texture2D:
					_stone_tex = res
					break
	var m := StandardMaterial3D.new()
	m.resource_name = "TetraFoundationStone"
	m.albedo_color = Color(0.84, 0.82, 0.78)
	m.roughness = 0.94
	m.metallic = 0.0
	m.metallic_specular = 0.25
	if _stone_tex != null:
		m.albedo_texture = _stone_tex
		m.uv1_triplanar = true
		m.uv1_world_triplanar = true
		m.uv1_scale = Vector3(0.32, 0.32, 0.32)
		m.texture_filter = BaseMaterial3D.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS_ANISOTROPIC
	return m


func _color_from(v: Variant, fallback: Color) -> Color:
	if typeof(v) == TYPE_ARRAY and (v as Array).size() >= 3:
		var a: Array = v
		return Color(float(a[0]), float(a[1]), float(a[2]), 1.0)
	return fallback


func _collect_meshes(node: Node, out: Dictionary) -> void:
	for c in node.get_children():
		if c is MeshInstance3D:
			out[str(c.name)] = c
		_collect_meshes(c, out)


func _mesh_tri_count(mesh: Mesh) -> int:
	var total := 0
	for s in range(mesh.get_surface_count()):
		var arr := mesh.surface_get_arrays(s)
		var idx_v: Variant = arr[Mesh.ARRAY_INDEX]
		if idx_v != null and typeof(idx_v) == TYPE_PACKED_INT32_ARRAY:
			total += (idx_v as PackedInt32Array).size() / 3
		else:
			var vv: Variant = arr[Mesh.ARRAY_VERTEX]
			if vv != null and typeof(vv) == TYPE_PACKED_VECTOR3_ARRAY:
				total += (vv as PackedVector3Array).size() / 3
	return total


func _sample(face: String, wx: float, wz: float) -> float:
	if _world == null:
		return NAN
	return _world.sample_height(face, wx, wz)


func _min_terrain_line(face: String, px: float, pz: float, yaw: float, lx0: float, lx1: float, lz: float) -> float:
	var mn := INF
	var n := 8
	for i in range(n + 1):
		var lx := lerpf(lx0, lx1, float(i) / float(n))
		var wp := _local_to_world(px, 0.0, pz, yaw, lx, 0.0, lz)
		var h := _sample(face, wp.x, wp.z)
		if is_nan(h):
			return NAN
		mn = minf(mn, h)
	return mn


func _instantiate_glb(glb_path: String) -> Node3D:
	if _glb_cache.has(glb_path):
		var cached: Variant = _glb_cache[glb_path]
		if cached is PackedScene:
			var n0: Node = (cached as PackedScene).instantiate()
			if n0 is Node3D:
				return n0 as Node3D
			if n0 != null:
				n0.queue_free()
			return null
	if ResourceLoader.exists(glb_path):
		var res: Variant = load(glb_path)
		if res is PackedScene:
			_glb_cache[glb_path] = res
			var n: Node = (res as PackedScene).instantiate()
			if n is Node3D:
				return n as Node3D
			if n != null:
				n.queue_free()
			return null
	# Runtime glTF fallback (e.g. before `--import`).
	var fs_path := ProjectSettings.globalize_path(glb_path) if glb_path.begins_with("res://") else glb_path
	if not FileAccess.file_exists(fs_path):
		return null
	var doc := GLTFDocument.new()
	var state := GLTFState.new()
	if doc.append_from_file(fs_path, state) != OK:
		return null
	var scene: Variant = doc.generate_scene(state)
	if scene is Node3D:
		return scene as Node3D
	if scene != null:
		(scene as Node).queue_free()
	return null


# ---------------------------------------------------------------------------
# Door event log wording
# ---------------------------------------------------------------------------

func _on_door_opened(d) -> void:
	event.emit("Door: %s / %s → OPEN (hinge %.0f° → %.0f°, swing %.0f°, %.2fs, translation fixed)" % [d.building_name, d.door_node, d.hinge_yaw_deg, d.hinge_yaw_deg + d.open_angle_deg, absf(d.open_angle_deg), d.swing_seconds])


func _on_door_closed(d) -> void:
	event.emit("Door: %s / %s → CLOSE (%.0f° → %.0f°, collider re-enabled below %.0f%% swing)" % [d.building_name, d.door_node, d.hinge_yaw_deg + d.open_angle_deg, d.hinge_yaw_deg, d.open_threshold * 100.0])


func _on_door_collision_changed(d, enabled_now: bool) -> void:
	event.emit("Door collision: %s / %s → %s at swing %.0f%% (yaw %.1f° / closed %.1f° / open %.1f°)" % [d.building_name, d.door_node, "ENABLED" if enabled_now else "DISABLED", d.progress * 100.0, rad_to_deg(d.rotation.y), d.hinge_yaw_deg, d.hinge_yaw_deg + d.open_angle_deg])


func _on_door_settled(d) -> void:
	event.emit("Door settled: %s / %s — state=%s progress=%.2f yaw=%.1f° translation=(%.2f, %.2f, %.2f) collider=%s toggles=%d" % [d.building_name, d.door_node, "open" if d.is_open else "closed", d.progress, rad_to_deg(d.rotation.y), d.position.x, d.position.y, d.position.z, "on" if d.is_collider_enabled() else "off", d.toggles])


# ---------------------------------------------------------------------------
# Interaction targeting (F)
# ---------------------------------------------------------------------------

func reset_target() -> void:
	current_target = null
	current_target_distance = 0.0
	current_target_source = ""


func update_interaction(camera_pos: Vector3, cam_fwd: Vector3, space_state: PhysicsDirectSpaceState3D, exclude_rids: Array) -> Dictionary:
	## Target selection: (1) camera ray against layer 2 — hitting a Door_* leaf wins; else
	## (2) nearest door whose clear-opening centre is inside the use range and roughly in front
	## of the camera, with a line-of-sight ray that accepts the door leaf itself. Works from
	## outside and inside, and for the door on either side while it is open.
	current_target = null
	current_target_distance = 0.0
	current_target_source = ""
	if space_state == null or doors.is_empty():
		return get_prompt()
	var fwd := cam_fwd.normalized()
	# (1) camera ray
	var q := PhysicsRayQueryParameters3D.create(camera_pos, camera_pos + fwd * RAY_RANGE, BUILDING_LAYER, exclude_rids)
	q.collide_with_areas = false
	q.collide_with_bodies = true
	var hit: Dictionary = space_state.intersect_ray(q)
	if not hit.is_empty():
		var col: Variant = hit.get("collider")
		if col is StaticBody3D and (col as StaticBody3D).has_meta("tetra_door"):
			var dv: Variant = (col as StaticBody3D).get_meta("tetra_door")
			if is_instance_valid(dv):
				current_target = dv
				current_target_distance = camera_pos.distance_to((hit.get("position", camera_pos) as Vector3))
				current_target_source = "ray"
	var best: Variant = null
	var best_score := INF
	var best_dist := 0.0
	for d_v in doors:
		if not is_instance_valid(d_v):
			continue
		var d: Variant = d_v
		var centre: Vector3 = d.get_door_centre_world()
		var to := centre - camera_pos
		var dist := to.length()
		if dist > USE_RANGE:
			continue
		var dot := to.normalized().dot(fwd)
		if dist > NEAR_FACE_RANGE and dot < 0.60:
			continue
		if dist <= NEAR_FACE_RANGE and dot < 0.10:
			continue
		# line of sight to the clear-opening centre (accept the door's own leaf, empty, or
		# nothing before the centre). The ray ends at the centre so geometry beyond it
		# (interior walls/furniture when the leaf is open) cannot block the prompt.
		var q2 := PhysicsRayQueryParameters3D.create(camera_pos, centre, BUILDING_LAYER, exclude_rids)
		var h2: Dictionary = space_state.intersect_ray(q2)
		if not h2.is_empty():
			var c2: Variant = h2.get("collider")
			if c2 != d.collider:
				continue
		var score := dist + (1.0 - dot) * 2.5
		if score < best_score:
			best_score = score
			best = d
			best_dist = dist
	if current_target == null and best != null:
		current_target = best
		current_target_distance = best_dist
		current_target_source = "nearest"
	elif current_target != null and best == current_target:
		current_target_source = "ray+nearest"
	return get_prompt()


func get_prompt() -> Dictionary:
	if current_target == null or not is_instance_valid(current_target):
		return {"show": false}
	var d: Variant = current_target
	return {
		"show": true,
		"action": d.prompt_action(),
		"detail": d.prompt_detail(),
		"door": d.door_node,
		"building": d.building_name,
		"placement": d.placement_id,
		"open": d.is_open,
		"progress": d.progress,
		"collider": d.is_collider_enabled(),
		"distance": current_target_distance,
		"source": current_target_source,
	}


func prompt_line() -> String:
	## Human/QA readable single line, e.g. "F — Open front door · Willow Cottage · Living & Kitchen".
	var p := get_prompt()
	if not bool(p.get("show", false)):
		return ""
	return "F — %s · %s" % [str(p.action), str(p.detail)]


# ---------------------------------------------------------------------------
# Queries used by QA automation
# ---------------------------------------------------------------------------

func get_placement(arg: String) -> Dictionary:
	## Resolve a placement by id, asset id, kit name or a loose suffix (e.g. "tavern").
	var needle := arg.strip_edges().to_lower()
	if needle == "":
		return {}
	for pl in placements:
		if str(pl.id).to_lower() == needle or str(pl.asset_id).to_lower() == needle or str(pl.name).to_lower() == needle:
			return pl
	for pl in placements:
		if str(pl.asset_id).to_lower().ends_with(needle) or str(pl.asset_id).to_lower().find(needle) >= 0:
			return pl
	return {}


func get_meta_approach(arg: String) -> Dictionary:
	## Pre-build QA spawn/look estimate for `--auto-enter=<arg>`: 2.3 m outside the terrace
	## front edge, centred on the front-door opening, plus the door-front look target.
	var needle := arg.strip_edges().to_lower()
	if needle == "":
		return {}
	for m in placements_meta:
		if _meta_matches(m, needle):
			var entry: Dictionary = m.manifest
			var ent: Dictionary = entry.get("entrance", {}) if typeof(entry.get("entrance", {})) == TYPE_DICTIONARY else {}
			var door_x := (float(ent.get("opening_from", -0.6)) + float(ent.get("opening_to", 0.6))) * 0.5
			var yaw := deg_to_rad(float(m.yaw_deg))
			var edge := float(m.bmax.z) + TERRACE_MARGIN
			var sp := _local_to_world(float(m.x), 0.0, float(m.z), yaw, door_x, 0.0, edge + 4.2)
			var lk := _local_to_world(float(m.x), 0.0, float(m.z), yaw, door_x, 0.0, float(m.bmax.z))
			return {"spawn": Vector2(sp.x, sp.z), "look": Vector2(lk.x, lk.z), "id": str(m.id)}
	return {}


func _meta_matches(m: Dictionary, needle: String) -> bool:
	var id := str(m.id).to_lower()
	var aid := str(m.asset_id).to_lower()
	var nm := str(m.name).to_lower()
	if id == needle or aid == needle or nm == needle:
		return true
	return aid.ends_with(needle) or aid.find(needle) >= 0


func get_door(placement: Dictionary, node_name: String = "Door_Front") -> Variant:
	if placement.is_empty():
		return null
	var ds: Dictionary = placement.get("doors", {})
	if ds.has(node_name):
		return ds[node_name]
	return null


func placement_local_to_world(pl: Dictionary, lx: float, ly: float, lz: float) -> Vector3:
	return _local_to_world(float(pl.x), float(pl.base_y), float(pl.z), float(pl.yaw), lx, ly, lz)


func world_to_local(pl: Dictionary, world: Vector3) -> Vector3:
	## World → building-local coordinates (for "is the player inside the footprint?" checks).
	var root_v: Variant = pl.get("root", null)
	if root_v is Node3D and (root_v as Node3D).is_inside_tree():
		return (root_v as Node3D).to_local(world)
	return world - Vector3(float(pl.x), float(pl.get("base_y", 0.0)), float(pl.z))


func waypoint_world(pl: Dictionary, wp_name: String) -> Vector3:
	var wps: Dictionary = pl.get("waypoints", {})
	if not wps.has(wp_name):
		return Vector3(NAN, NAN, NAN)
	var w: Vector2 = wps[wp_name]
	return placement_local_to_world(pl, w.x, 0.0, w.y)


func get_info() -> Dictionary:
	var buildings: Array = []
	for pl in placements:
		var door_infos: Array = []
		var ds: Dictionary = pl.get("doors", {})
		for dn in ds.keys():
			var d: Variant = ds[dn]
			door_infos.append({
				"node": str(dn),
				"label": d.door_label,
				"room": d.room_label,
				"is_open": d.is_open,
				"progress": d.progress,
				"toggles": d.toggles,
				"collider_enabled": d.is_collider_enabled(),
			})
		buildings.append({
			"id": pl.id,
			"asset_id": pl.asset_id,
			"name": pl.name,
			"x": pl.x,
			"z": pl.z,
			"yaw_deg": pl.yaw_deg,
			"base_y": pl.base_y,
			"terrain_min": pl.terrain_min,
			"terrain_max": pl.terrain_max,
			"relief": pl.relief,
			"tris": pl.tris,
			"static_bodies": pl.static_bodies,
			"static_collision_tris": pl.static_collision_tris,
			"lights": pl.lights,
			"apron": pl.apron,
			"doors": door_infos,
			"rooms": _room_names(pl.manifest),
		})
	return {
		"available": _built,
		"prepared": _prepared,
		"enabled": enabled,
		"reason": _reason,
		"assets": manifest_index.size(),
		"placements": placements_meta.size(),
		"placed": _placed,
		"triangles": _tris,
		"collision_triangles": _collision_tris,
		"doors": doors.size(),
		"interior_lights": _interior_lights,
		"missing_assets": _missing_assets.duplicate(),
		"failed_files": _failed.duplicate(),
		"no_terrain": _no_terrain.duplicate(),
		"missing_nodes": _missing_nodes.duplicate(),
		"buildings": buildings,
	}


func reset() -> void:
	for c in get_children():
		c.queue_free()
	doors = []
	placements = []
	placements_meta = []
	current_target = null
	_built = false
	_prepared = false
	_reason = ""


func _room_names(entry: Dictionary) -> Array:
	var out: Array = []
	var rv: Variant = entry.get("rooms", [])
	if typeof(rv) == TYPE_ARRAY:
		for r in rv:
			if typeof(r) == TYPE_DICTIONARY:
				var nm := str((r as Dictionary).get("name", ""))
				if nm != "":
					out.append(nm)
	return out


func nearest_door_xz(feet_x: float, feet_z: float) -> Vector2:
	## XZ of the nearest door's clear-opening centre (for the HUD "nearest door" hint).
	var best := Vector2(INF, INF)
	var best_d := INF
	for d_v in doors:
		if not is_instance_valid(d_v):
			continue
		var c: Vector3 = d_v.get_door_centre_world()
		var dd := Vector2(c.x - feet_x, c.z - feet_z).length_squared()
		if dd < best_d:
			best_d = dd
			best = Vector2(c.x, c.z)
	return best
