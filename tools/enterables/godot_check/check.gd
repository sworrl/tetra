extends SceneTree
## Loads every GLB listed in the enterables manifest through Godot's real glTF
## importer and checks nodes, triangles, materials, and Door_* hinge transforms.
## Run via `godot --headless --path <check-project> --script res://check.gd`.

func _walk(n: Node, acc: Dictionary) -> void:
	acc[String(n.name)] = n
	for c in n.get_children():
		_walk(c, acc)


func _wrap_deg(d: float) -> float:
	while d > 180.0:
		d -= 360.0
	while d < -180.0:
		d += 360.0
	return d


func _initialize() -> void:
	var report := {
		"engine": Engine.get_version_info().get("string", "unknown"),
		"importer": "Godot 4.8 glTF 2.0 scene importer (load PackedScene + instantiate)",
		"assets": [],
		"all_ok": true,
	}
	var base := "res://assets/enterables/"
	var txt := FileAccess.get_file_as_string(base + "manifest.json")
	var manifest = JSON.parse_string(txt)
	if manifest == null or not manifest.has("assets"):
		report["all_ok"] = false
		report["error"] = "manifest.json could not be parsed"
		_write(report)
		quit(1)
		return
	for asset in manifest["assets"]:
		var rec := {"id": String(asset["id"]), "file": String(asset["file"]), "checks": {}}
		var ok := true
		var path: String = base + String(asset["file"])
		var res = load(path)
		if res == null:
			rec["ok"] = false
			rec["error"] = "load(%s) returned null" % path
			report["all_ok"] = false
			report["assets"].append(rec)
			continue
		var inst: Node = res.instantiate()
		var nodes := {}
		_walk(inst, nodes)
		var mesh_nodes: Array = []
		var tris := 0
		var mat_names := {}
		for k in nodes:
			var n = nodes[k]
			if n is MeshInstance3D:
				mesh_nodes.append(n)
				var mesh: Mesh = n.mesh
				if mesh != null:
					var faces: PackedVector3Array = mesh.get_faces()
					tris += int(faces.size() / 3)
					for s in range(mesh.get_surface_count()):
						var m: Material = mesh.surface_get_material(s)
						if m != null:
							mat_names[String(m.resource_name)] = true
		rec["node_names"] = nodes.keys()
		rec["mesh_nodes"] = mesh_nodes.map(func(n): return String(n.name))
		rec["mesh_count"] = mesh_nodes.size()
		rec["triangles"] = tris
		rec["triangles_expected"] = int(asset["triangles"])
		rec["material_names"] = mat_names.keys()
		rec["material_count"] = mat_names.size()
		rec["checks"]["triangles_match"] = (tris == int(asset["triangles"]))
		var expected_mats: Array = asset.get("materials", [])
		var expected_mcount: int = int(asset.get("material_count", expected_mats.size()))
		var mats_ok: bool = (mat_names.size() == expected_mcount)
		for m in mat_names:
			if not expected_mats.has(String(m)):
				mats_ok = false
		rec["checks"]["materials_loaded"] = mats_ok
		rec["checks"]["mesh_objects_present"] = (mesh_nodes.size() > 0)
		if not rec["checks"]["triangles_match"] or not rec["checks"]["materials_loaded"] or not rec["checks"]["mesh_objects_present"]:
			ok = false
		if String(asset["category"]) == "enterable_building":
			for nm in ["Structure", "Roof", "Furniture", "Decor"]:
				var present: bool = nodes.has(nm) and nodes[nm] is MeshInstance3D
				rec["checks"]["node_%s" % nm] = present
				if not present:
					ok = false
			var door_count := 0
			for k in nodes:
				if String(k).begins_with("Door_") and nodes[k] is MeshInstance3D:
					door_count += 1
			rec["checks"]["door_count"] = (door_count == asset["doors"].size())
			if door_count != asset["doors"].size():
				ok = false
			var doors_out: Array = []
			for d in asset["doors"]:
				var dn := String(d["node"])
				if not nodes.has(dn) or not (nodes[dn] is MeshInstance3D):
					rec["checks"]["door_%s_present" % dn] = false
					ok = false
					continue
				var n := nodes[dn] as MeshInstance3D
				var hp: Array = d["hinge_position"]
				var pos_ok: bool = abs(n.position.x - float(hp[0])) <= 0.008 and abs(n.position.y - float(hp[1])) <= 0.008 and abs(n.position.z - float(hp[2])) <= 0.008
				var yaw := _wrap_deg(rad_to_deg(n.rotation.y))
				var yaw_ok: bool = abs(_wrap_deg(yaw - float(d["rest_yaw_deg"]))) <= 0.3
				doors_out.append({
					"node": dn,
					"position": [snappedf(n.position.x, 0.001), snappedf(n.position.y, 0.001), snappedf(n.position.z, 0.001)],
					"expected_hinge_position": hp,
					"rotation_y_deg": snappedf(yaw, 0.01),
					"expected_rest_yaw_deg": float(d["rest_yaw_deg"]),
					"position_ok": pos_ok,
					"yaw_ok": yaw_ok,
				})
				rec["checks"]["door_%s_hinge" % dn] = pos_ok
				rec["checks"]["door_%s_rest_yaw" % dn] = yaw_ok
				if not pos_ok or not yaw_ok:
					ok = false
			rec["doors"] = doors_out
			# sanity: root node has a Node3D transform and everything is in one hierarchy
			rec["root_class"] = inst.get_class()
		else:
			rec["checks"]["single_mesh_object"] = (mesh_nodes.size() == 1)
			if mesh_nodes.size() != 1:
				ok = false
		rec["ok"] = ok
		if not ok:
			report["all_ok"] = false
		report["assets"].append(rec)
		print("[godot] %-26s meshes %2d  tris %5d/%5d  mats %2d  ok=%s" % [asset["id"], mesh_nodes.size(), tris, int(asset["triangles"]), mat_names.size(), str(ok)])
		if not ok:
			for ck in rec["checks"]:
				if not rec["checks"][ck]:
					print("   failed:", ck)
		inst.free()
	report["assets_total"] = report["assets"].size()
	var n_ok := 0
	for a in report["assets"]:
		if a.get("ok", false):
			n_ok += 1
	report["assets_ok"] = n_ok
	_write(report)
	print("godot report: assets_ok=%d/%d all_ok=%s" % [n_ok, report["assets_total"], str(report["all_ok"])])
	quit(0 if report["all_ok"] else 1)


func _write(report: Dictionary) -> void:
	var f := FileAccess.open("res://godot_report.json", FileAccess.WRITE)
	if f != null:
		f.store_string(JSON.stringify(report, "  "))
		f.close()
