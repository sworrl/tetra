extends RefCounted
## Stylized low-poly presentation of the Rust worldgen props (worldgen::PropKind).
## The server sends the deterministic prop list with heights; this factory only decides
## how each kind is drawn, so the Godot client never runs world generation itself.
##
## NOTE: rail and trains are no longer worldgen props. The gateway now sends continuous
## track + coupled consists in the top-level `rail` payload and `rail_network.gd` renders
## them. `LEGACY_RAIL_KINDS` are the old tile-aligned prop kinds; world.gd skips them
## (counted, never drawn) so an older server cannot double-draw a ladder-like railway.

const UiKit = preload("res://scripts/ui_kit.gd")

const BUILDING_KINDS: Array[String] = [
	"OldHouse", "EuroTenement", "BrutalistBlock", "AsterholmVilla", "SlumShanty",
	"FornFemChurch", "TtvTower", "VegabBarracks",
]
## Superseded tile-aligned rail/train prop kinds (see rail_network.gd for the new scene).
const LEGACY_RAIL_KINDS: Array[String] = ["RailTrackSegment", "VegabTrainCar"]
## Simple static footprint (local, unrotated) for procedural buildings so the player cannot
## walk through houses the server's worldgen placed. Only the RecloySo quarter uses GLB AABBs.
const BLOCKER_SIZES := {
	"OldHouse": Vector3(4.7, 3.0, 3.7),
	"EuroTenement": Vector3(6.0, 5.0, 4.6),
	"BrutalistBlock": Vector3(7.0, 6.6, 5.6),
	"AsterholmVilla": Vector3(5.6, 3.1, 4.2),
	"SlumShanty": Vector3(3.3, 2.3, 2.8),
	"FornFemChurch": Vector3(5.8, 6.0, 9.4),
	"TtvTower": Vector3(3.6, 9.0, 3.6),
	"VegabBarracks": Vector3(6.5, 3.0, 4.2),
}

const C_TRUNK := Color("#413122")
const C_TRUNK_GREY := Color("#655647")
const C_PINE := Color("#29422e")
const C_PINE_LIGHT := Color("#3a5a3a")
const C_CYPRESS := Color("#233a2d")
const C_ROCK := Color("#77746c")
const C_ROCK_DARK := Color("#565450")
const C_IRON := Color("#2b3036")
const C_STEEL := Color("#596169")
const C_LAMP := Color("#ffd28f")
const C_CRYSTAL := Color("#4fe3cf")
const C_GOLD := Color("#c9974a")
const C_WALL_OLD := Color("#b08f61")
const C_WALL_CREAM := Color("#cdbb96")
const C_WALL_CONCRETE := Color("#8d8d88")
const C_WALL_RUST := Color("#825b43")
const C_WALL_OLIVE := Color("#6b6f55")
const C_WALL_STONE := Color("#b6a68c")
const C_ROOF := Color("#5f3c2c")
const C_ROOF_SLATE := Color("#3e434a")
const C_ROOF_GREY := Color("#5c6066")
const C_WINDOW := Color("#1b2530")
const C_WINDOW_LIT := Color("#ffc675")
const C_DOOR := Color("#33261b")
const C_TEAL := Color("#2f6f6a")

var _mesh_cache: Dictionary = {}
var _mat_cache: Dictionary = {}
var _lights_added: int = 0
var max_lights: int = 26


func reset_limits() -> void:
	_lights_added = 0


func build(parent: Node3D, prop: Dictionary, tile_size: float, allow_light: bool, h: int) -> Node3D:
	var kind := str(prop.get("kind", ""))
	var lx := int(prop.get("lx", 0))
	var lz := int(prop.get("lz", 0))
	var px := (float(lx) + 0.5) * tile_size + float(prop.get("offset_x", 0.0))
	var pz := (float(lz) + 0.5) * tile_size + float(prop.get("offset_z", 0.0))
	var py := float(prop.get("height", 0.0))
	var root := Node3D.new()
	root.name = "Prop_" + kind
	root.position = Vector3(px, py, pz)
	if kind in BUILDING_KINDS:
		root.rotation.y = float(h % 4) * PI * 0.5
	parent.add_child(root)
	var r := float(h % 1000) / 1000.0
	match kind:
		"PineTree":
			_pine(root, r, 1.0)
		"CypressTree":
			_pine(root, r, 1.35)
		"DryTree":
			_dry_tree(root, r)
		"Boulder":
			_boulder(root, r)
		"Streetlamp":
			_streetlamp(root, allow_light)
		"VilhaelmiteNode":
			_vilhaelmite(root, r, allow_light)
		"PowerPole":
			_power_pole(root)
		"MiningDerrick":
			_derrick(root)
		"CableCarPylon":
			_cable_pylon(root)
		"RoadSign":
			_road_sign(root)
		"WaterPump":
			_water_pump(root)
		"OldHouse":
			_old_house(root, r)
		"EuroTenement":
			_tenement(root, r)
		"BrutalistBlock":
			_brutalist(root, r)
		"AsterholmVilla":
			_villa(root, r)
		"SlumShanty":
			_shanty(root, r)
		"FornFemChurch":
			_church(root, r, allow_light)
		"TtvTower":
			_ttv_tower(root, r, allow_light)
		"VegabBarracks":
			_barracks(root, r)
		_:
			_pp(root, "box", [Vector3(1.1, 1.1, 1.1)], C_ROCK, Vector3(0.0, 0.55, 0.0))
	if BLOCKER_SIZES.has(kind):
		_add_blocker(root, BLOCKER_SIZES[kind])
	return root


# ---------------------------------------------------------------------------
# Trees, rocks, lamps & utilities
# ---------------------------------------------------------------------------

func _pine(root: Node3D, r: float, tall: float) -> void:
	var s := 0.82 + r * 0.5
	root.scale = Vector3(s, s * tall, s)
	_pp(root, "cyl", [0.16, 0.26, 1.5, 7], C_TRUNK, Vector3(0.0, 0.75, 0.0))
	if tall > 1.2:
		# Cypress: narrow dark column of foliage.
		_pp(root, "cyl", [0.06, 0.86, 3.8, 7], C_CYPRESS, Vector3(0.0, 2.9, 0.0))
		_pp(root, "cyl", [0.02, 0.6, 2.6, 7], C_PINE, Vector3(0.0, 4.7, 0.0))
	else:
		_pp(root, "cyl", [0.02, 1.55, 2.5, 8], C_PINE, Vector3(0.0, 2.35, 0.0))
		_pp(root, "cyl", [0.02, 1.2, 2.1, 8], C_PINE_LIGHT, Vector3(0.0, 3.55, 0.0))
		_pp(root, "cyl", [0.02, 0.82, 1.7, 8], C_PINE, Vector3(0.0, 4.55, 0.0))


func _dry_tree(root: Node3D, r: float) -> void:
	var s := 0.8 + r * 0.45
	root.scale = Vector3(s, s, s)
	_pp(root, "cyl", [0.12, 0.26, 2.7, 6], C_TRUNK_GREY, Vector3(0.0, 1.35, 0.0))
	_pp(root, "cyl", [0.04, 0.1, 1.8, 5], C_TRUNK_GREY, Vector3(0.46, 2.7, 0.0), Vector3(0.0, 0.0, -38.0))
	_pp(root, "cyl", [0.035, 0.09, 1.3, 5], C_TRUNK_GREY, Vector3(-0.4, 2.9, 0.1), Vector3(0.0, 0.0, 36.0))
	_pp(root, "cyl", [0.03, 0.07, 1.2, 5], C_TRUNK_GREY, Vector3(0.1, 3.35, -0.3), Vector3(34.0, 0.0, 0.0))
	_pp(root, "cyl", [0.03, 0.07, 0.95, 5], C_TRUNK_GREY, Vector3(0.72, 3.35, 0.05), Vector3(0.0, 0.0, -18.0))


func _boulder(root: Node3D, r: float) -> void:
	var s := 0.75 + r * 0.7
	var col := C_ROCK if r > 0.45 else C_ROCK_DARK
	_pp(root, "sphere", [0.86, 1.35, 8, 5], col, Vector3(0.0, 0.35, 0.0), Vector3(0.0, r * 120.0, 0.0), Vector3(1.15 * s, 0.82 * s, 0.95 * s))
	if r > 0.55:
		_pp(root, "sphere", [0.52, 0.86, 7, 4], C_ROCK_DARK, Vector3(0.75, 0.2, 0.35), Vector3(0.0, r * 240.0, 0.0), Vector3(1.0, 0.75, 0.9))


func _streetlamp(root: Node3D, allow_light: bool) -> void:
	_pp(root, "cyl", [0.07, 0.12, 4.6, 6], C_IRON, Vector3(0.0, 2.3, 0.0))
	_pp(root, "cyl", [0.16, 0.2, 0.35, 7], C_IRON, Vector3(0.0, 0.17, 0.0))
	_pp(root, "box", [0.95, 0.08, 0.1], C_IRON, Vector3(0.42, 4.56, 0.0))
	_pp(root, "box", [0.46, 0.12, 0.24], C_IRON, Vector3(0.82, 4.48, 0.0))
	_pp(root, "box", [0.34, 0.06, 0.18], C_LAMP, Vector3(0.82, 4.41, 0.0), Vector3.ZERO, Vector3.ONE, 0.4, C_LAMP, 3.4)
	if allow_light:
		_add_light(root, Vector3(0.82, 4.2, 0.0), C_LAMP, 1.15, 8.5)


func _vilhaelmite(root: Node3D, r: float, allow_light: bool) -> void:
	_pp(root, "sphere", [0.72, 1.0, 8, 4], C_ROCK_DARK, Vector3(0.0, 0.3, 0.0), Vector3(0.0, r * 180.0, 0.0), Vector3(1.15, 0.72, 0.95))
	_pp(root, "cyl", [0.02, 0.17, 1.05, 6], C_CRYSTAL, Vector3(0.1, 0.85, 0.05), Vector3(8.0, 0.0, -9.0), Vector3.ONE, 0.2, C_CRYSTAL, 2.4)
	_pp(root, "cyl", [0.02, 0.13, 0.8, 6], C_CRYSTAL, Vector3(-0.28, 0.7, 0.12), Vector3(-6.0, 0.0, 22.0), Vector3.ONE, 0.2, C_CRYSTAL, 2.0)
	_pp(root, "cyl", [0.02, 0.1, 0.62, 6], C_CRYSTAL, Vector3(0.32, 0.56, -0.22), Vector3(18.0, 0.0, -24.0), Vector3.ONE, 0.2, C_CRYSTAL, 1.8)
	_pp(root, "sphere", [0.1, 0.2, 6, 3], Color("#c9fff7"), Vector3(0.0, 0.62, 0.0), Vector3.ZERO, Vector3.ONE, 0.2, C_CRYSTAL, 3.0)
	if allow_light:
		_add_light(root, Vector3(0.0, 1.0, 0.0), C_CRYSTAL, 1.05, 5.5)


func _power_pole(root: Node3D) -> void:
	_pp(root, "cyl", [0.1, 0.17, 6.6, 6], C_IRON, Vector3(0.0, 3.3, 0.0))
	_pp(root, "box", [2.3, 0.12, 0.14], C_IRON, Vector3(0.0, 6.05, 0.0))
	_pp(root, "box", [1.5, 0.1, 0.12], C_IRON, Vector3(0.0, 5.45, 0.0))
	for x in [-1.0, 1.0]:
		_pp(root, "cyl", [0.05, 0.06, 0.22, 5], Color("#8a8f93"), Vector3(x, 6.15, 0.0))


func _derrick(root: Node3D) -> void:
	_pp(root, "box", [3.4, 0.2, 2.6], Color("#4c443a"), Vector3(0.0, 0.25, 0.0))
	for x in [-1.2, 1.2]:
		_pp(root, "cyl", [0.1, 0.18, 6.2, 6], C_IRON, Vector3(x * 0.86, 3.2, 0.0), Vector3(0.0, 0.0, 8.0 * sign(x)))
		_pp(root, "cyl", [0.08, 0.14, 2.2, 5], C_IRON, Vector3(x * 1.25, 1.2, 0.9), Vector3(24.0, 0.0, 0.0))
		_pp(root, "cyl", [0.08, 0.14, 2.2, 5], C_IRON, Vector3(x * 1.25, 1.2, -0.9), Vector3(-24.0, 0.0, 0.0))
	_pp(root, "box", [2.9, 0.2, 1.7], Color("#5a5045"), Vector3(0.0, 5.55, 0.0))
	_pp(root, "cyl", [0.05, 0.09, 5.4, 5], C_STEEL, Vector3(0.0, 3.0, 0.0))
	_pp(root, "box", [0.5, 0.6, 0.7], C_GOLD, Vector3(0.0, 6.0, 0.0))


func _cable_pylon(root: Node3D) -> void:
	_pp(root, "cyl", [0.13, 0.28, 8.6, 6], C_STEEL, Vector3(0.0, 4.3, 0.0))
	_pp(root, "box", [3.2, 0.14, 0.16], C_IRON, Vector3(0.0, 8.15, 0.0))
	_pp(root, "box", [0.16, 0.16, 1.2], C_IRON, Vector3(0.0, 8.1, 0.0))
	for x in [-1.35, 1.35]:
		_pp(root, "cyl", [0.06, 0.06, 0.35, 5], Color("#8a8f93"), Vector3(x, 8.35, 0.0))
		_pp(root, "cyl", [0.025, 0.025, 3.6, 4], C_IRON, Vector3(x * 1.1, 6.4, 2.8), Vector3(70.0, 0.0, 0.0))


func _road_sign(root: Node3D) -> void:
	_pp(root, "cyl", [0.06, 0.08, 2.7, 6], C_IRON, Vector3(0.0, 1.35, 0.0))
	_pp(root, "box", [1.5, 0.62, 0.08], C_GOLD, Vector3(0.0, 2.5, 0.0))
	_pp(root, "box", [1.26, 0.1, 0.1], Color("#2a241b"), Vector3(0.0, 2.56, 0.02))
	_pp(root, "box", [0.9, 0.1, 0.1], Color("#2a241b"), Vector3(-0.1, 2.34, 0.02))


func _water_pump(root: Node3D) -> void:
	_pp(root, "cyl", [0.32, 0.4, 0.85, 8], C_ROCK_DARK, Vector3(0.0, 0.42, 0.0))
	_pp(root, "box", [0.5, 0.72, 0.42], C_IRON, Vector3(0.0, 1.15, 0.0))
	_pp(root, "cyl", [0.07, 0.07, 0.55, 6], C_STEEL, Vector3(0.38, 1.24, 0.0), Vector3(0.0, 0.0, 90.0))
	_pp(root, "box", [0.55, 0.07, 0.09], C_STEEL, Vector3(-0.12, 1.68, 0.0), Vector3(0.0, 0.0, 32.0))
	_pp(root, "cyl", [0.06, 0.08, 0.1, 6], C_GOLD, Vector3(0.0, 1.54, 0.0))


# ---------------------------------------------------------------------------
# Procedural worldgen buildings (distinct from the RecloySo quarter GLBs)
# ---------------------------------------------------------------------------

func _window(root: Node3D, pos: Vector3, size: Vector3, lit: bool, facing_z: bool = true) -> void:
	var s := size if facing_z else Vector3(size.z, size.y, size.x)
	var col := C_WINDOW_LIT if lit else C_WINDOW
	_pp(root, "box", [s], col, pos, Vector3.ZERO, Vector3.ONE, 0.4, (C_WINDOW_LIT if lit else Color(0, 0, 0)), (1.15 if lit else 0.0))


func _old_house(root: Node3D, r: float) -> void:
	_pp(root, "box", [5.0, 3.0, 4.0], C_WALL_OLD, Vector3(0.0, 1.5, 0.0))
	_pp(root, "prism", [Vector3(5.45, 1.85, 4.45)], C_ROOF, Vector3(0.0, 3.92, 0.0))
	_pp(root, "box", [0.5, 1.25, 0.5], C_ROCK_DARK, Vector3(1.55, 4.55, -0.9))
	_pp(root, "box", [0.85, 1.65, 0.08], C_DOOR, Vector3(0.0, 0.82, 2.02))
	_window(root, Vector3(-1.55, 1.85, 2.02), Vector3(0.72, 0.85, 0.08), r > 0.55)
	_window(root, Vector3(1.55, 1.85, 2.02), Vector3(0.72, 0.85, 0.08), r < 0.3)
	_window(root, Vector3(2.52, 1.85, 0.0), Vector3(0.08, 0.85, 0.72), false, false)


func _tenement(root: Node3D, r: float) -> void:
	_pp(root, "box", [6.4, 5.0, 5.0], C_WALL_CREAM, Vector3(0.0, 2.5, 0.0))
	_pp(root, "box", [6.75, 0.26, 5.35], C_ROOF_SLATE, Vector3(0.0, 5.12, 0.0))
	_pp(root, "box", [6.0, 0.5, 4.6], C_ROOF_GREY, Vector3(0.0, 5.45, 0.0))
	_pp(root, "box", [0.95, 1.75, 0.08], C_DOOR, Vector3(0.0, 0.88, 2.52))
	_pp(root, "box", [1.5, 0.28, 0.7], C_ROOF_SLATE, Vector3(0.0, 2.0, 2.62))
	for row in range(3):
		for col in range(3):
			var x := -1.95 + float(col) * 1.95
			var y := 1.15 + float(row) * 1.45
			if row == 0 and col == 1:
				continue
			var lit := ((int(r * 1000.0) + row * 3 + col * 7) % 5) == 0
			_window(root, Vector3(x, y, 2.52), Vector3(0.74, 0.85, 0.08), lit)
	# side windows
	for row in range(2):
		_window(root, Vector3(3.22, 2.1 + float(row) * 1.5, 0.9), Vector3(0.08, 0.8, 0.75), false, false)
		_window(root, Vector3(3.22, 2.1 + float(row) * 1.5, -0.9), Vector3(0.08, 0.8, 0.75), false, false)


func _brutalist(root: Node3D, r: float) -> void:
	_pp(root, "box", [7.4, 6.6, 6.0], C_WALL_CONCRETE, Vector3(0.0, 3.3, 0.0))
	for y in [1.65, 3.35, 5.05]:
		_pp(root, "box", [7.44, 0.52, 6.04], C_WINDOW, Vector3(0.0, y, 0.0))
		_pp(root, "box", [7.47, 0.07, 6.07], C_ROOF_SLATE, Vector3(0.0, y + 0.32, 0.0))
	_pp(root, "box", [7.7, 0.22, 6.3], C_ROOF_SLATE, Vector3(0.0, 6.72, 0.0))
	_pp(root, "box", [1.5, 2.4, 0.12], Color("#3a3f45"), Vector3(0.0, 1.22, 3.02))
	_pp(root, "box", [2.4, 0.5, 1.1], C_STEEL, Vector3(-2.0, 6.98, -1.2))
	_pp(root, "box", [1.4, 0.45, 0.4], C_TEAL, Vector3(2.4, 6.95, 1.6))


func _villa(root: Node3D, r: float) -> void:
	_pp(root, "box", [6.0, 3.2, 4.6], Color("#d2c3a4"), Vector3(0.0, 1.6, 0.0))
	_pp(root, "prism", [Vector3(6.45, 1.6, 5.0)], C_ROOF, Vector3(0.0, 4.0, 0.0))
	_pp(root, "box", [1.5, 0.3, 1.6], C_WALL_CREAM, Vector3(0.0, 0.15, 3.05))
	_pp(root, "box", [2.6, 0.2, 1.2], C_ROOF, Vector3(0.0, 2.9, 3.0))
	for x in [-1.75, 1.75]:
		_pp(root, "cyl", [0.13, 0.16, 2.9, 7], C_WALL_CREAM, Vector3(x, 1.45, 3.0))
	_pp(root, "box", [0.95, 1.8, 0.08], C_DOOR, Vector3(0.0, 0.9, 2.32))
	_window(root, Vector3(-1.75, 1.85, 2.32), Vector3(0.8, 0.9, 0.08), r > 0.5)
	_window(root, Vector3(1.75, 1.85, 2.32), Vector3(0.8, 0.9, 0.08), r < 0.4)
	_window(root, Vector3(0.0, 3.35, 2.4), Vector3(0.7, 0.6, 0.08), false)
	_pp(root, "box", [0.6, 1.1, 0.6], C_ROCK_DARK, Vector3(-2.0, 4.8, -0.8))


func _shanty(root: Node3D, r: float) -> void:
	_pp(root, "box", [3.6, 2.3, 3.1], C_WALL_RUST, Vector3(0.0, 1.15, 0.0))
	_pp(root, "prism", [Vector3(4.0, 1.05, 3.5)], (C_ROOF_SLATE if r > 0.4 else C_ROOF_GREY), Vector3(0.0, 2.8, 0.0))
	_pp(root, "box", [0.72, 1.42, 0.07], C_DOOR, Vector3(-0.65, 0.72, 1.57))
	_window(root, Vector3(0.75, 1.4, 1.57), Vector3(0.68, 0.56, 0.07), r < 0.45)
	_pp(root, "box", [0.55, 0.9, 0.55], Color("#5a5f63"), Vector3(0.95, 2.95, -0.7))
	_pp(root, "box", [1.1, 0.08, 0.08], Color("#4a3a2c"), Vector3(-0.8, 2.25, 1.6), Vector3(24.0, 0.0, 0.0))


func _church(root: Node3D, r: float, allow_light: bool) -> void:
	# Nave
	_pp(root, "box", [6.2, 6.0, 10.0], C_WALL_STONE, Vector3(0.0, 3.0, 0.0))
	_pp(root, "prism", [Vector3(6.7, 2.5, 10.5)], C_ROOF_SLATE, Vector3(0.0, 7.25, 0.0))
	# Buttresses
	for z in [-3.6, -1.2, 1.2, 3.6]:
		for x in [-3.22, 3.22]:
			_pp(root, "box", [0.34, 4.6, 0.55], Color("#a29177"), Vector3(x, 2.3, z))
	for z in [-3.2, -1.2, 1.2, 3.2]:
		for x in [-3.14, 3.14]:
			_window(root, Vector3(x, 3.9, z), Vector3(0.1, 2.1, 0.72), ((int(r * 100.0) + int(z * 2.0)) % 4) == 0, false)
	# West tower with spire
	_pp(root, "box", [2.6, 9.6, 2.6], C_WALL_STONE, Vector3(0.0, 4.8, 5.9))
	_pp(root, "box", [3.0, 0.3, 3.0], Color("#9d8b70"), Vector3(0.0, 9.7, 5.9))
	_pp(root, "cyl", [0.02, 1.85, 4.2, 4], C_ROOF_SLATE, Vector3(0.0, 11.95, 5.9))
	_pp(root, "sphere", [0.32, 0.64, 8, 4], C_GOLD, Vector3(0.0, 14.15, 5.9), Vector3.ZERO, Vector3.ONE, 0.3, C_GOLD, 0.9)
	_pp(root, "box", [0.12, 0.95, 0.12], C_GOLD, Vector3(0.0, 14.85, 5.9))
	_pp(root, "box", [0.12, 0.12, 0.55], C_GOLD, Vector3(0.0, 15.0, 5.9))
	_pp(root, "box", [1.35, 2.7, 0.1], C_DOOR, Vector3(0.0, 1.36, 7.22))
	_pp(root, "cyl", [0.62, 0.62, 0.1, 14], C_WINDOW_LIT, Vector3(0.0, 7.1, 7.22), Vector3(90.0, 0.0, 0.0), Vector3.ONE, 0.4, C_WINDOW_LIT, 1.35)
	_pp(root, "box", [1.9, 0.14, 0.35], Color("#a29177"), Vector3(0.0, 2.8, 7.25))
	if allow_light:
		_add_light(root, Vector3(0.0, 2.6, 8.4), C_WINDOW_LIT, 1.3, 9.5)


func _ttv_tower(root: Node3D, r: float, allow_light: bool) -> void:
	_pp(root, "box", [4.2, 9.5, 4.2], Color("#5e666e"), Vector3(0.0, 4.75, 0.0))
	_pp(root, "box", [2.8, 8.5, 2.8], Color("#4b535b"), Vector3(0.0, 13.6, 0.0))
	_pp(root, "box", [4.3, 0.34, 4.3], C_TEAL, Vector3(0.0, 9.1, 0.0), Vector3.ZERO, Vector3.ONE, 0.5, C_TEAL, 1.8)
	_pp(root, "box", [2.9, 0.3, 2.9], C_TEAL, Vector3(0.0, 13.6, 0.0), Vector3.ZERO, Vector3.ONE, 0.5, C_TEAL, 1.8)
	_pp(root, "box", [1.6, 5.0, 1.6], Color("#3d444b"), Vector3(0.0, 20.2, 0.0))
	_pp(root, "cyl", [0.07, 0.22, 5.6, 6], C_IRON, Vector3(0.0, 25.0, 0.0))
	_pp(root, "sphere", [0.22, 0.44, 8, 4], Color("#ff7a5c"), Vector3(0.0, 28.0, 0.0), Vector3.ZERO, Vector3.ONE, 0.4, Color("#ff7a5c"), 4.0)
	for y in [2.4, 5.4, 8.2]:
		_pp(root, "box", [4.24, 0.32, 4.24], C_WINDOW, Vector3(0.0, y, 0.0))
	_pp(root, "box", [2.9, 0.3, 2.9], C_WINDOW, Vector3(0.0, 13.6, 0.0))
	_pp(root, "box", [0.9, 2.2, 0.1], C_DOOR, Vector3(0.0, 1.12, 2.12))
	if allow_light:
		_add_light(root, Vector3(0.0, 3.4, 3.4), C_TEAL, 1.2, 12.0)


func _barracks(root: Node3D, r: float) -> void:
	_pp(root, "box", [7.0, 3.0, 4.6], C_WALL_OLIVE, Vector3(0.0, 1.5, 0.0))
	_pp(root, "prism", [Vector3(7.35, 1.25, 4.95)], C_ROOF_SLATE, Vector3(0.0, 3.62, 0.0))
	_pp(root, "box", [7.02, 0.38, 4.62], C_GOLD, Vector3(0.0, 2.74, 0.0))
	_pp(root, "box", [0.95, 1.85, 0.08], C_DOOR, Vector3(-2.2, 0.94, 2.32))
	for x in [-0.9, 0.5, 1.9]:
		_window(root, Vector3(x, 1.8, 2.32), Vector3(0.8, 0.72, 0.08), ((int(r * 100.0) + int(x * 10.0)) % 4) == 0)
	for x in [-2.2, -0.8, 0.8, 2.2]:
		_pp(root, "box", [0.16, 3.0, 0.16], Color("#4b4f3e"), Vector3(x, 1.5, 2.34))
	_pp(root, "box", [1.0, 0.5, 0.5], C_IRON, Vector3(2.8, 4.1, 1.4))


# ---------------------------------------------------------------------------
# Low-level part helpers
# ---------------------------------------------------------------------------

func _pp(parent: Node3D, kind: String, params: Array, color: Color, pos: Vector3, rot_deg: Vector3 = Vector3.ZERO, scale: Vector3 = Vector3.ONE, roughness: float = 0.9, emission: Color = Color(0, 0, 0), emission_energy: float = 0.0) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	mi.mesh = _prim_mesh(kind, params)
	mi.material_override = _mat(color, roughness, emission, emission_energy)
	mi.position = pos
	mi.rotation_degrees = rot_deg
	mi.scale = scale
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	parent.add_child(mi)
	return mi


func _prim_mesh(kind: String, params: Array) -> PrimitiveMesh:
	var key := kind + "|" + str(params)
	if _mesh_cache.has(key):
		return _mesh_cache[key]
	var m: PrimitiveMesh
	match kind:
		"box":
			var b := BoxMesh.new()
			if typeof(params[0]) == TYPE_VECTOR3:
				b.size = params[0]
			else:
				b.size = Vector3(float(params[0]), float(params[1]), float(params[2]))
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
			s.rings = int(params[3]) if params.size() > 3 else 5
			m = s
		"prism":
			var p := PrismMesh.new()
			p.size = params[0]
			m = p
		_:
			m = BoxMesh.new()
	_mesh_cache[key] = m
	return m


func _mat(color: Color, roughness: float = 0.9, emission: Color = Color(0, 0, 0), emission_energy: float = 0.0) -> StandardMaterial3D:
	var key := "%s|%.2f|%s|%.2f" % [color.to_html(), roughness, emission.to_html(), emission_energy]
	if _mat_cache.has(key):
		return _mat_cache[key]
	var m := StandardMaterial3D.new()
	m.albedo_color = color
	m.roughness = roughness
	m.metallic = 0.0
	if emission_energy > 0.0:
		m.emission_enabled = true
		m.emission = emission
		m.emission_energy_multiplier = emission_energy
	_mat_cache[key] = m
	return m


func _add_light(root: Node3D, pos: Vector3, color: Color, energy: float, light_range: float) -> void:
	if _lights_added >= max_lights:
		return
	_lights_added += 1
	var l := OmniLight3D.new()
	l.position = pos
	l.light_color = color
	l.light_energy = energy
	l.omni_range = light_range
	l.omni_attenuation = 1.4
	l.shadow_enabled = false
	root.add_child(l)


func _add_blocker(root: Node3D, size: Vector3) -> void:
	var body := StaticBody3D.new()
	body.name = "PropBlocker"
	body.collision_layer = 2
	body.collision_mask = 0
	var shape := BoxShape3D.new()
	shape.size = size
	var cs := CollisionShape3D.new()
	cs.shape = shape
	cs.position = Vector3(0.0, size.y * 0.5, 0.0)
	body.add_child(cs)
	root.add_child(body)
