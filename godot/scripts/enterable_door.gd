extends MeshInstance3D
## One hinged Door_* leaf from the Tetra Walk-In Kit (enterables GLBs).
##
## The exported GLB has the leaf ajar at `rest_yaw_deg`. This script attaches to the
## imported MeshInstance3D, records the hinge origin, then starts CLOSED directly
## (`rotation.y = hinge_yaw_deg`). Opening animates `rotation.y` from
## `hinge_yaw_deg` to `hinge_yaw_deg + open_angle_deg`; `position` (the hinge translation)
## is never touched. The leaf carries its own thin layer-2 StaticBody3D (trimesh from the
## leaf mesh) while it is closed enough to block the 0.7 m player capsule; once the swing
## reaches `open_threshold` (50 % by default, ~42-43 deg) the collider is disabled, and it
## is re-enabled while the leaf swings back below the threshold.
##
## Purely local: no server replication. Signals: `opened`, `closed`, `collision_changed`,
## `settled`, `toggled`.

signal opened(door: MeshInstance3D)
signal closed(door: MeshInstance3D)
signal collision_changed(door: MeshInstance3D, enabled: bool)
signal settled(door: MeshInstance3D)
signal toggled(door: MeshInstance3D)

var building_id: String = ""
var building_name: String = ""
var placement_id: String = ""
var door_node: String = ""
var door_label: String = "front door"
var room_label: String = ""
var hinge_yaw_deg: float = 0.0
var open_angle_deg: float = 84.0
var rest_yaw_deg: float = 24.0
var swing_seconds: float = 0.36
var open_threshold: float = 0.5
var clear_width_m: float = 1.24
var leaf_width_m: float = 1.2
var hinge_local: Vector3 = Vector3.ZERO
var clear_span_local: Vector2 = Vector2(-0.6, 0.6)

## Public state (read by the HUD prompt, QA automation and logs).
var is_open: bool = false
var progress: float = 0.0
var toggles: int = 0

var collider: StaticBody3D
var collider_shape: CollisionShape3D
var _closed_rotation_y: float = 0.0
var _open_rotation_y: float = 0.0
var _from: float = 0.0
var _to: float = 0.0
var _t: float = 1.0
var _collision_on: bool = true
var _initialized: bool = false


func configure(meta: Dictionary, body: StaticBody3D, shape: CollisionShape3D) -> void:
	## `meta` is the manifest `doors[]` entry for this node. Called once by enterables.gd.
	collider = body
	collider_shape = shape
	hinge_local = position
	hinge_yaw_deg = float(meta.get("hinge_yaw_deg", 0.0))
	open_angle_deg = float(meta.get("open_angle_deg", 84.0))
	rest_yaw_deg = float(meta.get("rest_yaw_deg", hinge_yaw_deg))
	leaf_width_m = float(meta.get("width_m", 1.2))
	var co_v: Variant = meta.get("clear_opening_m", {})
	var co: Dictionary = co_v if typeof(co_v) == TYPE_DICTIONARY else {}
	clear_width_m = float(co.get("width", leaf_width_m))
	clear_span_local = Vector2(float(co.get("from", -leaf_width_m * 0.5)), float(co.get("to", leaf_width_m * 0.5)))
	_closed_rotation_y = deg_to_rad(hinge_yaw_deg)
	_open_rotation_y = deg_to_rad(hinge_yaw_deg + open_angle_deg)
	# Start CLOSED directly (the exported ajar rest pose is only the glTF rest state).
	is_open = false
	progress = 0.0
	toggles = 0
	_from = 0.0
	_to = 0.0
	_t = 1.0
	rotation = Vector3(0.0, _closed_rotation_y, 0.0)
	position = hinge_local
	_collision_on = true
	_apply_collider(true)
	_initialized = true
	set_process(true)


func _process(delta: float) -> void:
	if _t >= 1.0:
		return
	_t = minf(_t + delta / maxf(swing_seconds, 0.05), 1.0)
	var e: float = smoothstep(0.0, 1.0, _t)
	progress = lerpf(_from, _to, e)
	rotation = Vector3(0.0, lerpf(_closed_rotation_y, _open_rotation_y, progress), 0.0)
	position = hinge_local
	_apply_collider(false)
	if _t >= 1.0:
		settled.emit(self)


func toggle() -> void:
	set_open(not is_open)


func set_open(open: bool, instant: bool = false) -> void:
	## Animate between hinge_yaw_deg (closed) and hinge_yaw_deg + open_angle_deg (open).
	## `translation` stays at `hinge_local` throughout.
	if not _initialized:
		return
	if is_open == open and _t >= 1.0 and not instant:
		return
	var was_open := is_open
	is_open = open
	toggles += 1
	_to = 1.0 if open else 0.0
	if instant:
		_from = _to
		_t = 1.0
		progress = _to
		rotation = Vector3(0.0, lerpf(_closed_rotation_y, _open_rotation_y, progress), 0.0)
		position = hinge_local
		_apply_collider(false)
		settled.emit(self)
	else:
		_from = progress
		_t = 0.0
		set_process(true)
	if open and not was_open:
		opened.emit(self)
	elif not open and was_open:
		closed.emit(self)
	toggled.emit(self)


func is_animating() -> bool:
	return _t < 1.0


func is_fully_open() -> bool:
	return is_open and _t >= 1.0 and progress >= 0.999


func is_fully_closed() -> bool:
	return (not is_open) and _t >= 1.0 and progress <= 0.001


func is_collider_enabled() -> bool:
	return _collision_on


func _apply_collider(force: bool) -> void:
	## Collision is on while the leaf is closed enough to narrow the opening below what a
	## 0.70 m capsule can pass: progress < open_threshold. At 50 % of an 84-86 deg swing the
	## leaf is ~42-43 deg inward and a 0.35 m radius capsule clears both leaf and jamb.
	var should := progress < open_threshold
	if not force and should == _collision_on:
		return
	_collision_on = should
	if collider != null:
		collider.collision_layer = 2 if should else 0
		collider.collision_mask = 0
	if collider_shape != null:
		collider_shape.disabled = not should
	if not force:
		collision_changed.emit(self, should)


func _exit_tree() -> void:
	pass


## World-space centre of the clear opening at handle height (1.10 m above the hinge).
func get_door_centre_world() -> Vector3:
	return get_use_point_world(Vector3(0.0, 1.10, 0.0))


func get_hinge_world() -> Vector3:
	var root_v: Variant = get_parent()
	var local := hinge_local
	if root_v is Node3D and (root_v as Node3D).is_inside_tree():
		return (root_v as Node3D).global_transform * local
	return local


## Transform a point given in the door's CLOSED-space building coordinates to world.
## `offset` is relative to the clear-opening centre at wall mid-plane / hinge height; note
## manifest `clear_opening_m.from/to` are ABSOLUTE building-local X coordinates (the opening
## is not necessarily centred on the hinge: e.g. the workshop hinge sits at x=-2.63 and the
## opening spans -2.65..-1.4, so its centre is -2.025, i.e. 0.605 m from the hinge).
func get_use_point_world(offset: Vector3) -> Vector3:
	var centre_x := (clear_span_local.x + clear_span_local.y) * 0.5
	var local := Vector3(centre_x + offset.x, hinge_local.y + offset.y, hinge_local.z + offset.z)
	var root: Node3D = get_parent() as Node3D
	if root != null and root.is_inside_tree():
		return root.global_transform * local
	return local


func get_leaf_world_centre() -> Vector3:
	## Centre of the actual leaf (used for the camera ray when the door is closed/ajar).
	var local := hinge_local + Vector3(cos(rotation.y), 0.0, -sin(rotation.y)) * (leaf_width_m * 0.5) + Vector3(0.0, 1.10, 0.0)
	var root: Node3D = get_parent() as Node3D
	if root != null and root.is_inside_tree():
		return root.global_transform * local
	return local


func prompt_action() -> String:
	return "Close %s" % door_label if is_open else "Open %s" % door_label


func prompt_detail() -> String:
	if room_label != "":
		return "%s  ·  %s" % [building_name, room_label]
	return building_name
