extends CanvasLayer
## In-game HUD: Tetra identity, character sheet, online count, clock/weather,
## RecloySo Quarter card, controls, event log, crosshair and streaming overlay.
## Purely presentational; main.gd feeds it server data.

signal leave_requested()

const UiKit = preload("res://scripts/ui_kit.gd")
const MAX_LOG_ROWS := 7
const MAX_QUARTER_ROWS := 6
const TONE_COLORS := {
	"info": "#e4dfd5",
	"server": "#e5b769",
	"good": "#a9c7a4",
	"error": "#f08372",
	"event": "#8fd0c8",
	"welcome": "#f1d6a4",
}
const VAAGI_LABELS := {"None": "None", "Latent": "Latent", "Valder": "Valder"}
const DISPOSITION_LABELS := {
	"Compassionate": "Compassionate", "Analytical": "Analytical", "Ambitious": "Ambitious",
	"Mystic": "Mystic", "Defiant": "Defiant",
}

class Crosshair extends Control:
	func _ready() -> void:
		mouse_filter = Control.MOUSE_FILTER_IGNORE
	func _draw() -> void:
		var c := size * 0.5
		draw_circle(c + Vector2(0.0, 1.0), 3.0, Color(0.0, 0.0, 0.0, 0.35))
		draw_circle(c, 1.9, Color(1.0, 0.95, 0.85, 0.92))
		for d in [Vector2(7.0, 0.0), Vector2(-7.0, 0.0), Vector2(0.0, 7.0), Vector2(0.0, -7.0)]:
			draw_line(c + d + Vector2(0.0, 1.0), c + d * 1.9 + Vector2(0.0, 1.0), Color(0.0, 0.0, 0.0, 0.35), 2.2, true)
			draw_line(c + d, c + d * 1.9, Color(1.0, 0.93, 0.8, 0.82), 1.6, true)

var _root: Control
var _loc_label: Label
var _live_dot: ColorRect
var _online_label: Label
var _clock_label: Label
var _weather_label: Label

var _name_label: Label
var _sub_label: Label
var _trade_label: Label
var _level_label: Label
var _meta_label: Label
var _bars: Dictionary = {}
var _bar_values: Dictionary = {}

var _quarter_body: VBoxContainer
var _quarter_header_count: Label
var _waypoint_panel: PanelContainer
var _waypoint_label: Label

var _log_label: RichTextLabel
var _log_entries: Array = []
var _clock_text: String = ""
var _current_face: String = "Innangaard"
var _has_quarter: bool = false
var _waypoint_face: String = ""
var _waypoint_x: float = 0.0
var _waypoint_z: float = 0.0

var _loading_panel: PanelContainer
var _loading_status: Label
var _loading_bar: ProgressBar
var _loading_sub: Label
var _look_hint: PanelContainer
var _crosshair: Crosshair

# Walk-in buildings (enterables): F interaction prompt + Walk-in card.
var _interact_panel: PanelContainer
var _interact_action: Label
var _interact_detail: Label
var _interact_key: Label
var _walkin_panel: PanelContainer
var _walkin_head: Label
var _walkin_body: VBoxContainer
var _walkin_dist: Label
var _interact_visible: bool = false
var _walkin_have: bool = false
var _walkin_target_x: float = 0.0
var _walkin_target_z: float = 0.0
var _walkin_target_face: String = ""


func _ready() -> void:
	layer = 10
	_build()
	_root.visible = false


func _build() -> void:
	_root = Control.new()
	_root.name = "HudRoot"
	_root.anchor_right = 1.0
	_root.anchor_bottom = 1.0
	_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_root)

	_build_top_bar()
	_build_character_column()
	_build_quarter_column()
	_build_controls_panel()
	_build_log_panel()
	_build_loading_panel()
	_build_interact_prompt()

	_crosshair = Crosshair.new()
	_crosshair.anchor_left = 0.5
	_crosshair.anchor_top = 0.5
	_crosshair.anchor_right = 0.5
	_crosshair.anchor_bottom = 0.5
	_crosshair.offset_left = -16.0
	_crosshair.offset_top = -16.0
	_crosshair.offset_right = 16.0
	_crosshair.offset_bottom = 16.0
	_root.add_child(_crosshair)

	_look_hint = PanelContainer.new()
	_look_hint.add_theme_stylebox_override("panel", UiKit.panel_style(Color(0.03, 0.043, 0.06, 0.86), UiKit.COLOR_LINE, 4, 1, 14.0, 7.0, false))
	_look_hint.anchor_left = 0.5
	_look_hint.anchor_top = 0.5
	_look_hint.anchor_right = 0.5
	_look_hint.anchor_bottom = 0.5
	_look_hint.offset_left = -216.0
	_look_hint.offset_right = 216.0
	_look_hint.offset_top = 54.0
	_look_hint.offset_bottom = 90.0
	_look_hint.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_look_hint.visible = false
	_root.add_child(_look_hint)
	var lh := UiKit.make_label("CLICK TO LOOK AROUND   ·   ESC RELEASES THE CURSOR", 11, UiKit.COLOR_GOLD_PALE, 3, 0.35)
	lh.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	lh.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_look_hint.add_child(lh)


func _build_interact_prompt() -> void:
	## Centre-bottom "F — Open front door" prompt, shown while a walk-in door is targeted.
	_interact_panel = PanelContainer.new()
	_interact_panel.name = "InteractPrompt"
	_interact_panel.add_theme_stylebox_override("panel", UiKit.panel_style(Color(0.035, 0.047, 0.060, 0.94), Color(0.90, 0.68, 0.36, 0.85), 9, 1, 16.0, 11.0, true))
	_interact_panel.anchor_left = 0.5
	_interact_panel.anchor_top = 1.0
	_interact_panel.anchor_right = 0.5
	_interact_panel.anchor_bottom = 1.0
	_interact_panel.offset_left = -270.0
	_interact_panel.offset_right = 270.0
	_interact_panel.offset_top = -166.0
	_interact_panel.offset_bottom = -86.0
	_interact_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_interact_panel.visible = false
	_root.add_child(_interact_panel)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 13)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_interact_panel.add_child(row)
	var key_cap := PanelContainer.new()
	key_cap.add_theme_stylebox_override("panel", UiKit.panel_style(Color("#e5b769"), Color("#f1d6a4"), 6, 1, 11.0, 4.0, false))
	key_cap.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	key_cap.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_interact_key = UiKit.make_label("F", 19, Color("#16120c"), 0, 0.35)
	_interact_key.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_interact_key.custom_minimum_size = Vector2(22.0, 0.0)
	key_cap.add_child(_interact_key)
	row.add_child(key_cap)
	var col := VBoxContainer.new()
	col.add_theme_constant_override("separation", 2)
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	col.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(col)
	_interact_action = UiKit.make_label("Open front door", 17, UiKit.COLOR_CREAM, 0, 0.2)
	_interact_action.clip_text = true
	col.add_child(_interact_action)
	_interact_detail = UiKit.make_label("WILLOW COTTAGE  ·  Living & Kitchen", 10, UiKit.COLOR_GOLD_PALE, 2, 0.35)
	_interact_detail.clip_text = true
	col.add_child(_interact_detail)


func _panel(bg: Color = UiKit.COLOR_PANEL_SOFT, border: Color = UiKit.COLOR_LINE, pad_x: float = 14.0, pad_y: float = 10.0, shadow: bool = true) -> PanelContainer:
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", UiKit.panel_style(bg, border, 6, 1, pad_x, pad_y, shadow))
	p.mouse_filter = Control.MOUSE_FILTER_STOP
	return p


func _build_top_bar() -> void:
	var top := HBoxContainer.new()
	top.anchor_right = 1.0
	top.offset_left = 24.0
	top.offset_top = 16.0
	top.offset_right = -24.0
	top.offset_bottom = 78.0
	top.add_theme_constant_override("separation", 10)
	top.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(top)

	# Brand / location pill
	var brand := _panel(Color(0.035, 0.048, 0.065, 0.9), UiKit.COLOR_LINE, 14.0, 8.0)
	brand.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	brand.mouse_filter = Control.MOUSE_FILTER_IGNORE
	top.add_child(brand)
	var brand_row := HBoxContainer.new()
	brand_row.add_theme_constant_override("separation", 10)
	brand_row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	brand.add_child(brand_row)
	var icon_tex := _load_tex("res://assets/ui/tetra-icon.png")
	if icon_tex != null:
		var icon := TextureRect.new()
		icon.texture = icon_tex
		icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		icon.custom_minimum_size = Vector2(26.0, 26.0)
		icon.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
		brand_row.add_child(icon)
	brand_row.add_child(_vc(UiKit.make_label("TETRA", 16, UiKit.COLOR_GOLD_LIGHT, 6, 0.6)))
	brand_row.add_child(_vc(UiKit.make_label("|", 14, UiKit.COLOR_FAINT)))
	_loc_label = _vc(UiKit.make_label("LOWER THIRD · INNANGAARD", 12, UiKit.COLOR_CREAM, 3, 0.25))
	brand_row.add_child(_loc_label)

	var sp1 := Control.new()
	sp1.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sp1.mouse_filter = Control.MOUSE_FILTER_IGNORE
	top.add_child(sp1)

	# Live / online pill
	var online := _panel(Color(0.035, 0.048, 0.065, 0.82), UiKit.COLOR_LINE_SOFT, 12.0, 7.0, false)
	online.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	online.mouse_filter = Control.MOUSE_FILTER_IGNORE
	top.add_child(online)
	var online_row := HBoxContainer.new()
	online_row.add_theme_constant_override("separation", 8)
	online_row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	online.add_child(online_row)
	_live_dot = ColorRect.new()
	_live_dot.color = UiKit.COLOR_GREEN
	_live_dot.custom_minimum_size = Vector2(7.0, 7.0)
	_live_dot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_live_dot.mouse_filter = Control.MOUSE_FILTER_IGNORE
	online_row.add_child(_live_dot)
	_online_label = _vc(UiKit.make_label("1 ONLINE  ·  0 NPCS", 11, UiKit.COLOR_GREEN, 2, 0.3))
	online_row.add_child(_online_label)

	var sp2 := Control.new()
	sp2.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sp2.mouse_filter = Control.MOUSE_FILTER_IGNORE
	top.add_child(sp2)

	# Clock + weather pill
	var clock_panel := _panel(Color(0.035, 0.048, 0.065, 0.86), UiKit.COLOR_LINE, 14.0, 8.0)
	clock_panel.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	clock_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	top.add_child(clock_panel)
	var clock_row := HBoxContainer.new()
	clock_row.add_theme_constant_override("separation", 10)
	clock_row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	clock_panel.add_child(clock_row)
	clock_row.add_child(_vc(UiKit.make_label("◷", 14, UiKit.COLOR_GOLD_LIGHT)))
	_clock_label = _vc(UiKit.make_label("BLOOM  ·  DAY 1  ·  06:00", 12, UiKit.COLOR_CREAM, 2))
	clock_row.add_child(_clock_label)
	clock_row.add_child(_vc(UiKit.make_label("|", 13, UiKit.COLOR_FAINT)))
	_weather_label = _vc(UiKit.make_label("Blistering Clear  ·  36°C", 12, UiKit.COLOR_GOLD_LIGHT, 1))
	clock_row.add_child(_weather_label)

	var leave := Button.new()
	leave.text = "LEAVE"
	leave.custom_minimum_size = Vector2(76.0, 34.0)
	UiKit.apply_button(leave, false, true)
	leave.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	leave.tooltip_text = "Disconnect and return to the gate"
	leave.pressed.connect(func() -> void: leave_requested.emit())
	top.add_child(leave)


func _build_character_column() -> void:
	var col := VBoxContainer.new()
	col.anchor_bottom = 1.0
	col.offset_left = 24.0
	col.offset_top = 92.0
	col.offset_right = 344.0
	col.offset_bottom = -180.0
	col.add_theme_constant_override("separation", 10)
	col.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(col)

	var panel := _panel()
	col.add_child(panel)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 6)
	panel.add_child(v)

	var head := HBoxContainer.new()
	v.add_child(head)
	head.add_child(UiKit.make_label("CHARACTER", 10, UiKit.COLOR_GOLD_LIGHT, 4, 0.55))
	var hs := Control.new()
	hs.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(hs)
	_level_label = UiKit.make_label("LV 1", 11, UiKit.COLOR_GOLD_LIGHT, 2, 0.45)
	head.add_child(_level_label)

	_name_label = UiKit.make_label("Traveler", 25, UiKit.COLOR_CREAM, 1, 0.55)
	_name_label.clip_text = true
	v.add_child(_name_label)
	_sub_label = UiKit.make_label("Lower Working  ·  Milena of Love", 13, UiKit.COLOR_GOLD_LIGHT, 1)
	_sub_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	v.add_child(_sub_label)
	_trade_label = UiKit.make_label("Trade: —", 12, UiKit.COLOR_MUTED)
	v.add_child(_trade_label)

	v.add_child(UiKit.make_spacer(2.0))
	v.add_child(UiKit.make_rule())
	v.add_child(UiKit.make_spacer(2.0))

	v.add_child(_stat_row("HEALTH", "health", UiKit.COLOR_GREEN))
	v.add_child(_stat_row("STAMINA", "stamina", UiKit.COLOR_GOLD_LIGHT))
	v.add_child(_stat_row("WATER", "water", UiKit.COLOR_CYAN))

	v.add_child(UiKit.make_spacer(2.0))
	v.add_child(UiKit.make_rule())
	v.add_child(UiKit.make_spacer(2.0))

	_meta_label = UiKit.make_label("AGE —  ·  VAAGI NONE  ·  DEBT 0 KR", 11, UiKit.COLOR_MUTED, 1)
	v.add_child(_meta_label)

	_waypoint_panel = _panel(Color(0.035, 0.048, 0.065, 0.82), UiKit.COLOR_LINE_SOFT, 13.0, 7.0, false)
	_waypoint_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_waypoint_panel.visible = false
	col.add_child(_waypoint_panel)
	var wp_row := HBoxContainer.new()
	wp_row.add_theme_constant_override("separation", 8)
	wp_row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_waypoint_panel.add_child(wp_row)
	wp_row.add_child(_vc(UiKit.make_label("◆", 12, UiKit.COLOR_GOLD_LIGHT)))
	_waypoint_label = _vc(UiKit.make_label("RECLOYSO QUARTER  ·  — m", 11, UiKit.COLOR_CREAM, 2, 0.3))
	wp_row.add_child(_waypoint_label)


func _stat_row(title: String, key: String, color: Color) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var l := UiKit.make_label(title, 10, UiKit.COLOR_MUTED, 2, 0.25)
	l.custom_minimum_size = Vector2(62.0, 0.0)
	l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(l)
	var bar := UiKit.make_bar(color)
	bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(bar)
	var val := UiKit.make_label("100", 11, UiKit.COLOR_CREAM)
	val.custom_minimum_size = Vector2(34.0, 0.0)
	val.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	val.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(val)
	_bars[key] = bar
	_bar_values[key] = val
	return row


func _build_quarter_column() -> void:
	var col := VBoxContainer.new()
	col.anchor_left = 1.0
	col.anchor_right = 1.0
	col.anchor_bottom = 1.0
	col.offset_left = -408.0
	col.offset_right = -24.0
	col.offset_top = 92.0
	col.offset_bottom = -214.0
	col.add_theme_constant_override("separation", 10)
	col.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(col)

	var panel := _panel()
	panel.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	col.add_child(panel)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 6)
	panel.add_child(v)

	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 8)
	v.add_child(head)
	head.add_child(UiKit.make_label("RECLOYSO QUARTER", 13, UiKit.COLOR_GOLD_LIGHT, 4, 0.55))
	var hs := Control.new()
	hs.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(hs)
	_quarter_header_count = UiKit.make_label("", 11, UiKit.COLOR_MUTED, 1)
	head.add_child(_quarter_header_count)

	var sub := UiKit.make_label("Innangaard  ·  buildings contributed for the Lower Third", 11, UiKit.COLOR_MUTED)
	sub.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	v.add_child(sub)
	v.add_child(UiKit.make_rule())

	_quarter_body = VBoxContainer.new()
	_quarter_body.add_theme_constant_override("separation", 5)
	v.add_child(_quarter_body)
	_refresh_quarter_body({})

	# --- Walk-in buildings card (Tetra Walk-In Kit enterables) ---------------------------
	_walkin_panel = _panel(Color(0.055, 0.050, 0.038, 0.90), UiKit.COLOR_LINE, 14.0, 10.0)
	_walkin_panel.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_walkin_panel.visible = false
	col.add_child(_walkin_panel)
	var wv := VBoxContainer.new()
	wv.add_theme_constant_override("separation", 5)
	wv.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_walkin_panel.add_child(wv)
	var whead := HBoxContainer.new()
	whead.add_theme_constant_override("separation", 8)
	whead.mouse_filter = Control.MOUSE_FILTER_IGNORE
	wv.add_child(whead)
	whead.add_child(UiKit.make_label("WALK-IN BUILDINGS", 12, UiKit.COLOR_GOLD_LIGHT, 4, 0.55))
	var wspace := Control.new()
	wspace.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	wspace.mouse_filter = Control.MOUSE_FILTER_IGNORE
	whead.add_child(wspace)
	_walkin_head = UiKit.make_label("", 10, UiKit.COLOR_MUTED, 1)
	whead.add_child(_walkin_head)
	var wsub := UiKit.make_label("Interim generated homes · west row by the spawn forecourt", 10, UiKit.COLOR_MUTED)
	wsub.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	wv.add_child(wsub)
	wv.add_child(UiKit.make_rule())
	_walkin_body = VBoxContainer.new()
	_walkin_body.add_theme_constant_override("separation", 4)
	_walkin_body.mouse_filter = Control.MOUSE_FILTER_IGNORE
	wv.add_child(_walkin_body)
	_walkin_dist = UiKit.make_label("", 10, UiKit.COLOR_GOLD_PALE, 1, 0.2)
	wv.add_child(_walkin_dist)


func _build_controls_panel() -> void:
	var panel := _panel(Color(0.035, 0.048, 0.065, 0.84), UiKit.COLOR_LINE_SOFT, 15.0, 10.0, false)
	panel.anchor_top = 1.0
	panel.anchor_bottom = 1.0
	panel.offset_left = 24.0
	panel.offset_right = 382.0
	panel.offset_top = -200.0
	panel.offset_bottom = -24.0
	panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(panel)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 4)
	v.mouse_filter = Control.MOUSE_FILTER_IGNORE
	panel.add_child(v)
	v.add_child(UiKit.make_label("CONTROLS", 10, UiKit.COLOR_GOLD_LIGHT, 4, 0.55))
	v.add_child(UiKit.make_spacer(1.0))
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 14)
	grid.add_theme_constant_override("v_separation", 3)
	grid.mouse_filter = Control.MOUSE_FILTER_IGNORE
	v.add_child(grid)
	for pair in [
		["W A S D", "Move"],
		["SHIFT", "Sprint"],
		["SPACE", "Jump"],
		["F", "Open / close a door"],
		["MOUSE", "Look around"],
		["ESC / CLICK", "Release / recapture cursor"],
		["LEAVE", "Return to the shard gate"],
	]:
		var key := UiKit.make_label(pair[0], 11, UiKit.COLOR_GOLD_PALE, 1, 0.35)
		key.custom_minimum_size = Vector2(104.0, 0.0)
		grid.add_child(key)
		grid.add_child(UiKit.make_label(pair[1], 11, UiKit.COLOR_MUTED))


func _build_log_panel() -> void:
	var panel := _panel(Color(0.035, 0.048, 0.065, 0.86), UiKit.COLOR_LINE_SOFT, 15.0, 10.0)
	panel.anchor_left = 1.0
	panel.anchor_top = 1.0
	panel.anchor_right = 1.0
	panel.anchor_bottom = 1.0
	panel.offset_left = -464.0
	panel.offset_right = -24.0
	panel.offset_top = -200.0
	panel.offset_bottom = -24.0
	panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(panel)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 5)
	v.mouse_filter = Control.MOUSE_FILTER_IGNORE
	panel.add_child(v)
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 8)
	head.mouse_filter = Control.MOUSE_FILTER_IGNORE
	v.add_child(head)
	head.add_child(UiKit.make_label("SHARD LOG", 10, UiKit.COLOR_GOLD_LIGHT, 4, 0.55))
	var hs := Control.new()
	hs.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hs.mouse_filter = Control.MOUSE_FILTER_IGNORE
	head.add_child(hs)
	head.add_child(UiKit.make_label("LIVE FEED", 9, UiKit.COLOR_FAINT, 3))
	v.add_child(UiKit.make_rule())
	_log_label = RichTextLabel.new()
	_log_label.bbcode_enabled = true
	_log_label.fit_content = false
	_log_label.scroll_active = false
	_log_label.selection_enabled = false
	_log_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_log_label.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_log_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_log_label.add_theme_font_size_override("normal_font_size", 12)
	_log_label.add_theme_constant_override("line_separation", 3)
	_log_label.add_theme_color_override("default_color", UiKit.COLOR_TEXT)
	v.add_child(_log_label)


func _build_loading_panel() -> void:
	_loading_panel = PanelContainer.new()
	_loading_panel.add_theme_stylebox_override("panel", UiKit.panel_style(Color(0.028, 0.04, 0.055, 0.93), UiKit.COLOR_LINE, 8, 1, 26.0, 20.0))
	_loading_panel.anchor_left = 0.5
	_loading_panel.anchor_top = 0.5
	_loading_panel.anchor_right = 0.5
	_loading_panel.anchor_bottom = 0.5
	_loading_panel.offset_left = -240.0
	_loading_panel.offset_right = 240.0
	_loading_panel.offset_top = -62.0
	_loading_panel.offset_bottom = 62.0
	_loading_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_loading_panel.visible = false
	_root.add_child(_loading_panel)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 9)
	_loading_panel.add_child(v)
	v.add_child(UiKit.make_label("STREAMING THE SHARD", 10, UiKit.COLOR_GOLD_LIGHT, 4, 0.55))
	_loading_status = UiKit.make_label("Contacting the world gateway…", 15, UiKit.COLOR_CREAM)
	_loading_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	v.add_child(_loading_status)
	_loading_bar = UiKit.make_bar(UiKit.COLOR_GOLD_LIGHT)
	_loading_bar.custom_minimum_size = Vector2(0.0, 6.0)
	_loading_bar.value = 0.0
	v.add_child(_loading_bar)
	_loading_sub = UiKit.make_label("Terrain is generated and owned by the Rust server.", 11, UiKit.COLOR_MUTED)
	v.add_child(_loading_sub)


func _vc(label: Label) -> Label:
	label.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return label


func _load_tex(path: String) -> Texture2D:
	if not FileAccess.file_exists(path):
		return null
	var img := Image.load_from_file(ProjectSettings.globalize_path(path))
	if img == null:
		return null
	return ImageTexture.create_from_image(img)


# ---------------------------------------------------------------------------
# Public API used by main.gd
# ---------------------------------------------------------------------------

func show_game(value: bool) -> void:
	_root.visible = value
	if not value:
		_loading_panel.visible = false
		_look_hint.visible = false
		if _interact_panel != null:
			_interact_panel.visible = false
			_interact_visible = false


func is_shown() -> bool:
	return _root.visible


func clear_log() -> void:
	_log_entries.clear()
	_render_log()


func add_log(text: String, tone: String = "info") -> void:
	var clean := text.strip_edges()
	if clean == "":
		return
	if _log_entries.size() >= MAX_LOG_ROWS + 2:
		# Keep a little history so removing the oldest row does not reorder the visible set.
		_log_entries = _log_entries.slice(0, MAX_LOG_ROWS + 1)
	var stamp := _clock_text
	if stamp == "":
		var t := Time.get_time_dict_from_system()
		stamp = "%02d:%02d" % [int(t.hour), int(t.minute)]
	_log_entries.push_front({"text": clean.replace("[", "[lb]"), "tone": tone, "stamp": stamp})
	if _log_entries.size() > MAX_LOG_ROWS:
		_log_entries.resize(MAX_LOG_ROWS)
	_render_log()


func _render_log() -> void:
	if _log_label == null:
		return
	var lines: Array[String] = []
	for e in _log_entries:
		var col: String = TONE_COLORS.get(str(e.tone), "#e4dfd5")
		lines.append("[color=#7b8792]%s[/color]  [color=%s]%s[/color]" % [str(e.stamp), col, str(e.text)])
	_log_label.text = "\n".join(lines)


func set_loading(show: bool, status_text: String = "", progress: float = 0.0, sub_text: String = "") -> void:
	_loading_panel.visible = show
	if not show:
		return
	if status_text != "":
		_loading_status.text = status_text
	_loading_bar.value = clampf(progress, 0.0, 1.0) * 100.0
	if sub_text != "":
		_loading_sub.text = sub_text


func set_look_hint(show: bool) -> void:
	_look_hint.visible = show


func set_character(sheet: Dictionary, region_key: String) -> void:
	var name_text := str(sheet.get("name", "Traveler"))
	var saint_key := str(sheet.get("saint", ""))
	var class_key := str(sheet.get("social_class", ""))
	var pos_v: Variant = sheet.get("pos", {})
	var pos: Dictionary = pos_v if typeof(pos_v) == TYPE_DICTIONARY else {}
	var face := str(pos.get("face", "Innangaard"))
	_current_face = face
	_name_label.text = name_text
	var sub_parts: Array[String] = []
	if class_key != "":
		sub_parts.append(UiKit.class_label(class_key))
	if saint_key != "":
		sub_parts.append(UiKit.saint_label(saint_key))
	_sub_label.text = "  ·  ".join(sub_parts) if not sub_parts.is_empty() else "Unassigned wanderer"
	var trade := str(sheet.get("trade", ""))
	_trade_label.text = "Trade: %s" % (trade if trade != "" else "—")
	_level_label.text = "LV %d" % int(sheet.get("level", 1))
	var vaagi := str(sheet.get("vaagi", "None"))
	var age := int(sheet.get("age_years", 29))
	var debt := int(sheet.get("debt_kronor", 0))
	_meta_label.text = "AGE %d  ·  VAAGI %s  ·  DEBT %s KR" % [age, str(VAAGI_LABELS.get(vaagi, vaagi)).to_upper(), UiKit.format_int(debt)]
	# Region + face chip in the top-left brand pill.
	_loc_label.text = "%s  ·  %s" % [UiKit.region_label(region_key).to_upper(), face.to_upper()]
	# Metabolism bars (0..100).
	var meta_v: Variant = sheet.get("metabolism", {})
	var meta: Dictionary = meta_v if typeof(meta_v) == TYPE_DICTIONARY else {}
	var health := clampf(float(meta.get("health", 100.0)), 0.0, 100.0)
	var stamina := clampf(float(meta.get("stamina_pct", 100.0)), 0.0, 100.0)
	var water := clampf((float(meta.get("water_ml", 2800.0)) / 3200.0) * 100.0, 0.0, 100.0)
	_set_bar("health", health)
	_set_bar("stamina", stamina)
	_set_bar("water", water)


func _set_bar(key: String, value: float) -> void:
	if _bars.has(key):
		(_bars[key] as ProgressBar).value = value
	if _bar_values.has(key):
		(_bar_values[key] as Label).text = str(int(round(value)))


func set_clock(clock: Dictionary, weather: Dictionary, face_key: String, elevation_m: float) -> void:
	if clock.is_empty():
		return
	var elapsed := float(clock.get("elapsed_sim_seconds", 21600.0))
	var cfg: Dictionary = clock.get("config", {}) if typeof(clock.get("config", {})) == TYPE_DICTIONARY else {}
	var bloom := maxf(float(cfg.get("bloom_days", 365)), 1.0)
	var morker := maxf(float(cfg.get("morker_days", 730)), 1.0)
	var total_days := bloom + morker
	var total_day := int(floor(elapsed / 86400.0))
	var doy := int(fposmod(float(total_day), total_days))
	var season := "Bloom" if doy < int(bloom) else "Morker"
	var override: Variant = clock.get("dev_season_override", null)
	if override != null:
		season = str(override)
	var tod := fposmod(elapsed, 86400.0) / 86400.0
	var hh := int(floor(tod * 24.0)) % 24
	var mm := int(floor(fposmod(tod * 24.0, 1.0) * 60.0)) % 60
	_clock_text = "%02d:%02d" % [hh, mm]
	var day_in_season := doy + 1 if season == "Bloom" else maxi(doy - int(bloom) + 1, 1)
	_clock_label.text = "%s  ·  DAY %d  ·  %s" % [season.to_upper(), day_in_season, _clock_text]
	# Weather + ambient temperature (mirrors Tetra's simple seasonal table for display only).
	var wk := str(weather.get("kind", "BlisteringClear"))
	var w_override: Variant = weather.get("dev_override", null)
	if w_override != null:
		wk = str(w_override)
	var base_temp := 20.0
	match face_key:
		"Innangaard":
			base_temp = 36.0 if season == "Bloom" else 7.0
		"Chasma":
			base_temp = 44.0 if season == "Bloom" else -4.0
		"Perata":
			base_temp = 8.0 if season == "Bloom" else -22.0
		"Neder":
			base_temp = -18.0
	var offsets := {
		"BlisteringClear": 4.0, "SmogBreak": -5.0, "DryStorm": -2.0, "WildfireHaze": 5.5,
		"DeadCalmDark": 0.0, "ColdMist": -3.5, "ChasmaDust": -1.5, "MountainSnow": -8.0,
	}
	var temp := base_temp - (maxf(elevation_m, 0.0) / 100.0) * 1.4 + float(offsets.get(wk, 0.0))
	_weather_label.text = "%s  ·  %d°C" % [UiKit.weather_label(wk), int(round(temp))]


func set_online(players: int, npcs: int) -> void:
	_online_label.text = "%d ONLINE  ·  %d %s" % [players, npcs, "NPC" if npcs == 1 else "NPCS"]


func set_quarter(info: Dictionary) -> void:
	_has_quarter = bool(info.get("available", false)) and int(info.get("placed", 0)) > 0
	# The HUD waypoint points at the heart of the square (centroid), not the spawn anchor.
	var wp_v: Variant = info.get("centroid", info.get("anchor", Vector2.ZERO))
	if typeof(wp_v) == TYPE_VECTOR2 and _has_quarter:
		_waypoint_face = str(info.get("face", "Innangaard"))
		_waypoint_x = (wp_v as Vector2).x
		_waypoint_z = (wp_v as Vector2).y
	_waypoint_panel.visible = _has_quarter
	_refresh_quarter_body(info)
	if _has_quarter:
		_waypoint_label.text = "RECLOYSO QUARTER  ·  — m"


func set_waypoint_distance(meters: float) -> void:
	if not _has_quarter:
		return
	if meters < 0.0:
		_waypoint_label.text = "RECLOYSO QUARTER"
		return
	var compass := _compass_to(_waypoint_x, _waypoint_z)
	_waypoint_label.text = "RECLOYSO QUARTER  ·  %d m %s" % [int(round(meters)), compass]


func get_waypoint() -> Dictionary:
	return {"has": _has_quarter, "face": _waypoint_face, "x": _waypoint_x, "z": _waypoint_z}


func _compass_to(x: float, z: float) -> String:
	if _player_lookup.is_empty():
		return ""
	var px := float(_player_lookup["x"])
	var pz := float(_player_lookup["z"])
	var dx := x - px
	var dz := z - pz
	# Forward at yaw 0 is -Z; positive yaw turns toward +X? Use a simple screen-relative label.
	var yaw := float(_player_lookup["yaw"])
	var fwd := Vector3(-sin(yaw), 0.0, -cos(yaw))
	var right := Vector3(cos(yaw), 0.0, -sin(yaw))
	var d := Vector3(dx, 0.0, dz)
	if d.length() < 0.01:
		return "here"
	var f := d.dot(fwd) / d.length()
	var r := d.dot(right) / d.length()
	if f >= 0.5:
		return "ahead"
	if f <= -0.5:
		return "behind"
	if r >= 0.0:
		return "right"
	return "left"

var _player_lookup: Dictionary = {}


func update_player_lookup(x: float, z: float, yaw: float) -> void:
	_player_lookup = {"x": x, "z": z, "yaw": yaw}


func _refresh_quarter_body(info: Dictionary) -> void:
	if _quarter_body == null:
		return
	for c in _quarter_body.get_children():
		c.queue_free()
	var available := bool(info.get("available", false))
	var assets_v: Variant = info.get("assets", [])
	var assets: Array = assets_v if typeof(assets_v) == TYPE_ARRAY else []
	var placed := int(info.get("placed", 0))
	var total_placements := int(info.get("placements", 0))
	var tris := int(info.get("triangles_placed", 0))
	if not available and assets.is_empty():
		_quarter_header_count.text = ""
		var msg := "Awaiting the building export.\nPlace manifest.json and layouts/quarter.json in recloyso/ and the quarter will rise here."
		var reason := str(info.get("reason", ""))
		if reason != "":
			msg += "\n\n" + reason
		var l := UiKit.make_label(msg, 12, UiKit.COLOR_MUTED)
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_quarter_body.add_child(l)
		return
	_quarter_header_count.text = "%d BLDG  ·  %s TRIS" % [placed, UiKit.compact_number(tris).to_upper()] if placed > 0 else "NOT PLACED"
	if placed == 0:
		var why := str(info.get("reason", ""))
		if int(info.get("other_face", 0)) > 0:
			why = "The quarter stands on %s; you are exploring %s. Join Lower Third to walk it." % [str(info.get("face", "Innangaard")), _current_face]
		elif not bool(info.get("layout_found", false)):
			why = "Layout pending — manifest loaded, waiting for layouts/quarter.json."
		var l2 := UiKit.make_label(("Quarter not placed yet. " + why).strip_edges(), 12, UiKit.COLOR_MUTED)
		l2.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_quarter_body.add_child(l2)
	else:
		var summary := "%d buildings on %d placements  ·  %d assets submitted" % [placed, total_placements, assets.size()]
		var sl := UiKit.make_label(summary, 11, UiKit.COLOR_MUTED)
		sl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_quarter_body.add_child(sl)
	var placed_list: Array = []
	for a in assets:
		if typeof(a) == TYPE_DICTIONARY and int((a as Dictionary).get("placed", 0)) > 0:
			placed_list.append(a)
	# Show the biggest / hero buildings first, cap the list so the HUD does not cover the
	# scene; the header still reports totals for every placement.
	placed_list.sort_custom(func(x: Dictionary, y: Dictionary) -> bool:
		var tx := int(x.get("triangles", 0))
		var ty := int(y.get("triangles", 0))
		if tx == ty:
			return str(x.get("name", "")) < str(y.get("name", ""))
		return tx > ty
	)
	var shown := 0
	for a in placed_list:
		if shown >= MAX_QUARTER_ROWS:
			break
		var ad: Dictionary = a
		var count := int(ad.get("placed", 0))
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 7)
		row.mouse_filter = Control.MOUSE_FILTER_IGNORE
		_quarter_body.add_child(row)
		var dot := UiKit.make_label("▪", 11, UiKit.COLOR_GOLD_LIGHT)
		dot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(dot)
		var nm := UiKit.make_label(str(ad.get("name", ad.get("id", "?"))), 12, UiKit.COLOR_CREAM)
		nm.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		nm.clip_text = true
		row.add_child(nm)
		var tri := int(ad.get("triangles", 0))
		if tri > 0:
			row.add_child(_vc(UiKit.make_label(UiKit.compact_number(tri) + " tris", 10, UiKit.COLOR_FAINT)))
		row.add_child(_vc(UiKit.make_label("×%d" % count, 11, UiKit.COLOR_GOLD_LIGHT)))
		shown += 1
	var hidden_count := placed_list.size() - shown
	if hidden_count > 0:
		var more_text := "  + %d more in the catalog  ·  %d assets submitted" % [hidden_count, assets.size()]
		var more_l := UiKit.make_label(more_text, 11, UiKit.COLOR_MUTED)
		more_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_quarter_body.add_child(more_l)
	var missing: Variant = info.get("missing_assets", [])
	var failed: Variant = info.get("failed_files", [])
	var notes: Array[String] = []
	if typeof(missing) == TYPE_ARRAY and (missing as Array).size() > 0:
		notes.append("%d placement(s) reference unknown asset ids" % (missing as Array).size())
	if typeof(failed) == TYPE_ARRAY and (failed as Array).size() > 0:
		notes.append("%d GLB file(s) missing or unreadable" % (failed as Array).size())
	if typeof(info.get("other_face", 0)) == TYPE_INT and int(info.get("other_face", 0)) > 0:
		notes.append("%d placement(s) on another face" % int(info.get("other_face", 0)))
	if not notes.is_empty():
		var nl := UiKit.make_label(" · ".join(notes), 10, UiKit.COLOR_AMBER)
		nl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_quarter_body.add_child(nl)


# ---------------------------------------------------------------------------
# Walk-in buildings: F prompt + Walk-in card
# ---------------------------------------------------------------------------

func set_interact_prompt(show_it: bool, action: String = "", detail: String = "", key: String = "F") -> void:
	## Centre-bottom prompt: [F]  Open front door  /  WILLOW COTTAGE · Living & Kitchen.
	if _interact_panel == null:
		return
	if _interact_panel.visible != show_it:
		_interact_panel.visible = show_it
	_interact_visible = show_it
	if show_it:
		if _interact_action.text != action:
			_interact_action.text = action
		if _interact_detail.text != detail:
			_interact_detail.text = detail
		if _interact_key.text != key:
			_interact_key.text = key


func interact_prompt_visible() -> bool:
	return _interact_visible


func set_enterables(info: Dictionary) -> void:
	## Populates the WALK-IN BUILDINGS card from world.get_enterables_info().
	if _walkin_panel == null:
		return
	_walkin_have = bool(info.get("available", false)) and int(info.get("placed", 0)) > 0
	_walkin_panel.visible = _walkin_have
	for c in _walkin_body.get_children():
		c.queue_free()
	if not _walkin_have:
		return
	var buildings: Array = info.get("buildings", []) if typeof(info.get("buildings", [])) == TYPE_ARRAY else []
	_walkin_head.text = "%d BLDG  ·  %d DOORS  ·  %s TRIS" % [int(info.get("placed", 0)), int(info.get("doors", 0)), UiKit.compact_number(int(info.get("triangles", 0))).to_upper()]
	for b_v in buildings:
		if typeof(b_v) != TYPE_DICTIONARY:
			continue
		var b: Dictionary = b_v
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 7)
		row.mouse_filter = Control.MOUSE_FILTER_IGNORE
		_walkin_body.add_child(row)
		var dot := UiKit.make_label("▪", 11, UiKit.COLOR_GOLD_LIGHT)
		dot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(dot)
		var nm := UiKit.make_label(str(b.get("name", b.get("id", "?"))), 12, UiKit.COLOR_CREAM)
		nm.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		nm.clip_text = true
		row.add_child(nm)
		var door_infos: Array = b.get("doors", []) if typeof(b.get("doors", [])) == TYPE_ARRAY else []
		row.add_child(_vc(UiKit.make_label("%d %s" % [door_infos.size(), "door" if door_infos.size() == 1 else "doors"], 10, UiKit.COLOR_FAINT)))
		var rooms_v: Array = b.get("rooms", []) if typeof(b.get("rooms", [])) == TYPE_ARRAY else []
		if rooms_v.size() > 0:
			var rl := UiKit.make_label("     " + "  /  ".join(rooms_v), 10, UiKit.COLOR_MUTED)
			rl.clip_text = true
			_walkin_body.add_child(rl)
	_walkin_dist.text = "F opens / closes every door"


func set_enterables_target(x: float, z: float) -> void:
	_walkin_target_x = x
	_walkin_target_z = z
	_walkin_target_face = _current_face


func set_enterables_distance(meters: float) -> void:
	if not _walkin_have or _walkin_dist == null:
		return
	if meters < 0.0:
		_walkin_dist.text = "F opens / closes every door"
		return
	var compass := _compass_to(_walkin_target_x, _walkin_target_z)
	_walkin_dist.text = "NEAREST DOOR  ·  %d m %s  ·  F to open" % [int(round(meters)), compass]


func _process(_delta: float) -> void:
	if not _root.visible or _live_dot == null:
		return
	var pulse := 0.62 + 0.38 * (0.5 + 0.5 * sin(float(Time.get_ticks_msec()) / 420.0))
	_live_dot.modulate.a = pulse
