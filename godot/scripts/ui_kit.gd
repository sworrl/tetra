extends RefCounted
## Tetra visual identity: shared palette, label tables and small Control style helpers.
## Used by menu.gd, hud.gd and world.gd so the client keeps one coherent look.
## The palette mirrors the existing Tetra site/branding: gold on cold slate, warm cream text.

const COLOR_BG := Color("#0a0d11")
const COLOR_PANEL := Color("#0d1219")
const COLOR_PANEL_SOFT := Color(0.047, 0.067, 0.090, 0.88)
const COLOR_GOLD := Color("#c28d42")
const COLOR_GOLD_LIGHT := Color("#e5b769")
const COLOR_GOLD_PALE := Color("#f1d6a4")
const COLOR_CREAM := Color("#ede4d0")
const COLOR_TEXT := Color("#e4dfd5")
const COLOR_MUTED := Color("#96a0aa")
const COLOR_FAINT := Color("#6c7782")
const COLOR_GREEN := Color("#a9c7a4")
const COLOR_CYAN := Color("#6dd6c2")
const COLOR_RED := Color("#f08372")
const COLOR_AMBER := Color("#f2b84b")
const COLOR_LINE := Color(0.76, 0.55, 0.26, 0.36)
const COLOR_LINE_SOFT := Color(1.0, 0.92, 0.78, 0.12)

const REGION_KEYS: Array[String] = ["LowerThird", "MolstadtOutskirts", "RailCorridor", "ChasmaFrontier"]
const DISPOSITION_KEYS: Array[String] = ["Compassionate", "Analytical", "Ambitious", "Mystic", "Defiant"]
const REGION_LABELS := {
	"LowerThird": "Lower Third",
	"MolstadtOutskirts": "Molstadt Outskirts",
	"RailCorridor": "VEGAB Rail Corridor",
	"ChasmaFrontier": "Chasma Frontier",
}
const REGION_BLURBS := {
	"LowerThird": "The RecloySo quarter · Innangaard",
	"MolstadtOutskirts": "City edge · Innangaard",
	"RailCorridor": "VEGAB rail line · Innangaard",
	"ChasmaFrontier": "Red shale frontier · Chasma",
}
const REGION_FACES := {
	"LowerThird": "Innangaard",
	"MolstadtOutskirts": "Innangaard",
	"RailCorridor": "Innangaard",
	"ChasmaFrontier": "Chasma",
}
const SAINT_LABELS := {
	"Milena": "Milena of Love",
	"Phobos": "Phobos of Truth",
	"Vlad": "Vlad of Power",
	"Valeda": "Valeda of Vaagi",
	"Unassigned": "Unassigned",
	"TheFifth": "The Fifth",
}
const SAINT_SHORT := {
	"Milena": "of Milena",
	"Phobos": "of Phobos",
	"Vlad": "of Vlad",
	"Valeda": "of Valeda",
	"Unassigned": "no saint",
	"TheFifth": "of The Fifth",
}
const CLASS_LABELS := {
	"Slums": "Slums",
	"LowerWorking": "Lower Working",
	"Middle": "Middle Class",
	"Upper": "Upper Class",
	"AsterholmFringe": "Asterholm Fringe",
}
const NPC_ROLE_LABELS := {
	"MolstadtCitizen": "Molstadt Citizen",
	"Shopkeeper": "Provisioner",
	"FornFemCleric": "Forn-Fem Cleric",
	"SlumScavenger": "Lower Third Scavenger",
	"VegabWarden": "VEGAB Security Warden",
	"ChasmaMiner": "Chasma Contract Miner",
	"FjellvikHoldout": "Fjellvik Holdout",
	"VaagiDrifter": "Road Drifter",
}
const WEATHER_LABELS := {
	"BlisteringClear": "Blistering Clear",
	"SmogBreak": "Smog Break",
	"DryStorm": "Dry Storm",
	"WildfireHaze": "Wildfire Haze",
	"DeadCalmDark": "Dead Calm Dark",
	"ColdMist": "Cold Mist",
	"ChasmaDust": "Chasma Dust",
	"MountainSnow": "Mountain Snow",
}
const FACE_COLORS := {
	"Innangaard": Color("#e5b769"),
	"Chasma": Color("#e0674d"),
	"Perata": Color("#8fbf7f"),
	"Neder": Color("#6ea6d8"),
}


static func spaced_font(glyph_spacing: int = 2, embolden: float = 0.0) -> FontVariation:
	var fv := FontVariation.new()
	fv.base_font = ThemeDB.fallback_font
	fv.spacing_glyph = glyph_spacing
	if embolden > 0.0:
		fv.variation_embolden = embolden
	return fv


static func make_label(text: String, size: int, color: Color, spacing: int = 0, embolden: float = 0.0) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", color)
	if spacing != 0 or embolden > 0.0:
		l.add_theme_font_override("font", spaced_font(spacing, embolden))
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return l


static func panel_style(bg: Color = COLOR_PANEL_SOFT, border: Color = COLOR_LINE, radius: int = 6, border_width: int = 1, pad_x: float = 16.0, pad_y: float = 12.0, shadow: bool = true) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.border_color = border
	s.set_border_width_all(border_width)
	s.set_corner_radius_all(radius)
	s.content_margin_left = pad_x
	s.content_margin_right = pad_x
	s.content_margin_top = pad_y
	s.content_margin_bottom = pad_y
	if shadow:
		s.shadow_color = Color(0.0, 0.0, 0.0, 0.34)
		s.shadow_size = 12
		s.shadow_offset = Vector2(0.0, 4.0)
	return s


static func input_style(focused: bool = false) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = Color(0.027, 0.039, 0.055, 0.94)
	s.border_color = COLOR_GOLD_LIGHT if focused else Color(1.0, 0.92, 0.78, 0.18)
	s.set_border_width_all(1)
	if focused:
		s.border_width_bottom = 2
	s.set_corner_radius_all(4)
	s.content_margin_left = 12
	s.content_margin_right = 12
	s.content_margin_top = 8
	s.content_margin_bottom = 8
	return s


static func button_style(bg: Color, border: Color, text: Color) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.border_color = border
	s.set_border_width_all(1)
	s.set_corner_radius_all(4)
	s.content_margin_left = 18
	s.content_margin_right = 18
	s.content_margin_top = 9
	s.content_margin_bottom = 9
	return s


static func apply_button(btn: Button, primary: bool = false, compact: bool = false) -> void:
	btn.focus_mode = Control.FOCUS_NONE
	btn.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	btn.add_theme_font_size_override("font_size", 12 if compact else (15 if primary else 13))
	btn.add_theme_font_override("font", spaced_font(1 if compact else 2, 0.45))
	if primary:
		btn.add_theme_stylebox_override("normal", button_style(COLOR_GOLD, COLOR_GOLD_LIGHT, Color("#0b0d10")))
		btn.add_theme_stylebox_override("hover", button_style(Color("#dba858"), COLOR_GOLD_PALE, Color("#0b0d10")))
		btn.add_theme_stylebox_override("pressed", button_style(Color("#a87732"), COLOR_GOLD, Color("#0b0d10")))
		btn.add_theme_stylebox_override("disabled", button_style(Color("#242c35"), Color("#333d47"), COLOR_FAINT))
		btn.add_theme_stylebox_override("focus", StyleBoxEmpty.new())
		btn.add_theme_color_override("font_color", Color("#0b0d10"))
		btn.add_theme_color_override("font_hover_color", Color("#0b0d10"))
		btn.add_theme_color_override("font_pressed_color", Color("#0b0d10"))
		btn.add_theme_color_override("font_focus_color", Color("#0b0d10"))
		btn.add_theme_color_override("font_disabled_color", COLOR_FAINT)
	else:
		btn.add_theme_stylebox_override("normal", button_style(Color(0.047, 0.067, 0.090, 0.72), COLOR_LINE, COLOR_GOLD_LIGHT))
		btn.add_theme_stylebox_override("hover", button_style(Color(0.76, 0.55, 0.26, 0.20), COLOR_GOLD_LIGHT, COLOR_GOLD_PALE))
		btn.add_theme_stylebox_override("pressed", button_style(Color(0.76, 0.55, 0.26, 0.30), COLOR_GOLD_LIGHT, COLOR_GOLD_PALE))
		btn.add_theme_stylebox_override("disabled", button_style(Color(0.047, 0.067, 0.090, 0.5), COLOR_LINE_SOFT, COLOR_FAINT))
		btn.add_theme_stylebox_override("focus", StyleBoxEmpty.new())
		btn.add_theme_color_override("font_color", COLOR_GOLD_LIGHT)
		btn.add_theme_color_override("font_hover_color", COLOR_GOLD_PALE)
		btn.add_theme_color_override("font_pressed_color", COLOR_CREAM)
		btn.add_theme_color_override("font_focus_color", COLOR_GOLD_LIGHT)
		btn.add_theme_color_override("font_disabled_color", COLOR_FAINT)


static func style_line_edit(le: LineEdit) -> void:
	le.add_theme_stylebox_override("normal", input_style(false))
	le.add_theme_stylebox_override("focus", input_style(true))
	le.add_theme_stylebox_override("read_only", input_style(false))
	le.add_theme_color_override("font_color", COLOR_CREAM)
	le.add_theme_color_override("font_placeholder_color", COLOR_FAINT)
	le.add_theme_color_override("font_selected_color", COLOR_BG)
	le.add_theme_color_override("font_uneditable_color", COLOR_MUTED)
	le.add_theme_color_override("caret_color", COLOR_GOLD_LIGHT)
	le.add_theme_color_override("selection_color", Color(0.76, 0.55, 0.26, 0.45))
	le.add_theme_font_size_override("font_size", 16)
	le.custom_minimum_size = Vector2(0.0, 42.0)
	le.mouse_default_cursor_shape = Control.CURSOR_IBEAM


static func style_option_button(ob: OptionButton) -> void:
	ob.focus_mode = Control.FOCUS_NONE
	ob.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	ob.add_theme_stylebox_override("normal", input_style(false))
	ob.add_theme_stylebox_override("hover", input_style(false))
	ob.add_theme_stylebox_override("pressed", input_style(true))
	ob.add_theme_stylebox_override("focus", input_style(true))
	ob.add_theme_stylebox_override("disabled", input_style(false))
	ob.add_theme_color_override("font_color", COLOR_CREAM)
	ob.add_theme_color_override("font_hover_color", COLOR_GOLD_PALE)
	ob.add_theme_color_override("font_pressed_color", COLOR_GOLD_LIGHT)
	ob.add_theme_color_override("font_focus_color", COLOR_CREAM)
	ob.add_theme_font_size_override("font_size", 15)
	ob.custom_minimum_size = Vector2(0.0, 42.0)
	var pm := ob.get_popup()
	pm.add_theme_stylebox_override("panel", panel_style(Color("#0d1219"), COLOR_LINE, 4, 1, 6.0, 6.0))
	pm.add_theme_stylebox_override("hover", button_style(Color(0.76, 0.55, 0.26, 0.22), Color(0, 0, 0, 0), COLOR_GOLD_PALE))
	pm.add_theme_font_size_override("font_size", 15)
	pm.add_theme_color_override("font_color", COLOR_CREAM)
	pm.add_theme_color_override("font_hover_color", COLOR_GOLD_PALE)
	pm.add_theme_color_override("font_separator_color", COLOR_FAINT)


static func make_bar(fill_color: Color) -> ProgressBar:
	var bar := ProgressBar.new()
	bar.show_percentage = false
	bar.min_value = 0.0
	bar.max_value = 100.0
	bar.value = 100.0
	bar.custom_minimum_size = Vector2(0.0, 7.0)
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var bg := StyleBoxFlat.new()
	bg.bg_color = Color(1.0, 1.0, 1.0, 0.085)
	bg.set_corner_radius_all(3)
	bg.content_margin_top = 0.0
	bg.content_margin_bottom = 0.0
	var fill := StyleBoxFlat.new()
	fill.bg_color = fill_color
	fill.set_corner_radius_all(3)
	fill.content_margin_top = 0.0
	fill.content_margin_bottom = 0.0
	bar.add_theme_stylebox_override("background", bg)
	bar.add_theme_stylebox_override("fill", fill)
	return bar


static func make_rule(color: Color = COLOR_LINE_SOFT) -> ColorRect:
	var r := ColorRect.new()
	r.color = color
	r.custom_minimum_size = Vector2(0.0, 1.0)
	r.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	r.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return r


static func make_spacer(height: float, expand: bool = false) -> Control:
	var c := Control.new()
	c.custom_minimum_size = Vector2(0.0, height)
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	if expand:
		c.size_flags_vertical = Control.SIZE_EXPAND_FILL
	return c


static func region_label(region_key: String) -> String:
	return str(REGION_LABELS.get(region_key, region_key))


static func saint_label(saint_key: String) -> String:
	return str(SAINT_LABELS.get(saint_key, saint_key))


static func saint_short(saint_key: String) -> String:
	return str(SAINT_SHORT.get(saint_key, saint_key))


static func class_label(class_key: String) -> String:
	return str(CLASS_LABELS.get(class_key, class_key))


static func npc_role_label(role_key: String) -> String:
	return str(NPC_ROLE_LABELS.get(role_key, role_key))


static func weather_label(kind: String) -> String:
	return str(WEATHER_LABELS.get(kind, kind))


static func compact_number(n: int) -> String:
	if n >= 1000000:
		return "%.1fM" % (float(n) / 1000000.0)
	if n >= 10000:
		return "%.0fk" % (float(n) / 1000.0)
	if n >= 1000:
		return "%.1fk" % (float(n) / 1000.0)
	return str(n)


static func format_int(n: int) -> String:
	var s := str(absi(n))
	var out := ""
	var count := 0
	for i in range(s.length() - 1, -1, -1):
		out = s[i] + out
		count += 1
		if count % 3 == 0 and i > 0:
			out = "," + out
	return ("-" if n < 0 else "") + out
