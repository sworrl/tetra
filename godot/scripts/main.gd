extends Node3D
## Tetra Godot client — entry point / orchestrator.
##
## Flow: landing gate -> WebSocket Join -> Welcome -> HTTP bootstrap + chunk stream ->
## terrain + RecloySo quarter -> first-person controller, ~10 Hz Move reports, ticks.
##
## CLI (user args after `--`), all optional:
##   --autoconnect            skip the landing gate and join immediately
##   --name=Tester            handle (default in autoconnect: Tester; menu default: Wanderer)
##   --region=LowerThird      LowerThird | MolstadtOutskirts | RailCorridor | ChasmaFrontier
##   --disposition=Compassionate
##   --server-url=ws://127.0.0.1:8080/ws
##   --http-url=http://127.0.0.1:8080   (default: derived from --server-url)
##   --quit-after=12          quit N seconds after launch
##   --screenshot=<path>      save a real viewport screenshot once the world is ready
##   --screenshot-delay=1.8   seconds after "world ready" at which to capture
##   --menu-shot              with --screenshot, capture the landing gate N seconds after launch instead
##   --chunk-radius=5         terrain streaming radius in chunks (1..8)
##   --facing=quarter|server  initial view direction (quarter = look toward the RecloySo Quarter)
##   --look-at=x,z            explicit initial view target in world coordinates
##   --pitch=<degrees>        QA: initial camera pitch in degrees (negative = look down)
##   --no-water               QA/fallback: do not build hydrology surfaces from `water`
##   --no-rail                QA/fallback: do not build track/trains from `rail`
##   --freeze-water           QA: hold the water animation at t=0 (A/B advection proof)
##   --hide-hud               QA: hide the HUD overlay for clean scene screenshots
##   --spawn=auto|welcome     auto: if the rolled home spawn sits inside/next to the quarter, use a
##                            clear "approach" point facing the square; welcome: always keep the server spawn
##   --spawn-at=x,z           QA: override the initial feet position (world coordinates on the active face)
##   --quarter-dir=<path>     override the RecloySo asset folder (QA / A-B testing; default res://assets/models/buildings/recloyso)
##   --no-mouse-capture       never capture the mouse (useful for unattended/interactive debug)
##   --log-file=<path>        also write the [TETRA] event log to a file
##   --auto-walk=<seconds>    QA: hold forward (with --auto-sprint) after the world is ready
##   --auto-jump              QA: press jump once after the world is ready and log the rise
##   --no-enterables          QA/fallback: skip the Tetra Walk-In Kit buildings (terrain/quarter only)
##   --auto-enter=<id>        QA: start at the approach of a walk-in (id or asset suffix), walk in
##                            through the real InputMap, press F (tetra_interact) to open the door,
##                            verify interior + on_floor, test closing/opening from inside, exit
##   --auto-shots=<dir>       QA: with --auto-enter, save the staged screenshots into this folder
##   --stay                   with --screenshot, keep running after capturing
##   --help                   print usage and exit

const UiKit = preload("res://scripts/ui_kit.gd")
const WsClient = preload("res://scripts/ws_client.gd")
const WorldGateway = preload("res://scripts/world_gateway.gd")
const WorldView = preload("res://scripts/world.gd")
const PlayerController = preload("res://scripts/player.gd")
const MenuScreen = preload("res://scripts/menu.gd")
const HudLayer = preload("res://scripts/hud.gd")

const DEFAULT_WS_URL := "ws://127.0.0.1:8080/ws"
const MOVE_INTERVAL_MS := 100
const FEET_OFFSET := 0.96

var opts: Dictionary = {}
var _arg_warnings: Array[String] = []

var _world: Node3D
var _player: CharacterBody3D
var _ws: Node
var _gateway: Node
var _menu: CanvasLayer
var _hud: CanvasLayer

var _character: Dictionary = {}
var _local_id: String = ""
var _active_face: String = "Innangaard"
var _current_handle: String = ""
var _current_region: String = "LowerThird"
var _current_disposition: String = "Compassionate"
var _current_ws_url: String = ""
var _current_http_url: String = ""
var _connected: bool = false
var _joining: bool = false
var _in_game: bool = false
var _world_ready: bool = false
var _loading: bool = false
var _load_generation: int = 0
var _bootstrapped: bool = false
var _shutting_down: bool = false
var _capture_disabled: bool = false

var _start_ms: int = 0
var _welcome_received_ms: int = 0
var _world_ready_ms: int = 0
var _quit_at_ms: int = 0
var _auto_quit_ms: int = -1
var _next_move_ms: int = 0
var _moves_sent: int = 0
var _first_move_logged: bool = false
var _ticks_received: int = 0
var _first_tick_logged: bool = false
var _shot_taken: bool = false
var _events_tolerated: int = 0
var _last_tick_ms: int = 0
var _chunk_counter: Dictionary = {}
var _quarter_local: bool = false

var _clock: Dictionary = {}
var _weather: Dictionary = {}
var _players_online: int = 0
var _npc_count: int = 0
var _seed_value: int = 0
var _spawn_feet: Vector3 = Vector3.ZERO

var _log_file: FileAccess
var _log_path: String = ""
var _shot_size: Vector2i = Vector2i(1600, 900)

# QA movement helpers
var _auto_walk_active: bool = false
var _auto_walk_until_ms: int = 0
var _auto_walk_start: Vector3 = Vector3.ZERO
var _auto_jump_at_ms: int = -1
var _auto_jump_release_ms: int = 0
var _auto_jump_done: bool = false
var _auto_jump_logged: bool = false
var _auto_jump_start_y: float = 0.0
var _auto_jump_peak_y: float = -INF

# Enterables (walk-in buildings): F interaction + QA auto-enter state.
var _enterables: Node3D
var _interact_prompt: Dictionary = {}
var _interact_down_prev: bool = false
var _interact_log_sig: String = ""
var _qa_running: bool = false
var _qa_tag: String = ""
var _qa_shot_index: int = 0
var _auto_shots_dir: String = ""
var _qa_meta_look: Vector2 = Vector2(INF, INF)
var _qa_walked_dist: float = 0.0


func _ready() -> void:
	_start_ms = Time.get_ticks_msec()
	_parse_args()
	if bool(opts.help):
		_print_usage()
		get_tree().quit()
		return
	if str(opts.log_file) != "":
		_open_log_file()
	_log("Tetra Godot client starting — Godot %s · %s (%s)" % [str(Engine.get_version_info().get("string", "?")), RenderingServer.get_current_rendering_method(), RenderingServer.get_current_rendering_driver_name()])
	_log("User args: %s" % str(OS.get_cmdline_user_args()))
	var win := get_window()
	_shot_size = win.size
	_log("Window: size=%s screen=%s scale=%.2f viewport_visible=%s" % [str(win.size), str(DisplayServer.screen_get_size()), DisplayServer.screen_get_scale(), str(get_viewport().get_visible_rect().size)])
	for w in _arg_warnings:
		_log("Arg warning: " + w)
	_capture_disabled = bool(opts.no_mouse_capture) or str(opts.screenshot) != ""

	# World first (environment, terrain roots), then the local player, networking, and UI.
	_world = WorldView.new()
	_world.name = "World"
	if str(opts.auto_shots) != "":
		# Staged QA screenshots replace the single --screenshot capture.
		opts.screenshot = ""
	if str(opts.quarter_dir) != "":
		var qdir := str(opts.quarter_dir)
		if not qdir.begins_with("res://") and not qdir.is_absolute_path():
			qdir = ProjectSettings.globalize_path("res://").path_join(qdir).simplify_path()
		_world.quarter_dir = qdir
		_log("Quarter dir override: %s" % qdir)
	add_child(_world)
	_world.water_enabled = not bool(opts.no_water)
	_world.rail_enabled = not bool(opts.no_rail)
	_world.freeze_water = bool(opts.freeze_water)
	_world.enterables_enabled = not bool(opts.no_enterables)
	_world.enterable_event.connect(_on_enterable_event)
	_enterables = _world.get_enterables()
	_player = PlayerController.new()
	add_child(_player)
	_player.set_active(false)
	_gateway = WorldGateway.new()
	_gateway.name = "WorldGateway"
	add_child(_gateway)
	_ws = WsClient.new()
	_ws.name = "WsClient"
	add_child(_ws)
	_ws.connected.connect(_on_ws_connected)
	_ws.disconnected.connect(_on_ws_disconnected)
	_ws.welcome.connect(_on_welcome)
	_ws.world_tick.connect(_on_world_tick)
	_ws.character_sync.connect(_on_character_sync)
	_ws.system_log.connect(_on_system_log)
	_ws.server_error.connect(_on_server_error)
	_ws.world_event.connect(_on_world_event)

	_hud = HudLayer.new()
	_hud.name = "Hud"
	add_child(_hud)
	_hud.leave_requested.connect(_on_leave_pressed)

	_menu = MenuScreen.new()
	_menu.name = "Menu"
	add_child(_menu)
	_menu.connect_requested.connect(_begin_connect)
	_menu.quit_requested.connect(_request_quit)

	var display_name := str(opts.name)
	if display_name == "":
		display_name = "Wanderer"
	_menu.configure(display_name, str(opts.server_url), str(opts.region), str(opts.disposition))
	if OS.has_feature("web"):
		_menu.set_busy(false, "Enter a handle and step through the gate. The browser client connects to this shard over WSS.", "idle")
	else:
		_menu.set_busy(false, "Enter a handle and step through the gate. The shard is live on 127.0.0.1:8080 by default.", "idle")

	if float(opts.quit_after) >= 0.0:
		_quit_at_ms = _start_ms + int(float(opts.quit_after) * 1000.0)
		_log("quit-after armed: %.1fs from launch" % float(opts.quit_after))
	if bool(opts.autoconnect):
		var h := str(opts.name)
		if h == "":
			h = "Tester"
		_log("Autoconnect requested — joining as %s" % h)
		_begin_connect.call_deferred(h, str(opts.server_url), str(opts.region), str(opts.disposition))
	else:
		_log("Landing gate shown — waiting for player input")


func _exit_tree() -> void:
	if _log_file != null:
		_log_file.flush()
		_log_file.close()
		_log_file = null


# ---------------------------------------------------------------------------
# CLI parsing
# ---------------------------------------------------------------------------

func _web_shard_ws_url() -> String:
	# Web builds are served from the same origin as the gateway. Derive the WSS
	# endpoint from the page URL instead of assuming the desktop localhost:8080.
	if not OS.has_feature("web"):
		return DEFAULT_WS_URL
	var host := ""
	var proto := "https:"
	if Engine.has_singleton("JavaScriptBridge"):
		var js := Engine.get_singleton("JavaScriptBridge")
		host = str(js.eval("window.location.host", true))
		proto = str(js.eval("window.location.protocol", true))
	if host == "" or host == "<null>" or host == "null":
		return DEFAULT_WS_URL
	return ("wss://" if proto == "https:" else "ws://") + host + "/ws"


func _parse_args() -> void:
	opts = {
		"autoconnect": false,
		"no_mouse_capture": false,
		"stay": false,
		"name": "",
		"region": "LowerThird",
		"disposition": "Compassionate",
		"server_url": DEFAULT_WS_URL,
		"http_url": "",
		"quit_after": -1.0,
		"screenshot": "",
		"screenshot_delay": 1.8,
		"menu_shot": false,
		"chunk_radius": 5,
		"facing": "quarter",
		"look_at": "",
		"pitch": 0.0,
		"no_water": false,
		"no_rail": false,
		"freeze_water": false,
		"hide_hud": false,
		"spawn": "auto",
		"spawn_at": "",
		"quarter_dir": "",
		"log_file": "",
		"auto_walk": 0.0,
		"auto_sprint": false,
		"auto_jump": false,
		"no_enterables": false,
		"auto_enter": "",
		"auto_shots": "",
		"help": false,
	}
	if OS.has_feature("web"):
		opts.server_url = _web_shard_ws_url()
		# 81 chunks at radius 4 covers the Lower Third spawn, quarter, Walk-In Row,
		# Slagwater Run and the mainline without the full desktop radius-5 load.
		opts.chunk_radius = 4
	for raw in OS.get_cmdline_user_args():
		var s := str(raw)
		if not s.begins_with("--"):
			_arg_warnings.append("ignored positional arg '%s'" % s)
			continue
		var body := s.substr(2)
		var key := body
		var value := ""
		var has_value := false
		var eq := body.find("=")
		if eq >= 0:
			key = body.substr(0, eq)
			value = body.substr(eq + 1)
			has_value = true
		match key:
			"autoconnect":
				opts.autoconnect = _flag(value, has_value, true)
			"no-mouse-capture":
				opts.no_mouse_capture = _flag(value, has_value, true)
			"stay":
				opts.stay = _flag(value, has_value, true)
			"help":
				opts.help = true
			"name":
				opts.name = value.strip_edges()
			"region":
				var r := _normalize_region(value)
				if r == "":
					_arg_warnings.append("unknown region '%s' (expected one of %s); keeping %s" % [value, ", ".join(UiKit.REGION_KEYS), str(opts.region)])
				else:
					opts.region = r
			"disposition":
				var d := _normalize_disposition(value)
				if d == "":
					_arg_warnings.append("unknown disposition '%s'; keeping %s" % [value, str(opts.disposition)])
				else:
					opts.disposition = d
			"server-url":
				opts.server_url = value.strip_edges()
			"http-url":
				opts.http_url = value.strip_edges()
			"quit-after":
				var qa := value.to_float()
				if qa > 0.0:
					opts.quit_after = qa
				else:
					_arg_warnings.append("invalid --quit-after='%s'" % value)
			"screenshot":
				opts.screenshot = value.strip_edges()
			"screenshot-delay":
				var sd := value.to_float()
				if sd >= 0.0:
					opts.screenshot_delay = clampf(sd, 0.0, 120.0)
			"menu-shot":
				opts.menu_shot = _flag(value, has_value, true)
			"chunk-radius":
				var cr := value.to_int()
				if cr >= 1 and cr <= 8:
					opts.chunk_radius = cr
				else:
					_arg_warnings.append("--chunk-radius must be 1..8; got '%s'" % value)
			"facing":
				if value == "quarter" or value == "server":
					opts.facing = value
				else:
					_arg_warnings.append("--facing must be quarter|server; got '%s'" % value)
			"look-at":
				opts.look_at = value.strip_edges()
			"pitch":
				if value.strip_edges().is_valid_float():
					opts.pitch = clampf(value.to_float(), -60.0, 45.0)
				else:
					_arg_warnings.append("--pitch expects degrees; got '%s'" % value)
			"no-water":
				opts.no_water = _flag(value, has_value, true)
			"no-rail":
				opts.no_rail = _flag(value, has_value, true)
			"freeze-water":
				opts.freeze_water = _flag(value, has_value, true)
			"hide-hud":
				opts.hide_hud = _flag(value, has_value, true)
			"spawn":
				if value == "auto" or value == "welcome":
					opts.spawn = value
				else:
					_arg_warnings.append("--spawn must be auto|welcome; got '%s'" % value)
			"spawn-at":
				opts.spawn_at = value.strip_edges()
			"quarter-dir":
				opts.quarter_dir = value.strip_edges()
			"log-file":
				opts.log_file = value.strip_edges()
			"auto-walk":
				var aw := value.to_float()
				if aw > 0.0 and aw <= 120.0:
					opts.auto_walk = aw
				else:
					_arg_warnings.append("--auto-walk expects seconds in 0..120; got '%s'" % value)
			"auto-sprint":
				opts.auto_sprint = _flag(value, has_value, true)
			"auto-jump":
				opts.auto_jump = _flag(value, has_value, true)
			"no-enterables":
				opts.no_enterables = _flag(value, has_value, true)
			"auto-enter":
				opts.auto_enter = value.strip_edges()
			"auto-shots":
				opts.auto_shots = value.strip_edges()
			_:
				_arg_warnings.append("unknown flag '%s'" % s)


func _flag(value: String, has_value: bool, fallback: bool) -> bool:
	if not has_value:
		return fallback
	var v := value.strip_edges().to_lower()
	return not (v == "0" or v == "false" or v == "no" or v == "off")


func _normalize_region(value: String) -> String:
	var needle := value.strip_edges().to_lower().replace(" ", "").replace("_", "").replace("-", "")
	for key in UiKit.REGION_KEYS:
		if key.to_lower() == needle:
			return key
		if str(UiKit.REGION_LABELS[key]).to_lower().replace(" ", "").replace("_", "").replace("-", "") == needle:
			return key
	return ""


func _normalize_disposition(value: String) -> String:
	var needle := value.strip_edges().to_lower()
	for key in UiKit.DISPOSITION_KEYS:
		if key.to_lower() == needle:
			return key
	return ""


func _print_usage() -> void:
	print("Tetra — Godot 4.8 client vertical slice")
	print("Usage: Godot_v4.8-stable_win64.exe --path godot -- [options]")
	print("")
	print("  --autoconnect              skip the landing gate and join immediately")
	print("  --name=Tester              handle to join with (menu default: Wanderer)")
	print("  --region=LowerThird        LowerThird | MolstadtOutskirts | RailCorridor | ChasmaFrontier")
	print("  --disposition=Compassionate")
	print("  --server-url=ws://127.0.0.1:8080/ws")
	print("  --http-url=http://127.0.0.1:8080     (default: derived from --server-url)")
	print("  --quit-after=12            quit N seconds after launch")
	print("  --screenshot=<path>        save a real viewport screenshot once the world is ready")
	print("  --screenshot-delay=1.8     seconds after world-ready to capture")
	print("  --menu-shot                with --screenshot: capture the landing gate (delay from launch)")
	print("  --chunk-radius=5           terrain streaming radius in chunks (1..8)")
	print("  --facing=quarter|server    initial view direction")
	print("  --look-at=x,z              explicit initial view target in world coordinates")
	print("  --pitch=<degrees>          QA: initial camera pitch (negative looks down)")
	print("  --no-water                 QA/fallback: skip top-level `water` (hydrology surfaces)")
	print("  --no-rail                  QA/fallback: skip top-level `rail` (track + trains)")
	print("  --freeze-water             QA: freeze water animation (A/B advection proof)")
	print("  --hide-hud                 QA: hide the HUD overlay for clean scene screenshots")
	print("  --spawn=auto|welcome       auto: approach point facing the quarter when the home spawn is inside/next to it")
	print("  --spawn-at=x,z             QA: override the initial feet position (e.g. -40,-140 for the anchor vista)")
	print("  --quarter-dir=<path>       override the RecloySo asset folder (QA / A-B testing)")
	print("  --no-mouse-capture         never capture the mouse")
	print("  --log-file=<path>          also write the [TETRA] event log to a file")
	print("  --auto-walk=<seconds>      QA: hold forward after world-ready (pair with --auto-sprint)")
	print("  --auto-jump                QA: press jump once after world-ready and log the rise")
	print("  --no-enterables            QA/fallback: skip the Tetra Walk-In Kit buildings")
	print("  --auto-enter=<id>          QA: walk into a walk-in (id/asset suffix) with F, then exit")
	print("  --auto-shots=<dir>         QA: with --auto-enter, save staged screenshots into this folder")
	print("  --stay                     with --screenshot, keep running after capturing")
	print("  --help                     show this message")
	print("")
	print("Example: Godot_v4.8-stable_win64.exe --path godot -- --autoconnect --name=Tester --region=LowerThird --server-url=ws://127.0.0.1:8080/ws --quit-after=14 --screenshot=E:/Dev/GitHub/Tetra/godot/screenshots/quarter.png")


# ---------------------------------------------------------------------------
# Logging
# ---------------------------------------------------------------------------

func _open_log_file() -> void:
	var p := _resolve_path(str(opts.log_file))
	DirAccess.make_dir_recursive_absolute(p.get_base_dir())
	_log_file = FileAccess.open(p, FileAccess.WRITE)
	if _log_file == null:
		push_warning("Tetra: could not open log file %s (error %d)" % [p, FileAccess.get_open_error()])
		return
	_log_path = p


func _resolve_path(path: String) -> String:
	var p := path.strip_edges()
	if p.begins_with("res://"):
		return ProjectSettings.globalize_path(p).simplify_path()
	if p.is_absolute_path():
		return p.simplify_path()
	return ProjectSettings.globalize_path("res://").path_join(p).simplify_path()


func _log(text: String) -> void:
	var ms := Time.get_ticks_msec() - _start_ms
	var line := "[TETRA %7.2fs] %s" % [float(ms) / 1000.0, text]
	print(line)
	if _log_file != null:
		_log_file.store_line(line)


# ---------------------------------------------------------------------------
# Connection flow
# ---------------------------------------------------------------------------

func _normalize_ws_url(url: String) -> String:
	var s := url.strip_edges()
	if s == "":
		return ""
	if s.begins_with("http://"):
		s = "ws://" + s.substr(7)
	elif s.begins_with("https://"):
		s = "wss://" + s.substr(8)
	elif not s.begins_with("ws://") and not s.begins_with("wss://"):
		s = "ws://" + s
	var scheme_end := s.find("://")
	if scheme_end < 0:
		return ""
	scheme_end += 3
	var path_start := s.find("/", scheme_end)
	var host := s.substr(scheme_end, (path_start - scheme_end) if path_start >= 0 else (s.length() - scheme_end))
	if host == "" or host.find(" ") >= 0:
		return ""
	if path_start < 0:
		s += "/ws"
	elif s.substr(path_start) == "/":
		s += "ws"
	return s


func _derive_http_url(ws_url: String) -> String:
	var explicit := str(opts.http_url).strip_edges()
	if explicit != "":
		var e := explicit
		while e.ends_with("/"):
			e = e.substr(0, e.length() - 1)
		return e
	var s := ws_url
	if s.begins_with("wss://"):
		s = "https://" + s.substr(6)
	elif s.begins_with("ws://"):
		s = "http://" + s.substr(5)
	if s.ends_with("/ws"):
		s = s.substr(0, s.length() - 3)
	while s.ends_with("/"):
		s = s.substr(0, s.length() - 1)
	return s


func _begin_connect(handle: String, server_url: String, region: String, disposition: String) -> void:
	if _in_game or _joining:
		return
	handle = handle.strip_edges()
	if handle == "":
		handle = "Tester"
	if handle.length() > 28:
		handle = handle.substr(0, 28)
	var norm := _normalize_ws_url(server_url)
	if norm == "":
		_log("Invalid server URL: '%s'" % server_url)
		_menu.notify_error("That does not look like a WebSocket URL. Use something like ws://127.0.0.1:8080/ws")
		return
	var region_ok := _normalize_region(region)
	if region_ok == "":
		region_ok = "LowerThird"
	var disp_ok := _normalize_disposition(disposition)
	if disp_ok == "":
		disp_ok = "Compassionate"

	_current_handle = handle
	_current_region = region_ok
	_current_disposition = disp_ok
	_current_ws_url = norm
	_current_http_url = _derive_http_url(norm)
	_joining = true
	_connected = false
	_in_game = false
	_world_ready = false
	_loading = false
	_load_generation += 1
	_ticks_received = 0
	_first_tick_logged = false
	_moves_sent = 0
	_first_move_logged = false
	_shot_taken = false
	_bootstrapped = false
	_events_tolerated = 0
	_character = {}
	_local_id = ""
	_clock = {}
	_weather = {}
	_players_online = 0
	_npc_count = 0
	_auto_quit_ms = -1
	_chunk_counter = {}
	_auto_walk_active = false
	_auto_jump_at_ms = -1
	_auto_jump_release_ms = 0
	_auto_jump_done = false
	_auto_jump_logged = false
	_quarter_local = false
	_world.reset_world()
	_player.set_active(false)
	_release_mouse()
	_hud.show_game(false)
	_hud.clear_log()
	_hud.set_look_hint(false)
	_menu.set_busy(true, "Connecting to %s …" % norm, "info")
	_log("Connecting: ws=%s http=%s handle=%s region=%s disposition=%s" % [norm, _current_http_url, handle, region_ok, disp_ok])
	var join_payload := {
		"Join": {
			"name": handle,
			"region": region_ok,
			"disposition": disp_ok,
			"account_id": null,
			"auth_key_hex": null,
			"appearance": null,
		}
	}
	_ws.connect_to(norm, join_payload)


func _on_ws_connected() -> void:
	_log("WebSocket open — sending Join")
	_menu.set_busy(true, "Socket open · joining the shard…", "info")


func _on_ws_disconnected(reason: String) -> void:
	if _shutting_down:
		return
	_log("WebSocket disconnected: " + reason)
	var was_active := _in_game or _joining or _connected
	var had_welcome := not _character.is_empty()
	_connected = false
	_joining = false
	if not was_active:
		return
	_in_game = false
	_world_ready = false
	_loading = false
	_load_generation += 1
	_stop_auto_actions()
	_release_mouse()
	_player.set_active(false)
	_hud.show_game(false)
	_hud.set_loading(false)
	_menu.show_menu()
	if had_welcome:
		_menu.notify_error("Connection lost — %s" % reason)
		_log("Returned to the shard gate after disconnect")
	else:
		_menu.notify_error("Could not join the shard — %s" % reason)


func _on_welcome(data: Dictionary) -> void:
	_joining = false
	_connected = true
	_in_game = true
	_world_ready = false
	_character = data.get("character", {}) if typeof(data.get("character", {})) == TYPE_DICTIONARY else {}
	_local_id = str(_character.get("id", ""))
	var pos_v: Variant = _character.get("pos", {})
	var pos: Dictionary = pos_v if typeof(pos_v) == TYPE_DICTIONARY else {}
	var face := str(pos.get("face", "Innangaard"))
	_active_face = face
	_clock = data.get("clock", {}) if typeof(data.get("clock", {})) == TYPE_DICTIONARY else {}
	_weather = data.get("weather", {}) if typeof(data.get("weather", {})) == TYPE_DICTIONARY else {}
	_seed_value = int(data.get("seed", 0))
	var npcs_v: Variant = data.get("npcs", [])
	var npcs: Array = npcs_v if typeof(npcs_v) == TYPE_ARRAY else []
	_npc_count = npcs.size()
	_players_online = 1
	var px := float(pos.get("x", 0.0))
	var py := float(pos.get("y", 0.0))
	var pz := float(pos.get("z", 0.0))
	var yaw := float(_character.get("yaw", 0.0))
	_welcome_received_ms = Time.get_ticks_msec()
	_log("Welcome received: id=%s name=%s face=%s pos=(%.2f, %.2f, %.2f) yaw=%.2f seed=%d npcs=%d dev_mode=%s" % [_local_id, str(_character.get("name", _current_handle)), face, px, py, pz, yaw, _seed_value, _npc_count, str(data.get("dev_mode", false))])
	_log("Clock: elapsed=%.1fs · Weather: %s intensity=%.2f" % [float(_clock.get("elapsed_sim_seconds", 0.0)), str(_weather.get("kind", "?")), float(_weather.get("intensity", 0.0))])
	_menu.hide_menu()
	_hud.show_game(true)
	if bool(opts.hide_hud):
		_hud.visible = false
	_hud.clear_log()
	_hud.set_character(_character, _current_region)
	_hud.set_clock(_clock, _weather, face, py)
	_hud.set_online(1, _npc_count)
	_hud.set_quarter({})
	_hud.add_log("Welcome to the shard, %s." % str(_character.get("name", _current_handle)), "welcome")
	_hud.add_log("%s · %s" % [UiKit.region_label(_current_region), face], "info")
	_player.place(Vector3(px, py - FEET_OFFSET, pz), yaw, face)
	_world.reset_world()
	_world.set_active_face(face)
	_world.set_spawn(face, px, pz)
	_world.apply_clock_weather(_clock, _weather)
	_world.sync_npcs(npcs)
	_shot_taken = false
	_load_generation += 1
	var gen := _load_generation
	_load_world_async(gen)


func _initial_look_target(qinfo: Dictionary, from_x: float, from_z: float) -> Vector2:
	if str(opts.look_at) != "":
		var parts := str(opts.look_at).split(",", true, 1)
		if parts.size() == 2 and parts[0].strip_edges().is_valid_float() and parts[1].strip_edges().is_valid_float():
			return Vector2(parts[0].to_float(), parts[1].to_float())
		_log("Could not parse --look-at='%s' (expected x,z)" % str(opts.look_at))
	if bool(qinfo.get("available", false)) and int(qinfo.get("placed", 0)) > 0 and str(qinfo.get("face", "")) == _active_face:
		var anchor_v: Variant = qinfo.get("anchor", Vector2.ZERO)
		var centroid_v: Variant = qinfo.get("centroid", Vector2.ZERO)
		var target := Vector2.ZERO
		if typeof(centroid_v) == TYPE_VECTOR2:
			target = centroid_v
		var from := Vector2(from_x, from_z)
		# Spawn sits just outside / at the edge of the square; aim at the square's heart.
		if target.distance_to(from) < 5.0 and typeof(anchor_v) == TYPE_VECTOR2:
			target = anchor_v
		return target
	return Vector2(INF, INF)


func _yaw_towards(from_x: float, from_z: float, to_x: float, to_z: float) -> float:
	# Server convention: forward = (-sin(yaw), 0, -cos(yaw)); yaw 0 looks down -Z.
	var dx := to_x - from_x
	var dz := to_z - from_z
	if absf(dx) < 0.0001 and absf(dz) < 0.0001:
		return 0.0
	return atan2(-dx, -dz)


func _parse_xz(text: String) -> Vector2:
	var parts := text.strip_edges().split(",", true, 1)
	if parts.size() == 2 and parts[0].strip_edges().is_valid_float() and parts[1].strip_edges().is_valid_float():
		return Vector2(parts[0].to_float(), parts[1].to_float())
	return Vector2(NAN, NAN)


func _approach_candidates(qmeta: Dictionary, px: float = 0.0, pz: float = 0.0) -> Array:
	## Candidate viewpoints used ONLY when the rolled "home" spawn lands inside or against a
	## quarter building (the layout normally keeps its spawn zone clear, in which case the
	## rolled spawn is kept). First candidate sits on the bearing the player came from, then
	## the footprint bounds' sides; --spawn=welcome disables the relocation.
	var out: Array = []
	if not bool(qmeta.get("available", false)) or str(qmeta.get("face", "")) != _active_face:
		return out
	if int(qmeta.get("placements", 0)) <= 0:
		return out
	var centroid_v: Variant = qmeta.get("centroid", Vector2.ZERO)
	if typeof(centroid_v) != TYPE_VECTOR2:
		return out
	var centroid: Vector2 = centroid_v
	var ring0 := maxf(float(qmeta.get("extent", 20.0)) + 8.0, 12.0)
	var dir0 := Vector2(px - centroid.x, pz - centroid.y)
	if dir0.length() > 0.5:
		out.append(centroid + dir0.normalized() * ring0)
	var b_v: Variant = qmeta.get("bounds", Rect2())
	if typeof(b_v) == TYPE_RECT2:
		var b: Rect2 = b_v
		if b.size.x > 0.5 and b.size.y > 0.5:
			var cx := clampf(centroid.x, b.position.x + 2.0, b.end.x - 2.0)
			var cz := clampf(centroid.y, b.position.y + 2.0, b.end.y - 2.0)
			out.append(Vector2(cx, b.position.y - 7.0))
			out.append(Vector2(b.position.x - 7.0, cz))
			out.append(Vector2(b.end.x + 7.0, cz))
			out.append(Vector2(cx, b.end.y + 7.0))
			out.append(Vector2(b.end.x + 6.5, b.end.y + 5.5))
			out.append(Vector2(b.position.x - 6.5, b.end.y + 5.5))
			out.append(Vector2(b.end.x + 8.0, b.end.y + 8.0))
			out.append(Vector2(b.position.x - 8.0, b.end.y + 8.0))
			out.append(Vector2(b.end.x + 8.0, b.position.y - 8.0))
			out.append(Vector2(b.position.x - 8.0, b.position.y - 8.0))
			return out
	var dirs: Array = [
		Vector2(0.0, 1.0), Vector2(0.38, 0.92), Vector2(-0.38, 0.92),
		Vector2(0.72, 0.7), Vector2(-0.72, 0.7), Vector2(1.0, 0.12),
		Vector2(-1.0, 0.12), Vector2(0.0, -1.0),
	]
	for d in dirs:
		out.append(centroid + (d as Vector2).normalized() * ring0)
	return out


func _quarter_is_local(qmeta: Dictionary, sp: Dictionary) -> bool:
	## True when this region's gateway spawn point sits at the quarter (Lower Third):
	## i.e. the quarter is the local destination for this join.
	if not bool(qmeta.get("available", false)):
		return false
	if str(qmeta.get("face", "")) != _active_face:
		return false
	if int(qmeta.get("placements", 0)) <= 0:
		return false
	if sp.is_empty() or str(sp.get("face", "")) != _active_face:
		return false
	var anchor_v: Variant = qmeta.get("anchor", Vector2.ZERO)
	if typeof(anchor_v) != TYPE_VECTOR2:
		return false
	return Vector2(float(sp.get("x", 0.0)), float(sp.get("z", 0.0))).distance_to(anchor_v) < 30.0


func _recommended_yaw(qinfo: Dictionary) -> float:
	## Layout-authored hero vista yaw (from quarter.json `view.recommended_spawn_yaw_deg`).
	if not _quarter_local:
		return NAN
	if not bool(qinfo.get("available", false)) or int(qinfo.get("placed", 0)) <= 0:
		return NAN
	if str(qinfo.get("face", "")) != _active_face:
		return NAN
	var rec: Variant = qinfo.get("recommended_yaw_deg", null)
	if rec == null:
		return NAN
	return deg_to_rad(float(rec))


func _load_world_async(gen: int) -> void:
	_loading = true
	_hud.set_loading(true, "Contacting the world gateway…", 0.0, "GET %s/api/godot/bootstrap" % _current_http_url)
	_log("Gateway bootstrap: GET %s/api/godot/bootstrap" % _current_http_url)
	var boot: Dictionary = await _gateway.fetch_bootstrap(_current_http_url)
	if gen != _load_generation or not _in_game:
		return
	if not bool(boot.get("ok", false)):
		var reason := str(boot.get("error", "unknown error"))
		_log("Gateway bootstrap failed: " + reason)
		_on_gateway_failed(gen, "World gateway unavailable — " + reason)
		return
	var bdata: Dictionary = boot.get("data", {})
	_bootstrapped = true
	_world.configure(bdata)
	var faces_v: Variant = bdata.get("faces", [])
	var faces: Array = faces_v if typeof(faces_v) == TYPE_ARRAY else []
	var pv := int(bdata.get("protocol_version", 1))
	var bseed := int(bdata.get("world_seed", 0))
	var spawn_points: Dictionary = bdata.get("spawn_points", {}) if typeof(bdata.get("spawn_points", {})) == TYPE_DICTIONARY else {}
	var sp: Dictionary = spawn_points.get(_current_region, {}) if typeof(spawn_points.get(_current_region, {})) == TYPE_DICTIONARY else {}
	_log("Bootstrap: protocol_version=%d world_seed=%d tick_hz=%d chunk_size=%d tile_size=%.2f chunk_world_size=%.2f faces=%s" % [pv, bseed, int(bdata.get("tick_hz", 0)), int(bdata.get("chunk_size", 0)), float(bdata.get("tile_size", 0.0)), float(bdata.get("chunk_world_size", 0.0)), str(faces)])
	_log("Bootstrap spawn_point[%s]: face=%s x=%.2f y=%.2f z=%.2f" % [_current_region, str(sp.get("face", "?")), float(sp.get("x", 0.0)), float(sp.get("y", 0.0)), float(sp.get("z", 0.0))])
	var hyd: Dictionary = bdata.get("hydrology", {}) if typeof(bdata.get("hydrology", {})) == TYPE_DICTIONARY else {}
	if not hyd.is_empty():
		var hcounts: Dictionary = hyd.get("counts", {}) if typeof(hyd.get("counts", {})) == TYPE_DICTIONARY else {}
		var hotspots: Array = hyd.get("hotspots", []) if typeof(hyd.get("hotspots", [])) == TYPE_ARRAY else []
		_log("Hydrology bootstrap: model=%s resolution=%d river_cells=%d river_length_m=%.0f lake_cells=%d lake_area_m2=%.0f hotspots=%d" % [str(hyd.get("model", "?")), int(hyd.get("resolution", 0)), int(hcounts.get("river_cells", 0)), float(hcounts.get("river_length_m", 0.0)), int(hcounts.get("lake_cells", 0)), float(hcounts.get("lake_area_m2", 0.0)), hotspots.size()])
		for h in hotspots:
			if typeof(h) != TYPE_DICTIONARY:
				continue
			var hd: Dictionary = h
			if str(hd.get("face", "")) != _active_face:
				continue
			_log("  hydrology hotspot: %s (%s) at (%.2f, %.2f)" % [str(hd.get("name", "?")), str(hd.get("kind", "?")), float(hd.get("x", 0.0)), float(hd.get("z", 0.0))])
	else:
		_log("Hydrology bootstrap: no `hydrology` summary (older gateway) — chunk water will be used if present")
	if pv != 1:
		_log("Warning: gateway protocol_version=%d (client understands 1) — continuing tolerantly" % pv)
	if not faces.is_empty() and not faces.has(_active_face):
		_log("Warning: active face '%s' is not listed by the gateway faces %s" % [_active_face, str(faces)])

	var qmeta: Dictionary = _world.prepare_quarter()
	if bool(qmeta.get("available", false)):
		_log("RecloySo manifest: %d assets, %d placements, anchor=%s face=%s" % [(qmeta.get("assets", []) as Array).size(), int(qmeta.get("placements", 0)), str(qmeta.get("anchor", Vector2.ZERO)), str(qmeta.get("face", "?"))])
	else:
		_log("RecloySo assets not ready: %s (client continues without buildings)" % str(qmeta.get("reason", "unavailable")))
		_hud.add_log("RecloySo Quarter not present yet — running with terrain and worldgen props only.", "info")

	# Tetra Walk-In Kit: metadata must be loaded before the spawn plan and chunk request so
	# its footprints are skipped by worldgen props / spawn clearance and its chunks are pulled.
	var emeta: Dictionary = _world.prepare_enterables()
	_qa_meta_look = Vector2(INF, INF)
	if bool(emeta.get("prepared", false)):
		_log("Enterables manifest: %d assets, layout '%s' face=%s with %d placements (Tetra Walk-In Kit)" % [int(emeta.get("assets", 0)), str(_enterables.layout.get("name", "?")), str(_enterables.layout.get("face", "?")), int(emeta.get("placements", 0))])
		for psum in _enterables.get_layout_summary():
			_log("  walk-in placement: %s (%s) at (%.2f, %.2f) yaw %.0f° doors=%s" % [str(psum.get("id", "?")), str(psum.get("asset_id", "?")), float(psum.get("x", 0.0)), float(psum.get("z", 0.0)), float(psum.get("yaw_deg", 0.0)), str(psum.get("doors", []))])
	else:
		_log("Enterables not ready: %s (client continues without walk-in buildings)" % str(emeta.get("reason", "unavailable")))
		_hud.add_log("Walk-in buildings not present — running with terrain, props and the RecloySo quarter only.", "info")
	if str(opts.auto_enter) != "":
		var meta_qa: Dictionary = _enterables.get_meta_approach(str(opts.auto_enter))
		if not meta_qa.is_empty():
			_qa_meta_look = meta_qa.get("look", Vector2(INF, INF))
		else:
			_log("QA auto-enter: unknown placement '%s' — no --auto-enter spawn override" % str(opts.auto_enter))

	var px := float(_character.get("pos", {}).get("x", 0.0))
	var pz := float(_character.get("pos", {}).get("z", 0.0))
	var iface := float(_world.get("chunk_world_size"))
	# --- Initial placement plan -------------------------------------------------------
	# The rolled character.pos is the "home" tile. On Lower Third the quarter is composed
	# around the gateway's bootstrap spawn anchor (-40,-140) as a hero vista, so with the
	# default --spawn=auto we start there when the quarter is the local destination
	# (--spawn=welcome keeps the rolled position; --spawn-at overrides both). The chunk
	# stream itself is always centred on the joined character.pos, with the chosen spawn
	# and any quarter placements added as extra chunks.
	_quarter_local = _quarter_is_local(qmeta, sp)
	var approach_candidates: Array = []
	if _quarter_local:
		approach_candidates = _approach_candidates(qmeta, px, pz)
	var spawn_at := Vector2(NAN, NAN)
	if str(opts.spawn_at) != "":
		spawn_at = _parse_xz(str(opts.spawn_at))
		if is_nan(spawn_at.x):
			_log("Could not parse --spawn-at='%s' (expected x,z) — ignoring" % str(opts.spawn_at))
	var auto_enter_spawn := false
	if is_nan(spawn_at.x) and str(opts.auto_enter) != "":
		# QA: start a few metres outside the chosen walk-in's door, on real terrain.
		var meta_spawn: Dictionary = _enterables.get_meta_approach(str(opts.auto_enter))
		if not meta_spawn.is_empty():
			spawn_at = meta_spawn.get("spawn", Vector2(NAN, NAN))
			auto_enter_spawn = not is_nan(spawn_at.x)
			_log("Spawn: --auto-enter=%s will start at its door approach (%.2f, %.2f)" % [str(opts.auto_enter), spawn_at.x, spawn_at.y])
	var desired := Vector2(px, pz)
	var desired_source := "rolled character.pos"
	if not is_nan(spawn_at.x):
		desired = spawn_at
		desired_source = "--auto-enter approach" if auto_enter_spawn and str(opts.spawn_at) == "" else "--spawn-at"
	elif _quarter_local and str(opts.spawn) == "auto" and not sp.is_empty():
		desired = Vector2(float(sp.get("x", 0.0)), float(sp.get("z", 0.0)))
		desired_source = "gateway spawn anchor (%s)" % _current_region
	_world.set_spawn(_active_face, desired.x, desired.y)
	var center := Vector2i(int(floor(px / iface)), int(floor(pz / iface)))
	var radius := int(opts.chunk_radius)
	var coords: Array = []
	for dy in range(-radius, radius + 1):
		for dx in range(-radius, radius + 1):
			coords.append(Vector2i(center.x + dx, center.y + dy))
	coords.sort_custom(func(a: Vector2i, b: Vector2i) -> bool:
		return (a - center).length_squared() < (b - center).length_squared()
	)
	var extras: Array = _world.get_required_chunk_coords()
	var extras_added := 0
	for e in extras:
		if not coords.has(e):
			coords.append(e)
			extras_added += 1
	if desired.distance_to(Vector2(px, pz)) > 0.01:
		var dchunk := Vector2i(int(floor(desired.x / iface)), int(floor(desired.y / iface)))
		for dy in range(-2, 3):
			for dx in range(-2, 3):
				var c2 := Vector2i(dchunk.x + dx, dchunk.y + dy)
				if not coords.has(c2):
					coords.append(c2)
					extras_added += 1
	var total := coords.size()
	_chunk_counter = {"gen": gen, "total": total, "done": 0, "ok": 0, "failed": 0}
	_hud.set_loading(true, "Streaming terrain  ·  0 / %d chunks" % total, 0.0, "Rust world gateway  →  %s" % _current_http_url)
	_log("Requesting %d terrain chunks around %s chunk (%d,%d), radius %d (+%d extra approach/quarter chunks)" % [total, _active_face, center.x, center.y, radius, extras_added])
	var result: Dictionary = await _gateway.fetch_chunks(_current_http_url, _active_face, coords, Callable(self, "_on_chunk_received").bind(gen), 6)
	if gen != _load_generation or not _in_game:
		return
	var ok := int(result.get("ok", 0))
	var failed := int(result.get("failed", 0))
	_log("Terrain stream complete: %d ok, %d failed, %d requested (took %.2fs since welcome)" % [ok, failed, total, float(Time.get_ticks_msec() - _welcome_received_ms) / 1000.0])
	if ok == 0:
		var errs: Array = result.get("errors", []) if typeof(result.get("errors", [])) == TYPE_ARRAY else []
		var first_err := str(errs[0]) if not errs.is_empty() else "no chunks returned"
		_on_gateway_failed(gen, "No terrain could be streamed — " + first_err)
		return
	if failed > 0:
		var errs2: Array = result.get("errors", []) if typeof(result.get("errors", [])) == TYPE_ARRAY else []
		_log("Chunk failures (first %d): %s" % [errs2.size(), "; ".join(errs2)])
	_hud.set_loading(true, "Raising the RecloySo Quarter…", 1.0, "Placing buildings at Rust terrain height")
	await get_tree().process_frame
	if gen != _load_generation or not _in_game:
		return
	var qinfo: Dictionary = _world.build_quarter()
	_hud.set_quarter(qinfo)
	_log_quarter(qinfo)
	_hud.set_loading(true, "Unlocking the walk-in buildings…", 1.0, "Hinged doors · trimesh interiors · stone terraces")
	await get_tree().process_frame
	if gen != _load_generation or not _in_game:
		return
	var einfo: Dictionary = _world.build_enterables()
	_hud.set_enterables(einfo)
	_log_enterables(einfo)

	# Place the local character on the streamed terrain. Preferred point (`desired`) is the
	# gateway anchor on Lower Third (or --spawn-at / rolled character.pos); if it is blocked
	# or lacks terrain, try the approach ring / free-ground spiral so we never start inside
	# a wall.
	var spawn_x := desired.x
	var spawn_z := desired.y
	var spawn_ok := false
	if not _world.is_spawn_blocked(spawn_x, spawn_z, 0.8) and not is_nan(_world.sample_height(_active_face, spawn_x, spawn_z)):
		spawn_ok = true
		var where := "rolled character.pos (%.2f, %.2f)" % [px, pz]
		if desired_source != "rolled character.pos":
			where = "%s; rolled character.pos was (%.2f, %.2f)" % [desired_source, px, pz]
		_log("Spawn: using %s at (%.2f, %.2f)" % [desired_source, spawn_x, spawn_z])
		if desired_source == "rolled character.pos":
			_log("Spawn: %s is clear of the quarter — keeping it" % where)
		else:
			_log("Spawn note: %s" % where)
	if not spawn_ok:
		_log("Preferred spawn (%.2f, %.2f) from %s is blocked or has no streamed terrain — searching fallbacks" % [spawn_x, spawn_z, desired_source])
		var fallbacks: Array = []
		fallbacks.append_array(approach_candidates)
		fallbacks.append(Vector2(px, pz))
		fallbacks.append(Vector2(float(sp.get("x", 0.0)), float(sp.get("z", 0.0))))
		for fb_v in fallbacks:
			var fb: Vector2 = fb_v
			if _world.is_spawn_blocked(fb.x, fb.y, 0.8):
				continue
			if is_nan(_world.sample_height(_active_face, fb.x, fb.y)):
				continue
			spawn_x = fb.x
			spawn_z = fb.y
			spawn_ok = true
			_log("Spawn fallback chosen at (%.2f, %.2f)" % [spawn_x, spawn_z])
			break
	if not spawn_ok:
		var free_pos: Vector2 = _world.find_free_spawn(px, pz)
		spawn_x = free_pos.x
		spawn_z = free_pos.y
		_log("Spawn: no clean fallback found — using free-ground search at (%.2f, %.2f)" % [spawn_x, spawn_z])
	var feet_y: float = _world.sample_height(_active_face, spawn_x, spawn_z)
	if is_nan(feet_y):
		feet_y = float(_character.get("pos", {}).get("y", 0.0)) - FEET_OFFSET
		_log("Warning: could not sample spawn height from streamed chunks; using server y (%.2f)" % feet_y)
	var feet := Vector3(spawn_x, feet_y, spawn_z)
	_spawn_feet = feet
	var start_yaw := float(_character.get("yaw", 0.0))
	if str(opts.facing) != "server":
		var rec_yaw := _recommended_yaw(qinfo)
		if str(opts.auto_enter) != "" and str(opts.look_at) == "" and _qa_meta_look.x != INF:
			start_yaw = _yaw_towards(spawn_x, spawn_z, _qa_meta_look.x, _qa_meta_look.y)
			_log("Initial view: facing the --auto-enter door front (%.1f, %.1f) → yaw %.1f°" % [_qa_meta_look.x, _qa_meta_look.y, rad_to_deg(start_yaw)])
		elif str(opts.look_at) == "" and not is_nan(rec_yaw):
			start_yaw = rec_yaw
			_log("Initial view: layout recommended yaw %.1f° (view.recommended_spawn_yaw_deg)" % rad_to_deg(start_yaw))
		else:
			var look := _initial_look_target(qinfo, spawn_x, spawn_z)
			if look.x != INF and look.y != INF:
				start_yaw = _yaw_towards(spawn_x, spawn_z, look.x, look.y)
				_log("Initial view: facing (%.1f, %.1f) → yaw %.1f°" % [look.x, look.y, rad_to_deg(start_yaw)])
			else:
				_log("Initial view: using server yaw %.1f° (no quarter landmark to face)" % rad_to_deg(start_yaw))
	_player.place(feet, start_yaw, _active_face)
	if float(opts.pitch) != 0.0:
		_player.pitch = clampf(deg_to_rad(float(opts.pitch)), -1.32, 1.32)
		_player.get_head().rotation.x = _player.pitch
		_log("Initial view pitch: %.1f° (--pitch)" % float(opts.pitch))
	_world.set_spawn(_active_face, spawn_x, spawn_z)

	_world_ready = true
	_loading = false
	_world_ready_ms = Time.get_ticks_msec()
	_hud.set_loading(false)
	_hud.set_look_hint(false)
	_player.set_active(true)
	_next_move_ms = 0
	var stats: Dictionary = _world.get_stats()
	_log("World ready in %.2fs: chunks=%d props=%d props_skipped=%d terrain_tris=%d height_range=[%.2f, %.2f]; player feet=(%.2f, %.2f, %.2f) yaw=%.1f°" % [float(_world_ready_ms - _start_ms) / 1000.0, int(stats.chunks), int(stats.props), int(stats.props_skipped), int(stats.terrain_triangles), float(stats.height_min), float(stats.height_max), feet.x, feet.y, feet.z, rad_to_deg(start_yaw)])
	_log_slices(stats)
	_hud.add_log("World ready — %d terrain chunks streamed from Rust." % int(stats.chunks), "good")
	if not _capture_disabled:
		_capture_mouse(true)
		_log("Mouse captured — WASD to walk, Esc to release the cursor")
	else:
		_log("Mouse capture disabled for this run (screenshot/no-mouse-capture)")
	_send_move()
	if bool(opts.auto_jump):
		_auto_jump_at_ms = Time.get_ticks_msec() + 600
		_auto_jump_done = false
		_auto_jump_logged = false
		_auto_jump_peak_y = -INF
	if float(opts.auto_walk) > 0.0:
		_auto_walk_active = true
		_auto_walk_start = _player.get_feet_position()
		_auto_walk_until_ms = Time.get_ticks_msec() + int(float(opts.auto_walk) * 1000.0)
		Input.action_press("tetra_forward")
		if bool(opts.auto_sprint):
			Input.action_press("tetra_sprint")
		_log("QA auto-walk: holding forward%s for %.1fs from (%.2f, %.2f, %.2f)" % [" + sprint" if bool(opts.auto_sprint) else "", float(opts.auto_walk), _auto_walk_start.x, _auto_walk_start.y, _auto_walk_start.z])
	if str(opts.auto_enter) != "":
		_qa_start_auto_enter.call_deferred(str(opts.auto_enter))


func _on_chunk_received(coord: Vector2i, payload: Dictionary, gen: int) -> void:
	if gen != _load_generation or not _in_game:
		return
	_chunk_counter["done"] = int(_chunk_counter.get("done", 0)) + 1
	var terrain_v: Variant = payload.get("terrain", {})
	var delta_v: Variant = payload.get("delta", {})
	var water_v: Variant = payload.get("water", {})
	var rail_v: Variant = payload.get("rail", {})
	var ok := false
	if typeof(terrain_v) == TYPE_DICTIONARY:
		ok = _world.add_chunk(
			terrain_v,
			delta_v if typeof(delta_v) == TYPE_DICTIONARY else {},
			water_v if typeof(water_v) == TYPE_DICTIONARY else {},
			rail_v if typeof(rail_v) == TYPE_DICTIONARY else {}
		)
	if ok:
		_chunk_counter["ok"] = int(_chunk_counter.get("ok", 0)) + 1
	else:
		_chunk_counter["failed"] = int(_chunk_counter.get("failed", 0)) + 1
	var done := int(_chunk_counter.get("done", 0))
	var total := maxi(int(_chunk_counter.get("total", 1)), 1)
	_hud.set_loading(true, "Streaming terrain  ·  %d / %d chunks" % [done, total], float(done) / float(total), "Rust world gateway  →  %s" % _current_http_url)
	if done == total or done % 25 == 0:
		_log("Chunks %d/%d (ok=%d failed=%d)" % [done, total, int(_chunk_counter.get("ok", 0)), int(_chunk_counter.get("failed", 0))])


func _log_slices(stats: Dictionary) -> void:
	## Logs the hydrology + rail/train slices: counts, connected bodies and consist makeup.
	var wsum: Dictionary = _world.summarize_hydrology()
	var rsum: Dictionary = _world.get_rail_stats()
	var hb: Dictionary = _world.get_hydrology_bootstrap()
	var hmodel := str(hb.get("model", "tetra-gravity-head-v1"))
	if int(wsum.get("chunks_with_water", 0)) > 0 or int(wsum.get("wet_vertices", 0)) > 0:
		_log("Hydrology: wet_samples=%d wet_cells=%d area=%.0f m2 water_bodies=%d (flowing=%d still=%d large>=400m2=%d largest=%.0f m2 %s) water_tris=%d water_meshes=%d chunks_with_water=%d model=%s" % [int(wsum.get("wet_vertices", 0)), int(wsum.get("wet_cells", 0)), float(wsum.get("area_m2", 0.0)), int(wsum.get("bodies", 0)), int(wsum.get("flowing_bodies", 0)), int(wsum.get("still_bodies", 0)), int(wsum.get("large_bodies", 0)), float(wsum.get("largest_area_m2", 0.0)), str(wsum.get("largest_kind", "-")), int(wsum.get("water_triangles", 0)), int(wsum.get("water_meshes", 0)), int(wsum.get("chunks_with_water", 0)), hmodel])
		_hud.add_log("Water live — %d bodies (%d flowing, %d still), %d wet samples." % [int(wsum.get("bodies", 0)), int(wsum.get("flowing_bodies", 0)), int(wsum.get("still_bodies", 0)), int(wsum.get("wet_vertices", 0))], "info")
	else:
		_log("Hydrology: no rendered water in the streamed chunks (water_enabled=%s)" % str(_world.water_enabled))
	if int(rsum.get("track_items", 0)) > 0 or int(rsum.get("cars", 0)) > 0:
		var consists: Array = rsum.get("consists", []) if typeof(rsum.get("consists", [])) == TYPE_ARRAY else []
		var parts: Array[String] = []
		for c in consists:
			if typeof(c) != TYPE_DICTIONARY:
				continue
			var cd: Dictionary = c
			parts.append("%s %d/%d cars" % [str(cd.get("id", "?")), int(cd.get("loaded", 0)), int(cd.get("expected", 0))])
		_log("Rail: track_items=%d track_segments_built=%d track_meshes=%d track_tris=%d locos=%d wagons=%d cars=%d car_tris=%d colliders=%d consists=%d [%s] rail_chunks=%d items_seen=%d unknown_items=%d legacy_rail_props_skipped=%d" % [int(rsum.get("track_items", 0)), int(rsum.get("track_built", 0)), int(rsum.get("track_meshes", 0)), int(rsum.get("track_triangles", 0)), int(rsum.get("locos", 0)), int(rsum.get("wagons", 0)), int(rsum.get("cars", 0)), int(rsum.get("car_triangles", 0)), int(rsum.get("colliders", 0)), int(rsum.get("consist_count", 0)), ", ".join(parts), int(rsum.get("chunks", 0)), int(rsum.get("items_seen", 0)), int(rsum.get("unknown_items", 0)), int(stats.get("legacy_rail_props_skipped", 0))])
		_hud.add_log("VEGAB line — %d track segments, %d cars across %d consists." % [int(rsum.get("track_items", 0)), int(rsum.get("cars", 0)), int(rsum.get("consist_count", 0))], "event")
	else:
		_log("Rail: no track or train items in the streamed chunks (rail_enabled=%s, legacy_props_skipped=%d)" % [str(_world.rail_enabled), int(stats.get("legacy_rail_props_skipped", 0))])


func _log_quarter(qinfo: Dictionary) -> void:
	if not bool(qinfo.get("available", false)):
		_log("RecloySo Quarter not instantiated: %s" % str(qinfo.get("reason", "assets unavailable")))
		return
	var assets: Array = qinfo.get("assets", []) if typeof(qinfo.get("assets", [])) == TYPE_ARRAY else []
	var placed_assets := 0
	for a in assets:
		if typeof(a) == TYPE_DICTIONARY and int(a.get("placed", 0)) > 0:
			placed_assets += 1
	_log("RecloySo Quarter: placed=%d/%d placements, assets_with_placements=%d/%d, triangles=%d, missing_asset_ids=%s, failed_files=%s, other_face=%d, no_terrain=%d" % [int(qinfo.get("placed", 0)), int(qinfo.get("placements", 0)), placed_assets, assets.size(), int(qinfo.get("triangles_placed", 0)), str(qinfo.get("missing_assets", [])), str(qinfo.get("failed_files", [])), int(qinfo.get("other_face", 0)), (qinfo.get("no_terrain", []) as Array).size() if typeof(qinfo.get("no_terrain", [])) == TYPE_ARRAY else 0])
	for a in assets:
		if typeof(a) == TYPE_DICTIONARY:
			var ad: Dictionary = a
			if int(ad.get("placed", 0)) > 0:
				_log("  building asset: %s (%s) ×%d · %d tris" % [str(ad.get("name", "?")), str(ad.get("id", "?")), int(ad.get("placed", 0)), int(ad.get("triangles", 0))])
	if int(qinfo.get("placed", 0)) > 0:
		_hud.add_log("RecloySo Quarter raised — %d buildings from %d assets." % [int(qinfo.get("placed", 0)), placed_assets], "event")
	else:
		_hud.add_log("RecloySo Quarter has no placed buildings — see log.", "error")


func _log_enterables(info: Dictionary) -> void:
	if not bool(info.get("available", false)):
		_log("Enterables: not instantiated (%s)" % str(info.get("reason", "unavailable")))
		return
	_log("Enterables: placed=%d/%d placements, doors=%d, triangles=%d, collision_tris=%d, interior_lights=%d, missing_assets=%s, failed_files=%s, no_terrain=%s, missing_nodes=%s" % [int(info.get("placed", 0)), int(info.get("placements", 0)), int(info.get("doors", 0)), int(info.get("triangles", 0)), int(info.get("collision_triangles", 0)), int(info.get("interior_lights", 0)), str(info.get("missing_assets", [])), str(info.get("failed_files", [])), str(info.get("no_terrain", [])), str(info.get("missing_nodes", []))])
	var buildings: Array = info.get("buildings", []) if typeof(info.get("buildings", [])) == TYPE_ARRAY else []
	for b_v in buildings:
		if typeof(b_v) != TYPE_DICTIONARY:
			continue
		var b: Dictionary = b_v
		var apron: Dictionary = b.get("apron", {}) if typeof(b.get("apron", {})) == TYPE_DICTIONARY else {}
		var door_parts: Array[String] = []
		var dlist: Array = b.get("doors", []) if typeof(b.get("doors", [])) == TYPE_ARRAY else []
		for d in dlist:
			if typeof(d) == TYPE_DICTIONARY:
				var dd: Dictionary = d
				door_parts.append("%s(%s → room '%s'; collider=%s)" % [str(dd.get("node", "?")), str(dd.get("label", "?")), str(dd.get("room", "")), "on" if bool(dd.get("collider_enabled", true)) else "off"])
		_log("  walk-in: %s (%s) at (%.2f, %.2f) yaw %.0f° base_y=%.2f [terrain %.2f..%.2f, relief %.2f m] apron=%.2f m run / %.0f° tris=%d static_bodies=%d collision_tris=%d lights=%d doors=[%s]" % [str(b.get("name", "?")), str(b.get("asset_id", "?")), float(b.get("x", 0.0)), float(b.get("z", 0.0)), float(b.get("yaw_deg", 0.0)), float(b.get("base_y", 0.0)), float(b.get("terrain_min", 0.0)), float(b.get("terrain_max", 0.0)), float(b.get("relief", 0.0)), float(apron.get("run", 0.0)), rad_to_deg(atan2(float(apron.get("drop", 0.0)), maxf(float(apron.get("run", 1.0)), 0.01))), int(b.get("tris", 0)), int(b.get("static_bodies", 0)), int(b.get("static_collision_tris", 0)), int(b.get("lights", 0)), ", ".join(door_parts)])
	_hud.add_log("Walk-in buildings ready — %d furnished interiors, %d hinged doors. Press F at a door." % [int(info.get("placed", 0)), int(info.get("doors", 0))], "event")


func _on_enterable_event(text: String) -> void:
	_log(text)
	_hud.add_log(text, "event")


func _on_gateway_failed(gen: int, message: String) -> void:
	if gen != _load_generation:
		return
	_log("ERROR: " + message)
	_hud.set_loading(false)
	_hud.add_log(message, "error")
	_loading = false
	_in_game = false
	_world_ready = false
	_joining = false
	_connected = false
	_load_generation += 1
	_release_mouse()
	_player.set_active(false)
	_hud.show_game(false)
	_ws.disconnect_gracefully()
	_menu.show_menu()
	_menu.notify_error(message)


# ---------------------------------------------------------------------------
# Server messages
# ---------------------------------------------------------------------------

func _on_world_tick(data: Dictionary) -> void:
	_ticks_received += 1
	_last_tick_ms = Time.get_ticks_msec()
	if not _in_game:
		return
	var clock_v: Variant = data.get("clock", {})
	if typeof(clock_v) == TYPE_DICTIONARY:
		_clock = clock_v
	var weather_v: Variant = data.get("weather", {})
	if typeof(weather_v) == TYPE_DICTIONARY:
		_weather = weather_v
	var players_v: Variant = data.get("players", [])
	var players: Array = players_v if typeof(players_v) == TYPE_ARRAY else []
	var npcs_v: Variant = data.get("npcs", [])
	var npcs: Array = npcs_v if typeof(npcs_v) == TYPE_ARRAY else []
	_players_online = players.size()
	_npc_count = npcs.size()
	_hud.set_online(_players_online, _npc_count)
	_hud.set_clock(_clock, _weather, _active_face, _player.get_feet_position().y)
	if not _first_tick_logged:
		_first_tick_logged = true
		_log("WorldTick received: players=%d npcs=%d clock=%.1fs weather=%s" % [_players_online, _npc_count, float(_clock.get("elapsed_sim_seconds", 0.0)), str(_weather.get("kind", "?"))])
		_hud.add_log("World tick stream live — %d player(s) online." % maxi(_players_online, 1), "good")
	_world.apply_clock_weather(_clock, _weather)
	if _world_ready:
		_world.sync_players(players, _local_id)
		_world.sync_npcs(npcs)


func _on_character_sync(data: Dictionary) -> void:
	var ch_v: Variant = data.get("character", {})
	if typeof(ch_v) == TYPE_DICTIONARY:
		_character = ch_v
		if str(_character.get("id", "")) != "":
			_local_id = str(_character.get("id", _local_id))
		_hud.set_character(_character, _current_region)
	var logs_v: Variant = data.get("log_messages", [])
	var count := 0
	if typeof(logs_v) == TYPE_ARRAY:
		for m in (logs_v as Array):
			var msg := str(m).strip_edges()
			if msg != "":
				count += 1
				_hud.add_log(msg, "server")
				_log("CharacterSync log: " + msg)
	_log("CharacterSync received: level=%s xp=%s logs=%d" % [str(_character.get("level", "?")), str(_character.get("xp", "?")), count])


func _on_system_log(message: String) -> void:
	var msg := message.strip_edges()
	if msg == "":
		return
	_log("SystemLog: " + msg)
	_hud.add_log(msg, "server")
	if not _in_game:
		_menu.notify_status(msg, "info")


func _on_server_error(message: String) -> void:
	var msg := message.strip_edges()
	if msg == "":
		msg = "Unknown server error"
	_log("Server Error: " + msg)
	if _in_game:
		_hud.add_log("Server: " + msg, "error")
		return
	# Join was rejected while still at the gate: stop spinning and show the reason.
	_joining = false
	_connected = false
	_load_generation += 1
	_ws.disconnect_gracefully()
	_menu.show_menu()
	_menu.notify_error("The shard rejected the join — " + msg)


func _on_world_event(kind: String, data: Dictionary) -> void:
	_events_tolerated += 1
	var detail := _describe_event(kind, data)
	_log("World event %s: %s" % [kind, detail])
	_hud.add_log(detail, "event")


func _describe_event(kind: String, data: Dictionary) -> String:
	match kind:
		"ChunkPatched":
			var coord: Dictionary = data.get("coord", {}) if typeof(data.get("coord", {})) == TYPE_DICTIONARY else {}
			var edit_v: Variant = data.get("edit", {})
			var edit: Dictionary = edit_v if typeof(edit_v) == TYPE_DICTIONARY else {}
			return "World edit: %s placed %s at tile (%d, %d) of %s" % [str(edit.get("author", "someone")), _kind_name(edit.get("kind", "")), int(edit.get("lx", 0)), int(edit.get("lz", 0)), str(coord.get("face", _active_face))]
		"PieceModified":
			return "A building piece was modified in the world"
		"PieceRemoved":
			var c2: Dictionary = data.get("coord", {}) if typeof(data.get("coord", {})) == TYPE_DICTIONARY else {}
			return "A building piece was removed in %s" % str(c2.get("face", _active_face))
		"TerrainDeformed":
			var deform: Dictionary = data.get("deform", {}) if typeof(data.get("deform", {})) == TYPE_DICTIONARY else {}
			return "Terrain reshaped at tile (%d, %d) (Δh %+.2f m)" % [int(deform.get("lx", 0)), int(deform.get("lz", 0)), float(deform.get("dh", 0.0))]
		"VoxelEdited":
			return "Voxel edit received for the world"
		"ChunkSync":
			var delta: Dictionary = data.get("delta", {}) if typeof(data.get("delta", {})) == TYPE_DICTIONARY else {}
			var edits_v: Variant = delta.get("edits", [])
			var cnt := (edits_v as Array).size() if typeof(edits_v) == TYPE_ARRAY else 0
			return "Chunk sync — %d stored edit(s)" % cnt
		"CharacterDied":
			return "A character died: %s" % str(data.get("cause", "unknown cause"))
		_:
			return "%s event received" % kind


func _kind_name(v: Variant) -> String:
	if typeof(v) == TYPE_DICTIONARY:
		var d: Dictionary = v
		if not d.is_empty():
			return str(d.keys()[0])
		return "structure"
	return str(v)


# ---------------------------------------------------------------------------
# Per-frame: movement reports, waypoint, hints, screenshot & quit timers
# ---------------------------------------------------------------------------

func _process(_delta: float) -> void:
	if _shutting_down:
		return
	var now := Time.get_ticks_msec()
	if _in_game and _world_ready:
		_process_qa_motion(now)
		_update_interaction()
		_update_walkin_hint()
		if now >= _next_move_ms:
			_next_move_ms = now + MOVE_INTERVAL_MS
			_send_move()
			_check_player_bounds()
		var wp: Dictionary = _hud.get_waypoint()
		if bool(wp.get("has", false)) and str(wp.get("face", "")) == _active_face:
			var feet: Vector3 = _player.get_feet_position()
			_hud.set_waypoint_distance(Vector2(feet.x, feet.z).distance_to(Vector2(float(wp.get("x", 0.0)), float(wp.get("z", 0.0)))))
			_hud.update_player_lookup(feet.x, feet.z, _player.get_yaw())
		if not _capture_disabled:
			_hud.set_look_hint(Input.mouse_mode != Input.MOUSE_MODE_CAPTURED)
		else:
			_hud.set_look_hint(false)

	# Screenshot once the world is up (and not on the loading overlay).
	var shot_path := str(opts.screenshot)
	if shot_path != "" and not _shot_taken and (_world_ready or bool(opts.menu_shot)):
		var delay_ms := int(float(opts.screenshot_delay) * 1000.0)
		var target := (_start_ms if bool(opts.menu_shot) else _world_ready_ms) + delay_ms
		if _quit_at_ms > 0:
			target = mini(target, _quit_at_ms - 600)
		if now >= target:
			_shot_taken = true
			_take_screenshot()

	if _auto_quit_ms >= 0 and now >= _auto_quit_ms:
		_log("Auto-quit after screenshot")
		_shutdown()
	elif _quit_at_ms > 0 and now >= _quit_at_ms:
		_log("quit-after %.1fs elapsed" % float(opts.quit_after))
		_shutdown()


func _check_player_bounds() -> void:
	var feet: Vector3 = _player.get_feet_position()
	if _world.chunk_count() == 0:
		return
	var range_v: Vector2 = _world.get_terrain_height_range()
	if feet.y < -80.0 or feet.y < range_v.x - 25.0:
		_log("Player left the world at (%.1f, %.1f, %.1f) — respawning at the saved spawn" % [feet.x, feet.y, feet.z])
		_player.respawn_at_spawn()
		_hud.add_log("Recovered to the spawn point.", "info")


# ---------------------------------------------------------------------------
# Walk-in door interaction (F) — prompt + toggle
# ---------------------------------------------------------------------------

func _update_interaction() -> void:
	## Every frame while in-game: ask the walk-in manager for the door under the camera ray /
	## the nearest door in reach, push the centre-bottom prompt to the HUD and edge-detect F.
	if _enterables == null or _player == null:
		return
	var cam: Camera3D = _player.get_camera()
	if cam == null:
		return
	var cam_pos: Vector3 = cam.global_position
	var cam_fwd: Vector3 = -cam.global_transform.basis.z
	var space: PhysicsDirectSpaceState3D = _player.get_world_3d().direct_space_state
	if space == null:
		return
	var exclude: Array = []
	if _player is CollisionObject3D:
		exclude.append((_player as CollisionObject3D).get_rid())
	var prompt: Dictionary = _enterables.update_interaction(cam_pos, cam_fwd, space, exclude)
	_interact_prompt = prompt
	if bool(prompt.get("show", false)):
		var action := str(prompt.get("action", "Open door"))
		var detail := str(prompt.get("detail", ""))
		_hud.set_interact_prompt(true, action, detail, "F")
		var sig := "%s|%s" % [action, detail]
		if sig != _interact_log_sig and not _qa_running:
			_interact_log_sig = sig
			_log("Interact prompt: F — %s · %s (door=%s/%s, source=%s, dist=%.2f m)" % [action, detail, str(prompt.get("building", "")), str(prompt.get("door", "")), str(prompt.get("source", "")), float(prompt.get("distance", 0.0))])
		else:
			_interact_log_sig = sig
	else:
		_hud.set_interact_prompt(false)
		_interact_log_sig = ""
	# Edge detection on the InputMap action (works with the mouse captured or released, and
	# with the QA coroutine pressing the same action).
	var down := Input.is_action_pressed("tetra_interact")
	if down and not _interact_down_prev:
		_do_interact()
	_interact_down_prev = down


func _do_interact() -> void:
	if _enterables == null or not _in_game or not _world_ready:
		return
	var door: Variant = _enterables.current_target
	if door == null or not is_instance_valid(door):
		_log("Interact: F pressed but no walk-in door is targeted")
		return
	var before := "open" if door.is_open else "closed"
	var prompt_before: String = str(_enterables.prompt_line())
	_log("Interact: F pressed (tetra_interact) on prompt '%s' → toggling %s (toggles before=%d)" % [prompt_before, before, int(door.toggles)])
	door.toggle()


func _update_walkin_hint() -> void:
	if _enterables == null or _enterables.doors.is_empty() or _hud == null:
		return
	var feet: Vector3 = _player.get_feet_position()
	var nd: Vector2 = _enterables.nearest_door_xz(feet.x, feet.z)
	if nd.x == INF:
		return
	_hud.set_enterables_target(nd.x, nd.y)
	_hud.set_enterables_distance(Vector2(feet.x, feet.z).distance_to(nd))


func _process_qa_motion(now: int) -> void:
	## QA helpers: deterministic forward walk / jump driven through the same InputMap
	## actions the keyboard uses, so they exercise the real CharacterBody3D controller.
	if _auto_walk_active and now >= _auto_walk_until_ms:
		_auto_walk_active = false
		Input.action_release("tetra_forward")
		Input.action_release("tetra_sprint")
		var endp: Vector3 = _player.get_feet_position()
		var moved := Vector2(endp.x - _auto_walk_start.x, endp.z - _auto_walk_start.z).length()
		_log("QA auto-walk finished: from (%.2f, %.2f) to (%.2f, %.2f, %.2f), moved %.2f m; on_floor=%s" % [_auto_walk_start.x, _auto_walk_start.z, endp.x, endp.y, endp.z, moved, str(_player.is_on_floor())])
		_hud.add_log("QA auto-walk: moved %.1f m." % moved, "info")
	if _auto_jump_at_ms >= 0 and not _auto_jump_done and now >= _auto_jump_at_ms:
		_auto_jump_done = true
		_auto_jump_start_y = _player.get_feet_position().y
		_auto_jump_peak_y = _auto_jump_start_y
		Input.action_press("tetra_jump")
		_auto_jump_release_ms = now + 140
		_log("QA auto-jump: jump pressed at feet y=%.2f, on_floor=%s" % [_auto_jump_start_y, str(_player.is_on_floor())])
	if _auto_jump_release_ms > 0 and now >= _auto_jump_release_ms:
		_auto_jump_release_ms = 0
		Input.action_release("tetra_jump")
	if _auto_jump_done and _auto_jump_release_ms == 0 and not _auto_jump_logged:
		var fy: float = _player.get_feet_position().y
		_auto_jump_peak_y = maxf(_auto_jump_peak_y, fy)
		if now >= _auto_jump_at_ms + 650:
			_auto_jump_logged = true
			_log("QA auto-jump: peak rise %.2f m; feet y=%.2f (start %.2f); on_floor=%s" % [_auto_jump_peak_y - _auto_jump_start_y, fy, _auto_jump_start_y, str(_player.is_on_floor())])


func _stop_auto_actions() -> void:
	if _auto_walk_active or Input.is_action_pressed("tetra_forward"):
		Input.action_release("tetra_forward")
		Input.action_release("tetra_sprint")
	_auto_walk_active = false
	if Input.is_action_pressed("tetra_jump"):
		Input.action_release("tetra_jump")
	if Input.is_action_pressed("tetra_interact"):
		Input.action_release("tetra_interact")


# ---------------------------------------------------------------------------
# QA: automated walk-in through a real door (InputMap actions only; no teleports)
# ---------------------------------------------------------------------------

func _qa_start_auto_enter(arg: String) -> void:
	if _qa_running or _enterables == null:
		return
	var pl: Dictionary = _enterables.get_placement(arg)
	if pl.is_empty():
		_log("QA auto-enter: FAILED — unknown placement '%s'" % arg)
		return
	_qa_running = true
	_qa_tag = str(pl.id)
	_qa_shot_index = 0
	_qa_walked_dist = 0.0
	_auto_shots_dir = ""
	if str(opts.auto_shots) != "":
		_auto_shots_dir = _resolve_path(str(opts.auto_shots))
		DirAccess.make_dir_recursive_absolute(_auto_shots_dir)
	_log("QA auto-enter: start placement=%s (%s) at (%.2f, %.2f) base_y=%.2f; approach=(%.2f, %.2f); doors start CLOSED; steering uses player.yaw + InputMap tetra_forward / tetra_interact only (no teleport, no collision bypass)"
		% [pl.id, pl.asset_id, float(pl.x), float(pl.z), float(pl.base_y), float(pl.approach_world.x), float(pl.approach_world.y)])
	var ok: bool = await _qa_run_route(pl)
	_qa_running = false
	_log("QA auto-enter: RESULT=%s placement=%s shots=%d leg_distance_sum=%.2f m" % ["PASS" if ok else "FAIL", _qa_tag, _qa_shot_index, _qa_walked_dist])
	_hud.add_log("QA auto-enter %s — %s." % ["passed" if ok else "FAILED", str(pl.name)], "good" if ok else "error")
	await _qa_wait(0.3)
	if not bool(opts.stay) and not _shutting_down:
		_shutdown()


func _qa_run_route(pl: Dictionary) -> bool:
	var aid := str(pl.asset_id)
	var door: Variant = _enterables.get_door(pl, "Door_Front")
	if door == null:
		_log("QA auto-enter: FAILED — %s has no Door_Front" % aid)
		return false
	var feet0: Vector3 = _player.get_feet_position()
	_log("QA auto-enter: at spawn feet=(%.2f, %.2f, %.2f) yaw=%.1f° on_floor=%s (terrain start; terrain_y=%.2f)"
		% [feet0.x, feet0.y, feet0.z, rad_to_deg(_player.get_yaw()), str(_player.is_on_floor()), float(pl.approach_terrain_y) if pl.has("approach_terrain_y") else feet0.y])
	# 0. full-facade view from the terrain approach (for the screenshot record)
	_qa_face_point(door.get_door_centre_world(), 7.0)
	await _qa_wait(0.65)
	await _qa_shot("exterior-facade")
	# 1. terrain start → apron approach (outside the stone terrace)
	if not await _qa_goto(pl.approach_world, 0.35, "apron approach (outside, on terrain)"):
		return false
	var feet_approach: Vector3 = _player.get_feet_position()
	# 2. door-axis viewpoint ~3.2 m from the door centre: inside the 3.5 m prompt range but far
	#    enough back to read the facade, porch and hanging sign in the same frame as the prompt.
	var view_w: Vector3 = _enterables.placement_local_to_world(pl, float(pl.viewpoint_local.x), 0.0, float(pl.viewpoint_local.y))
	if not await _qa_goto(Vector2(view_w.x, view_w.z), 0.28, "door viewpoint (3.2 m from the door centre)"):
		return false
	await _qa_wait(0.3)
	_qa_face_point(door.get_door_centre_world(), 8.0)
	await _qa_wait(0.6)
	var prompt: Dictionary = _interact_prompt
	if _enterables.current_target != door or not bool(prompt.get("show", false)):
		_log("QA auto-enter: FAILED — prompt does not target Door_Front from the door viewpoint (show=%s target=%s prompt='%s')" % [str(bool(prompt.get("show", false))), str(_enterables.current_target), _enterables.prompt_line()])
		return false
	_log("QA auto-enter: OUTSIDE PROMPT: '%s' (HUD prompt visible=%s, target=%s/%s, source=%s, dist=%.2f m, standing %.2f m from the door on the apron approach)" % [_enterables.prompt_line(), str(_hud.interact_prompt_visible()), str(pl.name), str(door.door_node), str(prompt.get("source", "")), float(prompt.get("distance", 0.0)), Vector2(view_w.x - feet_approach.x, view_w.z - feet_approach.z).length()])
	await _qa_wait(0.2)
	await _qa_shot("exterior-prompt")
	# 3. up the stone apron onto the terrace, to the porch in front of the door
	var porch_w: Vector3 = _enterables.placement_local_to_world(pl, float(pl.porch_local.x), 0.0, float(pl.porch_local.y))
	if not await _qa_goto(Vector2(porch_w.x, porch_w.z), 0.3, "terrace porch in front of Door_Front"):
		return false
	var feet_porch: Vector3 = _player.get_feet_position()
	var on_terrace: bool = _player.is_on_floor() and absf(feet_porch.y - (float(pl.base_y) + 0.1)) < 0.4
	var apron: Dictionary = pl.apron
	var apron_slope_deg := rad_to_deg(atan2(float(apron.get("drop", 0.0)), maxf(float(apron.get("run", 1.0)), 0.01)))
	_log("QA auto-enter: at porch feet=(%.2f, %.2f, %.2f) on_floor=%s (terrace Top≈%.2f; walked %.2f m from the approach; apron run %.2f m, drop %.2f m, slope %.1f°)"
		% [feet_porch.x, feet_porch.y, feet_porch.z, str(_player.is_on_floor()), float(pl.base_y) + 0.1, Vector2(feet_porch.x - feet_approach.x, feet_porch.z - feet_approach.z).length(), float(apron.get("run", 0.0)), float(apron.get("drop", 0.0)), apron_slope_deg])
	if not on_terrace:
		_log("QA auto-enter: FAILED — player is not standing on the terrace/porch after walking up the apron (feet.y=%.2f, expected ~%.2f, on_floor=%s)" % [feet_porch.y, float(pl.base_y) + 0.1, str(_player.is_on_floor())])
		return false
	# 3b. face the door from the porch and let the prompt settle before pressing F
	_qa_face_point(door.get_door_centre_world(), -5.0)
	await _qa_wait(0.5)
	# 4. F → open the front door
	if not await _qa_press_f(door, true, "Door_Front from the porch (open)"):
		return false
	await _qa_shot("door-open")
	# 5. walk through the doorway (door collider disabled) — first the inside anchor, then the room
	var inside_w: Vector3 = _enterables.placement_local_to_world(pl, float(pl.inside_local.x), 0.0, float(pl.inside_local.y))
	if not await _qa_goto(Vector2(inside_w.x, inside_w.z), 0.3, "just inside the front doorway"):
		return false
	var feet_inside: Vector3 = _player.get_feet_position()
	var loc_in: Vector3 = _enterables.world_to_local(pl, feet_inside)
	var floor_top := float(pl.base_y) + 0.10
	var inside1: bool = _qa_is_inside(pl, feet_inside)
	_log("QA auto-enter: THROUGH THE DOORWAY — feet=(%.2f, %.2f, %.2f) local=(%.2f, %.2f) on_floor=%s inside_footprint=%s feet_y=%.3f vs floor_top=%.3f (Δ%+.3f m); walked %.2f m from the porch; door open=%s collider_enabled=%s"
		% [feet_inside.x, feet_inside.y, feet_inside.z, loc_in.x, loc_in.z, str(_player.is_on_floor()), str(inside1), feet_inside.y, floor_top, feet_inside.y - floor_top, Vector2(feet_inside.x - feet_porch.x, feet_inside.z - feet_porch.z).length(), str(door.is_open), str(door.is_collider_enabled())])
	if not (inside1 and _player.is_on_floor()):
		_log("QA auto-enter: FAILED — not standing inside on the floor after walking through the doorway")
		return false
	var qa_cfg: Dictionary = pl.layout.get("qa", {}) if typeof(pl.layout.get("qa", {})) == TYPE_DICTIONARY else {}
	var wp_name := str(qa_cfg.get("interior_waypoint", ""))
	if wp_name == "" or not pl.waypoints.has(wp_name):
		_log("QA auto-enter: FAILED — layout has no valid qa.interior_waypoint (got '%s'; have %s)" % [wp_name, str(pl.waypoints.keys())])
		return false
	var wp_w: Vector3 = _enterables.waypoint_world(pl, wp_name)
	if not await _qa_goto(Vector2(wp_w.x, wp_w.z), 0.32, "interior waypoint '%s'" % wp_name):
		return false
	await _qa_wait(0.4)
	feet_inside = _player.get_feet_position()
	loc_in = _enterables.world_to_local(pl, feet_inside)
	inside1 = _qa_is_inside(pl, feet_inside)
	var floor_delta := feet_inside.y - floor_top
	_log("QA auto-enter: INSIDE %s — feet=(%.2f, %.2f, %.2f) local=(%.2f, %.2f) yaw=%.1f° on_floor=%s inside_footprint=%s feet_y-floor_top=%+.3f m; walked %.2f m from the porch on foot (no teleport); door open=%s progress=%.2f collider_enabled=%s; player capsule radius=0.35 m"
		% [str(pl.name), feet_inside.x, feet_inside.y, feet_inside.z, loc_in.x, loc_in.z, rad_to_deg(_player.get_yaw()), str(_player.is_on_floor()), str(inside1), floor_delta, Vector2(feet_inside.x - feet_porch.x, feet_inside.z - feet_porch.z).length(), str(door.is_open), float(door.progress), str(door.is_collider_enabled())])
	if not (inside1 and _player.is_on_floor()):
		_log("QA auto-enter: FAILED — interior waypoint did not leave the player inside on the floor")
		return false
	# 6. interior view: optional better vantage (view_waypoint), then aim at the furnishings
	var vw_name := str(qa_cfg.get("view_waypoint", ""))
	if vw_name != "" and pl.waypoints.has(vw_name):
		var vw_w: Vector3 = _enterables.waypoint_world(pl, vw_name)
		if await _qa_goto(Vector2(vw_w.x, vw_w.z), 0.28, "interior view waypoint '%s'" % vw_name):
			await _qa_wait(0.35)
	var look_v: Variant = qa_cfg.get("interior_look_at", [])
	if typeof(look_v) == TYPE_ARRAY and (look_v as Array).size() >= 3:
		var la: Array = look_v
		_qa_face_point(_enterables.placement_local_to_world(pl, float(la[0]), float(la[1]), float(la[2])), NAN)
	await _qa_wait(0.7)
	await _qa_shot("interior")
	# 7. tenement: linked bedroom via Door_Interior (open, walk through, close/open, return)
	if aid == "walkin-tenement" and pl.doors.has("Door_Interior"):
		if not await _qa_tenement_bedroom(pl):
			return false
	# 8. close + reopen the front door from INSIDE
	inside_w = _enterables.placement_local_to_world(pl, float(pl.inside_local.x), 0.0, float(pl.inside_local.y))
	if not await _qa_goto(Vector2(inside_w.x, inside_w.z), 0.3, "inside anchor facing the front door"):
		return false
	_qa_face_point(door.get_door_centre_world(), -4.0)
	await _qa_wait(0.55)
	prompt = _interact_prompt
	if _enterables.current_target != door:
		_log("QA auto-enter: FAILED — front door not targeted from inside (target=%s, prompt='%s')" % [str(_enterables.current_target), _enterables.prompt_line()])
		return false
	_log("QA auto-enter: INSIDE PROMPT: '%s' (HUD visible=%s, source=%s, dist=%.2f m)" % [_enterables.prompt_line(), str(_hud.interact_prompt_visible()), str(prompt.get("source", "")), float(prompt.get("distance", 0.0))])
	if not await _qa_press_f(door, false, "Door_Front from inside (close)"):
		return false
	if not await _qa_press_f(door, true, "Door_Front from inside (reopen)"):
		return false
	# 9. walk back out through the doorway, over the terrace and down the apron to the
	#    door viewpoint; face the building again for the exterior "exited" frame.
	if not await _qa_goto(Vector2(porch_w.x, porch_w.z), 0.32, "terrace porch (exit)"):
		return false
	var porch_out: Vector3 = _player.get_feet_position()
	if not await _qa_goto(Vector2(view_w.x, view_w.z), 0.3, "door viewpoint (exit, outside on the apron approach)"):
		return false
	await _qa_wait(0.35)
	var feet_out: Vector3 = _player.get_feet_position()
	var outside_ok: bool = (not _qa_is_inside(pl, feet_out)) and _player.is_on_floor()
	_qa_face_point(door.get_door_centre_world(), 8.0)
	await _qa_wait(0.55)
	_log("QA auto-enter: EXITED — feet=(%.2f, %.2f, %.2f) on_floor=%s outside_footprint=%s (walked %.2f m out from the porch; inside leg %.2f m); door open=%s collider_enabled=%s toggles=%d; leg_distance_sum=%.2f m"
		% [feet_out.x, feet_out.y, feet_out.z, str(_player.is_on_floor()), str(not _qa_is_inside(pl, feet_out)), Vector2(feet_out.x - porch_out.x, feet_out.z - porch_out.z).length(), Vector2(feet_inside.x - feet_porch.x, feet_inside.z - feet_porch.z).length(), str(door.is_open), str(door.is_collider_enabled()), int(door.toggles), _qa_walked_dist])
	if not outside_ok:
		_log("QA auto-enter: FAILED — exit did not leave the player on the ground outside")
		return false
	await _qa_shot("exited")
	# 10. close it again from OUTSIDE (tidy end state; proves outside close too)
	if _enterables.current_target == door:
		if not await _qa_press_f(door, false, "Door_Front from outside (close, tidy)"):
			return false
	else:
		_log("QA auto-enter: NOTE — front door was not re-targeted from %.2f m outside for the tidy close; leaving it open" % float(_enterables.current_target_distance))
	_log("QA auto-enter: front door final state: is_open=%s progress=%.2f yaw=%.1f° collider_enabled=%s toggles=%d"
		% [str(door.is_open), float(door.progress), rad_to_deg(door.rotation.y), str(door.is_collider_enabled()), int(door.toggles)])
	return true


func _qa_tenement_bedroom(pl: Dictionary) -> bool:
	var idoor: Variant = _enterables.get_door(pl, "Door_Interior")
	if idoor == null:
		return true
	var w_liv: Vector3 = _enterables.waypoint_world(pl, "bedroom_door_living_side")
	var qa_cfg: Dictionary = pl.layout.get("qa", {}) if typeof(pl.layout.get("qa", {})) == TYPE_DICTIONARY else {}
	var route_v: Variant = qa_cfg.get("door_route", [])
	var route: Array = route_v if typeof(route_v) == TYPE_ARRAY else []
	# The table + chairs sit between the entry and the interior door; walk the clear aisle
	# around the table's front/east side (via points derived from the 0.35 m walkability grid).
	for ri in range(route.size()):
		var rv: Variant = route[ri]
		if typeof(rv) != TYPE_ARRAY or (rv as Array).size() < 2:
			continue
		var ra: Array = rv
		var rw: Vector3 = _enterables.placement_local_to_world(pl, float(ra[0]), 0.0, float(ra[1]))
		if not await _qa_goto(Vector2(rw.x, rw.z), 0.24, "interior-door route point %d/%d (local %.2f, %.2f)" % [ri + 1, route.size(), float(ra[0]), float(ra[1])]):
			return false
	if not await _qa_goto(Vector2(w_liv.x, w_liv.z), 0.28, "living side of Door_Interior"):
		return false
	_qa_face_point(idoor.get_door_centre_world(), -4.0)
	await _qa_wait(0.55)
	if _enterables.current_target != idoor:
		_log("QA auto-enter: FAILED — Door_Interior not targeted from the living side (target=%s, prompt='%s')" % [str(_enterables.current_target), _enterables.prompt_line()])
		return false
	_log("QA auto-enter: INTERIOR DOOR PROMPT: '%s' (HUD visible=%s, source=%s, dist=%.2f m)" % [_enterables.prompt_line(), str(_hud.interact_prompt_visible()), str(_interact_prompt.get("source", "")), float(_interact_prompt.get("distance", 0.0))])
	if not await _qa_press_f(idoor, true, "Door_Interior from living side (open)"):
		return false
	await _qa_shot("interior-door-open")
	var w_b: Vector3 = _enterables.waypoint_world(pl, "bedroom_door_bedroom_side")
	if not await _qa_goto(Vector2(w_b.x, w_b.z), 0.28, "bedroom side of Door_Interior (through the interior doorway)"):
		return false
	var w_c: Vector3 = _enterables.waypoint_world(pl, "bedroom_centre")
	if not await _qa_goto(Vector2(w_c.x, w_c.z), 0.32, "bedroom_centre"):
		return false
	await _qa_wait(0.4)
	var feet_b: Vector3 = _player.get_feet_position()
	var loc_b: Vector3 = _enterables.world_to_local(pl, feet_b)
	var in_bedroom: bool = _qa_is_inside(pl, feet_b) and loc_b.z < -0.75
	_log("QA auto-enter: INSIDE BEDROOM — feet=(%.2f, %.2f, %.2f) local=(%.2f, %.2f) on_floor=%s inside_bedroom=%s (partition at local z≈-0.55); walked %.2f m from the living-side waypoint through Door_Interior (open=%s, progress=%.2f, collider_enabled=%s)"
		% [feet_b.x, feet_b.y, feet_b.z, loc_b.x, loc_b.z, str(_player.is_on_floor()), str(in_bedroom), Vector2(feet_b.x - w_liv.x, feet_b.z - w_liv.z).length(), str(idoor.is_open), float(idoor.progress), str(idoor.is_collider_enabled())])
	if not (in_bedroom and _player.is_on_floor()):
		_log("QA auto-enter: FAILED — did not reach the bedroom on the floor")
		return false
	_qa_face_point(_enterables.placement_local_to_world(pl, -1.1, 0.95, -1.65), NAN)
	await _qa_wait(0.7)
	await _qa_shot("bedroom")
	# close + reopen Door_Interior from the bedroom side. We stay at bedroom_centre (~1.7 m
	# from the door centre, outside the leaf's 1.06 m swing arc) so the closing leaf cannot
	# shove the capsule and the doorway stays in clear line of sight.
	_qa_face_point(idoor.get_door_centre_world(), -4.0)
	await _qa_wait(0.6)
	if _enterables.current_target == idoor:
		_log("QA auto-enter: INTERIOR DOOR (bedroom side) PROMPT: '%s' (HUD visible=%s, source=%s, dist=%.2f m)" % [_enterables.prompt_line(), str(_hud.interact_prompt_visible()), str(_interact_prompt.get("source", "")), float(_interact_prompt.get("distance", 0.0))])
		if not await _qa_press_f(idoor, false, "Door_Interior from bedroom side (close)"):
			return false
		if not await _qa_press_f(idoor, true, "Door_Interior from bedroom side (reopen)"):
			return false
	else:
		_log("QA auto-enter: NOTE — Door_Interior not targeted from bedroom_centre (target=%s, prompt='%s'); leaving it open" % [str(_enterables.current_target), _enterables.prompt_line()])
	if not await _qa_goto(Vector2(w_b.x, w_b.z), 0.3, "bedroom side of Door_Interior (return)"):
		return false
	if not await _qa_goto(Vector2(w_liv.x, w_liv.z), 0.3, "living side of Door_Interior (back through the interior doorway)"):
		return false
	for ri in range(route.size() - 1, -1, -1):
		var rv2: Variant = route[ri]
		if typeof(rv2) != TYPE_ARRAY or (rv2 as Array).size() < 2:
			continue
		var ra2: Array = rv2
		var rw2: Vector3 = _enterables.placement_local_to_world(pl, float(ra2[0]), 0.0, float(ra2[1]))
		if not await _qa_goto(Vector2(rw2.x, rw2.z), 0.24, "return route point %d (local %.2f, %.2f)" % [ri + 1, float(ra2[0]), float(ra2[1])]):
			return false
	var wl: Vector3 = _enterables.waypoint_world(pl, "living_kitchen_centre")
	if not await _qa_goto(Vector2(wl.x, wl.z), 0.32, "living_kitchen_centre (back from the bedroom)"):
		return false
	return true


func _qa_press_f(door: Variant, expect_open: bool, label: String) -> bool:
	## Presses the real InputMap action for one frame and waits for the hinge animation to
	## settle. Verifies the toggled state, the final hinge yaw, the fixed hinge translation and
	## the door's own collider state.
	for i in range(24):
		if _enterables.current_target == door:
			break
		await get_tree().process_frame
	if _enterables.current_target != door:
		_log("QA auto-enter: FAILED [%s] — Door not targeted before pressing F; prompt='%s'" % [label, _enterables.prompt_line()])
		return false
	var prompt_before: String = str(_enterables.prompt_line())
	var toggles_before: int = door.toggles
	var hinge_before: Vector3 = door.position
	Input.action_press("tetra_interact")
	await get_tree().process_frame
	await get_tree().process_frame
	Input.action_release("tetra_interact")
	await get_tree().process_frame
	if int(door.toggles) != toggles_before + 1:
		_log("QA auto-enter: FAILED [%s] — F did not toggle the door (toggles %d → %d)" % [label, toggles_before, int(door.toggles)])
		return false
	_log("QA auto-enter: [%s] pressed F on '%s' → toggled: is_open=%s, toggles %d → %d" % [label, prompt_before, str(door.is_open), toggles_before, int(door.toggles)])
	var w0 := Time.get_ticks_msec()
	while door.is_animating() and Time.get_ticks_msec() - w0 < 4000:
		await get_tree().process_frame
	await get_tree().process_frame
	await get_tree().process_frame
	var want_open: bool = expect_open
	var ok: bool = (bool(door.is_open) == want_open) and int(door.toggles) == toggles_before + 1
	if want_open:
		ok = ok and door.is_fully_open() and (not door.is_collider_enabled())
	else:
		ok = ok and door.is_fully_closed() and door.is_collider_enabled()
	var trans_ok: bool = door.position.distance_to(hinge_before) < 0.0001
	_log("QA auto-enter: [%s] door settled: is_open=%s progress=%.2f yaw=%.1f° (closed pose %.1f°, open pose %.1f°) collider_enabled=%s hinge_translation=(%.2f, %.2f, %.2f) unchanged=%s toggles=%d → %s"
		% [label, str(door.is_open), float(door.progress), rad_to_deg(door.rotation.y), float(door.hinge_yaw_deg), float(door.hinge_yaw_deg) + float(door.open_angle_deg), str(door.is_collider_enabled()), door.position.x, door.position.y, door.position.z, str(trans_ok), int(door.toggles), "OK" if (ok and trans_ok) else "FAILED"])
	return ok and trans_ok


func _qa_goto(target: Vector2, tol: float, label: String, timeout_s: float = 16.0) -> bool:
	## Walks with the real controller: holds `tetra_forward` and steers player.yaw toward the
	## target each frame (the QA equivalent of moving the mouse). No position is ever written.
	var t0 := Time.get_ticks_msec()
	var start_feet: Vector3 = _player.get_feet_position()
	var last_check := t0
	var last_pos := start_feet
	var stuck := 0
	var result := "timeout"
	Input.action_press("tetra_forward")
	while true:
		await get_tree().process_frame
		if not _in_game or not _world_ready or _shutting_down:
			Input.action_release("tetra_forward")
			return false
		var feet: Vector3 = _player.get_feet_position()
		var dx := target.x - feet.x
		var dz := target.y - feet.z
		var dist := Vector2(dx, dz).length()
		if dist <= tol:
			result = "arrived"
			break
		var yaw := atan2(-dx, -dz)
		_player.yaw = yaw
		_player.rotation.y = yaw
		_player.pitch = 0.0
		_player.get_head().rotation.x = 0.0
		var now := Time.get_ticks_msec()
		if now - last_check >= 800:
			var moved := Vector2(feet.x - last_pos.x, feet.z - last_pos.z).length()
			if moved < 0.08:
				stuck += 1
				if stuck >= 2:
					result = "stuck"
					break
			else:
				stuck = 0
			last_check = now
			last_pos = feet
		if now - t0 > int(timeout_s * 1000.0):
			result = "timeout"
			break
	Input.action_release("tetra_forward")
	_player.velocity.x = 0.0
	_player.velocity.z = 0.0
	var endf: Vector3 = _player.get_feet_position()
	if result != "arrived":
		_log("QA auto-enter: FAILED walking to %s (%s) — %s after %.1fs at feet=(%.2f, %.2f, %.2f), %.2f m short, on_floor=%s" % [label, str(target), result, float(Time.get_ticks_msec() - t0) / 1000.0, endf.x, endf.y, endf.z, Vector2(target.x - endf.x, target.y - endf.z).length(), str(_player.is_on_floor())])
		return false
	var step := Vector2(endf.x - start_feet.x, endf.z - start_feet.z).length()
	_qa_walked_dist += step
	_log("QA auto-enter: walked to %s at (%.2f, %.2f) — feet=(%.2f, %.2f, %.2f) on_floor=%s, moved %.2f m on foot, %.1fs" % [label, target.x, target.y, endf.x, endf.y, endf.z, str(_player.is_on_floor()), step, float(Time.get_ticks_msec() - t0) / 1000.0])
	return true


func _qa_face_point(world_point: Vector3, pitch_deg: float = NAN) -> void:
	## Points the camera at a world position; only yaw/pitch are written (no travel).
	var feet: Vector3 = _player.get_feet_position()
	var eye := feet + Vector3(0.0, 1.66, 0.0)
	var dx := world_point.x - eye.x
	var dz := world_point.z - eye.z
	if absf(dx) < 0.0005 and absf(dz) < 0.0005:
		return
	var yaw := atan2(-dx, -dz)
	_player.yaw = yaw
	_player.rotation.y = yaw
	var pitch := 0.0
	if is_nan(pitch_deg):
		var horiz := sqrt(dx * dx + dz * dz)
		pitch = atan2(world_point.y - eye.y, maxf(horiz, 0.01))
	else:
		pitch = deg_to_rad(pitch_deg)
	_player.pitch = clampf(pitch, -1.2, 1.2)
	_player.get_head().rotation.x = _player.pitch


func _qa_wait(secs: float) -> void:
	var t0 := Time.get_ticks_msec()
	while Time.get_ticks_msec() - t0 < int(secs * 1000.0):
		await get_tree().process_frame


func _qa_shot(label: String) -> void:
	if _auto_shots_dir == "":
		return
	if DisplayServer.get_name() == "headless":
		_log("QA shot skipped (headless): %s" % label)
		return
	_qa_shot_index += 1
	var path := _auto_shots_dir.path_join("%s-%02d-%s.png" % [_qa_tag, _qa_shot_index, label])
	var win := get_window()
	if win.mode != Window.MODE_WINDOWED or win.size != _shot_size:
		win.mode = Window.MODE_WINDOWED
		win.size = _shot_size
		await get_tree().process_frame
		await get_tree().process_frame
	await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var img: Image = get_viewport().get_texture().get_image()
	if img == null or img.get_width() <= 0:
		_log("QA shot failed: empty viewport image for %s" % label)
		return
	DirAccess.make_dir_recursive_absolute(path.get_base_dir())
	var err := img.save_png(path)
	if err == OK:
		_log("QA shot saved: %s (%dx%d)" % [path, img.get_width(), img.get_height()])
	else:
		_log("QA shot failed: save_png error %d for %s" % [err, path])


func _qa_is_inside(pl: Dictionary, feet_world: Vector3) -> bool:
	var loc: Vector3 = _enterables.world_to_local(pl, feet_world)
	var fp: Dictionary = pl.manifest.get("footprint", {}) if typeof(pl.manifest.get("footprint", {})) == TYPE_DICTIONARY else {}
	var hw := float(fp.get("width", 6.0)) * 0.5 - 0.1
	var hd := float(fp.get("depth", 5.0)) * 0.5 - 0.1
	return absf(loc.x) <= hw and absf(loc.z) <= hd


func _send_move() -> void:
	if _ws == null or not _ws.is_open() or _local_id == "" or not _in_game:
		return
	var pos: Dictionary = _player.get_net_pos()
	pos["face"] = _active_face
	var yaw: float = _player.get_yaw()
	var ok: bool = _ws.send_move(pos, yaw)
	if ok:
		_moves_sent += 1
		if not _first_move_logged:
			_first_move_logged = true
			_log("First Move sent: pos=(%.2f, %.2f, %.2f) face=%s yaw=%.2f" % [float(pos["x"]), float(pos["y"]), float(pos["z"]), str(pos["face"]), yaw])


func _take_screenshot() -> void:
	var shot_path := _resolve_path(str(opts.screenshot))
	if DisplayServer.get_name() == "headless":
		_log("Screenshot skipped: headless display has no rendered framebuffer")
		_maybe_auto_quit()
		return
	# Keep unattended captures deterministic: if the desktop maximised/resized the window
	# while the world streamed, restore the launch size before grabbing the framebuffer.
	var win := get_window()
	if win.mode != Window.MODE_WINDOWED or win.size != _shot_size:
		_log("Window changed to size=%s mode=%d during run — restoring %s for capture" % [str(win.size), int(win.mode), str(_shot_size)])
		win.mode = Window.MODE_WINDOWED
		win.size = _shot_size
		await get_tree().process_frame
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var img: Image = get_viewport().get_texture().get_image()
	if img == null or img.get_width() <= 0:
		_log("Screenshot failed: viewport image was empty")
		_hud.add_log("Screenshot capture failed.", "error")
		_maybe_auto_quit()
		return
	DirAccess.make_dir_recursive_absolute(shot_path.get_base_dir())
	var err := img.save_png(shot_path)
	if err == OK:
		_log("Screenshot saved: %s (%dx%d)" % [shot_path, img.get_width(), img.get_height()])
		_hud.add_log("Screenshot captured.", "info")
	else:
		_log("Screenshot failed: save_png error %d for %s" % [err, shot_path])
		_hud.add_log("Screenshot capture failed.", "error")
	_maybe_auto_quit()


func _maybe_auto_quit() -> void:
	if _quit_at_ms <= 0 and not bool(opts.stay):
		_auto_quit_ms = Time.get_ticks_msec() + 900


# ---------------------------------------------------------------------------
# Input: mouse capture toggle / click-to-recapture
# ---------------------------------------------------------------------------

func _capture_mouse(capture: bool) -> void:
	if _capture_disabled:
		return
	if capture:
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
		_player.captured = true
		_hud.set_look_hint(false)
	else:
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
		_player.captured = false
		if _in_game and _world_ready:
			_hud.set_look_hint(true)


func _release_mouse() -> void:
	Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	if _player != null:
		_player.captured = false


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey:
		var k := event as InputEventKey
		if k.pressed and not k.echo and k.keycode == KEY_ESCAPE and _in_game and _world_ready:
			if _capture_disabled:
				get_viewport().set_input_as_handled()
				return
			if Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
				_capture_mouse(false)
				_log("Cursor released (Esc) — press Esc or click the viewport to look again")
			else:
				_capture_mouse(true)
			get_viewport().set_input_as_handled()
	elif event is InputEventMouseButton:
		var mb := event as InputEventMouseButton
		if mb.pressed and mb.button_index == MOUSE_BUTTON_LEFT and _in_game and _world_ready and not _capture_disabled:
			if Input.mouse_mode != Input.MOUSE_MODE_CAPTURED:
				_capture_mouse(true)


func _on_leave_pressed() -> void:
	if not _in_game:
		return
	_leave_to_gate("Left the shard")


func _leave_to_gate(reason: String) -> void:
	if _shutting_down:
		return
	_log("Leaving the shard: " + reason)
	_stop_auto_actions()
	var uptime := float(Time.get_ticks_msec() - _start_ms) / 1000.0
	_in_game = false
	_world_ready = false
	_loading = false
	_joining = false
	_connected = false
	_load_generation += 1
	_release_mouse()
	_player.set_active(false)
	_hud.show_game(false)
	_hud.set_loading(false)
	_ws.disconnect_gracefully()
	_menu.show_menu()
	_menu.set_busy(false, "You left the shard after %.0fs. Step back through the gate whenever you are ready." % uptime, "info")
	_log("At the shard gate; session reset (chunks=%d, ticks=%d, moves_sent=%d)" % [_world.chunk_count(), _ticks_received, _moves_sent])


func _request_quit() -> void:
	_log("Quit requested from the landing gate")
	_shutdown()


func _shutdown() -> void:
	if _shutting_down:
		return
	_shutting_down = true
	_stop_auto_actions()
	var uptime := float(Time.get_ticks_msec() - _start_ms) / 1000.0
	_log("Shutdown: uptime=%.1fs in_game=%s ticks_received=%d moves_sent=%d chunks=%d world_ready=%s events_tolerated=%d gate_requests=%d gate_failures=%d" % [uptime, str(_in_game), _ticks_received, _moves_sent, _world.chunk_count() if _world != null else 0, str(_world_ready), _events_tolerated, int(_gateway.requests_made) if _gateway != null else 0, int(_gateway.requests_failed) if _gateway != null else 0])
	_in_game = false
	_joining = false
	_connected = false
	_release_mouse()
	if _ws != null:
		_ws.disconnect_gracefully()
	if _log_file != null:
		_log_file.flush()
		_log_file.close()
		_log_file = null
	get_tree().quit()
