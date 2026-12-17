"""Blender-side assembly: build objects/materials from kit geometry, export GLB,
render previews.  Requires Blender 5.x (bpy); imported only by generate_assets.py."""
from __future__ import annotations

import math
import os
import time

import bpy
from mathutils import Vector

from .materials import MATERIALS, PREVIEW_MATERIALS, mat_def


# ---------------------------------------------------------------------------
# scene reset
# ---------------------------------------------------------------------------
def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.unit_settings.system = "METRIC"
    sc.unit_settings.scale_length = 1.0
    sc.render.engine = "BLENDER_EEVEE"
    sc.render.fps = 24
    return sc


def _bl(p):
    """authoring (Godot/glTF) coords -> Blender Z-up coords: (x, -z, y)."""
    return (p[0], -p[2], p[1])


# ---------------------------------------------------------------------------
# materials
# ---------------------------------------------------------------------------
def make_material(name, tex_dir, cache):
    if name in cache:
        return cache[name]
    defn = mat_def(name)
    mat = bpy.data.materials.new(name)
    try:
        mat.use_nodes = True
    except Exception:
        pass
    nt = mat.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    color = tuple(defn.get("color", (0.8, 0.8, 0.8)))
    bsdf.inputs["Base Color"].default_value = (color[0], color[1], color[2], 1.0)
    bsdf.inputs["Roughness"].default_value = defn.get("rough", 0.8)
    bsdf.inputs["Metallic"].default_value = defn.get("metallic", 0.0)
    alpha = defn.get("alpha", 1.0)
    if alpha < 1.0:
        bsdf.inputs["Alpha"].default_value = alpha
        try:
            mat.surface_render_method = "BLENDED"
        except Exception:
            pass
        mat.use_backface_culling = False
    em = defn.get("emission")
    if em:
        try:
            bsdf.inputs["Emission Color"].default_value = (em[0], em[1], em[2], 1.0)
            bsdf.inputs["Emission Strength"].default_value = defn.get("emission_strength", 1.0)
        except Exception:
            pass
    tex_name = defn.get("tex")
    if tex_name:
        img_path = os.path.join(tex_dir, tex_name)
        img = bpy.data.images.load(img_path, check_existing=True)
        try:
            img.colorspace_settings.name = "sRGB"
        except Exception:
            pass
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = img
        tex.interpolation = "Linear"
        tex.location = (-380, 240)
        nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    mat.diffuse_color = (color[0], color[1], color[2], 1.0)
    cache[name] = mat
    return mat


# ---------------------------------------------------------------------------
# geometry -> Blender objects
# ---------------------------------------------------------------------------
def create_mesh_object(geo, name, tex_dir, mat_cache, parent=None, location=(0, 0, 0), yaw_deg=0.0):
    """Create one mesh object for a Geo.  ``location``/``yaw_deg`` in authoring space."""
    verts = [_bl(p) for p in geo.verts]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], [list(f) for f in geo.faces])
    mesh.update()
    mats = []
    idx_of = {}
    for m in geo.mats:
        if m not in idx_of:
            idx_of[m] = len(mats)
            mats.append(m)
    for m in mats:
        mesh.materials.append(make_material(m, tex_dir, mat_cache))
    uv = mesh.uv_layers.new(name="UVMap")
    # loop order follows face order when from_pydata keeps polygons in order
    assert len(mesh.polygons) == len(geo.faces), "polygon count mismatch"
    for pi, poly in enumerate(mesh.polygons):
        poly.material_index = idx_of[geo.mats[pi]]
        poly.use_smooth = False
        fuv = geo.uvs[pi]
        for k in range(poly.loop_total):
            uv.data[poly.loop_start + k].uv = fuv[k]
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    if parent is not None:
        obj.parent = parent
    obj.location = _bl(location)
    obj.rotation_euler = (0.0, 0.0, math.radians(yaw_deg))
    obj["tetra_materials"] = ",".join(sorted(set(geo.mats)))
    return obj


def assemble_building(B, tex_dir, mat_cache):
    """Create the building hierarchy: root Empty -> Structure, Roof, Furniture, Decor, Door_*."""
    root = bpy.data.objects.new(B.name.replace(" ", "") + "_Root", None)
    root.empty_display_type = "PLAIN_AXES"
    root.empty_display_size = 0.4
    bpy.context.scene.collection.objects.link(root)
    objs = {}
    for gname in ("Structure", "Roof", "Furniture", "Decor"):
        geo = B.g[gname]
        if geo.faces:
            objs[gname] = create_mesh_object(geo, gname, tex_dir, mat_cache, parent=root)
    for d in B.doors:
        rec = d["rec"]
        o = create_mesh_object(d["geo"], rec["node"], tex_dir, mat_cache, parent=root,
                               location=d["hinge"], yaw_deg=d["rest_yaw"])
        objs[rec["node"]] = o
    return root, objs


def export_glb(root, objs, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    bpy.ops.object.select_all(action="DESELECT")
    root.select_set(True)
    for o in objs.values():
        o.select_set(True)
    bpy.context.view_layer.objects.active = root
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        use_selection=True,
        export_apply=True,
        export_yup=True,
        export_texcoords=True,
        export_normals=True,
        export_tangents=False,
        export_materials="EXPORT",
        export_image_format="AUTO",
        export_jpeg_quality=88,
        export_animations=False,
        export_skins=False,
        export_morph=False,
        export_cameras=False,
        export_lights=False,
        export_extras=True,
        export_copyright="Tetra Walk-In Kit — generated CC0 1.0 (tools/enterables)",
        export_import_convert_lighting_mode="SPEC",
    )
    return path


# ---------------------------------------------------------------------------
# preview rendering
# ---------------------------------------------------------------------------
def setup_preview_world(scene, strength=0.30):
    world = bpy.data.worlds.new("PreviewWorld")
    world.use_nodes = True
    scene.world = world
    nt = world.node_tree
    bg = nt.nodes.get("Background")
    try:
        sky = nt.nodes.new("ShaderNodeTexSky")
        sky.sky_type = "MULTIPLE_SCATTERING"
        sky.sun_elevation = math.radians(34.0)
        sky.sun_rotation = math.radians(205.0)
        sky.sun_disc = False
        sky.altitude = 120.0
        sky.air_density = 1.0
        sky.aerosol_density = 2.0
        nt.links.new(sky.outputs["Color"], bg.inputs["Color"])
        bg.inputs["Strength"].default_value = strength
    except Exception as exc:  # fallback flat sky
        print("sky texture unavailable, flat background:", exc)
        bg.inputs["Color"].default_value = (0.46, 0.60, 0.78, 1.0)
        bg.inputs["Strength"].default_value = 0.9
    return world


def setup_preview_materials(tex_dir, mat_cache, scene):
    # ground plane + approach path (preview only, never exported)
    gmat = make_material("Ground_Grass", tex_dir, mat_cache)
    smat = make_material("Preview_Stone", tex_dir, mat_cache)
    bpy.ops.mesh.primitive_plane_add(size=70.0, location=(0, 0, -0.012))
    ground = bpy.context.object
    ground.name = "PreviewGround"
    ground.data.materials.append(gmat)
    return ground, smat


def add_sun(scene, direction=(0.55, 0.75, -0.85), energy=3.6, color=(1.0, 0.93, 0.82)):
    ld = bpy.data.lights.new("PreviewSun", "SUN")
    ld.energy = energy
    ld.color = color
    ld.angle = math.radians(2.2)
    sun = bpy.data.objects.new("PreviewSun", ld)
    scene.collection.objects.link(sun)
    # direction = vector pointing from the scene towards the sun in authoring coords;
    # Blender sun emits along local -Z; convert & align -Z with the light travel direction.
    d = Vector(_bl(direction))
    travel = (-d).normalized()
    sun.rotation_euler = travel.to_track_quat("-Z", "Y").to_euler()
    return sun


def add_point_light(scene, name, pos, energy=60.0, color=(1.0, 0.72, 0.42), radius=0.15):
    ld = bpy.data.lights.new(name, "POINT")
    ld.energy = energy
    ld.color = color
    ld.shadow_soft_size = radius
    try:
        ld.use_shadow = False
    except Exception:
        pass
    o = bpy.data.objects.new(name, ld)
    scene.collection.objects.link(o)
    o.location = _bl(pos)
    return o


def add_area_light(scene, name, pos, energy=160.0, size=2.2, color=(1.0, 0.86, 0.68), target=(0, 1.0, 0), shadow=True):
    ld = bpy.data.lights.new(name, "AREA")
    ld.energy = energy
    ld.color = color
    ld.shape = "SQUARE"
    ld.size = size
    try:
        ld.use_shadow = shadow
    except Exception:
        pass
    o = bpy.data.objects.new(name, ld)
    scene.collection.objects.link(o)
    o.location = _bl(pos)
    d = Vector(_bl(target)) - Vector(_bl(pos))
    o.rotation_euler = d.normalized().to_track_quat("-Z", "Y").to_euler()
    return o


def add_camera(scene, name, pos, target, lens=32.0):
    cd = bpy.data.cameras.new(name)
    cd.lens = lens
    cd.sensor_width = 36.0
    cd.clip_start = 0.05
    cd.clip_end = 200.0
    cam = bpy.data.objects.new(name, cd)
    scene.collection.objects.link(cam)
    cam.location = _bl(pos)
    d = Vector(_bl(target)) - Vector(_bl(pos))
    cam.rotation_euler = d.normalized().to_track_quat("-Z", "Y").to_euler()
    scene.camera = cam
    return cam


def configure_eevee(scene, samples=40):
    ee = scene.eevee
    for attr, val in (("taa_render_samples", samples), ("use_shadows", True),
                      ("use_raytracing", True), ("use_fast_gi", True),
                      ("shadow_ray_count", 2), ("shadow_step_count", 8)):
        try:
            setattr(ee, attr, val)
        except Exception:
            pass
    try:
        scene.view_settings.view_transform = "AgX"
        scene.view_settings.look = "AgX - Medium High Contrast"
    except Exception:
        pass
    try:
        scene.view_settings.exposure = 0.35
    except Exception:
        pass
    r = scene.render
    r.image_settings.file_format = "PNG"
    r.image_settings.color_mode = "RGB"
    r.image_settings.color_depth = "8"
    r.film_transparent = False
    try:
        r.image_settings.compression = 40
    except Exception:
        pass


def render_still(scene, path, res=(1180, 760)):
    scene.render.resolution_x, scene.render.resolution_y = res
    scene.render.resolution_percentage = 100
    scene.render.filepath = path
    t = time.time()
    bpy.ops.render.render(write_still=True)
    print("  rendered %s in %.1fs" % (os.path.basename(path), time.time() - t))


def add_path_strip(scene, smat, xc, z0, z1, width=1.8):
    """Preview-only stone approach strip in front of the ramp."""
    length = z1 - z0
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=(xc, -(z0 + z1) / 2, 0.004))
    o = bpy.context.object
    o.name = "PreviewPath"
    o.scale = (width, length, 0.008)
    o.data.materials.append(smat)
    return o
