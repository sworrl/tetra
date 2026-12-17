"""Render quick previews of source .blend scenes or exported .glb files.

Only used for curation / verification; images go to .tools/ (never committed).

Examples:
  blender -b --factory-startup --python tools/blender/render_preview.py -- \
      --blend "assets/source/submissions/recloyso/Arcanum Church.blend" \
      --scene Scene --out .tools/recloyso-preview/church.png
  blender -b --factory-startup --python tools/blender/render_preview.py -- \
      --glb godot/assets/models/buildings/recloyso/church_arcanum.glb \
      --out .tools/recloyso-preview/church_glb.png

The palette fallback materials are applied in previews so the missing-texture
submissions are legible (same palette the exporter writes to the GLBs).
"""
from __future__ import annotations

import argparse
import math
import os
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import recloyso_palette as palette  # noqa: E402


def parse_args():
    argv = sys.argv
    argv = argv[argv.index("--") + 1:] if "--" in argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument("--blend", default=None)
    ap.add_argument("--glb", default=None)
    ap.add_argument("--scene", default=None)
    ap.add_argument("--roots", default=None, help="comma separated root object names to keep")
    ap.add_argument("--collection", default=None, help="keep all objects in this collection tree")
    ap.add_argument("--out", required=True)
    ap.add_argument("--res", default="1000x640")
    ap.add_argument("--camera", default="scene", choices=["scene", "auto"])
    ap.add_argument("--view", default="front", choices=["front", "back", "left", "right", "iso", "top"])
    ap.add_argument("--lens", type=float, default=40.0)
    ap.add_argument("--margin", type=float, default=1.18)
    ap.add_argument("--ground", action="store_true")
    ap.add_argument("--grid", action="store_true")
    ap.add_argument("--no-palette", action="store_true")
    ap.add_argument("--samples", type=int, default=24)
    ap.add_argument("--exposure", type=float, default=0.0)
    ap.add_argument("--sun", type=float, default=3.5)
    ap.add_argument("--world", type=float, default=0.7)
    ap.add_argument("--only", default=None, help="comma separated object names rotated/ignored? currently unused")
    return ap.parse_args(argv)


def make_simple_material(name: str, spec: dict):
    mat = bpy.data.materials.get("P_" + name)
    if mat is not None:
        return mat
    mat = bpy.data.materials.new("P_" + name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    rgba = palette.hex_to_rgba(spec["hex"], spec["alpha"])
    bsdf.inputs["Base Color"].default_value = rgba
    bsdf.inputs["Roughness"].default_value = spec["roughness"]
    bsdf.inputs["Metallic"].default_value = spec["metallic"]
    if spec["emission_strength"] > 0:
        bsdf.inputs["Emission Color"].default_value = palette.hex_to_rgba(spec["emission_hex"])
        bsdf.inputs["Emission Strength"].default_value = spec["emission_strength"]
    if spec["alpha"] < 1.0:
        try:
            mat.surface_render_method = "DITHERED"
        except Exception:
            pass
    mat.diffuse_color = rgba
    mat.roughness = spec["roughness"]
    mat.metallic = spec["metallic"]
    return mat


def apply_palette_to_objects(objs, replace=True):
    """Swap source materials for flat palette materials (in memory only)."""
    cache = {}
    for o in objs:
        if o.type != "MESH" or o.data is None:
            continue
        slots = o.material_slots
        if len(slots) == 0:
            continue
        for slot in slots:
            src = slot.material
            src_name = src.name if src else "default"
            if src_name in palette.HIDDEN_MATERIALS:
                continue
            if src_name not in cache:
                cache[src_name] = make_simple_material(src_name, palette.resolve(src_name))
            slot.material = cache[src_name]
        # make sure polygons referencing the new slots are fine (slot assignment unchanged)


def add_sun(direction=(-0.45, -0.55, 1.0), strength=3.5):
    data = bpy.data.lights.new("PreviewSun", type="SUN")
    data.energy = strength
    data.angle = math.radians(8)
    obj = bpy.data.objects.new("PreviewSun", data)
    bpy.context.scene.collection.objects.link(obj)
    d = Vector(direction).normalized()
    obj.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
    return obj


def add_fill(direction=(0.8, 0.4, 0.5), strength=1.4, color=(0.6, 0.72, 1.0)):
    data = bpy.data.lights.new("PreviewFill", type="SUN")
    data.energy = strength
    data.color = color
    obj = bpy.data.objects.new("PreviewFill", data)
    bpy.context.scene.collection.objects.link(obj)
    d = Vector(direction).normalized()
    obj.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
    return obj


def setup_world(strength=0.7, color=(0.075, 0.085, 0.105)):
    sc = bpy.context.scene
    world = sc.world or bpy.data.worlds.new("PreviewWorld")
    sc.world = world
    world.use_nodes = True
    nt = world.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputWorld")
    bg = nt.nodes.new("ShaderNodeBackground")
    bg.inputs["Color"].default_value = (*color, 1.0)
    bg.inputs["Strength"].default_value = strength
    nt.links.new(bg.outputs["Background"], out.inputs["Surface"])


def look_at(obj, target):
    d = Vector(target) - obj.location
    obj.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()


def mesh_bounds(objs):
    mn = Vector((1e30, 1e30, 1e30))
    mx = Vector((-1e30, -1e30, -1e30))
    any_v = False
    dg = bpy.context.evaluated_depsgraph_get()
    for o in objs:
        if o.type != "MESH":
            continue
        ev = o.evaluated_get(dg)
        try:
            me = ev.to_mesh()
        except Exception:
            continue
        if me is None:
            continue
        mw = ev.matrix_world
        for v in me.vertices:
            w = mw @ v.co
            for i in range(3):
                mn[i] = min(mn[i], w[i])
                mx[i] = max(mx[i], w[i])
            any_v = True
        ev.to_mesh_clear()
    if not any_v:
        return Vector((-1, -1, 0)), Vector((1, 1, 1))
    return mn, mx


def auto_camera(objs, view="front", lens=40.0, margin=1.18):
    sc = bpy.context.scene
    mn, mx = mesh_bounds(objs)
    center = (mn + mx) * 0.5
    size = mx - mn
    radius = max(size.length * 0.5, 1.0)
    sensor = 36.0
    fov = 2 * math.atan(sensor / (2 * lens))
    dist = radius / math.sin(fov * 0.5) * margin
    dirs = {
        "front": Vector((0.0, -1.0, 0.32)),
        "back": Vector((0.0, 1.0, 0.32)),
        "left": Vector((-1.0, -0.25, 0.32)),
        "right": Vector((1.0, -0.25, 0.32)),
        "iso": Vector((0.75, -1.0, 0.62)),
        "top": Vector((0.0, -0.15, 1.0)),
    }
    d = dirs[view].normalized()
    cam_data = bpy.data.cameras.new("PreviewCam")
    cam_data.lens = lens
    cam_data.clip_start = 0.05
    cam_data.clip_end = 50000.0
    cam = bpy.data.objects.new("PreviewCam", cam_data)
    sc.collection.objects.link(cam)
    cam.location = center + d * dist
    look_at(cam, center)
    sc.camera = cam
    return cam


def add_ground(mn, mx, color=(0.16, 0.155, 0.14)):
    size = max((mx - mn).length * 4.0, 60.0)
    bpy.ops.mesh.primitive_plane_add(size=size, location=((mn.x + mx.x) * 0.5, (mn.y + mx.y) * 0.5, mn.z - 0.02))
    plane = bpy.context.active_object
    plane.name = "PreviewGround"
    mat = bpy.data.materials.new("PreviewGroundMat")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (*color, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.95
    plane.data.materials.append(mat)
    return plane


def configure_render(args):
    sc = bpy.context.scene
    w, h = (int(x) for x in args.res.lower().split("x"))
    sc.render.resolution_x = w
    sc.render.resolution_y = h
    sc.render.resolution_percentage = 100
    sc.render.image_settings.file_format = "PNG"
    sc.render.filepath = os.path.abspath(args.out)
    sc.render.film_transparent = False
    sc.render.engine = "BLENDER_EEVEE"
    try:
        sc.eevee.taa_render_samples = args.samples
    except Exception:
        pass
    try:
        sc.view_settings.view_transform = "AgX"
        sc.view_settings.look = "AgX - Medium High Contrast"
    except Exception:
        try:
            sc.view_settings.view_transform = "Standard"
        except Exception:
            pass
    sc.view_settings.exposure = args.exposure
    try:
        sc.eevee.use_raytracing = False
    except Exception:
        pass


def main():
    args = parse_args()
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    if args.glb:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=os.path.abspath(args.glb))
        sc = bpy.context.scene
    else:
        bpy.ops.wm.open_mainfile(filepath=os.path.abspath(args.blend), load_ui=False, use_scripts=False)
        sc = bpy.context.scene
        if args.scene:
            for s in bpy.data.scenes:
                if s.name == args.scene:
                    sc = s
                    break
            try:
                bpy.context.window.scene = sc
            except Exception:
                pass
        # remove non-mesh clutter & non-selected roots
        keep_roots = set(x.strip() for x in args.roots.split(",")) if args.roots else None
        if keep_roots is None and args.collection:
            def _co(c):
                out = list(c.objects)
                for ch in c.children:
                    out += _co(ch)
                return out
            coll = bpy.data.collections.get(args.collection)
            if coll is not None:
                keep_roots = {o.name for o in _co(coll) if o.name in {x.name for x in sc.objects}}
        keep = set(sc.objects) if keep_roots is None else set()
        if keep_roots is not None:
            def add_desc(o):
                keep.add(o)
                for c in o.children:
                    add_desc(c)
            for o in sc.objects:
                if o.name in keep_roots:
                    add_desc(o)
        for o in list(sc.objects):
            if o not in keep or o.type in {"CAMERA", "LIGHT", "EMPTY", "CURVE", "CURVES", "FONT"}:
                # never orphan children: detach them first, keeping world transforms
                for c in list(o.children):
                    try:
                        mw = c.matrix_world.copy()
                        c.parent = None
                        c.matrix_world = mw
                    except Exception:
                        pass
                try:
                    bpy.data.objects.remove(o, do_unlink=True)
                except Exception:
                    pass
        if not args.no_palette:
            apply_palette_to_objects(list(sc.objects))

    meshes = [o for o in sc.objects if o.type == "MESH"]
    if args.blend and not args.glb and args.camera == "scene" and sc.camera is not None:
        cam = sc.camera
        cam.data.clip_start = 0.05
        cam.data.clip_end = 50000.0
    else:
        cam = auto_camera(meshes, view=args.view, lens=args.lens, margin=args.margin)
    mn, mx = mesh_bounds(meshes)

    for o in list(sc.objects):
        if o.type == "LIGHT":
            try:
                bpy.data.objects.remove(o, do_unlink=True)
            except Exception:
                pass
    setup_world(args.world)
    add_sun(strength=args.sun)
    add_fill(strength=args.sun * 0.35)
    if args.ground:
        add_ground(mn, mx)
    configure_render(args)
    bpy.ops.render.render(write_still=True)
    print(f"PREVIEW_OK {args.out} camera={tuple(round(v,2) for v in cam.location)} size={args.res}")


if __name__ == "__main__":
    main()
