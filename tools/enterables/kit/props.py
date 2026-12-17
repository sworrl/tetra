"""Standalone furniture / interior prop prefabs (models/props/*.glb).

Each prefab is a single MeshInstance3D-ready mesh node built with the same
builders as the buildings, normalised to a bottom-center pivot at y=0.
Wall-mounted prefabs keep the wall plane at z=0 and protrude into +Z; their
pivot is bottom-center on the wall plane.
"""
from __future__ import annotations

import types

from . import furniture as f
from .mesh import Geo


def _dummy():
    """Minimal wall context whose 'back' wall inner face is the plane z=0."""
    return types.SimpleNamespace(W=2.0, D=0.2, T=0.1, F=0.0, C=3.0, H=3.0, in_x=1.0, in_z=0.0)


def _norm(geo, wall_mounted=False):
    b = geo.bounds()
    mn, mx = b["min"], b["max"]
    dx = -(mn[0] + mx[0]) / 2.0
    dy = -mn[1]
    dz = -mn[2] if wall_mounted else -(mn[2] + mx[2]) / 2.0
    geo.translate(dx, dy, dz)
    return geo


# ---------------------------------------------------------------------------
# builders
# ---------------------------------------------------------------------------
def _bed():
    g = Geo("Prop_Bed")
    f.bed(g, 0, 0, w=1.0, l=1.98, yaw=0.0, base=0.0, pillows=1)
    return _norm(g)


def _table():
    g = Geo("Prop_Table")
    f.table(g, 0, 0, w=1.25, d=0.78, h=0.76, base=0.0)
    return _norm(g)


def _chair():
    g = Geo("Prop_Chair")
    f.chair(g, 0, 0, base=0.0, cushion="Cloth_Red")
    return _norm(g)


def _stool():
    g = Geo("Prop_Stool")
    f.stool(g, 0, 0, h=0.50, base=0.0)
    return _norm(g)


def _bench():
    g = Geo("Prop_Bench")
    f.bench(g, 0, 0, w=1.6, d=0.36, h=0.46, base=0.0)
    return _norm(g)


def _bookcase():
    g = Geo("Prop_Bookcase")
    f.bookcase(g, 0, 0, w=1.0, d=0.34, h=1.90, base=0.0, shelves=4, fill=True, seed=3)
    return _norm(g)


def _wardrobe():
    g = Geo("Prop_Wardrobe")
    f.wardrobe(g, 0, 0, w=1.15, d=0.56, h=2.05, base=0.0)
    return _norm(g)


def _locker():
    g = Geo("Prop_Locker")
    f.locker(g, 0, 0, w=0.50, d=0.50, h=1.90, base=0.0, number=7)
    return _norm(g)


def _stove():
    g = Geo("Prop_Stove")
    f.stove(g, 0, 0, yaw=0.0, base=0.0, pipe_top=2.15, pipe=True, kettle=True, pipe_cap=False)
    return _norm(g)


def _fireplace():
    g = Geo("Prop_Fireplace")
    f.fireplace(g, 0.0, -0.52, base=0.0, ceiling=3.08, w=2.30, lit=True)
    return _norm(g)


def _counter():
    g = Geo("Prop_KitchenCounter")
    B = _dummy()
    f.kitchen_counter(B, g, "back", -0.95, 0.95, depth=0.60, height=0.94, sink_at=0.10, base=0.0, seed=9)
    return _norm(g)


def _wall_shelf():
    g = Geo("Prop_WallShelf")
    B = _dummy()
    f.wall_shelf(B, g, "back", -0.72, 0.72, y=0.12, depth=0.25, levels=2, items=True, seed=13)
    return _norm(g, wall_mounted=True)


def _crate():
    g = Geo("Prop_Crate")
    f.crate(g, 0, 0, w=0.62, h=0.56, d=0.62, base=0.0)
    return _norm(g)


def _barrel():
    g = Geo("Prop_Barrel")
    f.barrel(g, 0, 0, r=0.29, h=0.86, base=0.0)
    return _norm(g)


def _chest():
    g = Geo("Prop_Chest")
    f.chest(g, 0, 0, w=0.95, d=0.50, h=0.48, base=0.0)
    return _norm(g)


def _lantern():
    g = Geo("Prop_Lantern")
    f.lantern_table(g, 0, 0, 0, s=1.0)
    return _norm(g)


def _pendant():
    g = Geo("Prop_PendantLantern")
    # pivot at the ceiling rose (top-center); lantern hangs below in -Y
    f.lantern_pendant(g, 0, 0, y_hang=0.0, drop=0.62, s=0.9)
    b = g.bounds()
    g.translate(-(b["min"][0] + b["max"][0]) / 2.0, 0.0, -(b["min"][2] + b["max"][2]) / 2.0)
    return g


def _rug():
    g = Geo("Prop_Rug")
    f.rug(g, 0, 0, w=2.20, d=1.50, mat="Fabric_Rug_Red", base=0.0)
    return _norm(g)


def _wall_art():
    g = Geo("Prop_WallArt")
    B = _dummy()
    f.wall_image(g, B, "back", 0.0, 0.41, 0.80, 0.60, "WallArt_Meadow", frame_mat="Timber_Dark", frame=0.055, depth=0.06)
    return _norm(g, wall_mounted=True)


def _poster():
    g = Geo("Prop_Poster")
    B = _dummy()
    f.wall_image(g, B, "back", 0.0, 0.30, 0.44, 0.59, "Poster_Rail", frame_mat="Timber_Dark", depth=0.012, poster=True)
    return _norm(g, wall_mounted=True)


def _tool_rack():
    g = Geo("Prop_ToolRack")
    B = _dummy()
    f.tool_rack(B, g, "back", -0.95, 0.95, y=1.00, seed=5)
    return _norm(g, wall_mounted=True)


def _coat_hooks():
    g = Geo("Prop_CoatHooks")
    B = _dummy()
    f.coat_hooks(B, g, "back", 0.0, y=0.82, length=0.95)
    return _norm(g, wall_mounted=True)


def _wall_lantern():
    g = Geo("Prop_WallLantern")
    B = _dummy()
    f.lantern_wall(B, g, "back", 0.0, 0.30, s=0.9)
    return _norm(g, wall_mounted=True)


def _plant():
    g = Geo("Prop_PottedPlant")
    f.potted_plant(g, 0, 0, 0, s=1.0, flowers=True)
    return _norm(g)


def _sack():
    g = Geo("Prop_Sack")
    f.sack(g, 0, 0, base=0.0, s=1.0)
    return _norm(g)


FLOOR_PIVOT = "bottom-center at y=0; front faces +Z; origin on the floor"
WALL_PIVOT = "bottom-center on the wall plane at z=0; +Z protrudes into the room; origin at the bottom of the piece"

PROPS = {
    "prop-bed": dict(name="Single Bed with Pillow & Blanket", subtype="bedroom", node_name="Prop_Bed", build=_bed,
                     description="Single timber bed (1.0 x 1.98 m) with linen mattress, pillow, plaid blanket and folded foot blanket; head at -Z.",
                     tags=["bed", "bedroom", "sleep", "lootable"]),
    "prop-table": dict(name="Farmhouse Table", subtype="dining", node_name="Prop_Table", build=_table,
                       description="Square-legged timber table with beveled top and apron (1.25 x 0.78 x 0.76 m).",
                       tags=["table", "dining", "kitchen"]),
    "prop-chair": dict(name="Cushioned Chair", subtype="seating", node_name="Prop_Chair", build=_chair,
                       description="Timber chair with red cushion, ladder back and stretchers; faces +Z (0.46 m seat height).",
                       tags=["chair", "seating", "dining"]),
    "prop-stool": dict(name="Round Stool", subtype="seating", node_name="Prop_Stool", build=_stool,
                       description="Low round timber stool with four splayed legs and foot ring (0.5 m high).",
                       tags=["stool", "seating", "tavern"]),
    "prop-bench": dict(name="Settle Bench", subtype="seating", node_name="Prop_Bench", build=_bench,
                       description="Backless timber bench with panel legs (1.6 x 0.36 x 0.46 m).",
                       tags=["bench", "seating", "tavern"]),
    "prop-bookcase": dict(name="Filled Bookcase", subtype="storage", node_name="Prop_Bookcase", build=_bookcase,
                          description="Four-shelf open bookcase (1.0 x 0.34 x 1.9 m) filled with coloured books, jars and a bottle.",
                          tags=["shelf", "bookcase", "storage", "books", "lootable"]),
    "prop-wardrobe": dict(name="Panelled Wardrobe", subtype="storage", node_name="Prop_Wardrobe", build=_wardrobe,
                          description="Two-door panelled wardrobe with cornice, brass knobs and dark plinth (1.15 x 0.56 x 2.05 m).",
                          tags=["wardrobe", "storage", "bedroom", "lootable"]),
    "prop-locker": dict(name="Steel Worker's Locker", subtype="storage", node_name="Prop_Locker", build=_locker,
                        description="Single riveted steel locker with louvre vents, brass number plate and handle (0.5 x 0.5 x 1.9 m).",
                        tags=["locker", "metal", "workshop", "storage", "lootable"]),
    "prop-stove": dict(name="Cast-Iron Stove with Kettle", subtype="heating", node_name="Prop_Stove", build=_stove,
                       description="Brick-hearth cast-iron box stove with glowing firebox slits, brass latch, kettle and 1.2 m flue stub (overall height 2.15 m); extend the flue to a chimney when placed.",
                       tags=["stove", "fire", "heat", "metal", "kitchen"]),
    "prop-fireplace": dict(name="Masonry Fireplace with Lit Fire", subtype="heating", node_name="Prop_Fireplace", build=_fireplace,
                           description="Stone-and-brick fireplace surround with raised hearth, lit logs, flames, iron grate, mantel shelf and brick chimney breast (2.3 m wide, 3.08 m tall; wall plane at -Z).",
                           tags=["fireplace", "hearth", "fire", "tavern", "heating"]),
    "prop-kitchen-counter": dict(name="Kitchen Counter with Inset Sink", subtype="kitchen", node_name="Prop_KitchenCounter", build=_counter,
                                 description="1.9 m fitted kitchen run (0.60 m deep, 0.94 m high) with panelled doors/drawers, brass knobs, beveled top, inset metal sink with brass tap, tiled backsplash and laid counter items.",
                                 tags=["kitchen", "counter", "sink", "cabinets", "water"]),
    "prop-wall-shelf": dict(name="Kitchen Wall Shelves (2 tiers)", subtype="storage", node_name="Prop_WallShelf", build=_wall_shelf,
                            description="Two-tier open timber wall shelves with brackets, jars, bottles, plate stacks, bowls and mugs (1.44 m wide); wall-mounted at z=0.",
                            tags=["shelf", "kitchen", "wall", "storage"], wall_mounted=True, placement="wall (z=0 plane, extends +Z)", pivot=WALL_PIVOT),
    "prop-crate": dict(name="Slatted Wooden Crate", subtype="container", node_name="Prop_Crate", build=_crate,
                       description="Slatted timber crate with corner posts and diagonal front brace (0.62 m cube, 0.56 m high).",
                       tags=["crate", "container", "lootable", "storage"]),
    "prop-barrel": dict(name="Staved Barrel", subtype="container", node_name="Prop_Barrel", build=_barrel,
                        description="Bulging 12-sided staved barrel with three iron hoops and a timber lid (0.58 m diameter, 0.86 m high).",
                        tags=["barrel", "container", "tavern", "lootable"]),
    "prop-chest": dict(name="Iron-Bound Blanket Chest", subtype="storage", node_name="Prop_Chest", build=_chest,
                       description="Domed-lid timber chest with iron straps, brass lock and side handles (0.95 x 0.5 x 0.48 m).",
                       tags=["chest", "trunk", "storage", "lootable"]),
    "prop-lantern": dict(name="Brass Carriage Lantern", subtype="lighting", node_name="Prop_Lantern", build=_lantern,
                         description="Tabletop brass lantern with glowing warm glass, carry ring and four guard bars (0.37 m high); emissive glass is a placeholder for a real light.",
                         tags=["lantern", "lamp", "light", "prop"]),
    "prop-pendant-lantern": dict(name="Hanging Iron Lantern", subtype="lighting", node_name="Prop_PendantLantern", build=_pendant,
                                 description="Wrought-iron pendant lantern with chain, cage bars and warm glowing glass; ceiling rose at origin (y=0), lantern hangs to about -0.56 m.",
                                 tags=["lantern", "pendant", "lamp", "light", "ceiling"], placement="ceiling (origin at ceiling plane, hangs -Y)", pivot="top-center at the ceiling rose (y=0); chain/lantern hang below in -Y"),
    "prop-rug": dict(name="Woven Red Rug", subtype="textile", node_name="Prop_Rug", build=_rug,
                     description="2.2 x 1.5 m geometric woven rug (red/navy/cream) with linen fringe; top at y=0.014, fully walkable.",
                     tags=["rug", "carpet", "textile", "decor"]),
    "prop-wall-art": dict(name="Framed Meadow Painting", subtype="decor", node_name="Prop_WallArt", build=_wall_art,
                          description="Timber-framed landscape painting (0.8 x 0.6 m) with a hand-painted-style generated meadow scene; wall-mounted at z=0.",
                          tags=["art", "painting", "frame", "wall", "decor"], wall_mounted=True, placement="wall (z=0 plane, extends +Z)", pivot=WALL_PIVOT),
    "prop-poster": dict(name="VEGAB Rail Poster", subtype="decor", node_name="Prop_Poster", build=_poster,
                        description="Printed 0.44 x 0.59 m 'VEGAB RAIL — The Line Runs On' lore poster; wall-mounted at z=0.",
                        tags=["poster", "print", "lore", "wall", "decor"], wall_mounted=True, placement="wall (z=0 plane, extends +Z)", pivot=WALL_PIVOT),
    "prop-tool-rack": dict(name="Wall Tool Rack with Tools", subtype="workshop", node_name="Prop_ToolRack", build=_tool_rack,
                           description="1.9 m timber tool board with peg rail, hammer, handsaw, spanners, tongs and a supply shelf of oil cans, jars and bottles; wall-mounted at z=0.",
                           tags=["toolrack", "tools", "workshop", "wall", "storage"], wall_mounted=True, placement="wall (z=0 plane, extends +Z)", pivot=WALL_PIVOT),
    "prop-coat-hooks": dict(name="Coat Peg Rail with Coat & Hat", subtype="decor", node_name="Prop_CoatHooks", build=_coat_hooks,
                            description="Timber peg rail with five brass pegs, hanging blue coat, scarf and dark hat; wall-mounted at z=0.",
                            tags=["coat", "hooks", "hat", "wall", "decor"], wall_mounted=True, placement="wall (z=0 plane, extends +Z)", pivot=WALL_PIVOT),
    "prop-wall-lantern": dict(name="Bracket Wall Lantern", subtype="lighting", node_name="Prop_WallLantern", build=_wall_lantern,
                              description="Iron bracket lantern with warm glowing glass and guard bars; wall-mounted at z=0, protrudes ~0.38 m.",
                              tags=["lantern", "wall", "light", "lamp"], wall_mounted=True, placement="wall (z=0 plane, extends +Z)", pivot=WALL_PIVOT),
    "prop-potted-plant": dict(name="Flowering Potted Plant", subtype="decor", node_name="Prop_PottedPlant", build=_plant,
                              description="Terracotta pot with leafy low-poly herb and small red/yellow blooms (about 0.65 m tall).",
                              tags=["plant", "pot", "flower", "decor"]),
    "prop-sack": dict(name="Burlap Sack", subtype="container", node_name="Prop_Sack", build=_sack,
                      description="Tied burlap sack with dark band (about 0.55 m tall), a filler/clutter prop.",
                      tags=["sack", "bag", "container", "lootable"]),
}
