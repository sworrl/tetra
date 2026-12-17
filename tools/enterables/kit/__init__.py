"""Tetra Walk-In Kit: procedural generator for CC0 enterable buildings and props.

Layout:
    materials.py  material table shared by the texture generator and the Blender builder
    texgen.py     pure-Pillow CC0 texture generator (run with any Python 3 with Pillow+numpy)
    mesh.py       tiny pure-Python mesh builder (world-space box-projected UVs, flat shading)
    arch.py       shell builders (walls with openings, windows, doors, roof, ceiling, trim)
    furniture.py  furniture + interior dressing builders
    buildings.py  the four walk-in building definitions
    props.py      standalone furniture prefab definitions
    blender_scene.py  Blender object/material assembly, GLB export, preview renders, re-import checks
"""

__all__ = ["materials", "texgen", "mesh", "arch", "furniture", "buildings", "props", "blender_scene"]
