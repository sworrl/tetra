"""Material fallback palette for the RecloySo Blender submission pack.

Why this exists
---------------
The submitted `.blend` files reference ~35 external 4K texture images
(`Grauel_brick_texture_*.png`, `Concrete044B_4K-JPG_Color.jpg`,
`Tiles138_4K-JPG_Color.jpg`, `Low Poly House big window.png`, flag PNGs, EXR
skies, ...).  None of those image files were part of the shared Drive folders;
every image datablock in the submissions resolves to 0x0 pixels and nothing is
packed.  Exporting the raw Principled BSDFs would therefore produce either
white/black models (textures dropped) or errors.  Rather than ship broken
materials we substitute a curated, material-name based fallback palette:
matte plaster, brick, timber, slate, glazed blue-grey windows and bronze/dark
metal, matching the low-poly late-19th-century town look the artist described.

This is a faithful-shape / approximate-colour fallback, NOT the original
texture art.  See docs/SUBMISSIONS.md for the full caveat.

Colours are authored as sRGB hex and converted to linear for Blender/glTF
`baseColorFactor`.  `roughness`/`metallic`/`emission` keep the PBR feel.
"""
from __future__ import annotations


def srgb_to_linear(c: float) -> float:
    if c <= 0.04045:
        return c / 12.92
    return ((c + 0.055) / 1.055) ** 2.4


def hex_to_linear(h: str):
    h = h.lstrip("#")
    r, g, b = (int(h[i:i + 2], 16) / 255.0 for i in (0, 2, 4))
    return (srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b))


def hex_to_rgba(h: str, alpha: float = 1.0):
    r, g, b = hex_to_linear(h)
    return (r, g, b, alpha)


# name -> (sRGB hex, roughness, metallic, emission strength, alpha)
# emission uses the same hex unless emission_hex is given via the long form.
# Long form: {"hex": ..., "rough": .., "metal": .., "emission": .., "emission_hex": .., "alpha": ..}
PALETTE = {
    # ---- House pack (House models1.blend) ---------------------------------
    "Big Window Material": {"hex": "#6F93A8", "rough": 0.16, "metal": 0.15},
    "Small Window Material": {"hex": "#5C7F93", "rough": 0.16, "metal": 0.15},
    "Curved Window Top Material": {"hex": "#55778B", "rough": 0.16, "metal": 0.15},
    "Window Black": {"hex": "#1B2228", "rough": 0.22, "metal": 0.0},
    "Window Panels Material": {"hex": "#2B353D", "rough": 0.55, "metal": 0.0},
    "Window Panels 2 Material": {"hex": "#26303A", "rough": 0.55, "metal": 0.0},
    "Building Brick Material": {"hex": "#8E5140", "rough": 0.88, "metal": 0.0},
    "Red Brick Material": {"hex": "#9C4F3D", "rough": 0.88, "metal": 0.0},
    "Building Detail Material": {"hex": "#C9B99B", "rough": 0.82, "metal": 0.0},
    "Building Rocks Material": {"hex": "#7C756B", "rough": 0.94, "metal": 0.0},
    "House Concrete Material": {"hex": "#ADA69A", "rough": 0.9, "metal": 0.0},
    "White Wall Material": {"hex": "#D9D0BD", "rough": 0.87, "metal": 0.0},
    "Dark Wall Material": {"hex": "#4C4742", "rough": 0.86, "metal": 0.0},
    "House corners Material": {"hex": "#4A3E35", "rough": 0.78, "metal": 0.0},
    "Dark Wood board Material": {"hex": "#503726", "rough": 0.86, "metal": 0.0},
    "Wood Board Material": {"hex": "#9D6F47", "rough": 0.86, "metal": 0.0},
    "Wood Door Material": {"hex": "#6E4529", "rough": 0.8, "metal": 0.0},
    "Wood Material": {"hex": "#8B5B37", "rough": 0.86, "metal": 0.0},
    "Walkway Material": {"hex": "#9C9488", "rough": 0.9, "metal": 0.0},
    "Dirt Material": {"hex": "#6D5D47", "rough": 1.0, "metal": 0.0},
    "Dark Metal Material": {"hex": "#232323", "rough": 0.52, "metal": 0.9},
    "Warm Light Material": {"hex": "#FFC778", "rough": 0.4, "metal": 0.0,
                            "emission": 1.2, "emission_hex": "#FFAE55"},

    # ---- Arcanum Church.blend ---------------------------------------------
    " Stone Wall Material": {"hex": "#8F897E", "rough": 0.94, "metal": 0.0},
    "Stone Wall Material": {"hex": "#8F897E", "rough": 0.94, "metal": 0.0},
    " Metal Material": {"hex": "#59595C", "rough": 0.45, "metal": 0.9},
    "Metal Material": {"hex": "#59595C", "rough": 0.45, "metal": 0.9},
    "Roof Material": {"hex": "#3C3C41", "rough": 0.85, "metal": 0.0},
    "Door Material": {"hex": "#4A2A1D", "rough": 0.72, "metal": 0.0},
    "GrassMaterial": {"hex": "#5B6E3D", "rough": 1.0, "metal": 0.0},
    "Leaves material": {"hex": "#3F5B33", "rough": 0.95, "metal": 0.0},
    "Church Window Material": {"hex": "#27394A", "rough": 0.14, "metal": 0.2},
    "Stained glass window": {"hex": "#3F6E92", "rough": 0.12, "metal": 0.2,
                             "emission": 0.25, "emission_hex": "#4C86B4"},
    "Christian Flag material": {"hex": "#E6DFCE", "rough": 0.86, "metal": 0.0},
    "Saxo Flag Material": {"hex": "#4F8A67", "rough": 0.86, "metal": 0.0},

    # ---- Foreground scene.blend (George house) -----------------------------
    "Brick Exterior Material": {"hex": "#9A5A45", "rough": 0.9, "metal": 0.0},
    "White Wall Material.001": {"hex": "#D9D2C4", "rough": 0.88, "metal": 0.0},
    "Dark metal Material": {"hex": "#262626", "rough": 0.42, "metal": 0.85},
    "Window_material": {"hex": "#2E3E49", "rough": 0.18, "metal": 0.15},
    "Glass_material": {"hex": "#7E9AA6", "rough": 0.1, "metal": 0.2},
    "Plastic_Handle_material": {"hex": "#C9C2B2", "rough": 0.45, "metal": 0.0},
    "Sill_material": {"hex": "#CFC8BA", "rough": 0.82, "metal": 0.0},
    "Roof Material.001": {"hex": "#4A2C22", "rough": 0.82, "metal": 0.0},
    "Black Ceiling Material": {"hex": "#191919", "rough": 0.88, "metal": 0.0},
    "Door_material": {"hex": "#6A4426", "rough": 0.74, "metal": 0.0},
    "Red Carpet Material": {"hex": "#7C2B25", "rough": 0.95, "metal": 0.0},
    "Red Wall Material": {"hex": "#8A3D32", "rough": 0.86, "metal": 0.0},
    "Green Wall Material": {"hex": "#668A5B", "rough": 0.86, "metal": 0.0},
    "Yellow Tile Floor Material": {"hex": "#C9A659", "rough": 0.35, "metal": 0.0},
    "Wood Floor Material": {"hex": "#8B6A44", "rough": 0.7, "metal": 0.0},
    "Marble": {"hex": "#DAD6CC", "rough": 0.35, "metal": 0.0},
    "Plastic": {"hex": "#C9C5BB", "rough": 0.5, "metal": 0.0},
    "PVC": {"hex": "#C2BEB4", "rough": 0.5, "metal": 0.0},
    "Glass": {"hex": "#7E9AA6", "rough": 0.1, "metal": 0.2},

    # ---- Kuppel dome files --------------------------------------------------
    "Concrete Material": {"hex": "#B2ADA2", "rough": 0.9, "metal": 0.0},
    "Pillar Material": {"hex": "#B8B2A6", "rough": 0.88, "metal": 0.0},
    "Plaster Material": {"hex": "#8B8880", "rough": 0.86, "metal": 0.0},
    "Black Windows Material": {"hex": "#2C3B47", "rough": 0.18, "metal": 0.2},
    "Copper Material": {"hex": "#6E2D1E", "rough": 0.32, "metal": 1.0},
    "Metal Dark Material": {"hex": "#16151C", "rough": 0.34, "metal": 0.9},
    "Metal Light Material": {"hex": "#9E9E9E", "rough": 0.36, "metal": 0.9},
    "Tiling floor Material": {"hex": "#8D8476", "rough": 0.78, "metal": 0.0},
    "Light Material": {"hex": "#FFE7AC", "rough": 0.4, "metal": 0.0,
                       "emission": 1.4, "emission_hex": "#FFDD8F"},
    "City Dome": {"hex": "#7E786C", "rough": 0.85, "metal": 0.0},
    "City Dome Base Material": {"hex": "#1A1A1C", "rough": 0.34, "metal": 0.9},
    "Mushroom Top Materials.001": {"hex": "#2B2F54", "rough": 0.84, "metal": 0.0},
    "Mushroom Top Materials": {"hex": "#2B2F54", "rough": 0.84, "metal": 0.0},
    "Mushroom Trunk Material.001": {"hex": "#A68674", "rough": 0.8, "metal": 0.0},
    "Mushroom Trunk Material": {"hex": "#A68674", "rough": 0.8, "metal": 0.0},
    "Grass Material": {"hex": "#5E6C40", "rough": 0.95, "metal": 0.0},
    "Material": {"hex": "#5E7B45", "rough": 0.82, "metal": 0.0},
    "Tree texture Material": {"hex": "#4E5F3B", "rough": 0.9, "metal": 0.0},
    "Bush Material": {"hex": "#4D633C", "rough": 0.9, "metal": 0.0},
    "Dome Frame Material": {"hex": "#8C8779", "rough": 0.72, "metal": 0.25},
    "Kuppel Dome frame Material": {"hex": "#8C8779", "rough": 0.72, "metal": 0.25},
    "Dome Glass Material": {"hex": "#55819B", "rough": 0.12, "metal": 0.2,
                            "emission": 0.12, "emission_hex": "#6FA6C4"},

    # ---- Sport arena.blend / Sports Arena 2.blend ---------------------------
    "Blue Tower Material": {"hex": "#1C2C63", "rough": 0.5, "metal": 0.0},
    "Orange Tower Material": {"hex": "#C4552B", "rough": 0.5, "metal": 0.0},
    "Tower Red Material": {"hex": "#7C1F24", "rough": 0.5, "metal": 0.0},
    "Tower White Material": {"hex": "#E3D9D2", "rough": 0.5, "metal": 0.0},
    "Tower Purple Material": {"hex": "#57357F", "rough": 0.5, "metal": 0.0},
    "Tower Yellow Material": {"hex": "#D2B14C", "rough": 0.5, "metal": 0.0},
    "Glass Material": {"hex": "#7E9AA6", "rough": 0.12, "metal": 0.25},
    "Metal Bronze Material": {"hex": "#8A5A35", "rough": 0.48, "metal": 0.9},
    "Silver Metal Material": {"hex": "#A3A3A3", "rough": 0.45, "metal": 0.9},
    "Wall Dark Material": {"hex": "#33312F", "rough": 0.58, "metal": 0.0},
    "Wood medium material": {"hex": "#8E6B4A", "rough": 0.84, "metal": 0.0},
    "Arena Material": {"hex": "#A57A4C", "rough": 0.78, "metal": 0.0},
    "Brick Wall Material": {"hex": "#8A5443", "rough": 0.88, "metal": 0.0},
    "Cushion Blue Material": {"hex": "#2A3163", "rough": 0.72, "metal": 0.0},
    "Sport Field Lines Material": {"hex": "#B89A6A", "rough": 0.8, "metal": 0.0},
    "Target light": {"hex": "#B8F2A8", "rough": 0.4, "metal": 0.0,
                     "emission": 1.6, "emission_hex": "#8DFF7A"},
    "Giant LightMaterial": {"hex": "#FFF0C9", "rough": 0.4, "metal": 0.0,
                            "emission": 2.0, "emission_hex": "#FFE3A0"},
    "Metal fence": {"hex": "#4A5058", "rough": 0.5, "metal": 0.6},
    "Green cloud Material": {"hex": "#B7C7AE", "rough": 0.9, "metal": 0.0},
}

# Material names that indicate the artist's own helper/occluder geometry and
# should never be exported.
HIDDEN_MATERIALS = {"hidden_material"}

# Names matching these suffixes/prefixes are control helpers (render-hidden in
# the source), excluded from merged prefabs.
CONTROL_PREFIXES = ("CTRL_",)


def resolve(name: str):
    """Return normalized material spec for a source material name.

    Exact palette hits win; otherwise derive a sensible fallback from the name
    so nothing exports as default grey.  Always returns a dict with
    hex/rough/metal/emission/emission_hex/alpha/principled_keep flags.
    """
    key = name
    spec = PALETTE.get(name)
    source = "palette"
    if spec is None and name.strip() != name:
        spec = PALETTE.get(name.strip())
    if spec is None:
        # strip Blender duplicate suffix: "Material.001" -> "Material"
        base = name.rsplit(".", 1)[0] if name.rsplit(".", 1)[-1].isdigit() else name
        spec = PALETTE.get(base)
    if spec is None:
        source = "heuristic"
        low = name.lower()
        if "window" in low or "glass" in low:
            spec = {"hex": "#54758A", "rough": 0.18, "metal": 0.15}
        elif "brick" in low:
            spec = {"hex": "#8E5140", "rough": 0.88, "metal": 0.0}
        elif "roof" in low or "slate" in low:
            spec = {"hex": "#3C3C41", "rough": 0.85, "metal": 0.0}
        elif "wood" in low or "timber" in low or "door" in low:
            spec = {"hex": "#7E5333", "rough": 0.84, "metal": 0.0}
        elif "metal" in low or "iron" in low or "steel" in low or "copper" in low or "bronze" in low:
            spec = {"hex": "#5E5E62", "rough": 0.46, "metal": 0.85}
        elif "concrete" in low or "stone" in low or "rock" in low or "pillar" in low or "wall" in low:
            spec = {"hex": "#A39C90", "rough": 0.9, "metal": 0.0}
        elif "grass" in low or "leav" in low or "tree" in low or "bush" in low or "green" in low:
            spec = {"hex": "#566B3E", "rough": 0.95, "metal": 0.0}
        elif "light" in low or "lamp" in low or "glow" in low:
            spec = {"hex": "#FFE3A8", "rough": 0.4, "metal": 0.0,
                    "emission": 1.2, "emission_hex": "#FFD27A"}
        else:
            spec = {"hex": "#9A9285", "rough": 0.82, "metal": 0.0}
        source = "heuristic:" + low
    out = {
        "hex": spec["hex"],
        "roughness": float(spec.get("rough", 0.8)),
        "metallic": float(spec.get("metal", 0.0)),
        "emission_strength": float(spec.get("emission", 0.0)),
        "emission_hex": spec.get("emission_hex", spec["hex"]),
        "alpha": float(spec.get("alpha", 1.0)),
        "source": source,
    }
    return out


def resolved_rgba(name: str):
    spec = resolve(name)
    return hex_to_rgba(spec["hex"], spec["alpha"])


if __name__ == "__main__":  # tiny self-check / palette dump
    import json
    print(json.dumps({k: resolve(k) for k in sorted(PALETTE)}, indent=1))
