extends CharacterBody3D
## First-person character controller.
## Local movement is simulated in Godot physics and reported to the Rust server in the
## legacy Move message (~10 Hz from main.gd). Rust remains authoritative for the session,
## characters and snapshots; this controller only presents/steers the local capsule.
##
## World convention (shared with Rust): x/z are the ground plane, y is up, and a yaw of 0
## faces -Z. Forward = (-sin(yaw), 0, -cos(yaw)) which matches the Bevy camera.

const CAPSULE_RADIUS := 0.35
const CAPSULE_HEIGHT := 1.8
const HALF_HEIGHT := CAPSULE_HEIGHT * 0.5
## The server's WorldPos.y is 0.96 m above the feet (mid-body), like the Bevy client.
const FEET_OFFSET := 0.96
const EYE_HEIGHT := 1.66
const EYE_LOCAL_Y := EYE_HEIGHT - HALF_HEIGHT

const WALK_SPEED := 5.1
const SPRINT_SPEED := 8.6
const JUMP_VELOCITY := 6.0
const GRAVITY := 18.0
const GROUND_ACCEL := 44.0
const AIR_ACCEL := 11.0
const MOUSE_SENSITIVITY := 0.0022

const ACTIONS := {
	"tetra_forward": [KEY_W, KEY_UP],
	"tetra_back": [KEY_S, KEY_DOWN],
	"tetra_left": [KEY_A, KEY_LEFT],
	"tetra_right": [KEY_D, KEY_RIGHT],
	"tetra_sprint": [KEY_SHIFT],
	"tetra_jump": [KEY_SPACE],
	# F — interact with the door the camera is looking at / nearest door within reach.
	# Handled by main.gd (polled each frame so it also works in --screenshot runs and from
	# QA automation that presses the same InputMap action).
	"tetra_interact": [KEY_F],
}

var yaw: float = 0.0
var pitch: float = 0.0
var face: String = "Innangaard"
var active: bool = false
var captured: bool = false
var mouse_sensitivity: float = MOUSE_SENSITIVITY

var _head: Node3D
var _camera: Camera3D
var _coyote: float = 0.0
var _jump_buffer: float = 0.0
var _bob_time: float = 0.0
var _spawn_feet: Vector3 = Vector3.ZERO
var _spawn_yaw: float = 0.0


func _ready() -> void:
	_register_actions()
	name = "Player"
	collision_layer = 4
	collision_mask = 1 | 2
	floor_max_angle = deg_to_rad(52.0)
	floor_snap_length = 0.45
	floor_stop_on_slope = true
	floor_block_on_wall = true
	safe_margin = 0.02
	motion_mode = CharacterBody3D.MOTION_MODE_GROUNDED

	var capsule := CapsuleShape3D.new()
	capsule.radius = CAPSULE_RADIUS
	capsule.height = CAPSULE_HEIGHT
	var col := CollisionShape3D.new()
	col.name = "Body"
	col.shape = capsule
	add_child(col)

	_head = Node3D.new()
	_head.name = "Head"
	_head.position = Vector3(0.0, EYE_LOCAL_Y, 0.0)
	add_child(_head)

	_camera = Camera3D.new()
	_camera.name = "Camera"
	_camera.fov = 74.0
	_camera.near = 0.06
	_camera.far = 460.0
	_camera.current = true
	_head.add_child(_camera)
	set_active(false)


func _register_actions() -> void:
	for action in ACTIONS.keys():
		if not InputMap.has_action(action):
			InputMap.add_action(action, 0.2)
		for key in ACTIONS[action]:
			var ev := InputEventKey.new()
			ev.physical_keycode = key
			InputMap.action_add_event(action, ev)


func set_active(value: bool) -> void:
	active = value
	if not value:
		velocity = Vector3.ZERO
		captured = false
	set_physics_process(value)
	set_process_unhandled_input(value)


func place(feet_pos: Vector3, new_yaw: float, new_face: String) -> void:
	face = new_face
	yaw = wrapf(new_yaw, -PI, PI)
	_spawn_feet = feet_pos
	_spawn_yaw = yaw
	pitch = 0.0
	velocity = Vector3.ZERO
	global_position = Vector3(feet_pos.x, feet_pos.y + HALF_HEIGHT + 0.12, feet_pos.z)
	rotation.y = yaw
	if _head != null:
		_head.rotation.x = 0.0
		_head.position = Vector3(0.0, EYE_LOCAL_Y, 0.0)
	_bob_time = 0.0
	_coyote = 0.0
	_jump_buffer = 0.0
	reset_physics_interpolation()


func respawn_at_spawn() -> void:
	place(_spawn_feet, _spawn_yaw, face)


func get_feet_position() -> Vector3:
	return Vector3(global_position.x, global_position.y - HALF_HEIGHT, global_position.z)


func get_net_pos() -> Dictionary:
	var feet := get_feet_position()
	return {
		"face": face,
		"x": snappedf(global_position.x, 0.001),
		"y": snappedf(feet.y + FEET_OFFSET, 0.001),
		"z": snappedf(global_position.z, 0.001),
	}


func get_yaw() -> float:
	return wrapf(yaw, -PI, PI)


func get_camera() -> Camera3D:
	return _camera


func get_head() -> Node3D:
	return _head


func _physics_process(delta: float) -> void:
	if not active:
		return
	var on_floor := is_on_floor()
	if on_floor:
		_coyote = 0.13
	else:
		_coyote = maxf(_coyote - delta, 0.0)
	if Input.is_action_just_pressed("tetra_jump"):
		_jump_buffer = 0.16
	else:
		_jump_buffer = maxf(_jump_buffer - delta, 0.0)
	if _jump_buffer > 0.0 and _coyote > 0.0:
		velocity.y = JUMP_VELOCITY
		_jump_buffer = 0.0
		_coyote = 0.0

	var ix := 0.0
	var iz := 0.0
	if Input.is_action_pressed("tetra_forward"):
		iz += 1.0
	if Input.is_action_pressed("tetra_back"):
		iz -= 1.0
	if Input.is_action_pressed("tetra_right"):
		ix += 1.0
	if Input.is_action_pressed("tetra_left"):
		ix -= 1.0

	var fwd := Vector3(-sin(yaw), 0.0, -cos(yaw))
	var right := Vector3(cos(yaw), 0.0, -sin(yaw))
	var wish := fwd * iz + right * ix
	if wish.length_squared() > 1.0:
		wish = wish.normalized()
	var sprinting := Input.is_action_pressed("tetra_sprint") and wish.length_squared() > 0.01
	var speed := SPRINT_SPEED if sprinting else WALK_SPEED
	var accel := GROUND_ACCEL if on_floor else AIR_ACCEL
	velocity.x = move_toward(velocity.x, wish.x * speed, accel * delta)
	velocity.z = move_toward(velocity.z, wish.z * speed, accel * delta)

	if not on_floor:
		velocity.y -= GRAVITY * delta
		if velocity.y < -46.0:
			velocity.y = -46.0
	elif velocity.y < 0.0:
		velocity.y = 0.0

	move_and_slide()

	# Subtle head bob while moving on the ground.
	var horiz_speed := Vector2(velocity.x, velocity.z).length()
	if is_on_floor() and horiz_speed > 0.6:
		_bob_time += delta * (11.0 if horiz_speed > 6.5 else 8.5)
		_head.position.x = sin(_bob_time) * 0.02
		_head.position.y = EYE_LOCAL_Y + sin(_bob_time * 2.0) * 0.026
	else:
		_bob_time = 0.0
		_head.position.x = lerpf(_head.position.x, 0.0, clampf(delta * 8.0, 0.0, 1.0))
		_head.position.y = lerpf(_head.position.y, EYE_LOCAL_Y, clampf(delta * 8.0, 0.0, 1.0))


func _unhandled_input(event: InputEvent) -> void:
	if not active or not captured:
		return
	if event is InputEventMouseMotion:
		var mm := event as InputEventMouseMotion
		yaw = wrapf(yaw - mm.relative.x * mouse_sensitivity, -PI, PI)
		pitch = clampf(pitch - mm.relative.y * mouse_sensitivity, -1.35, 1.35)
		rotation.y = yaw
		_head.rotation.x = pitch
		get_viewport().set_input_as_handled()
