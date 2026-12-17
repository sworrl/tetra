#!/usr/bin/env python3
"""Independent verifier for the Tetra Rust-server / Godot-client split.

Checks, against a running tetra-server:

  * HTTP: /health, /api/godot/bootstrap and /api/godot/chunks/... (contract, grid sizes,
    seed consistency, deterministic payloads, seam continuity, spawn heights, JSON 400s);
  * WebSocket: two real clients join, receive Welcome/SystemLog/WorldTick, see each other in
    tick snapshots, and each Move is reflected in a later WorldTick for both clients;
  * Artifacts: RecloySo manifest/layout, referenced GLB files (count/bytes/SHA-256/glTF
    header), placements within the client's streamed terrain radius, optional live
    cross-check of the layout's reference terrain heights, and optional screenshot checks.

It is intentionally read-only with respect to the repository and the server: the only
side effects are two throw-away characters with random handles (and their Move positions)
in the target server's database.

Usage:

    python tools/verify_godot_split.py --url http://127.0.0.1:18333 --require-screenshot

Exit status is 0 only when every check passes. Requires `websocket-client` for the WS
section (Pillow is optional, used only for screenshot luminance/content checks).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import secrets
import statistics
import struct
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

try:
    import websocket  # provided by `websocket-client`
except Exception:  # pragma: no cover - reported as a failed check
    websocket = None

try:
    from PIL import Image, ImageStat
except Exception:  # optional; screenshot check falls back to a PNG header read
    Image = None
    ImageStat = None


# Contract values documented in docs/GODOT-ARCHITECTURE.md and godot/README.md.
GODOT_PROTOCOL_VERSION = 1
EXPECTED_TICK_HZ = 10
EXPECTED_CHUNK_SIZE = 16
EXPECTED_TILE_SIZE = 2.0
EXPECTED_CHUNK_WORLD_SIZE = 32.0
EXPECTED_FACES = ["Innangaard", "Chasma", "Perata", "Neder"]
EXPECTED_ASSET_COUNT = 17
EXPECTED_PLACEMENT_COUNT = 16
EXPECTED_TRIANGLES = 170_803
DEFAULT_SEED = 4_207_374

EXPECTED_SPAWNS = {
    "LowerThird": ("Innangaard", -40.0, -140.0),
    "MolstadtOutskirts": ("Innangaard", -40.0, 70.0),
    "RailCorridor": ("Innangaard", 20.0, 20.0),
    "ChasmaFrontier": ("Chasma", 340.0, -36.0),
}

GROUND_KINDS = {
    "GrassValley",
    "DryRoad",
    "Cobble",
    "SlumMud",
    "MountainRock",
    "ChasmaShale",
    "RailBed",
    "Water",
}

PROP_KINDS = {
    "PineTree",
    "CypressTree",
    "DryTree",
    "Boulder",
    "Streetlamp",
    "VilhaelmiteNode",
    "OldHouse",
    "EuroTenement",
    "BrutalistBlock",
    "AsterholmVilla",
    "SlumShanty",
    "FornFemChurch",
    "TtvTower",
    "RailTrackSegment",
    "VegabTrainCar",
    "MiningDerrick",
    "CableCarPylon",
    "PowerPole",
    "VegabBarracks",
    "RoadSign",
    "WaterPump",
}

# Chunks chosen to cover: the quarter/streamed region around the LowerThird anchor, all
# four bootstrap spawn points, seams in +X and +Z, a negative-coordinate chunk, and all
# four faces.
CHUNK_COORDS = [
    ("Innangaard", 0, -4),   # rolled-spawn / quarter region near (-40, -140)
    ("Innangaard", -2, -5),  # contains the LowerThird spawn anchor (-40, -140)
    ("Innangaard", -2, 2),   # contains MolstadtOutskirts (-40, 70)
    ("Innangaard", 0, 0),    # contains RailCorridor (20, 20)
    ("Innangaard", 1, -4),   # +X seam neighbour of 0/-4
    ("Innangaard", 0, -3),   # +Z seam neighbour of 0/-4
    ("Chasma", 10, -2),      # contains ChasmaFrontier (340, -36)
    ("Chasma", -3, -2),      # negative coordinates
    ("Perata", 0, 0),
    ("Neder", 0, 0),
]

BAD_CHUNK_URIS = [
    "/api/godot/chunks/Atlantis/0/0",          # unknown face
    "/api/godot/chunks/innangaard/0/0",        # non-canonical face case
    "/api/godot/chunks/INNANGAARD/0/0",        # non-canonical face case
    "/api/godot/chunks/Innangaard/abc/0",      # non-integer x
    "/api/godot/chunks/Innangaard/0/1.5",      # non-integer y
    "/api/godot/chunks/Innangaard/999999999999/0",  # x outside i32
    "/api/godot/chunks/Innangaard/0/-999999999999",  # y outside i32
]

KNOWN_SERVER_TAGS = {
    "Welcome",
    "WorldTick",
    "ChunkSync",
    "ChunkPatched",
    "TerrainDeformed",
    "VoxelEdited",
    "PieceRemoved",
    "CharacterSync",
    "CharacterDied",
    "SystemLog",
    "Error",
}


class CheckFailure(Exception):
    """A check failed; the enclosing section is aborted (the failure is already recorded)."""


def is_int(value) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def is_number(value) -> bool:
    return (
        isinstance(value, (int, float))
        and not isinstance(value, bool)
        and math.isfinite(float(value))
    )


def is_vec3(value) -> bool:
    return isinstance(value, list) and len(value) == 3 and all(is_number(v) for v in value)


def media_type(headers) -> str:
    return (headers.get("Content-Type") or "").split(";")[0].strip().lower()


class Report:
    def __init__(self) -> None:
        self.checks: list[dict] = []
        self.warnings: list[dict] = []
        self.evidence: dict = {}
        self.section_name = "general"

    def section(self, title: str) -> None:
        self.section_name = title
        print(f"\n== {title} ==", flush=True)

    def check(self, name: str, ok: bool, detail: str = "") -> bool:
        ok = bool(ok)
        self.checks.append(
            {"section": self.section_name, "name": name, "ok": ok, "detail": detail}
        )
        print(f"[{'PASS' if ok else 'FAIL'}] {name}" + (f" -- {detail}" if detail else ""), flush=True)
        return ok

    def require(self, name: str, ok: bool, detail: str = "") -> None:
        if not self.check(name, ok, detail):
            raise CheckFailure(name)

    def warn(self, name: str, detail: str = "") -> None:
        self.warnings.append(
            {"section": self.section_name, "name": name, "detail": detail}
        )
        print(f"[WARN] {name}" + (f" -- {detail}" if detail else ""), flush=True)

    def info(self, text: str) -> None:
        print(f"       {text}", flush=True)

    @property
    def failed(self) -> int:
        return sum(1 for c in self.checks if not c["ok"])

    @property
    def passed(self) -> int:
        return sum(1 for c in self.checks if c["ok"])


class Api:
    """Small cached HTTP client for the Godot gateway."""

    def __init__(self, base_url: str, timeout: float) -> None:
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout
        self.chunks: dict[tuple[str, int, int], dict] = {}

    def get(self, path: str):
        url = self.base_url + path
        request = urllib.request.Request(
            url,
            headers={
                "Accept": "application/json",
                "User-Agent": "tetra-godot-split-verify/1",
            },
        )
        try:
            with urllib.request.urlopen(request, timeout=self.timeout) as response:
                return response.status, response.headers, response.read(), url
        except urllib.error.HTTPError as exc:
            return exc.code, exc.headers, exc.read(), url
        except Exception as exc:  # URLError, timeout, connection reset, ...
            raise CheckFailure(f"GET {url} failed: {exc}") from exc

    def get_json(self, path: str, expected_status: int = 200):
        status, headers, body, url = self.get(path)
        if status != expected_status:
            raise CheckFailure(
                f"GET {url}: expected HTTP {expected_status}, got {status}: "
                f"{body[:160]!r}"
            )
        try:
            return json.loads(body.decode("utf-8")), headers, body
        except Exception as exc:
            raise CheckFailure(f"GET {url}: body is not valid UTF-8 JSON: {exc}") from exc

    def ensure_chunk(self, face: str, cx: int, cy: int) -> dict:
        key = (face, cx, cy)
        if key in self.chunks:
            return self.chunks[key]
        status, headers, body, url = self.get(f"/api/godot/chunks/{face}/{cx}/{cy}")
        if status != 200:
            raise CheckFailure(
                f"GET {url}: expected HTTP 200 while cross-checking layout, got {status}"
            )
        try:
            payload = json.loads(body.decode("utf-8"))
        except Exception as exc:
            raise CheckFailure(f"GET {url}: invalid JSON: {exc}") from exc
        terrain = payload.get("terrain") if isinstance(payload, dict) else None
        heights = terrain.get("heights") if isinstance(terrain, dict) else None
        if not isinstance(heights, list) or len(heights) != (EXPECTED_CHUNK_SIZE + 1) ** 2:
            raise CheckFailure(f"GET {url}: unexpected heights array while cross-checking")
        self.chunks[key] = payload
        return payload


def check_json_envelope(
    report: Report,
    label: str,
    status: int,
    headers,
    expected_status: int = 200,
    gateway_headers: bool = True,
) -> None:
    ctype = media_type(headers)
    cache_control = (headers.get("Cache-Control") or "").strip().lower()
    nosniff = (headers.get("X-Content-Type-Options") or "").strip().lower()
    ok = status == expected_status and ctype == "application/json"
    if gateway_headers:
        # Only the /api/godot/* gateway routes add these; /health is the pre-existing
        # public status endpoint and is checked for HTTP 200 + JSON only.
        ok = ok and cache_control == "no-store" and nosniff == "nosniff"
    name = f"{label}: HTTP {expected_status}, JSON"
    if gateway_headers:
        name += ", Cache-Control: no-store, nosniff"
    report.check(
        name,
        ok,
        f"status={status}, content-type={ctype or 'missing'}"
        + (
            f", cache-control={cache_control or 'missing'}, "
            f"x-content-type-options={nosniff or 'missing'}"
            if gateway_headers
            else ""
        ),
    )
    if not ok:
        raise CheckFailure(f"{label}: response envelope mismatch")


def bilinear_height(terrain: dict, x: float, z: float) -> float:
    """Same bilinear sampling over the 17x17 corner grid that the Godot client uses."""
    heights = terrain["heights"]
    coord = terrain["coord"]
    ox = coord["cx"] * EXPECTED_CHUNK_WORLD_SIZE
    oz = coord["cy"] * EXPECTED_CHUNK_WORLD_SIZE
    n = EXPECTED_CHUNK_SIZE
    stride = n + 1
    fx = min(max((x - ox) / EXPECTED_TILE_SIZE, 0.0), float(n))
    fz = min(max((z - oz) / EXPECTED_TILE_SIZE, 0.0), float(n))
    ix = min(int(math.floor(fx)), n - 1)
    iz = min(int(math.floor(fz)), n - 1)
    tx = min(max(fx - ix, 0.0), 1.0)
    tz = min(max(fz - iz, 0.0), 1.0)
    h00 = heights[iz * stride + ix]
    h10 = heights[iz * stride + ix + 1]
    h01 = heights[(iz + 1) * stride + ix]
    h11 = heights[(iz + 1) * stride + ix + 1]
    return ((h00 * (1 - tx) + h10 * tx) * (1 - tz)) + (
        (h01 * (1 - tx) + h11 * tx) * tz
    )


def verify_http(api: Api, report: Report, state: dict, args) -> None:
    report.section("HTTP contract (/health, /api/godot/bootstrap, /api/godot/chunks)")

    # ---- /health ---------------------------------------------------------
    label = "GET /health"
    status, headers, body, url = api.get("/health")
    check_json_envelope(report, label, status, headers, gateway_headers=False)
    try:
        health = json.loads(body.decode("utf-8"))
    except Exception as exc:
        report.require(f"{label}: body parses as JSON", False, str(exc))
    report.require(
        f"{label}: status=ok with seed, season, day, online_players, vilhaelmite fields",
        isinstance(health, dict)
        and health.get("status") == "ok"
        and is_int(health.get("seed"))
        and isinstance(health.get("season"), str)
        and is_int(health.get("day"))
        and is_int(health.get("online_players"))
        and is_number(health.get("global_vilhaelmite_pct")),
        f"seed={health.get('seed') if isinstance(health, dict) else '?'} "
        f"season={health.get('season') if isinstance(health, dict) else '?'} "
        f"day={health.get('day') if isinstance(health, dict) else '?'} "
        f"online_players={health.get('online_players') if isinstance(health, dict) else '?'}",
    )
    state["health_initial"] = health
    report.info(
        f"health: status={health['status']} seed={health['seed']} season={health['season']} "
        f"day={health['day']} online_players={health['online_players']}"
    )

    # ---- /api/godot/bootstrap -------------------------------------------
    label = "GET /api/godot/bootstrap"
    status, headers, body, url = api.get("/api/godot/bootstrap")
    check_json_envelope(report, label, status, headers)
    try:
        bootstrap = json.loads(body.decode("utf-8"))
    except Exception as exc:
        report.require(f"{label}: body parses as JSON", False, str(exc))
    state["bootstrap"] = bootstrap
    report.require(
        f"{label}: has all documented top-level fields",
        isinstance(bootstrap, dict)
        and {
            "protocol_version",
            "world_seed",
            "tick_hz",
            "chunk_size",
            "tile_size",
            "chunk_world_size",
            "faces",
            "spawn_points",
        }
        <= set(bootstrap),
        f"keys={sorted(bootstrap) if isinstance(bootstrap, dict) else type(bootstrap).__name__}",
    )
    report.require(
        f"{label}: protocol_version=1, tick_hz=10, chunk_size=16, tile_size=2.0, chunk_world_size=32.0",
        bootstrap.get("protocol_version") == GODOT_PROTOCOL_VERSION
        and is_int(bootstrap.get("protocol_version"))
        and bootstrap.get("tick_hz") == EXPECTED_TICK_HZ
        and is_int(bootstrap.get("tick_hz"))
        and bootstrap.get("chunk_size") == EXPECTED_CHUNK_SIZE
        and is_int(bootstrap.get("chunk_size"))
        and is_number(bootstrap.get("tile_size"))
        and float(bootstrap["tile_size"]) == EXPECTED_TILE_SIZE
        and is_number(bootstrap.get("chunk_world_size"))
        and float(bootstrap["chunk_world_size"]) == EXPECTED_CHUNK_WORLD_SIZE,
        f"protocol_version={bootstrap.get('protocol_version')} tick_hz={bootstrap.get('tick_hz')} "
        f"chunk_size={bootstrap.get('chunk_size')} tile_size={bootstrap.get('tile_size')} "
        f"chunk_world_size={bootstrap.get('chunk_world_size')}",
    )
    report.require(
        f"{label}: chunk_world_size == chunk_size * tile_size",
        float(bootstrap["chunk_world_size"])
        == float(bootstrap["chunk_size"]) * float(bootstrap["tile_size"]),
        f"{bootstrap['chunk_size']} * {bootstrap['tile_size']} = "
        f"{float(bootstrap['chunk_size']) * float(bootstrap['tile_size'])}",
    )
    report.require(
        f"{label}: world_seed is a positive integer and matches /health",
        is_int(bootstrap.get("world_seed"))
        and bootstrap["world_seed"] > 0
        and bootstrap["world_seed"] == health.get("seed"),
        f"bootstrap.world_seed={bootstrap.get('world_seed')} health.seed={health.get('seed')}",
    )
    report.require(
        f"{label}: faces is the canonical four-face list",
        bootstrap.get("faces") == EXPECTED_FACES,
        f"faces={bootstrap.get('faces')}",
    )
    spawn_points = bootstrap.get("spawn_points")
    report.require(
        f"{label}: spawn_points has the four documented region keys",
        isinstance(spawn_points, dict) and set(spawn_points) == set(EXPECTED_SPAWNS),
        f"keys={sorted(spawn_points) if isinstance(spawn_points, dict) else type(spawn_points).__name__}",
    )
    spawn_problems = []
    for key, (face, x, z) in EXPECTED_SPAWNS.items():
        point = spawn_points.get(key)
        if not isinstance(point, dict):
            spawn_problems.append(f"{key}: not an object")
            continue
        if point.get("face") != face:
            spawn_problems.append(f"{key}.face={point.get('face')!r} (want {face!r})")
        if not is_number(point.get("x")) or float(point.get("x", "nan")) != x:
            spawn_problems.append(f"{key}.x={point.get('x')!r} (want {x})")
        if not is_number(point.get("z")) or float(point.get("z", "nan")) != z:
            spawn_problems.append(f"{key}.z={point.get('z')!r} (want {z})")
        if not is_number(point.get("y")):
            spawn_problems.append(f"{key}.y={point.get('y')!r} is not a finite number")
    report.require(
        f"{label}: spawn_points match the documented face/x/z anchors with finite y",
        not spawn_problems,
        "; ".join(spawn_problems) if spawn_problems else f"{len(EXPECTED_SPAWNS)} anchors verified",
    )
    report.info(
        "bootstrap: "
        + ", ".join(
            f"{key}={spawn_points[key]['face']}({spawn_points[key]['x']},{spawn_points[key]['z']})"
            f"@y={spawn_points[key]['y']:.3f}"
            for key in sorted(spawn_points)
        )
    )
    state["bootstrap_seed"] = bootstrap["world_seed"]

    # ---- /api/godot/chunks/... ------------------------------------------
    chunk_stats: list[dict] = []
    side = EXPECTED_CHUNK_SIZE + 1
    for face, cx, cy in CHUNK_COORDS:
        label = f"GET /api/godot/chunks/{face}/{cx}/{cy}"
        status, headers, body, url = api.get(f"/api/godot/chunks/{face}/{cx}/{cy}")
        check_json_envelope(report, label, status, headers)
        try:
            payload = json.loads(body.decode("utf-8"))
        except Exception as exc:
            report.require(f"{label}: body parses as JSON", False, str(exc))
        expected_coord = {"face": face, "cx": cx, "cy": cy}
        report.require(
            f"{label}: protocol_version=1 and seed matches bootstrap.world_seed",
            payload.get("protocol_version") == GODOT_PROTOCOL_VERSION
            and is_int(payload.get("protocol_version"))
            and payload.get("seed") == bootstrap["world_seed"],
            f"protocol_version={payload.get('protocol_version')} "
            f"seed={payload.get('seed')} (bootstrap {bootstrap['world_seed']})",
        )
        terrain = payload.get("terrain")
        delta = payload.get("delta")
        report.require(
            f"{label}: terrain.coord and delta.coord match the requested chunk",
            isinstance(terrain, dict)
            and terrain.get("coord") == expected_coord
            and isinstance(delta, dict)
            and delta.get("coord") == expected_coord,
            f"terrain.coord={terrain.get('coord') if isinstance(terrain, dict) else '?'} "
            f"delta.coord={delta.get('coord') if isinstance(delta, dict) else '?'}",
        )

        heights = terrain.get("heights")
        ground = terrain.get("ground")
        props = terrain.get("props")
        height_ok = (
            isinstance(heights, list)
            and len(heights) == side * side
            and all(is_number(h) for h in heights)
        )
        ground_ok = (
            isinstance(ground, list)
            and len(ground) == EXPECTED_CHUNK_SIZE * EXPECTED_CHUNK_SIZE
            and all(isinstance(g, str) and g in GROUND_KINDS for g in ground)
        )
        prop_problems: list[str] = []
        prop_list = props if isinstance(props, list) else []
        if not isinstance(props, list):
            prop_problems.append("props is not an array")
        for index, prop in enumerate(prop_list):
            if not isinstance(prop, dict):
                prop_problems.append(f"prop[{index}] is not an object")
                break
            if not (
                is_int(prop.get("lx"))
                and 0 <= prop["lx"] < EXPECTED_CHUNK_SIZE
                and is_int(prop.get("lz"))
                and 0 <= prop["lz"] < EXPECTED_CHUNK_SIZE
            ):
                prop_problems.append(f"prop[{index}] lx/lz out of tile range: {prop.get('lx')},{prop.get('lz')}")
                break
            if prop.get("kind") not in PROP_KINDS:
                prop_problems.append(f"prop[{index}] unknown kind {prop.get('kind')!r}")
                break
            if not all(is_number(prop.get(k)) for k in ("offset_x", "offset_z", "height")):
                prop_problems.append(f"prop[{index}] non-finite offsets/height")
                break
        height_range = (
            f"[{min(heights):.2f}, {max(heights):.2f}]" if height_ok else "n/a"
        )
        report.require(
            f"{label}: terrain grid = (chunk_size+1)^2 finite heights + chunk_size^2 valid ground kinds + valid props",
            height_ok and ground_ok and not prop_problems,
            f"heights={len(heights) if isinstance(heights, list) else type(heights).__name__} "
            f"range={height_range} ground={len(ground) if isinstance(ground, list) else type(ground).__name__} "
            f"kinds={sorted(set(ground)) if ground_ok else 'n/a'} props={len(props) if isinstance(props, list) else type(props).__name__}"
            + (f" prop_errors={prop_problems[:2]}" if prop_problems else ""),
        )
        delta_ok = (
            isinstance(delta, dict)
            and is_int(delta.get("version"))
            and delta["version"] >= 0
            and all(
                isinstance(delta.get(key), list)
                for key in ("edits", "height_deltas", "voxel_ops", "removed_pieces")
            )
        )
        report.require(
            f"{label}: delta has version and the four edit arrays",
            delta_ok,
            (
                f"version={delta.get('version')} edits={len(delta.get('edits', []))} "
                f"height_deltas={len(delta.get('height_deltas', []))} "
                f"voxel_ops={len(delta.get('voxel_ops', []))} "
                f"removed_pieces={len(delta.get('removed_pieces', []))}"
                if isinstance(delta, dict)
                else f"delta={type(delta).__name__}"
            ),
        )
        api.chunks[(face, cx, cy)] = payload
        chunk_stats.append(
            {
                "face": face,
                "cx": cx,
                "cy": cy,
                "height_min": round(min(heights), 4),
                "height_max": round(max(heights), 4),
                "ground_kinds": sorted(set(ground)),
                "props": len(prop_list),
            }
        )
        report.info(
            f"{face}/{cx}/{cy}: heights={len(heights)} range={height_range} "
            f"ground={len(ground)} kinds={sorted(set(ground))} props={len(props)} "
            f"delta.version={delta['version']}"
        )
    state["chunk_stats"] = chunk_stats

    # ---- deterministic payload ------------------------------------------
    status, headers, body, url = api.get("/api/godot/chunks/Innangaard/0/-4")
    check_json_envelope(report, "GET chunk again (determinism)", status, headers)
    repeat = json.loads(body.decode("utf-8"))
    first = api.chunks[("Innangaard", 0, -4)]
    report.check(
        "chunk payload is deterministic: repeat GET Innangaard/0/-4 returns identical terrain and delta",
        repeat.get("terrain") == first.get("terrain") and repeat.get("delta") == first.get("delta"),
        f"terrain_equal={repeat.get('terrain') == first.get('terrain')} "
        f"delta_equal={repeat.get('delta') == first.get('delta')}",
    )

    # ---- seam continuity -------------------------------------------------
    a = api.chunks[("Innangaard", 0, -4)]["terrain"]["heights"]
    east = api.chunks[("Innangaard", 1, -4)]["terrain"]["heights"]
    north = api.chunks[("Innangaard", 0, -3)]["terrain"]["heights"]
    east_diffs = [abs(a[vz * side + 16] - east[vz * side + 0]) for vz in range(side)]
    north_diffs = [abs(a[16 * side + vx] - north[0 * side + vx]) for vx in range(side)]
    report.check(
        "terrain seams match: Innangaard 0/-4 east edge == 1/-4 west edge (17 vertices)",
        max(east_diffs) <= 1e-4,
        f"max_abs_diff={max(east_diffs):.6g} m",
    )
    report.check(
        "terrain seams match: Innangaard 0/-4 north edge == 0/-3 south edge (17 vertices)",
        max(north_diffs) <= 1e-4,
        f"max_abs_diff={max(north_diffs):.6g} m",
    )

    # ---- bootstrap spawn y == authoritative heightfield vertex -----------
    spawn_diffs: list[tuple[str, float]] = []
    spawn_problems = []
    for key, (face, x, z) in EXPECTED_SPAWNS.items():
        point = spawn_points[key]
        cx = math.floor(x / EXPECTED_CHUNK_WORLD_SIZE)
        cy = math.floor(z / EXPECTED_CHUNK_WORLD_SIZE)
        try:
            terrain = api.ensure_chunk(face, cx, cy)["terrain"]
        except CheckFailure as exc:
            spawn_problems.append(f"{key}: {exc}")
            continue
        vx = (x - cx * EXPECTED_CHUNK_WORLD_SIZE) / EXPECTED_TILE_SIZE
        vz = (z - cy * EXPECTED_CHUNK_WORLD_SIZE) / EXPECTED_TILE_SIZE
        if abs(vx - round(vx)) > 1e-6 or abs(vz - round(vz)) > 1e-6:
            spawn_problems.append(f"{key}: anchor is not on a heightfield vertex")
            continue
        height = terrain["heights"][int(round(vz)) * side + int(round(vx))]
        diff = abs(float(point["y"]) - float(height))
        spawn_diffs.append((key, diff))
        if diff > 1e-3:
            spawn_problems.append(f"{key}: bootstrap y={point['y']} vs heightfield {height} (diff {diff:.6g})")
    report.check(
        "bootstrap spawn y values equal the chunk heightfield vertex at each anchor (4/4)",
        not spawn_problems and len(spawn_diffs) == len(EXPECTED_SPAWNS),
        (
            f"max_abs_diff={max(d for _, d in spawn_diffs):.6g} m; "
            + ", ".join(f"{key}={diff:.2g}" for key, diff in spawn_diffs)
            if spawn_diffs
            else "; ".join(spawn_problems)
        ),
    )
    state["spawn_diffs"] = spawn_diffs

    # ---- invalid requests -> JSON 400 ------------------------------------
    for uri in BAD_CHUNK_URIS:
        status, headers, body, url = api.get(uri)
        parse_ok = False
        detail = ""
        try:
            error_body = json.loads(body.decode("utf-8"))
            parse_ok = (
                isinstance(error_body, dict)
                and set(error_body.keys()) == {"error"}
                and isinstance(error_body.get("error"), str)
                and error_body["error"].strip() != ""
            )
            detail = f"status={status} body={error_body}" if parse_ok else f"status={status} body={error_body!r}"
        except Exception as exc:
            detail = f"status={status} non-JSON body={body[:120]!r} ({exc})"
        headers_ok = (
            media_type(headers) == "application/json"
            and (headers.get("Cache-Control") or "").strip().lower() == "no-store"
            and (headers.get("X-Content-Type-Options") or "").strip().lower() == "nosniff"
        )
        report.check(
            f"invalid request {uri}: HTTP 400 JSON {{'error': ...}} with gateway headers",
            status == 400 and parse_ok and headers_ok,
            detail,
        )
    status, headers, body, url = api.get("/api/godot/chunks/Perata/0/0")
    report.check(
        "valid chunk request still succeeds after the invalid-request cases",
        status == 200 and media_type(headers) == "application/json",
        f"GET /api/godot/chunks/Perata/0/0 -> HTTP {status}",
    )


class WsPeer:
    """A real WebSocket client that records every frame it receives."""

    def __init__(self, url: str, label: str, timeout: float) -> None:
        self.label = label
        self.url = url
        try:
            self.ws = websocket.create_connection(url, timeout=timeout)
        except Exception as exc:
            raise CheckFailure(f"WS connect {url} failed for {label}: {exc}") from exc
        self.ws.settimeout(0.1)
        self.messages: list[dict] = []
        self.closed = False

    def send(self, message: dict) -> None:
        try:
            self.ws.send(json.dumps(message, separators=(",", ":")))
        except Exception as exc:
            raise CheckFailure(f"WS {self.label}: send failed: {exc}") from exc

    def pump(self, seconds: float) -> None:
        deadline = time.monotonic() + seconds
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                break
            try:
                raw = self.ws.recv()
            except websocket.WebSocketTimeoutException:
                continue
            except websocket.WebSocketConnectionClosedException as exc:
                raise CheckFailure(f"WS {self.label}: connection closed unexpectedly: {exc}") from exc
            except Exception as exc:
                raise CheckFailure(f"WS {self.label}: recv failed: {exc}") from exc
            if raw is None or raw == b"" or raw == "":
                raise CheckFailure(f"WS {self.label}: server closed the socket")
            if isinstance(raw, bytes):
                raw = raw.decode("utf-8", "replace")
            try:
                envelope = json.loads(raw)
            except Exception as exc:
                raise CheckFailure(
                    f"WS {self.label}: non-JSON frame: {raw[:200]!r} ({exc})"
                ) from exc
            if not isinstance(envelope, dict) or len(envelope) != 1:
                raise CheckFailure(
                    f"WS {self.label}: expected a single-key externally-tagged message, "
                    f"got {str(envelope)[:200]}"
                )
            tag, payload = next(iter(envelope.items()))
            self.messages.append({"at": time.monotonic(), "tag": tag, "payload": payload})

    def wait(self, description: str, predicate, timeout: float, since: int = 0):
        deadline = time.monotonic() + timeout
        while True:
            for index in range(since, len(self.messages)):
                message = self.messages[index]
                if predicate(message):
                    return index, message
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                seen = [m["tag"] for m in self.messages[since:]]
                raise CheckFailure(
                    f"WS {self.label}: timed out after {timeout:.1f}s waiting for "
                    f"{description}; tags seen={seen[-20:]}"
                )
            self.pump(min(0.12, remaining))

    def close(self) -> None:
        if self.closed:
            return
        self.closed = True
        try:
            self.ws.close()
        except Exception:
            pass


def player_named(tick_payload, name: str):
    players = tick_payload.get("players") if isinstance(tick_payload, dict) else None
    if not isinstance(players, list):
        return None
    for player in players:
        if isinstance(player, dict) and player.get("name") == name:
            return player
    return None


def position_close(actual, expected, tolerance: float = 1e-3) -> tuple[bool, str]:
    if not isinstance(actual, dict) or not isinstance(expected, dict):
        return False, "position is not an object"
    if actual.get("face") != expected.get("face"):
        return False, f"face {actual.get('face')} != {expected.get('face')}"
    for axis in ("x", "y", "z"):
        if not is_number(actual.get(axis)) or not is_number(expected.get(axis)):
            return False, f"{axis} is not numeric"
        if abs(float(actual[axis]) - float(expected[axis])) > tolerance:
            return False, f"{axis} {actual[axis]} != {expected[axis]}"
    return True, "ok"


def yaw_close(actual, expected, tolerance: float = 2e-3) -> bool:
    return is_number(actual) and is_number(expected) and abs(float(actual) - float(expected)) <= tolerance


def _tick_has_player_at(message: dict, name: str, pos: dict, yaw: float) -> bool:
    if message["tag"] != "WorldTick":
        return False
    player = player_named(message["payload"], name)
    if player is None:
        return False
    pos_ok, _ = position_close(player.get("pos"), pos)
    return pos_ok and yaw_close(player.get("yaw"), yaw)


def _poll_health(api: Api, predicate, timeout: float = 3.0):
    deadline = time.monotonic() + timeout
    last = None
    while True:
        try:
            last, _, _ = api.get_json("/health")
        except CheckFailure:
            last = None
        if isinstance(last, dict) and predicate(last):
            return last
        if time.monotonic() >= deadline:
            return last
        time.sleep(0.15)


def verify_ws(api: Api, report: Report, state: dict, args, ws_url: str) -> None:
    report.section("WebSocket contract (real Join / Welcome / SystemLog / WorldTick / Move)")
    if websocket is None:
        report.require(
            "websocket-client is importable (pip install websocket-client)",
            False,
            "module 'websocket' could not be imported",
        )
    seed = state.get("bootstrap_seed")
    initial_online = None
    if isinstance(state.get("health_initial"), dict):
        initial_online = state["health_initial"].get("online_players")

    prefix = args.handle_prefix or ("QaV-" + secrets.token_hex(3))
    handle_a = prefix + "-A"
    handle_b = prefix + "-B"
    if len(handle_a) > 28 or len(handle_b) > 28:
        raise CheckFailure("handle prefix too long: handles are limited to 28 characters")
    timeout = args.timeout
    peers: list[WsPeer] = []
    try:
        # ---- client A joins ---------------------------------------------
        peer_a = WsPeer(ws_url, "A", timeout)
        peers.append(peer_a)
        peer_a.send(
            {
                "Join": {
                    "name": handle_a,
                    "region": "LowerThird",
                    "disposition": "Compassionate",
                    "account_id": None,
                    "auth_key_hex": None,
                    "appearance": None,
                }
            }
        )
        _, welcome_a_msg = peer_a.wait(
            "Welcome for A", lambda m: m["tag"] == "Welcome", timeout
        )
        welcome_a = welcome_a_msg["payload"]
        character_a = welcome_a.get("character") if isinstance(welcome_a, dict) else None
        report.require(
            f"WS A ({handle_a}): Join accepted; Welcome carries seed={seed}, character, clock, weather and NPCs",
            isinstance(welcome_a, dict)
            and isinstance(character_a, dict)
            and (seed is None or welcome_a.get("seed") == seed)
            and character_a.get("name") == handle_a
            and isinstance(character_a.get("id"), str)
            and bool(character_a.get("id"))
            and isinstance(character_a.get("pos"), dict)
            and position_close(character_a.get("pos"), character_a.get("pos"))[0]
            and isinstance(welcome_a.get("clock"), dict)
            and isinstance(welcome_a.get("weather"), dict)
            and isinstance(welcome_a.get("npcs"), list)
            and len(welcome_a["npcs"]) > 0,
            f"id={character_a.get('id') if isinstance(character_a, dict) else '?'} "
            f"pos={character_a.get('pos') if isinstance(character_a, dict) else '?'} "
            f"npcs={len(welcome_a.get('npcs', [])) if isinstance(welcome_a, dict) else '?'} "
            f"seed={welcome_a.get('seed') if isinstance(welcome_a, dict) else '?'}",
        )
        pos_a_initial = character_a["pos"]
        yaw_a_initial = character_a.get("yaw", 0.0)
        welcome_a_id = character_a["id"]

        _, log_a_msg = peer_a.wait(
            f"SystemLog announcing {handle_a}",
            lambda m: m["tag"] == "SystemLog"
            and isinstance(m["payload"], dict)
            and handle_a in str(m["payload"].get("message", ""))
            and "entered the shard" in str(m["payload"].get("message", "")),
            timeout,
        )
        report.check(
            "WS A: SystemLog announces the join",
            True,
            f"message={log_a_msg['payload'].get('message')!r}",
        )
        _, tick_a_msg = peer_a.wait(
            "WorldTick containing A",
            lambda m: m["tag"] == "WorldTick" and player_named(m["payload"], handle_a) is not None,
            timeout,
        )
        tick_a = tick_a_msg["payload"]
        player_a = player_named(tick_a, handle_a)
        pos_ok, pos_detail = position_close(player_a.get("pos"), pos_a_initial)
        report.check(
            "WS A: WorldTick lists A with its Welcome position and player id",
            player_a is not None
            and player_a.get("id") == welcome_a_id
            and pos_ok
            and isinstance(tick_a.get("clock"), dict)
            and isinstance(tick_a.get("npcs"), list)
            and len(tick_a["npcs"]) > 0,
            f"players={len(tick_a.get('players', []))} npcs={len(tick_a.get('npcs', []))} "
            f"pos={player_a.get('pos') if player_a else '?'} ({pos_detail})",
        )

        # ---- client B joins, both see each other -------------------------
        base_a_before_b = len(peer_a.messages)
        peer_b = WsPeer(ws_url, "B", timeout)
        peers.append(peer_b)
        peer_b.send(
            {
                "Join": {
                    "name": handle_b,
                    "region": "LowerThird",
                    "disposition": "Compassionate",
                    "account_id": None,
                    "auth_key_hex": None,
                    "appearance": None,
                }
            }
        )
        _, welcome_b_msg = peer_b.wait(
            "Welcome for B", lambda m: m["tag"] == "Welcome", timeout
        )
        welcome_b = welcome_b_msg["payload"]
        character_b = welcome_b.get("character") if isinstance(welcome_b, dict) else None
        report.require(
            f"WS B ({handle_b}): Join accepted with its own character id",
            isinstance(welcome_b, dict)
            and isinstance(character_b, dict)
            and (seed is None or welcome_b.get("seed") == seed)
            and character_b.get("name") == handle_b
            and isinstance(character_b.get("id"), str)
            and bool(character_b.get("id"))
            and character_b["id"] != welcome_a_id
            and isinstance(character_b.get("pos"), dict),
            f"id={character_b.get('id') if isinstance(character_b, dict) else '?'} "
            f"pos={character_b.get('pos') if isinstance(character_b, dict) else '?'}",
        )
        pos_b_initial = character_b["pos"]
        yaw_b_initial = character_b.get("yaw", 0.0)
        welcome_b_id = character_b["id"]

        # A must see B in a tick and in B's join SystemLog.
        _, tick_ab_a_msg = peer_a.wait(
            "WorldTick on A listing both A and B",
            lambda m: m["tag"] == "WorldTick"
            and player_named(m["payload"], handle_a) is not None
            and player_named(m["payload"], handle_b) is not None,
            timeout,
            since=base_a_before_b,
        )
        peer_a.wait(
            f"SystemLog on A announcing {handle_b}",
            lambda m: m["tag"] == "SystemLog"
            and isinstance(m["payload"], dict)
            and handle_b in str(m["payload"].get("message", ""))
            and "entered the shard" in str(m["payload"].get("message", "")),
            timeout,
            since=base_a_before_b,
        )
        a_sees_b = player_named(tick_ab_a_msg["payload"], handle_b)
        b_pos_ok, b_pos_detail = position_close(a_sees_b.get("pos"), pos_b_initial)
        report.check(
            "WS A: sees B join via WorldTick.players and SystemLog",
            b_pos_ok and a_sees_b.get("id") == welcome_b_id,
            f"B in A's tick: id={a_sees_b.get('id')} pos={a_sees_b.get('pos')} ({b_pos_detail})",
        )

        # B must see both A and B, and the join SystemLogs.
        _, tick_ab_b_msg = peer_b.wait(
            "WorldTick on B listing both A and B",
            lambda m: m["tag"] == "WorldTick"
            and player_named(m["payload"], handle_a) is not None
            and player_named(m["payload"], handle_b) is not None,
            timeout,
        )
        b_sees_a = player_named(tick_ab_b_msg["payload"], handle_a)
        a_pos_ok, a_pos_detail = position_close(b_sees_a.get("pos"), pos_a_initial)
        report.check(
            "WS B: sees A in WorldTick.players at A's Welcome position (players see each other)",
            a_pos_ok and b_sees_a.get("id") == welcome_a_id,
            f"A in B's tick: id={b_sees_a.get('id')} pos={b_sees_a.get('pos')} ({a_pos_detail})",
        )
        # Only B's own join log is guaranteed: A's join was broadcast before B connected.
        peer_b.wait(
            f"SystemLog on B announcing {handle_b}",
            lambda m: m["tag"] == "SystemLog"
            and isinstance(m["payload"], dict)
            and handle_b in str(m["payload"].get("message", ""))
            and "entered the shard" in str(m["payload"].get("message", "")),
            timeout,
        )
        report.check(
            "WS B: receives the SystemLog announcing its own join",
            True,
            f"log contains {handle_b} 'entered the shard'",
        )

        # ---- health reflects both clients ---------------------------------
        if state.get("health_initial") is not None:
            health_joined = _poll_health(
                api,
                lambda h: is_int(h.get("online_players")) and h["online_players"] >= 2,
                timeout=2.0,
            )
            report.check(
                "/health online_players reflects the two connected WS clients (>= 2)",
                isinstance(health_joined, dict)
                and is_int(health_joined.get("online_players"))
                and health_joined["online_players"] >= 2,
                f"online_players={health_joined.get('online_players') if isinstance(health_joined, dict) else '?'}",
            )

        # ---- Move A; both clients must see it on a later tick ------------
        target_a = {
            "face": pos_a_initial["face"],
            "x": round(float(pos_a_initial["x"]) + 6.5, 3),
            "y": pos_a_initial["y"],
            "z": round(float(pos_a_initial["z"]) - 4.25, 3),
        }
        yaw_a_new = round(float(yaw_a_initial) + 1.25, 4)
        base_a = len(peer_a.messages)
        base_b = len(peer_b.messages)
        sent_at = time.monotonic()
        peer_a.send({"Move": {"pos": target_a, "yaw": yaw_a_new}})
        _, tick_move_a = peer_a.wait(
            "later WorldTick on A reflecting A's Move",
            lambda m: _tick_has_player_at(m, handle_a, target_a, yaw_a_new),
            timeout,
            since=base_a,
        )
        latency_a = tick_move_a["at"] - sent_at
        player_after_a = player_named(tick_move_a["payload"], handle_a)
        pos_ok, pos_detail = position_close(player_after_a.get("pos"), target_a)
        report.check(
            "A's Move is reflected in a later WorldTick on A (position + yaw)",
            pos_ok and yaw_close(player_after_a.get("yaw"), yaw_a_new),
            f"sent pos={target_a} yaw={yaw_a_new}; tick pos={player_after_a.get('pos')} "
            f"yaw={player_after_a.get('yaw')}; latency={latency_a * 1000:.0f} ms",
        )
        _, tick_move_b = peer_b.wait(
            "later WorldTick on B reflecting A's Move",
            lambda m: _tick_has_player_at(m, handle_a, target_a, yaw_a_new),
            timeout,
            since=base_b,
        )
        report.check(
            "A's Move is broadcast to B: B's later tick shows A at the new position + yaw",
            True,
            f"tick arrived after {((tick_move_b['at'] - sent_at) * 1000):.0f} ms",
        )

        # ---- Move B; both clients must see it on a later tick ------------
        target_b = {
            "face": pos_b_initial["face"],
            "x": round(float(pos_b_initial["x"]) - 5.25, 3),
            "y": pos_b_initial["y"],
            "z": round(float(pos_b_initial["z"]) + 3.5, 3),
        }
        yaw_b_new = round(float(yaw_b_initial) + 1.111, 4)
        base_a = len(peer_a.messages)
        base_b = len(peer_b.messages)
        sent_at = time.monotonic()
        peer_b.send({"Move": {"pos": target_b, "yaw": yaw_b_new}})
        _, tick_move_b_own = peer_b.wait(
            "later WorldTick on B reflecting B's Move",
            lambda m: _tick_has_player_at(m, handle_b, target_b, yaw_b_new),
            timeout,
            since=base_b,
        )
        latency_b = tick_move_b_own["at"] - sent_at
        player_after_b = player_named(tick_move_b_own["payload"], handle_b)
        pos_ok, pos_detail = position_close(player_after_b.get("pos"), target_b)
        report.check(
            "B's Move is reflected in a later WorldTick on B (position + yaw)",
            pos_ok and yaw_close(player_after_b.get("yaw"), yaw_b_new),
            f"sent pos={target_b} yaw={yaw_b_new}; tick pos={player_after_b.get('pos')} "
            f"yaw={player_after_b.get('yaw')}; latency={latency_b * 1000:.0f} ms",
        )
        _, tick_move_b_seen_a = peer_a.wait(
            "later WorldTick on A reflecting B's Move",
            lambda m: _tick_has_player_at(m, handle_b, target_b, yaw_b_new),
            timeout,
            since=base_a,
        )
        report.check(
            "B's Move is broadcast to A: A's later tick shows B at the new position + yaw",
            True,
            f"tick arrived after {((tick_move_b_seen_a['at'] - sent_at) * 1000):.0f} ms",
        )

        # ---- tick cadence / message hygiene ------------------------------
        ticks = [m for m in peer_a.messages if m["tag"] == "WorldTick"]
        tick_count = len(ticks)
        hz = 0.0
        if tick_count >= 2:
            span = ticks[-1]["at"] - ticks[0]["at"]
            hz = (tick_count - 1) / span if span > 0 else 0.0
        report.check(
            "WorldTick cadence is live and consistent with the 10 Hz contract (>= 5 ticks, 2-25 Hz observed)",
            tick_count >= 5 and 2.0 <= hz <= 25.0,
            f"{tick_count} ticks observed over {((ticks[-1]['at'] - ticks[0]['at']) if tick_count >= 2 else 0):.2f} s "
            f"= {hz:.2f} Hz (server advertises tick_hz={state.get('bootstrap', {}).get('tick_hz', '?')})",
        )
        tags = sorted({m["tag"] for peer in (peer_a, peer_b) for m in peer.messages})
        errors = [
            m
            for peer in (peer_a, peer_b)
            for m in peer.messages
            if m["tag"] == "Error"
        ]
        report.check(
            "no Error frames received; required tags Welcome, WorldTick, SystemLog all observed",
            not errors and {"Welcome", "WorldTick", "SystemLog"} <= set(tags),
            f"tags={tags}"
            + (f" errors={[m['payload'] for m in errors[:3]]}" if errors else ""),
        )
        unknown_tags = sorted(set(tags) - KNOWN_SERVER_TAGS)
        if unknown_tags:
            report.warn("unexpected ServerMsg tags observed", f"{unknown_tags}")

        state["ws"] = {
            "handles": [handle_a, handle_b],
            "ids": [welcome_a_id, welcome_b_id],
            "welcome_a_pos": pos_a_initial,
            "welcome_b_pos": pos_b_initial,
            "move_a": {"pos": target_a, "yaw": yaw_a_new},
            "move_b": {"pos": target_b, "yaw": yaw_b_new},
            "latency_ms": [round(latency_a * 1000, 1), round(latency_b * 1000, 1)],
            "tick_count": tick_count,
            "observed_hz": round(hz, 2),
            "tags": tags,
        }
    finally:
        for peer in peers:
            peer.close()

    # ---- after closing: online count returns to baseline (dedicated server) ----
    if initial_online == 0 and state.get("health_initial") is not None:
        health_after = _poll_health(
            api,
            lambda h: h.get("online_players") == 0,
            timeout=3.0,
        )
        report.check(
            "/health online_players returns to 0 after both WS clients disconnect",
            isinstance(health_after, dict) and health_after.get("online_players") == 0,
            f"online_players={health_after.get('online_players') if isinstance(health_after, dict) else '?'}",
        )


def parse_glb(path: Path) -> dict:
    """Read and lightly validate a binary glTF 2.0 container for one asset."""
    raw = path.read_bytes()
    result = {"ok": False, "errors": [], "bytes": len(raw)}
    if len(raw) < 20:
        result["errors"].append("file too short for GLB")
        return result
    magic, version, declared_length = struct.unpack("<4sII", raw[:12])
    if magic != b"glTF":
        result["errors"].append(f"bad magic {magic!r}")
    if version != 2:
        result["errors"].append(f"glTF container version {version} (want 2)")
    if declared_length != len(raw):
        result["errors"].append(f"declared length {declared_length} != file bytes {len(raw)}")
    chunk_length, chunk_type = struct.unpack("<II", raw[12:20])
    json_type = 0x4E4F534A  # 'JSON'
    if chunk_type != json_type:
        result["errors"].append("first GLB chunk is not JSON")
        return result
    if 20 + chunk_length > len(raw):
        result["errors"].append("JSON chunk length exceeds file size")
        return result
    try:
        gltf = json.loads(raw[20 : 20 + chunk_length].decode("utf-8"))
    except Exception as exc:
        result["errors"].append(f"JSON chunk parse failed: {exc}")
        return result
    result["asset_version"] = (gltf.get("asset") or {}).get("version")
    result["meshes"] = len(gltf.get("meshes") or [])
    result["images"] = len(gltf.get("images") or [])
    result["textures"] = len(gltf.get("textures") or [])
    result["nodes"] = len(gltf.get("nodes") or [])
    if result["asset_version"] != "2.0":
        result["errors"].append(f"asset.version={result['asset_version']!r} (want '2.0')")
    if result["meshes"] < 1:
        result["errors"].append("no meshes in GLB")
    if result["images"] != 0 or result["textures"] != 0:
        result["errors"].append(
            f"expected no embedded images/textures, got images={result['images']} textures={result['textures']}"
        )
    result["ok"] = not result["errors"]
    return result


def image_stats(path: Path) -> dict:
    """Return width/height and, when Pillow is present, simple non-black smoke stats."""
    raw = path.read_bytes()
    stats: dict = {"bytes": len(raw)}
    if raw[:8] == b"\x89PNG\r\n\x1a\n" and len(raw) >= 24:
        width, height = struct.unpack(">II", raw[16:24])
        stats.update({"png": True, "width": width, "height": height})
    else:
        stats.update({"png": False, "width": 0, "height": 0})
    if Image is not None and stats.get("png"):
        with Image.open(path) as image:
            rgb = image.convert("RGB")
            gray = rgb.convert("L")
            stat = ImageStat.Stat(gray)
            small = rgb.resize((160, 90))
            colors = small.getcolors(maxcolors=160 * 90)
            stats.update(
                {
                    "mode": image.mode,
                    "mean_luma": round(float(stat.mean[0]), 2),
                    "std_luma": round(float(stat.stddev[0]), 2),
                    "distinct_colors_160x90": len(colors) if colors else 0,
                }
            )
    return stats


def verify_artifacts(report: Report, state: dict, args) -> None:
    report.section("Artifact checks (RecloySo manifest / layout / GLB files / screenshots)")
    repo_root = Path(args.repo_root).resolve()
    pack_dir = repo_root / "godot" / "assets" / "models" / "buildings" / "recloyso"
    manifest_path = pack_dir / "manifest.json"
    report.require(
        "RecloySo manifest.json exists",
        manifest_path.is_file(),
        str(manifest_path),
    )
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except Exception as exc:
        report.require("RecloySo manifest.json parses as JSON", False, str(exc))
    assets = manifest.get("assets")
    report.require(
        "manifest has an assets array",
        isinstance(assets, list) and len(assets) > 0,
        f"type={type(assets).__name__} count={len(assets) if isinstance(assets, list) else '?'}",
    )
    ids = [asset.get("id") if isinstance(asset, dict) else None for asset in assets]
    report.require(
        "manifest ids are unique non-empty strings",
        all(isinstance(asset_id, str) and asset_id for asset_id in ids)
        and len(set(ids)) == len(ids),
        f"{len(ids)} ids, {len(set(ids))} unique",
    )
    asset_index = {asset["id"]: asset for asset in assets}
    sum_tris = sum(
        int(asset.get("triangles", 0))
        for asset in assets
        if isinstance(asset.get("triangles"), int)
    )
    report.check(
        f"manifest asset_count = {EXPECTED_ASSET_COUNT}, triangle_total = {EXPECTED_TRIANGLES} = sum(assets.triangles)",
        len(assets) == EXPECTED_ASSET_COUNT
        and manifest.get("asset_count") == len(assets)
        and manifest.get("triangle_total") == sum_tris == EXPECTED_TRIANGLES,
        f"assets={len(assets)} asset_count={manifest.get('asset_count')} "
        f"triangle_total={manifest.get('triangle_total')} sum={sum_tris}",
    )

    # ---- per-asset fields and GLB files ---------------------------------
    asset_problems: list[str] = []
    glb_files: list[Path] = []
    for asset in assets:
        asset_id = asset.get("id")
        required = ("id", "name", "file", "category", "triangles", "bounds")
        if any(key not in asset for key in required):
            asset_problems.append(f"{asset_id}: missing fields")
            continue
        if not isinstance(asset.get("triangles"), int) or asset["triangles"] <= 0:
            asset_problems.append(f"{asset_id}: invalid triangles")
        bounds = asset.get("bounds")
        if not (
            isinstance(bounds, dict)
            and is_vec3(bounds.get("size"))
            and is_vec3(bounds.get("min"))
            and is_vec3(bounds.get("max"))
        ):
            asset_problems.append(f"{asset_id}: invalid bounds")
        else:
            for axis in range(3):
                if bounds["min"][axis] > bounds["max"][axis] + 1e-6:
                    asset_problems.append(f"{asset_id}: min>max on axis {axis}")
                if abs(bounds["size"][axis] - (bounds["max"][axis] - bounds["min"][axis])) > 0.02:
                    asset_problems.append(f"{asset_id}: size != max-min on axis {axis}")
        file_name = asset.get("file")
        if not isinstance(file_name, str) or not file_name or ".." in Path(file_name).parts:
            asset_problems.append(f"{asset_id}: invalid file name {file_name!r}")
            continue
        glb_path = pack_dir / file_name
        if not glb_path.is_file():
            asset_problems.append(f"{asset_id}: missing GLB {glb_path}")
            continue
        glb_files.append(glb_path)
        raw = glb_path.read_bytes()
        if "glb_bytes" in asset and asset["glb_bytes"] != len(raw):
            asset_problems.append(
                f"{asset_id}: glb_bytes={asset['glb_bytes']} but file is {len(raw)} bytes"
            )
        if "glb_sha256" in asset:
            digest = hashlib.sha256(raw).hexdigest()
            if digest != asset["glb_sha256"]:
                asset_problems.append(f"{asset_id}: sha256 mismatch ({digest[:12]}...)")
        parsed = parse_glb(glb_path)
        if not parsed["ok"]:
            asset_problems.append(f"{asset_id}: GLB invalid: {parsed['errors']}")
        if asset.get("textures_embedded", 0) != 0:
            asset_problems.append(f"{asset_id}: manifest claims embedded textures")
    report.require(
        "every manifest asset has valid metadata, a referenced GLB, matching bytes/SHA-256, and a valid glTF 2.0 header (no embedded textures)",
        not asset_problems,
        "; ".join(asset_problems[:5]) if asset_problems else f"{len(glb_files)} GLBs verified",
    )
    on_disk_glbs = sorted(path.name for path in pack_dir.glob("*.glb"))
    manifest_glbs = sorted(asset["file"] for asset in assets)
    report.check(
        f"GLB files on disk match the manifest exactly ({EXPECTED_ASSET_COUNT} .glb files, no extras/missing)",
        on_disk_glbs == manifest_glbs and len(on_disk_glbs) == EXPECTED_ASSET_COUNT,
        f"on_disk={len(on_disk_glbs)} manifest={len(manifest_glbs)} "
        f"missing={sorted(set(manifest_glbs) - set(on_disk_glbs))} "
        f"extra={sorted(set(on_disk_glbs) - set(manifest_glbs))}",
    )
    report.info(
        f"manifest: {len(assets)} assets, {sum_tris} triangles, {sum(p.stat().st_size for p in glb_files) / (1024 * 1024):.2f} MiB GLB, "
        f"sha256/bytes/header checked for all {len(glb_files)}"
    )

    # ---- layout ----------------------------------------------------------
    layout_rel = manifest.get("layout") if isinstance(manifest.get("layout"), str) else "layouts/quarter.json"
    layout_path = pack_dir / layout_rel
    report.require("RecloySo layout file exists", layout_path.is_file(), str(layout_path))
    try:
        layout = json.loads(layout_path.read_text(encoding="utf-8"))
    except Exception as exc:
        report.require("RecloySo layout parses as JSON", False, str(exc))
    anchor = layout.get("anchor") if isinstance(layout.get("anchor"), dict) else {}
    placements = layout.get("placements") if isinstance(layout.get("placements"), list) else []
    report.require(
        "layout has anchor {face,x,z}, placements array, and view.recommended_spawn_yaw_deg",
        isinstance(anchor.get("face"), str)
        and is_number(anchor.get("x"))
        and is_number(anchor.get("z"))
        and len(placements) > 0
        and is_number((layout.get("view") or {}).get("recommended_spawn_yaw_deg")),
        f"anchor={anchor} placements={len(placements)} "
        f"yaw={(layout.get('view') or {}).get('recommended_spawn_yaw_deg')}",
    )
    report.check(
        f"layout has {EXPECTED_PLACEMENT_COUNT} placements",
        len(placements) == EXPECTED_PLACEMENT_COUNT,
        f"placements={len(placements)}",
    )

    placement_ids = [p.get("asset_id") for p in placements if isinstance(p, dict)]
    not_placed = layout.get("not_placed") if isinstance(layout.get("not_placed"), list) else []
    not_placed_ids = [p.get("asset_id") for p in not_placed if isinstance(p, dict)]
    placement_problems: list[str] = []
    for index, placement in enumerate(placements):
        if not isinstance(placement, dict):
            placement_problems.append(f"placement[{index}] is not an object")
            continue
        asset_id = placement.get("asset_id")
        if asset_id not in asset_index:
            placement_problems.append(f"placement[{index}] unknown asset_id {asset_id!r}")
            continue
        if not is_number(placement.get("x")) or not is_number(placement.get("z")):
            placement_problems.append(f"{asset_id}: x/z not numeric")
        if not is_number(placement.get("yaw_deg")):
            placement_problems.append(f"{asset_id}: yaw_deg not numeric")
        if not is_number(placement.get("scale")) or abs(float(placement["scale"]) - 1.0) > 1e-6:
            placement_problems.append(f"{asset_id}: scale={placement.get('scale')!r} (want 1.0)")
        face_override = placement.get("face", anchor.get("face"))
        if face_override not in EXPECTED_FACES:
            placement_problems.append(f"{asset_id}: invalid face {face_override!r}")
    report.require(
        "every placement references a manifest asset with valid x/z/yaw_deg/scale=1.0 and face",
        not placement_problems and all(isinstance(pid, str) for pid in placement_ids),
        "; ".join(placement_problems[:6]) if placement_problems else f"{len(placements)} placements valid",
    )
    report.check(
        "no duplicate placements; every asset is placed or explicitly catalog-only (kuppel-dome)",
        len(set(placement_ids)) == len(placement_ids)
        and set(placement_ids).isdisjoint(set(not_placed_ids))
        and set(placement_ids) | set(not_placed_ids) == set(asset_index)
        and "kuppel-dome" in not_placed_ids
        and "kuppel-dome" not in placement_ids,
        f"placed={len(set(placement_ids))} not_placed={not_placed_ids} "
        f"unaccounted={sorted(set(asset_index) - set(placement_ids) - set(not_placed_ids))}",
    )
    report.info(
        f"layout: {layout.get('name')!r} anchor={anchor.get('face')}({anchor.get('x')},{anchor.get('z')}) "
        f"placements={len(placements)} not_placed={not_placed_ids}"
    )

    # ---- positions within streamed terrain radius -----------------------
    radius_m = float(args.chunk_radius) * EXPECTED_CHUNK_WORLD_SIZE
    anchor_x = float(anchor["x"])
    anchor_z = float(anchor["z"])
    anchor_distances = [
        math.hypot(float(p["x"]) - anchor_x, float(p["z"]) - anchor_z)
        for p in placements
        if isinstance(p, dict) and is_number(p.get("x")) and is_number(p.get("z"))
    ]
    max_anchor_dist = max(anchor_distances) if anchor_distances else float("inf")
    report.check(
        f"all placements lie within the streamed terrain radius around the anchor ({args.chunk_radius} chunks x 32 m = {radius_m:.0f} m)",
        len(anchor_distances) == len(placements) and max_anchor_dist <= radius_m,
        f"max_distance_from_anchor={max_anchor_dist:.2f} m (limit {radius_m:.0f} m)",
    )
    stream_center = None
    ws_state = state.get("ws") or {}
    if isinstance(ws_state.get("welcome_a_pos"), dict):
        stream_center = ws_state["welcome_a_pos"]
    if stream_center is not None:
        center_distances = [
            math.hypot(float(p["x"]) - float(stream_center["x"]), float(p["z"]) - float(stream_center["z"]))
            for p in placements
            if isinstance(p, dict) and is_number(p.get("x")) and is_number(p.get("z"))
        ]
        max_center_dist = max(center_distances)
        report.check(
            f"all placements lie within the streamed chunk radius of the rolled Welcome spawn A (-{args.chunk_radius}..+{args.chunk_radius} chunks = {radius_m:.0f} m)",
            len(center_distances) == len(placements) and max_center_dist <= radius_m,
            f"rolled_spawn=({stream_center['x']:.2f},{stream_center['z']:.2f}) "
            f"max_distance={max_center_dist:.2f} m (limit {radius_m:.0f} m)",
        )
    else:
        report.warn("rolled-spawn placement coverage skipped", "WS section did not supply Welcome character.pos")

    # ---- optional live terrain reference cross-check ---------------------
    bootstrap = state.get("bootstrap")
    if isinstance(bootstrap, dict) and isinstance(api := state.get("api"), Api):
        seed = bootstrap.get("world_seed")
        gateway_ref = str((layout.get("terrain") or {}).get("gateway", ""))
        match = re.search(r"world_seed\s+(\d+)", gateway_ref)
        reference_seed = int(match.group(1)) if match else DEFAULT_SEED
        if seed != reference_seed:
            report.warn(
                "layout terrain_y cross-check skipped",
                f"server world_seed={seed} != layout reference seed={reference_seed}",
            )
        else:
            terrain_diffs: list[tuple[str, float]] = []
            terrain_problems: list[str] = []
            for placement in placements:
                asset_id = placement["asset_id"]
                face = placement.get("face", anchor["face"])
                x = float(placement["x"])
                z = float(placement["z"])
                cx = math.floor(x / EXPECTED_CHUNK_WORLD_SIZE)
                cy = math.floor(z / EXPECTED_CHUNK_WORLD_SIZE)
                try:
                    terrain = api.ensure_chunk(face, cx, cy)["terrain"]
                except CheckFailure as exc:
                    terrain_problems.append(f"{asset_id}: {exc}")
                    continue
                sampled = bilinear_height(terrain, x, z)
                reference_y = placement.get("terrain_y")
                if not is_number(reference_y):
                    terrain_problems.append(f"{asset_id}: no numeric terrain_y")
                    continue
                diff = abs(sampled - float(reference_y))
                terrain_diffs.append((asset_id, diff))
                if diff > 0.05:
                    terrain_problems.append(
                        f"{asset_id}: live bilinear={sampled:.3f} vs layout terrain_y={reference_y} (diff {diff:.3f} m)"
                    )
            max_terrain_diff = max(d for _, d in terrain_diffs) if terrain_diffs else float("inf")
            report.check(
                f"layout reference terrain_y values match live gateway heights at all placements (seed {seed}, bilinear sample, tolerance 0.05 m)",
                not terrain_problems and len(terrain_diffs) == len(placements),
                (
                    f"max_abs_diff={max_terrain_diff:.4f} m across {len(terrain_diffs)} placements"
                    if not terrain_problems
                    else "; ".join(terrain_problems[:5])
                ),
            )
            anchor_height = (layout.get("terrain") or {}).get("anchor_height_m")
            lower = (bootstrap.get("spawn_points") or {}).get("LowerThird") or {}
            if is_number(anchor_height) and is_number(lower.get("y")):
                report.check(
                    "layout terrain.anchor_height_m equals bootstrap LowerThird spawn y",
                    abs(float(anchor_height) - float(lower["y"])) <= 1e-3,
                    f"layout={anchor_height} bootstrap={lower['y']}",
                )
    else:
        report.warn(
            "live layout terrain_y cross-check skipped",
            "HTTP bootstrap/chunk data unavailable in this run",
        )

    # ---- screenshots (optional / documented QA artifact) -----------------
    screenshot_dir = (
        Path(args.screenshot_dir).resolve()
        if args.screenshot_dir
        else repo_root / "docs" / "images"
    )
    shots = sorted(screenshot_dir.glob("godot-client*.png")) if screenshot_dir.is_dir() else []
    if not shots:
        if args.require_screenshot:
            report.require(
                f"at least one godot-client*.png QA screenshot exists in {screenshot_dir}",
                False,
                "none found",
            )
        else:
            report.info(f"screenshots: none found in {screenshot_dir} (use --require-screenshot to enforce)")
    else:
        shot_evidence = []
        for shot in shots:
            stats = image_stats(shot)
            shot_evidence.append({"path": str(shot.relative_to(repo_root)) if shot.is_relative_to(repo_root) else str(shot), **stats})
            if Image is not None and stats.get("png"):
                non_black = (
                    stats.get("mean_luma", 0.0) >= 8.0
                    and stats.get("std_luma", 0.0) >= 6.0
                    and stats.get("distinct_colors_160x90", 0) >= 40
                )
            else:
                non_black = stats.get("png") and stats.get("bytes", 0) >= 30_000
            report.check(
                f"screenshot {shot.name}: 1600x900-class PNG with non-black, varied content",
                bool(stats.get("png"))
                and stats.get("width", 0) >= 1280
                and stats.get("height", 0) >= 720
                and stats.get("bytes", 0) >= 30_000
                and non_black,
                f"{stats.get('width')}x{stats.get('height')}, {stats.get('bytes', 0) / 1024:.0f} KiB"
                + (
                    f", mean_luma={stats.get('mean_luma')}, std_luma={stats.get('std_luma')}, "
                    f"distinct_colors={stats.get('distinct_colors_160x90')}"
                    if stats.get("png") and "mean_luma" in stats
                    else ""
                ),
            )
        state["screenshots"] = shot_evidence
        if args.require_screenshot:
            report.check(
                f"at least one godot-client*.png QA screenshot exists in {screenshot_dir}",
                len(shots) >= 1,
                f"{len(shots)} file(s)",
            )


def derive_ws_url(http_url: str) -> str:
    parts = urllib.parse.urlsplit(http_url)
    if parts.scheme not in ("http", "https") or not parts.netloc:
        raise ValueError(f"--url must be an http(s) base URL, got {http_url!r}")
    scheme = "wss" if parts.scheme == "https" else "ws"
    path = parts.path.rstrip("/")
    if not path.endswith("/ws"):
        path = path + "/ws"
    return urllib.parse.urlunsplit((scheme, parts.netloc, path, "", ""))


def parse_args(argv=None):
    parser = argparse.ArgumentParser(
        description="Independent HTTP + WebSocket + artifact verifier for the Tetra Godot split.",
        formatter_class=argparse.ArgumentDefaultsHelpFormatter,
    )
    parser.add_argument(
        "--url",
        default="http://127.0.0.1:8080",
        help="HTTP base URL of a running tetra-server (gateway and /ws live on the same port)",
    )
    parser.add_argument(
        "--ws-url",
        default=None,
        help="WebSocket URL (default: derived from --url as ws://host:port/ws)",
    )
    parser.add_argument(
        "--repo-root",
        default=str(Path(__file__).resolve().parent.parent),
        help="repository root used for manifest/layout/GLB and screenshot artifact checks",
    )
    parser.add_argument("--timeout", type=float, default=12.0, help="HTTP/WS receive timeout in seconds")
    parser.add_argument(
        "--chunk-radius",
        type=int,
        default=5,
        help="client chunk radius used for the placement-in-terrain-radius check (chunks x 32 m)",
    )
    parser.add_argument("--skip-http", action="store_true", help="skip the HTTP contract section")
    parser.add_argument("--skip-ws", action="store_true", help="skip the live WebSocket section")
    parser.add_argument("--skip-artifacts", action="store_true", help="skip manifest/layout/GLB/screenshot checks")
    parser.add_argument(
        "--require-screenshot",
        action="store_true",
        help="fail if no docs/images/godot-client*.png QA screenshot is present",
    )
    parser.add_argument(
        "--screenshot-dir",
        default=None,
        help="directory scanned for godot-client*.png (default: <repo>/docs/images)",
    )
    parser.add_argument(
        "--handle-prefix",
        default=None,
        help="prefix for the two throw-away WS handles (default: random QaV-xxxxxx; +2 chars must be <= 28)",
    )
    parser.add_argument("--json-report", default=None, help="optional path to write the full results as JSON")
    return parser.parse_args(argv)


def main(argv=None) -> int:
    args = parse_args(argv)
    started_wall = datetime.now(timezone.utc)
    started = time.monotonic()
    report = Report()
    state: dict = {"api": None}

    try:
        ws_url = args.ws_url or derive_ws_url(args.url)
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2
    if args.chunk_radius < 1 or args.chunk_radius > 8:
        report.warn("--chunk-radius outside the client's documented 1..8 range", str(args.chunk_radius))

    print("Tetra Godot split verification")
    print(f"  time (UTC):   {started_wall.isoformat(timespec='seconds')}")
    print(f"  HTTP base:    {args.url}")
    print(f"  WS URL:       {ws_url}")
    print(f"  repo root:    {Path(args.repo_root).resolve()}")
    print(f"  chunk radius: {args.chunk_radius} chunks ({args.chunk_radius * 32} m)")
    print(f"  python:       {sys.version.split()[0]}")
    print(f"  websocket-client: {getattr(websocket, '__version__', 'MISSING')}")
    print(f"  Pillow:       {getattr(Image, '__version__', 'MISSING')}")

    api = Api(args.url, args.timeout)
    state["api"] = api

    if not args.skip_http:
        checks_before = len(report.checks)
        try:
            verify_http(api, report, state, args)
        except CheckFailure as exc:
            # Usually the failing check is already recorded; connection failures may raise
            # before any check is written, so make sure the section can never pass silently.
            if not any(not c["ok"] for c in report.checks[checks_before:]):
                report.check("HTTP section aborted", False, str(exc))
        except Exception as exc:  # unexpected bug / malformed payload
            report.check("HTTP section aborted", False, f"{type(exc).__name__}: {exc}")
    else:
        report.section("HTTP contract (skipped)")
        report.warn("HTTP section skipped", "--skip-http")

    if not args.skip_ws:
        checks_before = len(report.checks)
        try:
            verify_ws(api, report, state, args, ws_url)
        except CheckFailure as exc:
            if not any(not c["ok"] for c in report.checks[checks_before:]):
                report.check("WebSocket section aborted", False, str(exc))
        except Exception as exc:
            report.check("WebSocket section aborted", False, f"{type(exc).__name__}: {exc}")
    else:
        report.section("WebSocket contract (skipped)")
        report.warn("WebSocket section skipped", "--skip-ws")

    if not args.skip_artifacts:
        checks_before = len(report.checks)
        try:
            verify_artifacts(report, state, args)
        except CheckFailure as exc:
            if not any(not c["ok"] for c in report.checks[checks_before:]):
                report.check("Artifact section aborted", False, str(exc))
        except Exception as exc:
            report.check("Artifact section aborted", False, f"{type(exc).__name__}: {exc}")
    else:
        report.section("Artifact checks (skipped)")
        report.warn("Artifact section skipped", "--skip-artifacts")

    duration = time.monotonic() - started
    failed = report.failed
    passed = report.passed
    print()
    print("=" * 78)
    print(
        f"RESULT: {'PASS' if failed == 0 else 'FAIL'} -- {passed} checks passed, "
        f"{failed} failed, {len(report.warnings)} warning(s), {duration:.1f} s"
    )
    for check in report.checks:
        if not check["ok"]:
            print(f"  FAILED: [{check['section']}] {check['name']} -- {check['detail']}")
    if report.warnings:
        for warning in report.warnings:
            print(f"  WARN:   [{warning['section']}] {warning['name']} -- {warning['detail']}")
    print("=" * 78)

    if args.json_report:
        output = {
            "started_at": started_wall.isoformat(timespec="seconds"),
            "duration_s": round(duration, 2),
            "url": args.url,
            "ws_url": ws_url,
            "chunk_radius": args.chunk_radius,
            "result": "pass" if failed == 0 else "fail",
            "passed": passed,
            "failed": failed,
            "warnings": report.warnings,
            "checks": report.checks,
            "evidence": {
                "health_initial": state.get("health_initial"),
                "bootstrap_seed": state.get("bootstrap_seed"),
                "chunks": state.get("chunk_stats"),
                "spawn_height_diffs": state.get("spawn_diffs"),
                "ws": state.get("ws"),
                "screenshots": state.get("screenshots"),
            },
        }
        output_path = Path(args.json_report)
        output_path.parent.mkdir(parents=True, exist_ok=True)
        output_path.write_text(json.dumps(output, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"JSON report written to {output_path}")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
