extends CanvasLayer
## Landing / connection screen: Tetra identity, hero art, handle + server + region + disposition,
## connection status and retry. Purely presentational; main.gd owns the network.

signal connect_requested(handle: String, server_url: String, region: String, disposition: String)
signal quit_requested()

const UiKit = preload("res://scripts/ui_kit.gd")
const HERO_PATH := "res://assets/ui/tetra-hero.png"
const ICON_PATH := "res://assets/ui/tetra-icon.png"
const DEFAULT_SERVER := "ws://127.0.0.1:8080/ws"

var _root: Control
var _handle_edit: LineEdit
var _server_edit: LineEdit
var _region_option: OptionButton
var _disposition_option: OptionButton
var _connect_button: Button
var _quit_button: Button
var _status_label: Label
var _status_dot: ColorRect
var _busy: bool = false
var _tone: String = "idle"


func _ready() -> void:
	layer = 20
	_build()
	_apply_status("Enter a handle and step through the gate.", "idle")


func _build() -> void:
	_root = Control.new()
	_root.name = "MenuRoot"
	_root.anchor_right = 1.0
	_root.anchor_bottom = 1.0
	_root.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(_root)

	# --- Backdrop: hero art + legibility tints ----------------------------------------
	var hero := TextureRect.new()
	hero.texture = _load_tex(HERO_PATH)
	hero.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	hero.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
	hero.anchor_right = 1.0
	hero.anchor_bottom = 1.0
	hero.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(hero)

	var tint := ColorRect.new()
	tint.color = Color(0.015, 0.022, 0.032, 0.30)
	tint.anchor_right = 1.0
	tint.anchor_bottom = 1.0
	tint.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(tint)

	var g := Gradient.new()
	g.set_color(0, Color(0.012, 0.018, 0.026, 0.98))
	g.set_color(1, Color(0.012, 0.018, 0.026, 0.0))
	g.add_point(0.52, Color(0.012, 0.018, 0.026, 0.88))
	g.add_point(0.82, Color(0.012, 0.018, 0.026, 0.28))
	var gt := GradientTexture2D.new()
	gt.gradient = g
	gt.width = 512
	gt.height = 8
	gt.fill = GradientTexture2D.FILL_LINEAR
	gt.fill_from = Vector2(0.0, 0.5)
	gt.fill_to = Vector2(1.0, 0.5)
	var grad := TextureRect.new()
	grad.texture = gt
	grad.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	grad.stretch_mode = TextureRect.STRETCH_SCALE
	grad.anchor_right = 0.78
	grad.anchor_bottom = 1.0
	grad.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(grad)

	var bottom_fade := ColorRect.new()
	bottom_fade.color = Color(0.012, 0.018, 0.026, 0.72)
	bottom_fade.anchor_top = 1.0
	bottom_fade.anchor_right = 1.0
	bottom_fade.anchor_bottom = 1.0
	bottom_fade.offset_top = -46.0
	bottom_fade.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(bottom_fade)

	# --- Top bar ----------------------------------------------------------------------
	var top := HBoxContainer.new()
	top.anchor_right = 1.0
	top.offset_left = 64.0
	top.offset_top = 40.0
	top.offset_right = -64.0
	top.offset_bottom = 82.0
	top.add_theme_constant_override("separation", 12)
	top.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(top)

	var icon_tex := _load_tex(ICON_PATH)
	if icon_tex != null:
		var icon := TextureRect.new()
		icon.texture = icon_tex
		icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		icon.custom_minimum_size = Vector2(30.0, 30.0)
		icon.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
		top.add_child(icon)
	top.add_child(_center_v(UiKit.make_label("TETRA", 19, UiKit.COLOR_GOLD_LIGHT, 7, 0.6)))
	top.add_child(_center_v(UiKit.make_label("·", 16, UiKit.COLOR_FAINT)))
	top.add_child(_center_v(UiKit.make_label("THE FOUR-FACED WORLD · SHARD GATE", 11, UiKit.COLOR_MUTED, 3)))
	var top_spacer := Control.new()
	top_spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top_spacer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	top.add_child(top_spacer)
	top.add_child(_center_v(UiKit.make_label("GODOT 4.8  ·  VERTICAL SLICE", 11, UiKit.COLOR_FAINT, 3)))

	# --- Main content column ------------------------------------------------------------
	var content := VBoxContainer.new()
	content.anchor_bottom = 1.0
	content.offset_left = 76.0
	content.offset_top = 92.0
	content.offset_right = 806.0
	content.offset_bottom = -58.0
	content.alignment = BoxContainer.ALIGNMENT_CENTER
	content.add_theme_constant_override("separation", 0)
	content.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(content)

	content.add_child(UiKit.make_label("INNANGAARD  ·  CHASMA  ·  PERATA  ·  NEDER", 12, UiKit.COLOR_GOLD_LIGHT, 4, 0.35))

	var title := UiKit.make_label("TETRA", 122, UiKit.COLOR_GOLD_LIGHT, 20, 0.55)
	title.add_theme_color_override("font_shadow_color", Color(0.0, 0.0, 0.0, 0.55))
	title.add_theme_constant_override("shadow_offset_x", 0)
	title.add_theme_constant_override("shadow_offset_y", 5)
	title.add_theme_constant_override("shadow_outline_size", 10)
	title.custom_minimum_size = Vector2(0.0, 150.0)
	title.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	content.add_child(title)

	var sub_row := HBoxContainer.new()
	sub_row.add_theme_constant_override("separation", 14)
	sub_row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	content.add_child(sub_row)
	sub_row.add_child(UiKit.make_label("THE FOUR-FACED WORLD", 20, UiKit.COLOR_CREAM, 6, 0.4))
	sub_row.add_child(_center_v(UiKit.make_label("—", 18, UiKit.COLOR_GOLD)))
	sub_row.add_child(_center_v(UiKit.make_label("WALK THE SHARD", 13, UiKit.COLOR_MUTED, 4)))

	var desc := UiKit.make_label("A living shard simulated in Rust, presented in Godot. Step through the gate into the Lower Third in first person — a street of lamps, a living roster of neighbours, and the RecloySo quarter waiting to be walked.", 15, Color(0.87, 0.85, 0.81, 0.92))
	desc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	desc.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	desc.custom_minimum_size = Vector2(0.0, 48.0)
	desc.add_theme_constant_override("line_spacing", 5)
	content.add_child(UiKit.make_spacer(12.0))
	content.add_child(desc)
	content.add_child(UiKit.make_spacer(24.0))

	# --- Gate form panel -----------------------------------------------------------------
	var form_panel := PanelContainer.new()
	form_panel.add_theme_stylebox_override("panel", UiKit.panel_style(Color(0.027, 0.039, 0.055, 0.90), UiKit.COLOR_LINE, 8, 1, 22.0, 18.0))
	form_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	content.add_child(form_panel)
	var form := VBoxContainer.new()
	form.add_theme_constant_override("separation", 11)
	form_panel.add_child(form)

	var form_head := HBoxContainer.new()
	form_head.add_theme_constant_override("separation", 8)
	form.add_child(form_head)
	form_head.add_child(UiKit.make_label("SHARD GATE", 12, UiKit.COLOR_GOLD_LIGHT, 4, 0.6))
	form_head.add_child(_center_v(UiKit.make_label("·", 12, UiKit.COLOR_FAINT)))
	form_head.add_child(_center_v(UiKit.make_label("LIVE MULTIPLAYER", 11, UiKit.COLOR_MUTED, 3)))
	var head_spacer := Control.new()
	head_spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	form_head.add_child(head_spacer)
	form_head.add_child(_center_v(UiKit.make_label("NO ACCOUNT NEEDED", 10, UiKit.COLOR_FAINT, 3)))

	var handle_col := VBoxContainer.new()
	handle_col.add_theme_constant_override("separation", 5)
	handle_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	form.add_child(handle_col)
	handle_col.add_child(UiKit.make_label("HANDLE", 10, UiKit.COLOR_MUTED, 3))
	_handle_edit = LineEdit.new()
	_handle_edit.placeholder_text = "Your name on the shard"
	_handle_edit.max_length = 28
	_handle_edit.text = "Wanderer"
	UiKit.style_line_edit(_handle_edit)
	handle_col.add_child(_handle_edit)

	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 14)
	form.add_child(row)

	var region_col := VBoxContainer.new()
	region_col.add_theme_constant_override("separation", 5)
	region_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	region_col.size_flags_stretch_ratio = 1.15
	row.add_child(region_col)
	region_col.add_child(UiKit.make_label("REGION", 10, UiKit.COLOR_MUTED, 3))
	_region_option = OptionButton.new()
	UiKit.style_option_button(_region_option)
	for key in UiKit.REGION_KEYS:
		_region_option.add_item(UiKit.region_label(key))
	region_col.add_child(_region_option)

	var disp_col := VBoxContainer.new()
	disp_col.add_theme_constant_override("separation", 5)
	disp_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(disp_col)
	disp_col.add_child(UiKit.make_label("DISPOSITION", 10, UiKit.COLOR_MUTED, 3))
	_disposition_option = OptionButton.new()
	UiKit.style_option_button(_disposition_option)
	for key in UiKit.DISPOSITION_KEYS:
		_disposition_option.add_item(key)
	disp_col.add_child(_disposition_option)

	var server_col := VBoxContainer.new()
	server_col.add_theme_constant_override("separation", 5)
	server_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	form.add_child(server_col)
	server_col.add_child(UiKit.make_label("SHARD SERVER (WEBSOCKET)", 10, UiKit.COLOR_MUTED, 3))
	_server_edit = LineEdit.new()
	_server_edit.placeholder_text = DEFAULT_SERVER
	_server_edit.text = DEFAULT_SERVER
	UiKit.style_line_edit(_server_edit)
	server_col.add_child(_server_edit)

	_connect_button = Button.new()
	_connect_button.text = "ENTER THE SHARD   →"
	_connect_button.custom_minimum_size = Vector2(0.0, 48.0)
	UiKit.apply_button(_connect_button, true)
	form.add_child(_connect_button)

	var status_row := HBoxContainer.new()
	status_row.add_theme_constant_override("separation", 9)
	status_row.alignment = BoxContainer.ALIGNMENT_BEGIN
	form.add_child(status_row)
	_status_dot = ColorRect.new()
	_status_dot.custom_minimum_size = Vector2(7.0, 7.0)
	_status_dot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_status_dot.mouse_filter = Control.MOUSE_FILTER_IGNORE
	status_row.add_child(_status_dot)
	_status_label = UiKit.make_label("", 13, UiKit.COLOR_MUTED)
	_status_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_status_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	status_row.add_child(_status_label)

	content.add_child(UiKit.make_spacer(14.0))

	var foot_row := HBoxContainer.new()
	foot_row.add_theme_constant_override("separation", 10)
	foot_row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	content.add_child(foot_row)
	var renderer_note := "GODOT 4.8  ·  WEBGL 2  ·  RUST-AUTHORITATIVE SHARD" if OS.has_feature("web") else "GODOT 4.8  ·  FORWARD+  ·  RUST-AUTHORITATIVE SHARD"
	foot_row.add_child(_center_v(UiKit.make_label(renderer_note, 10, UiKit.COLOR_FAINT, 2)))
	var foot_spacer := Control.new()
	foot_spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	foot_row.add_child(foot_spacer)
	_quit_button = Button.new()
	_quit_button.text = "QUIT"
	_quit_button.custom_minimum_size = Vector2(84.0, 34.0)
	UiKit.apply_button(_quit_button, false, true)
	foot_row.add_child(_quit_button)

	# --- Bottom-right caption + face chips ------------------------------------------------
	var footer := VBoxContainer.new()
	footer.anchor_left = 1.0
	footer.anchor_top = 1.0
	footer.anchor_right = 1.0
	footer.anchor_bottom = 1.0
	footer.offset_left = -560.0
	footer.offset_right = -64.0
	footer.offset_top = -112.0
	footer.offset_bottom = -62.0
	footer.alignment = BoxContainer.ALIGNMENT_END
	footer.add_theme_constant_override("separation", 6)
	footer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(footer)

	var chips := HBoxContainer.new()
	chips.alignment = BoxContainer.ALIGNMENT_END
	chips.add_theme_constant_override("separation", 14)
	chips.mouse_filter = Control.MOUSE_FILTER_IGNORE
	footer.add_child(chips)
	var faces := ["Innangaard", "Chasma", "Perata", "Neder"]
	for i in range(faces.size()):
		var face_name: String = faces[i]
		chips.add_child(UiKit.make_label(face_name.to_upper(), 11, UiKit.FACE_COLORS[face_name], 4, 0.5))
		if i < faces.size() - 1:
			chips.add_child(_center_v(UiKit.make_label("·", 11, UiKit.COLOR_FAINT)))
	var credit := UiKit.make_label("Buildings: RecloySo submissions  ·  World & simulation: Tetra (Rust)", 11, Color(0.85, 0.82, 0.77, 0.75))
	credit.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	footer.add_child(credit)

	_connect_button.pressed.connect(_on_connect_pressed)
	_quit_button.pressed.connect(func() -> void: quit_requested.emit())
	_handle_edit.text_submitted.connect(func(_t: String) -> void: _on_connect_pressed())
	_server_edit.text_submitted.connect(func(_t: String) -> void: _on_connect_pressed())


func _center_v(label: Label) -> Label:
	label.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return label


func _load_tex(path: String) -> Texture2D:
	if not FileAccess.file_exists(path):
		return null
	var img := Image.load_from_file(ProjectSettings.globalize_path(path))
	if img == null:
		return null
	return ImageTexture.create_from_image(img)


func configure(handle: String, server_url: String, region: String, disposition: String) -> void:
	if _handle_edit == null:
		return
	var h := handle.strip_edges()
	if h != "":
		_handle_edit.text = h
	if server_url.strip_edges() != "":
		_server_edit.text = server_url.strip_edges()
	var ri := UiKit.REGION_KEYS.find(region)
	if ri < 0:
		ri = 0
	_region_option.select(ri)
	var di := UiKit.DISPOSITION_KEYS.find(disposition)
	if di < 0:
		di = 0
	_disposition_option.select(di)


func show_menu() -> void:
	visible = true
	if _busy:
		_set_busy_ui(false)
	if _handle_edit != null:
		_handle_edit.grab_focus.call_deferred()


func hide_menu() -> void:
	visible = false


func set_busy(busy: bool, status_text: String = "", tone: String = "info") -> void:
	if status_text != "":
		_apply_status(status_text, tone)
	_set_busy_ui(busy)


func _set_busy_ui(busy: bool) -> void:
	_busy = busy
	if _handle_edit == null:
		return
	_handle_edit.editable = not busy
	_server_edit.editable = not busy
	_region_option.disabled = busy
	_disposition_option.disabled = busy
	_connect_button.disabled = busy
	_quit_button.disabled = busy
	if busy:
		_connect_button.text = "CONNECTING TO SHARD…"
	else:
		_connect_button.text = ("RETRY CONNECTION   →" if _tone == "error" else "ENTER THE SHARD   →")


func notify_error(message: String) -> void:
	_set_busy_ui(false)
	_apply_status(message, "error")
	_connect_button.text = "RETRY CONNECTION   →"


func notify_status(message: String, tone: String = "info") -> void:
	_apply_status(message, tone)


func _apply_status(message: String, tone: String) -> void:
	_tone = tone
	if _status_label == null:
		return
	_status_label.text = message
	var dot := UiKit.COLOR_GOLD
	var txt := UiKit.COLOR_MUTED
	match tone:
		"good":
			dot = UiKit.COLOR_GREEN
			txt = Color(0.74, 0.84, 0.72)
		"error":
			dot = UiKit.COLOR_RED
			txt = Color(0.94, 0.66, 0.6)
		"info":
			dot = UiKit.COLOR_GOLD_LIGHT
			txt = Color(0.85, 0.83, 0.79)
		_:
			dot = UiKit.COLOR_GOLD
			txt = UiKit.COLOR_MUTED
	_status_dot.color = dot
	_status_label.add_theme_color_override("font_color", txt)


func _on_connect_pressed() -> void:
	if _busy:
		return
	var handle := _handle_edit.text.strip_edges()
	if handle == "":
		_apply_status("Enter a handle to join the shard.", "error")
		_handle_edit.grab_focus()
		return
	var server := _server_edit.text.strip_edges()
	if server == "":
		server = DEFAULT_SERVER
		_server_edit.text = server
	var ri := _region_option.selected
	if ri < 0 or ri >= UiKit.REGION_KEYS.size():
		ri = 0
	var di := _disposition_option.selected
	if di < 0 or di >= UiKit.DISPOSITION_KEYS.size():
		di = 0
	connect_requested.emit(handle, server, UiKit.REGION_KEYS[ri], UiKit.DISPOSITION_KEYS[di])
