"""Building shell: walls with real openings, windows, doors, roof, ceiling, trims.

All coordinates are authoring/export space (metres, +Y up, +Z is the front of the
building, +X right).  A building is a ``Build`` with four static geometry groups
(Structure / Roof / Furniture / Decor) plus one Geo per ``Door_*`` node.
"""
from __future__ import annotations

import math

from .materials import MATERIALS
from .mesh import Geo, xf


class Build:
    def __init__(self, id, name, W, D, T=0.22, F=0.10, H=3.20, R=4.80, C=3.04,
                 wall_ext="Plaster_Cream", wall_int="Plaster_Interior",
                 roof_mat="Roof_Terracotta", trim="Timber_Dark",
                 roof_overhang=(0.34, 0.40), roof_thick=0.14, ceiling_mat="Wood_Floor"):
        self.id = id
        self.name = name
        self.W, self.D, self.T, self.F, self.H, self.R, self.C = W, D, T, F, H, R, C
        self.in_x = W / 2 - T
        self.in_z = D / 2 - T
        self.wall_ext = wall_ext
        self.wall_int = wall_int
        self.roof_mat = roof_mat
        self.trim = trim
        self.ov_x, self.ov_z = roof_overhang
        self.roof_thick = roof_thick
        self.ceiling_mat = ceiling_mat
        self.g = {k: Geo(k) for k in ("Structure", "Roof", "Furniture", "Decor")}
        self.doors = []
        self.extra_nodes = []          # e.g. standalone door groups, unused for buildings
        self.rooms = []
        self.contents = []
        self.waypoints = []            # (name, x, z) reachability checks for walkcheck
        self.design_notes = []
        self.openings_by_side = {"front": [], "back": [], "left": [], "right": []}

    # ------------------------------------------------------------------ walls
    def _wall_geom(self, side):
        """Return (axis, start, end, fix_center, ext_key, int_key) for a side."""
        T, W, D = self.T, self.W, self.D
        if side == "front":
            return ("x", -self.in_x, self.in_x, D / 2 - T / 2, "+z", "-z")
        if side == "back":
            return ("x", -self.in_x, self.in_x, -(D / 2 - T / 2), "-z", "+z")
        if side == "right":
            return ("z", -D / 2, D / 2, W / 2 - T / 2, "+x", "-x")
        if side == "left":
            return ("z", -D / 2, D / 2, -(W / 2 - T / 2), "-x", "+x")
        raise ValueError(side)

    def _aBox(self, side, along_c, y_c, depth_c, a_len, y_len, depth_len, mat, along=None, y=None):
        """Box positioned in wall-aligned coordinates; 'along' is x for front/back walls and z for side walls."""
        axis, _, _, fix, _, _ = self._wall_geom(side)
        if along is not None:
            along_c = along
        if y is not None:
            y_c = y
        if axis == "x":
            center = (along_c, y_c, fix + depth_c)
            size = (a_len, y_len, depth_len)
        else:
            center = (fix + depth_c, y_c, along_c)
            size = (depth_len, y_len, a_len)
        return center, size

    def add_wall(self, side, openings=(), mat_ext=None, mat_int=None, edge=None,
                 y0=None, y1=None, frame=True, glass=True):
        """Build one perimeter wall with real rectangular openings and dressed frames.

        openings: list of dicts {a, b, bottom, top, kind} where a/b are world
        coordinates along the wall (x for front/back, z for left/right).
        """
        mat_ext = mat_ext or self.wall_ext
        mat_int = mat_int or self.wall_int
        edge = edge or self.trim
        axis, start, end, zc, ext_key, int_key = self._wall_geom(side)
        T, F, H = self.T, self.F, self.H
        y0 = F if y0 is None else y0
        y1 = H if y1 is None else y1
        ops = sorted(openings, key=lambda o: o["a"])
        panels = []
        cur = start
        for op in ops:
            a, b = op["a"], op["b"]
            if a > cur + 1e-6:
                panels.append((cur, a, y0, y1))
            if op["bottom"] > y0 + 1e-6:
                panels.append((a, b, y0, op["bottom"]))
            if op["top"] < y1 - 1e-6:
                panels.append((a, b, op["top"], y1))
            cur = b
        if cur < end - 1e-6:
            panels.append((cur, end, y0, y1))

        for (a, b, ya, yb) in panels:
            c, s = self._aBox(side, (a + b) / 2, (ya + yb) / 2, 0.0, b - a, yb - ya, T,
                              mat_ext, along=(a + b) / 2, y=(ya + yb) / 2)
            mats = {ext_key: mat_ext, int_key: mat_int}
            for k in ("+x", "-x", "+y", "-y", "+z", "-z"):
                mats.setdefault(k, edge)
            self.g["Structure"].box_multi(c, s, mats)

        sig = 1.0 if side in ("front", "right") else -1.0
        for op in ops:
            a, b = op["a"], op["b"]
            bottom, top = op["bottom"], op["top"]
            self.openings_by_side[side].append(dict(op))
            if not frame:
                continue
            gs = self.g["Structure"]
            fw = 0.085
            # jamb boxes sit *outside* the structural opening so the clear opening stays full width
            for jc in (a - fw / 2, b + fw / 2):
                c, s = self._aBox(side, jc, (bottom + top) / 2, 0.0, fw, (top - bottom) + 0.0, T + 0.085, self.trim)
                gs.box(c, s, self.trim)
            c, s = self._aBox(side, (a + b) / 2, top + fw / 2, 0.0, (b - a) + 2 * fw, fw, T + 0.085, self.trim)
            gs.box(c, s, self.trim)
            if op["kind"] == "door":
                # head casing slightly wider
                c, s = self._aBox(side, (a + b) / 2, top + fw + 0.025, 0.0, (b - a) + 2 * fw + 0.14, 0.05, T + 0.12, self.trim)
                gs.box(c, s, self.trim)
                continue
            # window: sill + apron + glass + muntins
            c, s = self._aBox(side, (a + b) / 2, bottom - 0.035, 0.0, (b - a) + 2 * fw + 0.16, 0.07, T + 0.20, self.trim)
            gs.box(c, s, self.trim)
            # inner sill board (interior)
            c, s = self._aBox(side, (a + b) / 2, bottom - 0.012, -sig * (T / 2 + 0.03), (b - a), 0.035, 0.07, self.trim)
            gs.box(c, s, self.trim)
            if glass:
                c, s = self._aBox(side, (a + b) / 2, (bottom + top) / 2, 0.0, (b - a) - 0.01, (top - bottom) - 0.01, 0.016, "Glass_Window")
                gs.box(c, s, "Glass_Window")
            # muntins (one vertical + one horizontal) inside the opening depth
            c, s = self._aBox(side, (a + b) / 2, (bottom + top) / 2, 0.0, 0.045, (top - bottom), 0.075, self.trim)
            gs.box(c, s, self.trim)
            c, s = self._aBox(side, (a + b) / 2, (bottom + top) / 2, 0.0, (b - a), 0.045, 0.075, self.trim)
            gs.box(c, s, self.trim)

    # --------------------------------------------------------------- openings
    def add_door_at(self, node, hinge_pos, closed_yaw, open_angle, rest_angle, width, height,
                    swing_direction, clear_opening=None, leaf_mat="Wood_Furniture",
                    hinge_side=None, leaf_thickness=0.046):
        """Build a separate ``Door_*`` leaf node at an explicit hinge (building coords).

        The leaf mesh is authored in door-local space (+X from hinge across the opening,
        +Y up, thin along Z).  Exported node translation = hinge_pos and rotation.y =
        closed_yaw + rest_angle, so the door is modelled slightly ajar in the GLB.
        """
        geo = Geo(node)
        build_door_leaf(geo, width, height, leaf_mat=leaf_mat)
        rec = {
            "node": node,
            "width_m": round(width, 3),
            "height_m": round(height, 3),
            "leaf_thickness_m": leaf_thickness,
            "hinge_position": [round(hinge_pos[0], 3), round(hinge_pos[1], 3), round(hinge_pos[2], 3)],
            "hinge_axis": "+Y",
            "hinge_side": hinge_side or ("left" if closed_yaw == 0.0 else "right"),
            "hinge_yaw_deg": round(closed_yaw, 2),
            "rest_angle_deg": round(rest_angle, 2),
            "rest_yaw_deg": round(closed_yaw + rest_angle, 2),
            "open_angle_deg": round(open_angle, 2),
            "open_yaw_deg": round(closed_yaw + open_angle, 2),
            "swing_direction": swing_direction,
            "closed_pose": "rotation.y = deg_to_rad(hinge_yaw_deg)",
            "open_pose": "rotation.y = deg_to_rad(hinge_yaw_deg + open_angle_deg)",
            "exported_pose": "rotation.y = deg_to_rad(rest_yaw_deg); translation = hinge_position",
        }
        if clear_opening is not None:
            rec["clear_opening_m"] = clear_opening
        self.doors.append({"rec": rec, "geo": geo, "hinge": hinge_pos, "rest_yaw": closed_yaw + rest_angle})
        return rec

    def add_door(self, node, side, a, b, top, hinge="left", open_angle=None, rest_angle=None,
                 width=None, leaf_height=None, leaf_mat="Wood_Furniture", swing_text=None):
        """Record + build a ``Door_*`` leaf in a perimeter wall opening.

        a/b: opening extents along the wall (world x for front/back, world z for side walls).
        top: opening header height (world y).  Hinge at 'left' or 'right' jamb.
        """
        F = self.F
        axis, _, _, fix, _, _ = self._wall_geom(side)
        width = width if width is not None else (b - a) - 0.04
        height = leaf_height if leaf_height is not None else (top - F) - 0.06
        hinge_side = hinge
        if hinge == "left":
            hx = a + 0.02
            closed_yaw = 0.0
            default_open = 84.0
        else:
            hx = b - 0.02
            closed_yaw = 180.0
            default_open = -84.0
        if open_angle is None:
            open_angle = default_open
        if rest_angle is None:
            rest_angle = math.copysign(26.0, open_angle)
        hinge_pos = (hx, F, fix) if axis == "x" else (fix, F, hx)
        # Where does the free edge point when fully open?
        if axis == "x":
            # closed leaf points +X (left hinge) or -X (right hinge); rotating +angle turns toward -Z,
            # rotating -angle turns toward +Z.
            free_z = -1.0 if open_angle > 0 else 1.0
            inward = (side == "front" and free_z < 0) or (side == "back" and free_z > 0)
            swing = "%s (leaf swings toward %s)" % ("inward" if inward else "outward", "-Z" if free_z < 0 else "+Z")
        else:
            free_x = 1.0 if open_angle > 0 else -1.0
            inward = (side == "right" and free_x < 0) or (side == "left" and free_x > 0)
            swing = "%s (leaf swings toward %s)" % ("inward" if inward else "outward", "+X" if free_x > 0 else "-X")
        if swing_text:
            swing = swing_text
        clear = {"width": round(b - a, 3), "height": round(top - F, 3),
                 "from": round(a, 3), "to": round(b, 3), "bottom_y": round(F, 3), "top_y": round(top, 3)}
        return self.add_door_at(node, hinge_pos, closed_yaw, open_angle, rest_angle, width, height,
                                swing, clear_opening=clear, leaf_mat=leaf_mat, hinge_side=hinge_side)

    # ------------------------------------------------------------ roof & ceiling
    def add_roof(self, vents=True, fascia=True):
        g = self.g["Roof"]
        W, D, H, R, T = self.W, self.D, self.H, self.R, self.T
        ov_x, ov_z, th = self.ov_x, self.ov_z, self.roof_thick
        xL, xR = -W / 2 - ov_x, W / 2 + ov_x
        slope = (R - H) / (D / 2)
        zE = D / 2 + ov_z
        eave_top = R - slope * zE
        eave_bot = eave_top - th
        ridge_bot = R - th
        bottom_mat = self.trim
        for s in (1, -1):
            zs = s * zE
            # top
            g.quad((xL, R, 0), (xR, R, 0), (xR, eave_top, zs), (xL, eave_top, zs), self.roof_mat, out=(0, 1, 0))
            # bottom (soffit / roof underside)
            g.quad((xL, ridge_bot, 0), (xR, ridge_bot, 0), (xR, eave_bot, zs), (xL, eave_bot, zs), bottom_mat, out=(0, -1, 0))
            # eave end
            g.quad((xL, eave_top, zs), (xR, eave_top, zs), (xR, eave_bot, zs), (xL, eave_bot, zs), self.roof_mat, out=(0, 0, s))
            # gable end faces
            g.quad((xL, R, 0), (xL, eave_top, zs), (xL, eave_bot, zs), (xL, ridge_bot, 0), self.roof_mat, out=(-1, 0, 0))
            g.quad((xR, R, 0), (xR, eave_top, zs), (xR, eave_bot, zs), (xR, ridge_bot, 0), self.roof_mat, out=(1, 0, 0))
        # ridge
        g.quad((xL, R, 0), (xR, R, 0), (xR, ridge_bot, 0), (xL, ridge_bot, 0), self.roof_mat, out=(0, 0, 1))
        g.quad((xL, R, 0), (xR, R, 0), (xR, ridge_bot, 0), (xL, ridge_bot, 0), self.roof_mat, out=(0, 0, -1))
        # gable infill triangles (closes the attic at both ends, flush with the walls)
        for sgn, xc in ((1, W / 2 - T / 2), (-1, -(W / 2 - T / 2))):
            x0, x1 = xc - T / 2, xc + T / 2
            ext_key = "+x" if sgn > 0 else "-x"
            g.extrude_x([(-D / 2, H), (D / 2, H), (0.0, R)], x0, x1, self.wall_ext,
                        mats={ext_key: self.wall_ext, "side": self.wall_ext})
            if vents:
                vx_out = x0 - 0.012 if sgn < 0 else x1 + 0.012
                vx_in = vx_out - (-0.02 if sgn > 0 else 0.02)
                # louvre slats: three dark strips in a timber frame
                self._gable_vent(g, sgn, xc, x1 if sgn > 0 else x0)
        # ridge cap
        g.extrude_x([(-0.19, R - 0.03), (0.19, R - 0.03), (0.0, R + 0.11)], xL - 0.04, xR + 0.04, self.roof_mat)
        if fascia:
            for s in (1, -1):
                g.box((0, eave_top - 0.075, s * (zE - 0.02)), (2 * (W / 2 + ov_x), 0.15, 0.055), self.trim)

    def _gable_vent(self, g, sgn, xc, x_out):
        """Small slatted attic vent on a gable end."""
        x_face = x_out + sgn * 0.028
        yc = self.H + (self.R - self.H) * 0.34
        fw, fh = 0.48, 0.42
        # frame
        g.box((x_face, yc + fh / 2, 0), (0.06, 0.07, fw + 0.12), self.trim)
        g.box((x_face, yc - fh / 2, 0), (0.06, 0.07, fw + 0.12), self.trim)
        g.box((x_face, yc, fw / 2 + 0.03), (0.06, fh, 0.07), self.trim)
        g.box((x_face, yc, -fw / 2 - 0.03), (0.06, fh, 0.07), self.trim)
        g.box((x_face - sgn * 0.015, yc, 0), (0.03, fh, fw), "Dark_Interior")
        for i in range(4):
            y = yc - fh / 2 + 0.07 + i * 0.095
            g.box((x_face + sgn * 0.012, y, 0), (0.045, 0.045, fw), self.trim, pitch=0.0)

    def add_chimney(self, cx, cz, extra=0.75, w=0.62, mat="Brick_Red", pots=True, cap=True):
        g = self.g["Roof"]
        H, R, D = self.H, self.R, self.D
        slope = (R - H) / (D / 2)
        roof_top = R - slope * abs(cz) if abs(cz) <= D / 2 + self.ov_z else H
        top = roof_top + extra
        base = max(self.C + 0.03, H - 0.35)   # never poke through the interior ceiling
        g.box((cx, (base + top) / 2, cz), (w, top - base, w), mat)
        # brick banding
        g.box((cx, top - 0.10, cz), (w + 0.07, 0.12, w + 0.07), mat)
        if cap:
            g.box((cx, top + 0.05, cz), (w + 0.20, 0.10, w + 0.20), "Stone_Foundation")
        if pots:
            for dx in (-0.13, 0.13):
                g.cylinder((cx + dx, top + 0.10, cz), 0.08, 0.24, "Clay_Terracotta", seg=8,
                           top_mat="Dark_Interior")
        return top

    def add_ceiling(self, beams=True, beam_z=None, trim_rail=True, ceiling_mat=None):
        g = self.g["Roof"]
        C, T = self.C, self.T
        ix, iz = self.in_x, self.in_z
        g.box_multi((0, C + 0.06, 0), (2 * ix + 0.04, 0.12, 2 * iz + 0.04),
                    {"-y": ceiling_mat or self.ceiling_mat, "+y": "Wood_Siding",
                     "+x": self.trim, "-x": self.trim, "+z": self.trim, "-z": self.trim})
        if beams:
            if beam_z is None:
                beam_z = []
                span = 2 * iz
                n = max(2, int(round(span / 1.45)))
                for i in range(1, n):
                    beam_z.append(-iz + span * i / n)
            for z in beam_z:
                g.box((0, C - 0.085, z), (2 * ix + 0.02, 0.17, 0.13), self.trim)
                # little corbel ends
                for sx in (-1, 1):
                    g.box((sx * (ix - 0.13), C - 0.19, z), (0.16, 0.10, 0.19), self.trim)
        if trim_rail:
            y = C - 0.075
            g.box((0, y, iz - 0.02), (2 * ix, 0.13, 0.05), self.trim)
            g.box((0, y, -iz + 0.02), (2 * ix, 0.13, 0.05), self.trim)
            g.box((ix - 0.02, y, 0), (0.05, 0.13, 2 * iz), self.trim)
            g.box((-ix + 0.02, y, 0), (0.05, 0.13, 2 * iz), self.trim)

    # ------------------------------------------------------------- base & trim
    def add_foundation(self):
        g = self.g["Structure"]
        F, W, D = self.F, self.W, self.D
        g.box_multi((0, F / 2, 0), (W, F, D),
                    {"+y": "Wood_Floor", "-y": "Stone_Foundation",
                     "+x": "Stone_Foundation", "-x": "Stone_Foundation",
                     "+z": "Stone_Foundation", "-z": "Stone_Foundation"})

    def add_skirt(self, doors_only=True, height=0.34, mat="Stone_Foundation", sill=0.0):
        """Stone plinth band on the exterior wall feet, skipped across exterior door spans."""
        g = self.g["Structure"]
        T, W, D = self.T, self.W, self.D
        sides = ["front", "back", "left", "right"]
        for side in sides:
            axis, start, end, zc, ext_key, _ = self._wall_geom(side)
            ops = []
            for op in self.openings_by_side[side]:
                if op["kind"] == "door" and op["bottom"] <= self.F + 0.02:
                    ops.append((op["a"] - 0.11, op["b"] + 0.11))
            ops.sort()
            segs = []
            cur = start
            for a, b in ops:
                if a > cur + 0.01:
                    segs.append((cur, a))
                cur = max(cur, b)
            if cur < end - 0.01:
                segs.append((cur, end))
            for a, b in segs:
                c, s = self._aBox(side, (a + b) / 2, height / 2, 0.0, b - a, height, T + 0.075, mat)
                # shift outward: outer face protrudes 0.0375 beyond wall
                if side == "front":
                    c = (c[0], c[1], c[2] + 0.02)
                elif side == "back":
                    c = (c[0], c[1], c[2] - 0.02)
                elif side == "right":
                    c = (c[0] + 0.02, c[1], c[2])
                else:
                    c = (c[0] - 0.02, c[1], c[2])
                g.box(c, s, mat)
                # thin cap ledge on the plinth
                if sill:
                    c2, s2 = self._aBox(side, (a + b) / 2, height + 0.02, 0.0, b - a + 0.02, 0.045, T + 0.12, "Stone_Foundation")
                    if side == "front":
                        c2 = (c2[0], c2[1], c2[2] + 0.03)
                    elif side == "back":
                        c2 = (c2[0], c2[1], c2[2] - 0.03)
                    elif side == "right":
                        c2 = (c2[0] + 0.03, c2[1], c2[2])
                    else:
                        c2 = (c2[0] - 0.03, c2[1], c2[2])
                    g.box(c2, s2, "Stone_Foundation")

    def add_step_ramp(self, side, a, b, out=0.9, pad=0.28, yawn=None):
        """Gentle stone ramp so the 0.10 m raised interior floor is walkable from ground."""
        g = self.g["Structure"]
        F, T = self.F, self.T
        axis, _, _, _, _, _ = self._wall_geom(side)
        xc = (a + b) / 2
        w = (b - a) + 2 * pad
        if side == "front":
            z0 = self.D / 2 - 0.012
            prof = [(z0, 0.0), (z0 + out, 0.0), (z0 + out, 0.008), (z0, F)]
            g.extrude_x(prof, xc - w / 2, xc + w / 2, "Stone_Foundation")
            # wing cheek stones
            for sx in (-1, 1):
                g.box((xc + sx * (w / 2 - 0.075), 0.075, z0 + out * 0.5), (0.15, 0.15, out * 0.92), "Stone_Foundation")
        elif side == "back":
            z0 = -self.D / 2 + 0.012
            prof = [(z0, 0.0), (z0 - out, 0.0), (z0 - out, 0.008), (z0, F)]
            g.extrude_x(prof, xc - w / 2, xc + w / 2, "Stone_Foundation")
        else:
            raise ValueError("step ramps are only implemented for front/back walls")
        return {"type": "stone_entry_ramp", "side": side, "width_m": round(w, 3),
                "run_m": out, "rise_m": F, "slope_deg": round(math.degrees(math.atan2(F, out)), 2),
                "top_meets_floor_at": {"side": side, "y": F}}

    def add_corner_posts(self, mat=None, size=0.20, y0=None, y1=None):
        """Timber corner posts wrapping the four outer corners (character + cover seams)."""
        mat = mat or self.trim
        g = self.g["Structure"]
        W, D = self.W, self.D
        y0 = self.F if y0 is None else y0
        y1 = self.H if y1 is None else y1
        for sx in (-1, 1):
            for sz in (-1, 1):
                g.box((sx * (W / 2), (y0 + y1) / 2, sz * (D / 2)), (size, y1 - y0, size), mat)

    def add_top_plate(self, mat=None):
        """Exterior timber band under the eaves (ties corners together)."""
        mat = mat or self.trim
        g = self.g["Structure"]
        W, D, H = self.W, self.D, self.H
        for sz in (-1, 1):
            g.box((0, H - 0.12, sz * (D / 2 + 0.03)), (W + 0.10, 0.17, 0.075), mat)
        for sx in (-1, 1):
            g.box((sx * (W / 2 + 0.03), H - 0.12, 0), (0.075, 0.17, D + 0.10), mat)

    # ------------------------------------------------------------------ decor
    def add_sign(self, side, along, y, w, h, mat, backing=True, hood=True):
        """Mounted sign board with a full-UV face on the exterior wall."""
        axis, _, _, zc, ext_key, _ = self._wall_geom(side)
        g = self.g["Decor"]
        if side == "front":
            z = self.D / 2 + 0.035
            g.box((along, y, z + 0.005), (w + 0.10, h + 0.10, 0.07), self.trim) if backing else None
            zf = z + 0.043
            pts = [(along - w / 2, y - h / 2, zf), (along + w / 2, y - h / 2, zf),
                   (along + w / 2, y + h / 2, zf), (along - w / 2, y + h / 2, zf)]
            g.face(pts, mat, uvs=[(0, 0), (1, 0), (1, 1), (0, 1)], out=(0, 0, 1))
            # little weather hood above
            if hood:
                g.box((along, y + h / 2 + 0.075, z + 0.045), (w + 0.22, 0.045, 0.16), self.trim)
        elif side == "back":
            z = -self.D / 2 - 0.035
            if backing:
                g.box((along, y, z - 0.005), (w + 0.10, h + 0.10, 0.07), self.trim)
            zf = z - 0.043
            pts = [(along + w / 2, y - h / 2, zf), (along - w / 2, y - h / 2, zf),
                   (along - w / 2, y + h / 2, zf), (along + w / 2, y + h / 2, zf)]
            g.face(pts, mat, uvs=[(0, 0), (1, 0), (1, 1), (0, 1)], out=(0, 0, -1))
        else:
            raise ValueError("signs implemented for front/back walls")

    def add_hanging_sign(self, along, z_center, y_top, w, h, mat, backing=True):
        """Front-facing sign board hung on a porch beam (visible from the front)."""
        g = self.g["Decor"]
        yc = y_top - h / 2.0
        if backing:
            g.box((along, yc, z_center), (w + 0.10, h + 0.10, 0.07), self.trim)
        zf = z_center + 0.038
        pts = [(along - w / 2, yc - h / 2, zf), (along + w / 2, yc - h / 2, zf),
               (along + w / 2, yc + h / 2, zf), (along - w / 2, yc + h / 2, zf)]
        g.face(pts, mat, uvs=[(0, 0), (1, 0), (1, 1), (0, 1)], out=(0, 0, 1))
        # two iron hanger straps up to the porch beam
        for sx in (-1, 1):
            g.box((along + sx * w * 0.31, y_top + 0.015, z_center - 0.02), (0.04, 0.15, 0.07), "Metal_Iron")

    def add_curtain(self, side, a, b, top, drop=0.55, mat="Fabric_Linen", drape=0.24, rod_mat="Metal_Brass"):
        """Pair of simple interior drapes on a brass rod inside a window opening."""
        g = self.g["Decor"]
        axis, _, _, zc, ext_key, _ = self._wall_geom(side)
        sign = 1.0 if side in ("front", "right") else -1.0
        T = self.T
        if axis == "x":
            z_in = zc - sign * (T / 2)
            zc_curt = z_in - sign * 0.075
            y_top = top + 0.02
            rod_c = ((a + b) / 2, y_top, zc_curt)
            g.box(rod_c, (b - a + 0.36, 0.03, 0.03), rod_mat)
            for sx in (-1, 1):
                g.box(((a + b) / 2 + sx * (b - a + 0.36) / 2, y_top, zc_curt), (0.055, 0.085, 0.05), rod_mat)
            for sx, edge in ((-1, a), (1, b)):
                g.box((edge + sx * drape / 2, y_top - drop / 2 - 0.02, zc_curt), (drape, drop, 0.035), mat)
                # gentle pleat strip proud of the main drape
                g.box((edge + sx * drape * 0.55, y_top - drop / 2 - 0.04, zc_curt - sign * 0.02), (drape * 0.32, drop - 0.05, 0.028), mat)
        else:
            x_in = zc - sign * (T / 2)
            xc_curt = x_in - sign * 0.075
            y_top = top + 0.02
            g.box((xc_curt, y_top, (a + b) / 2), (0.03, 0.03, b - a + 0.36), rod_mat)
            for sx in (-1, 1):
                g.box((xc_curt, y_top, (a + b) / 2 + sx * (b - a + 0.36) / 2), (0.05, 0.085, 0.055), rod_mat)
            for sx, edge in ((-1, a), (1, b)):
                g.box((xc_curt, y_top - drop / 2 - 0.02, edge + sx * drape / 2), (0.035, drop, drape), mat)
                g.box((xc_curt - sign * 0.02, y_top - drop / 2 - 0.04, edge + sx * drape * 0.55), (0.028, drop - 0.05, drape * 0.32), mat)


# ---------------------------------------------------------------------------
# door leaf geometry (local space: hinge at origin, leaf spans local +X)
# ---------------------------------------------------------------------------
def build_door_leaf(g, width, height, leaf_mat="Wood_Furniture", style="panel"):
    """Door leaf mesh in door-local space.  Origin = hinge edge at floor; +X across
    the closed opening; +Y up; leaf thickness centred on Z=0.  Node yaw swings it."""
    th = 0.046
    x0, x1 = 0.012, width - 0.012
    w = x1 - x0
    xc = (x0 + x1) / 2
    # slab (two-tone: dark core, warm raised frame on both faces)
    g.box((xc, height / 2 + 0.008, 0.0), (w, height - 0.016, th), "Timber_Dark", bevel=0.006)
    stile = 0.115
    for sz in (-1, 1):
        zf = sz * (th / 2 + 0.001)
        zc_p = zf + sz * 0.009
        st = 0.022
        # stiles + rails (flat boxes, 12 tris each — the relief from the proud strips reads well)
        g.box((x0 + stile / 2, height / 2, zc_p), (stile, height - 0.03, st), leaf_mat)
        g.box((x1 - stile / 2, height / 2, zc_p), (stile, height - 0.03, st), leaf_mat)
        for (ya, yb) in ((0.025, 0.20), (height * 0.44, height * 0.44 + 0.13), (height - 0.19, height - 0.025)):
            g.box((xc, (ya + yb) / 2, zc_p), (w - 2 * stile + 0.02, yb - ya, st), leaf_mat)
        # inset panel fields: thin dark boards below the frame faces
        for (ya, yb) in ((0.20, height * 0.44), (height * 0.44 + 0.13, height - 0.19)):
            g.box((xc, (ya + yb) / 2, zf + sz * 0.002), (w - 2 * stile + 0.02, yb - ya, 0.012), "Timber_Dark")
        # iron strap hinges on the hinge edge
        for y in (0.36, height - 0.36):
            g.box((x0 + 0.16, y, zf + sz * 0.012), (0.32, 0.052, 0.02), "Metal_Iron")
        # brass backplate + knob near the free edge
        g.box((x1 - 0.095, height * 0.50, zf + sz * 0.014), (0.065, 0.19, 0.02), "Metal_Brass")
        g.sphere((x1 - 0.095, height * 0.50, zf + sz * 0.052), 0.033, "Metal_Brass", seg=7, rings=4)
        g.box((x1 - 0.095, height * 0.50, zf + sz * 0.03), (0.028, 0.028, 0.05), "Metal_Brass")
