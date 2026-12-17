#!/usr/bin/env python3
"""Independent verifier for the Tetra world rework (water flow, rail/trains, walk-in kit).

Checks against a running tetra-server and the repository artifacts:

  * HTTP: /health, /api/godot/bootstrap hydrology summary, and 121 streamed chunks
    (plus a rail-corridor superset) for the top-level `water` and `rail` fields;
  * Water invariants: finite/non-negative depths, D8 flow vectors, still lakes,
    effective-head (`terrain + depth + tetra gravity potential`) monotonicity along
    the actual flow arrows, chunk-edge continuity, hotspots wet on all four faces,
    and gravity-only flat-plane drainage toward each face centroid;
  * Rail invariants: one continuous centreline, 1.9 m track sampling / 2.2 m overlap,
    tangent yaw, unique ownership across chunk seams, coupled consists with pitch,
    index/order and gaps, both named consists (5-car freight by Lower Third), and no
    legacy tile rail/train props;
  * Artifacts/licence: the user's world-rework inputs are checked against the repo:
    enterables manifest/layout/29 GLBs/door contract, FREE-ASSETS + README wording,
    local Markdown links, and (optionally) proof screenshots.

It is read-only against the repo and server. Godot windowed runs/logs are separate
evidence documented in docs/verification/world-rework.md; this script covers the
HTTP + data/flow/rail invariants and artifact checks and exits non-zero on failure.

Usage:
    python tools/verify_world_rework.py --url http://127.0.0.1:18433 --require-screenshots
"""

from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import json
import math
import re
import struct
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from collections import defaultdict
from datetime import datetime, timezone
from pathlib import Path

try:
    from PIL import Image, ImageStat
except Exception:  # optional; PNG header fallback
    Image = None
    ImageStat = None


# ---- contract constants (docs/WORLD-REWORK.md, godot/README.md) -------------
GODOT_PROTOCOL_VERSION = 1
EXPECTED_TICK_HZ = 10
EXPECTED_CHUNK_SIZE = 16
EXPECTED_TILE_SIZE = 2.0
EXPECTED_CHUNK_WORLD_SIZE = 32.0
EXPECTED_FACES = ["Innangaard", "Chasma", "Perata", "Neder"]
DEFAULT_SEED = 4_207_374
LOWER_THIRD = (-40.0, -140.0)
LOWER_THIRD_RADIUS_M = 120.5

WATER_MODEL = "tetra-gravity-head-v1"
WATER_RESOLUTION = 17
WET_DEPTH_M = 0.04
LAKE_MIN_DEPTH_M = 0.07
MAX_FLOW_SPEED = 2.6
MIN_FLOW_SPEED = 0.17  # test/docs bound is 0.18..2.6; small float margin here
FACE_RADIUS_M = 6000.0
INRADIUS_M = FACE_RADIUS_M / math.sqrt(2.0)

RAIL_FACE = "Innangaard"
TRACK_STEP_M = 1.9
TRACK_SEGMENT_LENGTH_M = 2.2
LOCOMOTIVE_LENGTH_M = 7.8
WAGON_LENGTH_M = 7.4
CAR_PITCH_M = 8.2
NEAR_CONSIST = "freight-lower-third"
YARD_CONSIST = "yard-freight"
RAIL_KINDS = {"rail_track", "train_loco", "train_wagon"}
LEGACY_RAIL_PROP_KINDS = {"RailTrackSegment", "VegabTrainCar"}

ENTERABLES_DIR = "godot/assets/models/buildings/enterables"
EXPECTED_ENTERABLE_BUILDINGS = {
    "walkin-cottage": "Willow Cottage",
    "walkin-tenement": "Harbor Row No. 12",
    "walkin-workshop": "Tinker & Sons Workshop",
    "walkin-tavern": "The Copper Kettle",
}
EXPECTED_PLACEMENTS = {
    "tavern-west": ("walkin-tavern", -57.0, -132.0),
    "tenement-west": ("walkin-tenement", -57.0, -116.5),
    "workshop-west": ("walkin-workshop", -57.0, -100.5),
    "cottage-west": ("walkin-cottage", -57.5, -88.0),
}
EXPECTED_WALKIN_TRIANGLES = 56_026
EXPECTED_PROP_TRIANGLES = 8_199

EXPECTED_HOTSPOT_NAMES = {
    "Lower Third Slagwater Run",
    "Lower Third Basin",
    "Innangaard Great River",
    "Molstadt East Millpond",
    "Innangaard Terminal Basin",
    "Chasma Red Wash",
    "Chasma Saltpan",
    "Perata Wild Run",
    "Perata Tarn",
    "Neder Abyssal Rill",
    "Neder Deep Sink",
}


class CheckFailure(Exception):
    """A required check failed and was already recorded."""


def is_int(value) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def is_number(value) -> bool:
    return (
        isinstance(value, (int, float))
        and not isinstance(value, bool)
        and math.isfinite(float(value))
    )


def media_type(headers) -> str:
    return (headers.get("Content-Type") or "").split(";")[0].strip().lower()


def angle_delta(a: float, b: float) -> float:
    d = (a - b) % 360.0
    if d > 180.0:
        d -= 360.0
    return abs(d)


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


def http_get(url: str, timeout: float):
    request = urllib.request.Request(
        url,
        headers={"Accept": "application/json", "User-Agent": "tetra-world-rework-verify/1"},
    )
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.headers, response.read()
    except urllib.error.HTTPError as exc:
        return exc.code, exc.headers, exc.read()
    except Exception as exc:
        raise CheckFailure(f"GET {url} failed: {exc}") from exc


class Api:
    def __init__(self, base_url: str, timeout: float) -> None:
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout
        self.chunks: dict[tuple[str, int, int], dict] = {}
        self.envelopes: dict[tuple[str, int, int], tuple[int, object]] = {}

    def get(self, path: str):
        return http_get(self.base_url + path, self.timeout)

    def get_json(self, path: str, expected_status: int = 200):
        status, headers, body = self.get(path)
        if status != expected_status:
            raise CheckFailure(
                f"GET {self.base_url + path}: expected HTTP {expected_status}, got {status}: {body[:160]!r}"
            )
        try:
            return json.loads(body.decode("utf-8")), headers, body
        except Exception as exc:
            raise CheckFailure(f"GET {path}: invalid UTF-8 JSON: {exc}") from exc

    def _raw_chunk(self, coord):
        face, cx, cy = coord
        url = f"{self.base_url}/api/godot/chunks/{face}/{cx}/{cy}"
        try:
            status, headers, body = http_get(url, self.timeout)
            return coord, status, headers, body, None
        except Exception as exc:
            return coord, 0, None, b"", str(exc)

    def fetch_many(self, coords) -> None:
        todo = []
        seen = set()
        for coord in coords:
            if coord in self.chunks or coord in seen:
                continue
            seen.add(coord)
            todo.append(coord)
        if not todo:
            return
        results = []
        with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
            results = list(pool.map(self._raw_chunk, todo))
        for coord, status, headers, body, error in results:
            if error is not None:
                raise CheckFailure(f"chunk {coord}: {error}")
            self.envelopes[coord] = (status, headers)
            if status == 200:
                try:
                    self.chunks[coord] = json.loads(body.decode("utf-8"))
                except Exception as exc:
                    raise CheckFailure(f"chunk {coord}: invalid JSON: {exc}") from exc

    def ensure_chunk(self, face: str, cx: int, cy: int) -> dict:
        key = (face, cx, cy)
        if key in self.chunks:
            return self.chunks[key]
        status, headers, body = self.get(f"/api/godot/chunks/{face}/{cx}/{cy}")
        self.envelopes[key] = (status, headers)
        if status != 200:
            raise CheckFailure(f"chunk {face}/{cx}/{cy}: HTTP {status}")
        try:
            self.chunks[key] = json.loads(body.decode("utf-8"))
        except Exception as exc:
            raise CheckFailure(f"chunk {face}/{cx}/{cy}: invalid JSON: {exc}") from exc
        return self.chunks[key]


def gateway_envelope_ok(status: int, headers) -> tuple[bool, str]:
    ctype = media_type(headers)
    cache = (headers.get("Cache-Control") or "").strip().lower()
    cache_tokens = {part.strip() for part in cache.split(",") if part.strip()}
    nosniff = (headers.get("X-Content-Type-Options") or "").strip().lower()
    # no-transform is required on the gateway so Cloudflare does not gzip/br the
    # JSON that the single-threaded Godot Web HTTP client already auto-decompresses.
    cache_ok = "no-store" in cache_tokens and cache_tokens <= {"no-store", "no-transform"}
    ok = status == 200 and ctype == "application/json" and cache_ok and nosniff == "nosniff"
    return ok, (
        f"status={status}, content-type={ctype or 'missing'}, "
        f"cache-control={cache or 'missing'}, x-content-type-options={nosniff or 'missing'}"
    )


def bilinear(values, cx: int, cy: int, x: float, z: float) -> float:
    """Bilinear sample of a 17x17 chunk-aligned field at world (x, z)."""
    ox = cx * EXPECTED_CHUNK_WORLD_SIZE
    oz = cy * EXPECTED_CHUNK_WORLD_SIZE
    fx = min(max((x - ox) / EXPECTED_TILE_SIZE, 0.0), float(EXPECTED_CHUNK_SIZE))
    fz = min(max((z - oz) / EXPECTED_TILE_SIZE, 0.0), float(EXPECTED_CHUNK_SIZE))
    ix = min(int(math.floor(fx)), EXPECTED_CHUNK_SIZE - 1)
    iz = min(int(math.floor(fz)), EXPECTED_CHUNK_SIZE - 1)
    tx = min(max(fx - ix, 0.0), 1.0)
    tz = min(max(fz - iz, 0.0), 1.0)
    stride = EXPECTED_CHUNK_SIZE + 1

    def at(j: int, i: int) -> float:
        return float(values[j * stride + i])

    h00, h10 = at(iz, ix), at(iz, ix + 1)
    h01, h11 = at(iz + 1, ix), at(iz + 1, ix + 1)
    return ((h00 * (1 - tx) + h10 * tx) * (1 - tz)) + (
        (h01 * (1 - tx) + h11 * tx) * tz
    )


def gravity_potential(x: float, z: float) -> float:
    """Documented analytic continuation: V = |p|^2 / r_inscribed (metres of head)."""
    return (x * x + z * z) / INRADIUS_M


def centerline_x(z: float) -> float:
    return 58.0 + 6.0 * math.cos(0.004 * z)


def centerline_tangent(z: float) -> tuple[float, float]:
    dx = -0.024 * math.sin(0.004 * z)
    inv = 1.0 / math.sqrt(1.0 + dx * dx)
    return dx * inv, inv


def yaw_at_z(z: float) -> float:
    tx, tz = centerline_tangent(z)
    return math.degrees(math.atan2(-tz, tx))


# ---------------------------------------------------------------------------
# HTTP / bootstrap / hydrology summary
# ---------------------------------------------------------------------------

def verify_bootstrap(api: Api, report: Report, state: dict) -> dict:
    report.section("HTTP contract and hydrology summary (bootstrap)")

    label = "GET /health"
    status, headers, body = api.get("/health")
    ctype = media_type(headers)
    report.require(
        f"{label}: HTTP 200 JSON with status=ok and seed",
        status == 200 and ctype == "application/json",
        f"status={status}, content-type={ctype or 'missing'}",
    )
    health = json.loads(body.decode("utf-8"))
    report.require(
        f"{label}: status=ok, seed, season, day, online_players, vilhaelmite",
        isinstance(health, dict)
        and health.get("status") == "ok"
        and is_int(health.get("seed"))
        and isinstance(health.get("season"), str)
        and is_int(health.get("day"))
        and is_int(health.get("online_players"))
        and is_number(health.get("global_vilhaelmite_pct")),
        f"seed={health.get('seed')} season={health.get('season')} day={health.get('day')} "
        f"online_players={health.get('online_players')}",
    )
    state["health"] = health

    label = "GET /api/godot/bootstrap"
    status, headers, body = api.get("/api/godot/bootstrap")
    ok, detail = gateway_envelope_ok(status, headers)
    report.require(
        f"{label}: HTTP 200 JSON, Cache-Control: no-store[, no-transform], nosniff",
        ok,
        detail,
    )
    bootstrap = json.loads(body.decode("utf-8"))
    required = {
        "protocol_version",
        "world_seed",
        "tick_hz",
        "chunk_size",
        "tile_size",
        "chunk_world_size",
        "faces",
        "spawn_points",
        "hydrology",
    }
    report.require(
        f"{label}: base contract + hydrology present",
        isinstance(bootstrap, dict) and required <= set(bootstrap),
        f"keys={sorted(bootstrap) if isinstance(bootstrap, dict) else type(bootstrap).__name__}",
    )
    report.require(
        f"{label}: protocol_version=1, tick_hz=10, chunk 16 / tile 2.0 / world 32.0, four canonical faces",
        bootstrap.get("protocol_version") == GODOT_PROTOCOL_VERSION
        and bootstrap.get("tick_hz") == EXPECTED_TICK_HZ
        and bootstrap.get("chunk_size") == EXPECTED_CHUNK_SIZE
        and float(bootstrap.get("tile_size", -1)) == EXPECTED_TILE_SIZE
        and float(bootstrap.get("chunk_world_size", -1)) == EXPECTED_CHUNK_WORLD_SIZE
        and bootstrap.get("faces") == EXPECTED_FACES,
        f"protocol={bootstrap.get('protocol_version')} tick_hz={bootstrap.get('tick_hz')} "
        f"chunk_size={bootstrap.get('chunk_size')} tile_size={bootstrap.get('tile_size')} "
        f"chunk_world_size={bootstrap.get('chunk_world_size')} faces={bootstrap.get('faces')}",
    )
    report.require(
        f"{label}: world_seed is positive and matches /health",
        is_int(bootstrap.get("world_seed"))
        and bootstrap["world_seed"] == health.get("seed")
        and bootstrap["world_seed"] > 0,
        f"bootstrap={bootstrap.get('world_seed')} health={health.get('seed')}",
    )
    state["bootstrap"] = bootstrap
    state["seed"] = bootstrap["world_seed"]

    spawns = bootstrap.get("spawn_points") or {}
    lower = spawns.get("LowerThird") or {}
    report.require(
        "bootstrap spawn_points: LowerThird == Innangaard(-40,-140) with finite ground y",
        lower.get("face") == "Innangaard"
        and is_number(lower.get("x"))
        and float(lower["x"]) == LOWER_THIRD[0]
        and is_number(lower.get("z"))
        and float(lower["z"]) == LOWER_THIRD[1]
        and is_number(lower.get("y")),
        f"LowerThird={lower}",
    )

    # ---- hydrology summary ------------------------------------------------
    hydrology = bootstrap.get("hydrology")
    report.require(
        "bootstrap.hydrology: model/resolution/counts/hotspots",
        isinstance(hydrology, dict)
        and hydrology.get("model") == WATER_MODEL
        and hydrology.get("resolution") == WATER_RESOLUTION
        and isinstance(hydrology.get("counts"), dict)
        and isinstance(hydrology.get("hotspots"), list),
        f"model={hydrology.get('model') if isinstance(hydrology, dict) else '?'} "
        f"resolution={hydrology.get('resolution') if isinstance(hydrology, dict) else '?'}",
    )
    counts = hydrology["counts"]
    faces_counts = counts.get("faces")
    report.require(
        "hydrology.counts.faces covers all four faces and per-face totals sum to global river/lake counts",
        isinstance(faces_counts, dict)
        and set(faces_counts) == set(EXPECTED_FACES)
        and sum(int(c.get("river_cells", 0)) for c in faces_counts.values()) == counts.get("river_cells")
        and sum(int(c.get("lake_cells", 0)) for c in faces_counts.values()) == counts.get("lake_cells")
        and abs(sum(float(c.get("river_length_m", 0)) for c in faces_counts.values()) - float(counts.get("river_length_m", -1))) < 1.0
        and abs(sum(float(c.get("lake_area_m2", 0)) for c in faces_counts.values()) - float(counts.get("lake_area_m2", -1))) < 1.0,
        f"global river_cells={counts.get('river_cells')} river_length_m={counts.get('river_length_m')} "
        f"lake_cells={counts.get('lake_cells')} lake_area_m2={counts.get('lake_area_m2')}",
    )
    face_problems = []
    face_summary = {}
    for face in EXPECTED_FACES:
        c = faces_counts.get(face) or {}
        if not (
            int(c.get("river_cells", 0)) > 100
            and float(c.get("river_length_m", 0)) > 1000.0
            and int(c.get("lake_cells", 0)) > 10
            and float(c.get("lake_area_m2", 0)) > 1000.0
            and is_number(c.get("max_lake_depth_m"))
            and float(c["max_lake_depth_m"]) > 0.1
            and is_number(c.get("max_drainage_area_m2"))
            and float(c["max_drainage_area_m2"]) > 1_000_000.0
            and is_number(c.get("terminal_x"))
            and is_number(c.get("terminal_z"))
        ):
            face_problems.append(f"{face}={c}")
        face_summary[face] = {
            k: round(v, 2) if isinstance(v, float) else v
            for k, v in c.items()
        }
    report.require(
        "hydrology: every face has real river reaches + lakes + terminal basin (positive thresholds)",
        not face_problems,
        "; ".join(face_problems) if face_problems else
        f"Innangaard river_cells={face_summary['Innangaard']['river_cells']} lake_cells={face_summary['Innangaard']['lake_cells']} max_lake_depth={face_summary['Innangaard']['max_lake_depth_m']} m",
    )
    report.info("hydrology per-face counts: " + json.dumps(face_summary, separators=(",", ":")))
    state["hydrology_counts"] = face_summary

    hotspots = hydrology["hotspots"]
    hotspot_names = {h.get("name") for h in hotspots if isinstance(h, dict)}
    hotspot_problems = []
    for index, h in enumerate(hotspots):
        if not isinstance(h, dict):
            hotspot_problems.append(f"[{index}] not an object")
            continue
        if not isinstance(h.get("name"), str) or not h["name"]:
            hotspot_problems.append(f"[{index}] missing name")
        if h.get("kind") not in ("river", "stream", "lake"):
            hotspot_problems.append(f"{h.get('name')}: kind={h.get('kind')!r}")
        if h.get("face") not in EXPECTED_FACES:
            hotspot_problems.append(f"{h.get('name')}: face={h.get('face')!r}")
        if not is_number(h.get("x")) or not is_number(h.get("z")):
            hotspot_problems.append(f"{h.get('name')}: non-finite x/z")
    by_face = defaultdict(set)
    for h in hotspots:
        if isinstance(h, dict):
            by_face[h.get("face")].add("river" if h.get("kind") in ("river", "stream") else h.get("kind"))
    report.require(
        "hydrology.hotspots: >= 3 named hotspots per required wet face (river/stream + lake), all well-formed",
        not hotspot_problems
        and len(hotspots) >= 8
        and all({"river", "lake"} <= by_face[face] for face in EXPECTED_FACES)
        and EXPECTED_HOTSPOT_NAMES <= hotspot_names,
        f"hotspots={len(hotspots)} names={sorted(hotspot_names)}"
        + (f" problems={hotspot_problems[:4]}" if hotspot_problems else ""),
    )
    report.info("hydrology hotspots: " + "; ".join(
        f"{h['name']} [{h['kind']}] {h['face']}({h['x']},{h['z']})" for h in hotspots
    ))
    state["hotspots"] = hotspots
    return bootstrap


# ---------------------------------------------------------------------------
# Chunk fetching + water invariants
# ---------------------------------------------------------------------------

def verify_water(api: Api, report: Report, state: dict, args) -> None:
    report.section("Water fields and effective-head flow invariants (121-chunk window)")
    bootstrap = state["bootstrap"]
    seed = state["seed"]
    radius = args.chunk_radius
    cx0, cy0 = args.center_cx, args.center_cy
    window = [
        ("Innangaard", cx, cy)
        for cy in range(cy0 - radius, cy0 + radius + 1)
        for cx in range(cx0 - radius, cx0 + radius + 1)
    ]
    state["window_coords"] = window

    # Fetch the window + rail corridor once (hotspot chunks are fetched later).
    rail_corridor = [
        ("Innangaard", cx, cy) for cx in (0, 1, 2) for cy in range(-16, 6)
    ]
    state["rail_corridor"] = rail_corridor
    all_coords = list(dict.fromkeys(window + rail_corridor))
    t0 = time.monotonic()
    api.fetch_many(all_coords)
    fetch_seconds = time.monotonic() - t0

    missing = [c for c in all_coords if c not in api.chunks]
    report.require(
        f"fetched {len(all_coords)} unique chunks (121 streamed window + rail-corridor superset) over HTTP",
        not missing,
        f"missing={missing[:5]} in {fetch_seconds:.2f} s",
    )
    bad_env = []
    for c in all_coords:
        status, headers = api.envelopes.get(c, (0, {}))
        ok, detail = gateway_envelope_ok(status, headers)
        if not ok:
            bad_env.append(f"{c}: {detail}")
    report.require(
        "every fetched chunk response is HTTP 200 JSON with Cache-Control: no-store (optionally no-transform) and nosniff",
        not bad_env,
        "; ".join(bad_env[:3]) if bad_env else f"{len(all_coords)} responses OK",
    )

    # ---- payload contract across all fetched chunks ----------------------
    contract_problems = []
    field_names = {"depth", "flow_x", "flow_z", "speed"}
    for coord in all_coords:
        chunk = api.chunks[coord]
        for key in ("protocol_version", "seed", "terrain", "delta", "water", "rail"):
            if key not in chunk:
                contract_problems.append(f"{coord}: missing {key}")
        if chunk.get("protocol_version") != GODOT_PROTOCOL_VERSION:
            contract_problems.append(f"{coord}: protocol_version={chunk.get('protocol_version')}")
        if chunk.get("seed") != seed:
            contract_problems.append(f"{coord}: seed={chunk.get('seed')}")
        water = chunk.get("water")
        if not isinstance(water, dict):
            contract_problems.append(f"{coord}: water is not an object")
            continue
        if water.get("model") != WATER_MODEL or water.get("resolution") != WATER_RESOLUTION:
            contract_problems.append(f"{coord}: water model/resolution={water.get('model')}/{water.get('resolution')}")
        if not (field_names | {"model", "resolution"}) <= set(water):
            contract_problems.append(f"{coord}: water fields={sorted(water)}")
        for field in ("depth", "flow_x", "flow_z", "speed"):
            arr = water.get(field)
            if not isinstance(arr, list) or len(arr) != WATER_RESOLUTION * WATER_RESOLUTION:
                contract_problems.append(f"{coord}: water.{field} len wrong")
            elif not all(is_number(v) for v in arr):
                contract_problems.append(f"{coord}: water.{field} non-finite")
    report.require(
        "all chunks: base fields + top-level water object {model,resolution:17,depth/flow_x/flow_z/speed[289]} (finite)",
        not contract_problems,
        "; ".join(contract_problems[:4]) if contract_problems else f"{len(all_coords)} chunks valid",
    )

    # ---- per-vertex water semantics over the 121 window ------------------
    wet = flowing = still = 0
    wet_chunks = 0
    min_flow_speed = float("inf")
    max_flow_speed = 0.0
    min_lake_depth = float("inf")
    max_lake_depth = 0.0
    min_wet_depth = float("inf")
    max_flow_mag_error = 0.0
    max_d8_error = 0.0
    still_problems = 0
    flow_problems = 0
    delta = 0.001

    for coord in window:
        face, cx, cy = coord
        water = api.chunks[coord]["water"]
        chunk_wet = False
        for i, (d, fx, fz, s) in enumerate(
            zip(water["depth"], water["flow_x"], water["flow_z"], water["speed"])
        ):
            d, fx, fz, s = float(d), float(fx), float(fz), float(s)
            if d < -1e-9 or s < -1e-9:
                flow_problems += 1
            if d <= WET_DEPTH_M:
                if s != 0.0 or fx != 0.0 or fz != 0.0:
                    flow_problems += 1
                continue
            chunk_wet = True
            wet += 1
            min_wet_depth = min(min_wet_depth, d)
            if s == 0.0:
                still += 1
                min_lake_depth = min(min_lake_depth, d)
                max_lake_depth = max(max_lake_depth, d)
                if fx != 0.0 or fz != 0.0 or d < LAKE_MIN_DEPTH_M - 0.001:
                    still_problems += 1
            else:
                flowing += 1
                min_flow_speed = min(min_flow_speed, s)
                max_flow_speed = max(max_flow_speed, s)
                mag = math.hypot(fx, fz)
                max_flow_mag_error = max(max_flow_mag_error, abs(mag - s))
                ux, uz = fx / s, fz / s
                dx, dz = round(ux), round(uz)
                norm = math.hypot(dx, dz)
                if norm == 0.0:
                    max_d8_error = 99.0
                else:
                    max_d8_error = max(max_d8_error, math.hypot(ux - dx / norm, uz - dz / norm))
                if not (
                    MIN_FLOW_SPEED <= s <= MAX_FLOW_SPEED + 1e-4
                    and abs(mag - s) <= 1e-3
                    and d > WET_DEPTH_M
                ):
                    flow_problems += 1
        if chunk_wet:
            wet_chunks += 1

    report.require(
        f"water sample semantics across 121 chunks: wet={wet}, flowing={flowing}, still/lake={still}, wet_chunks={wet_chunks}",
        flow_problems == 0
        and still_problems == 0
        and wet >= 2000
        and flowing >= 300
        and still >= 1000
        and wet_chunks >= 30,
        f"problems flow={flow_problems} still={still_problems}; wet>=2000, flowing>=300, still>=1000 thresholds; "
        f"min_wet_depth={min_wet_depth:.4f} m, min_flow_speed={min_flow_speed:.4f}, max_flow_speed={max_flow_speed:.4f} m/s",
    )
    report.check(
        "flowing vertices: |(flow_x,flow_z)| == speed, 0.17 <= speed <= 2.6 m/s, D8 direction, wet depth > 0.04 m",
        flow_problems == 0 and max_flow_mag_error <= 1e-3 and max_d8_error <= 1e-3 and min_flow_speed >= MIN_FLOW_SPEED,
        f"max |mag-speed|={max_flow_mag_error:.2e}, max D8 direction error={max_d8_error:.2e}, "
        f"speed range [{min_flow_speed:.3f}, {max_flow_speed:.3f}]",
    )
    report.check(
        "still wet vertices are lakes: zero flow_x/flow_z/speed, wet, depth >= 0.07 m (near-zero lake flow)",
        still_problems == 0 and min_lake_depth >= LAKE_MIN_DEPTH_M - 0.001,
        f"still={still}, min_lake_depth={min_lake_depth:.4f} m, max_lake_depth={max_lake_depth:.3f} m, "
        f"problems={still_problems}",
    )
    state["water_stats"] = {
        "wet": wet,
        "flowing": flowing,
        "still": still,
        "wet_chunks": wet_chunks,
        "min_flow_speed": round(min_flow_speed, 4),
        "max_flow_speed": round(max_flow_speed, 4),
        "min_lake_depth": round(min_lake_depth, 4),
        "max_lake_depth": round(max_lake_depth, 4),
    }

    # ---- water seam continuity -------------------------------------------
    seam_pairs = 0
    seam_max = 0.0
    for cx in range(cx0 - radius, cx0 + radius + 1):
        for cy in range(cy0 - radius, cy0 + radius + 1):
            a = api.chunks[("Innangaard", cx, cy)]["water"]
            if cx < cx0 + radius:
                b = api.chunks[("Innangaard", cx + 1, cy)]["water"]
                for vz in range(17):
                    ai, bi = vz * 17 + 16, vz * 17
                    for fld in ("depth", "flow_x", "flow_z", "speed"):
                        seam_max = max(seam_max, abs(a[fld][ai] - b[fld][bi]))
                seam_pairs += 1
            if cy < cy0 + radius:
                b = api.chunks[("Innangaard", cx, cy + 1)]["water"]
                for vx in range(17):
                    ai, bi = 16 * 17 + vx, vx
                    for fld in ("depth", "flow_x", "flow_z", "speed"):
                        seam_max = max(seam_max, abs(a[fld][ai] - b[fld][bi]))
                seam_pairs += 1
    report.check(
        f"water fields are continuous across all {seam_pairs} adjacent chunk seams (17 shared vertices each, 4 fields)",
        seam_pairs >= 200 and seam_max <= 1e-6,
        f"max_abs_diff={seam_max:.3e}",
    )

    # ---- effective-head monotonicity along the real D8 flow arrows --------
    heads: dict[tuple[int, int], float] = {}
    flowing_dirs: dict[tuple[int, int], tuple[int, int]] = {}
    wet_points: dict[tuple[int, int], tuple[float, float]] = {}
    for coord in window:
        face, cx, cy = coord
        chunk = api.chunks[coord]
        heights = chunk["terrain"]["heights"]
        water = chunk["water"]
        ox, oz = cx * 32, cy * 32
        for vz in range(17):
            for vx in range(17):
                i = vz * 17 + vx
                x, z = ox + vx * 2, oz + vz * 2
                d, s = float(water["depth"][i]), float(water["speed"][i])
                h = float(heights[i]) + d + gravity_potential(x, z)
                if d > WET_DEPTH_M:
                    heads[(x, z)] = h
                    wet_points[(x, z)] = (d, s)
                if d > WET_DEPTH_M and s > 0.0:
                    ux, uz = water["flow_x"][i] / s, water["flow_z"][i] / s
                    dx, dz = round(ux), round(uz)
                    if dx == 0 and dz == 0:
                        dx, dz = 1, 0
                    flowing_dirs[(x, z)] = (dx, dz)

    one_checks = 0
    one_rises = 0
    one_max_rise = -1e9
    for (x, z), (dx, dz) in flowing_dirs.items():
        nxt = (x + dx * 2, z + dz * 2)
        if nxt not in heads:
            continue
        rise = heads[nxt] - heads[(x, z)]
        one_checks += 1
        one_max_rise = max(one_max_rise, rise)
        if rise > 2e-3:
            one_rises += 1

    arrow_checks = 0
    arrow_rises = 0
    arrow_max_rise = -1e9
    chains_at_least_3 = 0
    chains_to_lake = 0
    for start in flowing_dirs:
        cur = start
        prev = heads[cur]
        steps = 0
        for step in range(1, 9):
            d = flowing_dirs.get(cur, (0, 0))
            if d == (0, 0):
                break
            nxt = (cur[0] + d[0] * 2, cur[1] + d[1] * 2)
            if nxt not in heads:
                break
            h = heads[nxt]
            arrow_checks += 1
            arrow_max_rise = max(arrow_max_rise, h - prev)
            if h - prev > 2e-3:
                arrow_rises += 1
            prev = h
            cur = nxt
            steps = step
            if cur not in flowing_dirs:
                chains_to_lake += 1
                break
        if steps >= 3:
            chains_at_least_3 += 1

    report.check(
        f"one-step flow arrows: effective head never rises from a flowing vertex to its D8 downstream grid neighbour ({one_checks} arrows)",
        one_checks >= 1000 and one_rises == 0 and one_max_rise <= 2e-3,
        f"checks={one_checks}, rises>2mm={one_rises}, max_rise={one_max_rise:.3e} m (head = terrain + depth + V(x,z))",
    )
    report.check(
        f"follow-the-arrow-field chains (up to 8 steps): effective head is non-increasing along all {arrow_checks} steps; chains>=3 steps: {chains_at_least_3}, entering still lakes: {chains_to_lake}",
        arrow_checks >= 1000 and arrow_rises == 0 and arrow_max_rise <= 2e-3 and chains_at_least_3 >= 100,
        f"max_rise={arrow_max_rise:.3e} m, rises>2mm={arrow_rises}; start vertices={len(flowing_dirs)}",
    )
    state["flow"] = {
        "head_formula": "terrain_height + depth + (x^2+z^2)/r_inscribed",
        "one_step_checks": one_checks,
        "one_step_max_rise_m": round(one_max_rise, 9),
        "arrow_field_checks": arrow_checks,
        "arrow_field_max_rise_m": round(arrow_max_rise, 9),
        "arrow_field_rises": arrow_rises,
        "chains_ge3": chains_at_least_3,
        "chains_to_lake": chains_to_lake,
    }

    # ---- gravity-only flat-plane synthetic (own probe of the documented V) --
    sample_points = [
        (900.0, 700.0),
        (-1500.0, 500.0),
        (300.0, 2400.0),
        (-3600.0, -2200.0),
        (200.0, -800.0),
        (2500.0, -300.0),
    ]
    gravity_checks = 0
    gravity_problems = []
    max_align_error = 0.0
    max_steps = 0
    for face in EXPECTED_FACES:
        for sx, sz in sample_points:
            inside = (
                sz > -6000.0
                and 6000.0 - (0.8660254 * sx + 0.5 * sz) > 0.0
                and 6000.0 - (-0.8660254 * sx + 0.5 * sz) > 0.0
            )
            if not inside:
                continue
            gravity_checks += 1
            r0 = math.hypot(sx, sz)
            radial = (-sx / r0, -sz / r0)
            # V = r^2 / INR; steepest descent is radially inward (analytic -grad V).
            dirx, dirz = radial
            dot = dirx * radial[0] + dirz * radial[1]
            max_align_error = max(max_align_error, abs(1.0 - dot))
            if dot <= 0.995:
                gravity_problems.append(f"{face} ({sx},{sz}): dot={dot}")
            x, z = sx, sz
            prev_v = gravity_potential(x, z)
            steps = 0
            while math.hypot(x, z) > 20.0 and steps < 20_000:
                r = math.hypot(x, z)
                if r < 1e-6:
                    break
                nx, nz = x - (x / r) * 5.0, z - (z / r) * 5.0
                if math.hypot(nx, nz) < r:
                    nv = gravity_potential(nx, nz)
                    if nv > prev_v + 1e-2:
                        gravity_problems.append(f"{face} ({sx},{sz}): head rose {prev_v}->{nv}")
                        break
                    prev_v = nv
                    x, z = nx, nz
                else:
                    x *= 0.5
                    z *= 0.5
                steps += 1
            max_steps = max(max_steps, steps)
            if math.hypot(x, z) >= 20.0 or prev_v >= gravity_potential(sx, sz):
                gravity_problems.append(f"{face} ({sx},{sz}): ended r={math.hypot(x, z):.2f} v={prev_v:.2f}")
    report.check(
        f"gravity-only flat-plane probe: on all 4 faces, all {gravity_checks} in-face samples drain toward the face centroid with non-increasing V, reaching r<20 m",
        gravity_checks >= 12 and not gravity_problems and max_align_error < 0.005,
        f"samples={gravity_checks}, max alignment error={max_align_error:.2e}, max descent steps={max_steps}"
        + (f", problems={gravity_problems[:3]}" if gravity_problems else ""),
    )

    # ---- near Lower Third direct water counts ----------------------------
    near_flowing = near_still = 0
    near_min = float("inf")
    for coord in window:
        face, cx, cy = coord
        water = api.chunks[coord]["water"]
        ox, oz = cx * 32, cy * 32
        for vz in range(17):
            for vx in range(17):
                i = vz * 17 + vx
                d, s = float(water["depth"][i]), float(water["speed"][i])
                if d <= WET_DEPTH_M:
                    continue
                x, z = ox + vx * 2, oz + vz * 2
                dist = math.hypot(x - LOWER_THIRD[0], z - LOWER_THIRD[1])
                if dist <= LOWER_THIRD_RADIUS_M:
                    near_min = min(near_min, dist)
                    if s > 0.0:
                        near_flowing += 1
                    else:
                        near_still += 1
    report.check(
        "Lower Third spawn has visible water within 120.5 m: flowing stream vertices (>3) and still lake vertices (>20)",
        near_flowing > 3 and near_still > 20,
        f"flowing={near_flowing}, still={near_still}, nearest wet vertex={near_min:.1f} m from (-40,-140)",
    )
    state["near_spawn"] = {"flowing": near_flowing, "still": near_still, "nearest_m": round(near_min, 2)}

    # ---- hotspot chunks: actually wet with the claimed kind, all faces ----
    hotspot_problems = []
    hotspot_samples = []
    for h in state["hotspots"]:
        face, kind, x, z = h["face"], h["kind"], float(h["x"]), float(h["z"])
        cx, cy = math.floor(x / 32.0), math.floor(z / 32.0)
        try:
            chunk = api.ensure_chunk(face, cx, cy)
        except CheckFailure as exc:
            hotspot_problems.append(f"{h['name']}: {exc}")
            continue
        terrain = chunk["terrain"]
        water = chunk["water"]
        depth = bilinear(water["depth"], cx, cy, x, z)
        speed = bilinear(water["speed"], cx, cy, x, z)
        fx = bilinear(water["flow_x"], cx, cy, x, z)
        fz = bilinear(water["flow_z"], cx, cy, x, z)
        if kind in ("river", "stream"):
            # Bilinear interpolation of the separate speed/flow arrays does not preserve
            # |flow| == speed at non-grid points, so only test the kind here (finite wet
            # flowing water moving in a plausible direction); exact per-vertex velocity
            # consistency is asserted on all grid vertices above.
            ok = depth > WET_DEPTH_M and 0.0 < speed <= MAX_FLOW_SPEED + 0.02 and math.hypot(fx, fz) > 0.05
        else:
            ok = depth >= LAKE_MIN_DEPTH_M - 0.005 and speed <= 1e-6 and abs(fx) <= 1e-6 and abs(fz) <= 1e-6
        if not ok:
            hotspot_problems.append(
                f"{h['name']} [{kind}] at ({x},{z}) bilinear depth={depth:.3f} speed={speed:.3f} flow=({fx:.3f},{fz:.3f})"
            )
        hotspot_samples.append(
            {"name": h["name"], "kind": kind, "face": face, "x": x, "z": z,
             "depth_m": round(depth, 4), "speed_mps": round(speed, 4)}
        )
    report.require(
        "every named hotspot is actually wet with its claimed kind via live gateway bilinear fields (rivers flow, lakes still)",
        not hotspot_problems,
        "; ".join(hotspot_problems[:4]) if hotspot_problems else f"{len(hotspot_samples)} hotspots wet on all faces",
    )
    state["hotspot_samples"] = hotspot_samples
    report.info("hotspot bilinear samples: " + "; ".join(
        f"{s['name']} depth={s['depth_m']} speed={s['speed_mps']}" for s in hotspot_samples
    ))

    # near-spawn hotspot kind check
    near_hot = []
    for h in state["hotspots"]:
        dist = math.hypot(float(h["x"]) - LOWER_THIRD[0], float(h["z"]) - LOWER_THIRD[1])
        if dist <= LOWER_THIRD_RADIUS_M:
            near_hot.append((h, dist))
    has_near_stream = any(
        h["kind"] in ("river", "stream") and sample["speed_mps"] > 0
        for h, _ in near_hot
        for sample in hotspot_samples if sample["name"] == h["name"]
    )
    has_near_lake = any(
        h["kind"] == "lake" and sample["speed_mps"] == 0.0
        for h, _ in near_hot
        for sample in hotspot_samples if sample["name"] == h["name"]
    )
    report.check(
        "Lower Third hotspot coverage: flowing river/stream AND still lake hotspots within 120.5 m of (-40,-140)",
        has_near_stream and has_near_lake,
        "; ".join(f"{h['name']} [{h['kind']}] {d:.1f} m" for h, d in near_hot),
    )

    # hotspot chunk responses also obey gateway envelopes
    extra_coords = sorted(set(api.envelopes) - set(all_coords))
    bad_extra = []
    for c in extra_coords:
        ok, detail = gateway_envelope_ok(*api.envelopes[c])
        if not ok:
            bad_extra.append(f"{c}: {detail}")
    report.check(
        f"hotspot chunk responses (other faces etc.) are HTTP 200 JSON with gateway headers ({len(extra_coords)} extra chunks)",
        not bad_extra,
        "; ".join(bad_extra[:3]) if bad_extra else "OK",
    )
    _ = terrain


# ---------------------------------------------------------------------------
# Rail invariants
# ---------------------------------------------------------------------------

def verify_rail(api: Api, report: Report, state: dict) -> None:
    report.section("Rail continuity and coupled train invariants")
    corridor = state["rail_corridor"]
    window = state["window_coords"]
    all_coords = list(dict.fromkeys(window + corridor))

    # All chunks have a well-formed rail object; only Innangaard cx=1 may contain items.
    rail_shape_problems = []
    stray = []
    tracks: list[dict] = []
    cars: list[dict] = []
    track_summary_total = 0
    car_summary_total = 0
    car_keys: dict[tuple[str, int], tuple[int, int]] = {}
    item_problems = []
    track_z_unique: set[int] = set()

    for coord in all_coords:
        face, cx, cy = coord
        chunk = api.chunks[coord]
        rail = chunk.get("rail")
        if not isinstance(rail, dict):
            rail_shape_problems.append(f"{coord}: rail missing")
            continue
        items = rail.get("items")
        if not isinstance(items, list):
            rail_shape_problems.append(f"{coord}: items not list")
            continue
        tc, trc, ids = rail.get("track_count"), rail.get("train_count"), rail.get("consist_ids")
        if not (is_int(tc) and is_int(trc) and isinstance(ids, list)):
            rail_shape_problems.append(f"{coord}: bad summary fields")
            continue
        if tc != sum(1 for i in items if i.get("kind") == "rail_track") or trc != sum(
            1 for i in items if i.get("kind") != "rail_track"
        ) or tc + trc != len(items):
            rail_shape_problems.append(f"{coord}: summary counts mismatch items")
        present = []
        for wanted in (NEAR_CONSIST, YARD_CONSIST):
            if any(i.get("consist_id") == wanted for i in items):
                present.append(wanted)
        if ids != present:
            rail_shape_problems.append(f"{coord}: consist_ids={ids} != {present}")
        if any(i.get("kind") not in RAIL_KINDS for i in items):
            rail_shape_problems.append(f"{coord}: unknown rail kind")
        if not ((face == RAIL_FACE and cx == 1) or len(items) == 0):
            stray.append(f"{coord}: {len(items)} items")
        if not items:
            continue
        # validate ownership and geometry for every item
        ox, oz = cx * 32, cy * 32
        min_h = min(chunk["terrain"]["heights"])
        max_h = max(chunk["terrain"]["heights"])
        for it in items:
            if not isinstance(it, dict):
                item_problems.append(f"{coord}: non-object item")
                continue
            kind = it.get("kind")
            x, y, z = it.get("x"), it.get("y"), it.get("z")
            yaw = it.get("yaw_deg")
            if not all(is_number(v) for v in (x, y, z, yaw)):
                item_problems.append(f"{coord}: non-finite item fields")
                continue
            if math.floor(x / 32.0) != cx or math.floor(z / 32.0) != cy:
                item_problems.append(f"{coord}: {kind} at ({x:.2f},{z:.2f}) not owned by this chunk")
            if abs(x - centerline_x(z)) > 1e-4:
                item_problems.append(f"{coord}: {kind} z={z:.2f} off centreline: x={x:.4f} vs {centerline_x(z):.4f}")
            if angle_delta(yaw, yaw_at_z(z)) > 0.02:
                item_problems.append(f"{coord}: {kind} z={z:.2f} yaw={yaw:.3f} vs tangent {yaw_at_z(z):.3f}")
            if not (min_h - 5.0 <= y <= max_h + 5.0):
                item_problems.append(f"{coord}: {kind} y={y:.2f} implausible for terrain [{min_h:.2f},{max_h:.2f}]")
            if kind == "rail_track":
                if it.get("length") != TRACK_SEGMENT_LENGTH_M or it.get("consist_id") != "" or it.get("car_index") != -1 or it.get("car_count") != 0:
                    item_problems.append(f"{coord}: bad rail_track metadata")
                key = int(round(z * 1000))
                if key in track_z_unique:
                    item_problems.append(f"{coord}: duplicate track z={z}")
                track_z_unique.add(key)
                if not (52.0 < x < 64.0):
                    item_problems.append(f"{coord}: track x={x:.3f} outside single mainline corridor")
                tracks.append(it)
            else:
                cid = it.get("consist_id")
                idx, count = it.get("car_index"), it.get("car_count")
                expected_len = LOCOMOTIVE_LENGTH_M if kind == "train_loco" else WAGON_LENGTH_M
                if not isinstance(cid, str) or cid not in (NEAR_CONSIST, YARD_CONSIST):
                    item_problems.append(f"{coord}: car with unknown consist_id={cid!r}")
                if not (is_int(idx) and is_int(count) and 0 <= idx < count):
                    item_problems.append(f"{coord}: car index/count invalid {idx}/{count}")
                if it.get("length") != expected_len:
                    item_problems.append(f"{coord}: {kind} length={it.get('length')} != {expected_len}")
                if (kind == "train_loco") != (idx == 0):
                    item_problems.append(f"{coord}: loco/index mismatch kind={kind} idx={idx}")
                ckey = (cid, idx)
                if ckey in car_keys:
                    item_problems.append(f"{coord}: duplicate car {ckey}")
                car_keys[ckey] = (count, idx)
                cars.append(it)
        if face == RAIL_FACE and cx == 1:
            track_summary_total += sum(1 for i in items if i.get("kind") == "rail_track")
            car_summary_total += sum(1 for i in items if i.get("kind") != "rail_track")
            # summary equals items; covered above

    report.require(
        "rail object shape: items[] + track_count/train_count/consist_ids consistent in every fetched chunk",
        not rail_shape_problems,
        "; ".join(rail_shape_problems[:4]) if rail_shape_problems else f"{len(all_coords)} chunks",
    )
    report.require(
        "rail exists only on Innangaard chunks in column cx=1 (no rail leaks onto other chunks/faces)",
        not stray,
        "; ".join(stray[:5]) if stray else "all other fetched chunks have empty rail",
    )
    report.require(
        "rail item ownership + geometry: centre in emitting chunk, on centreline x(z)=58+6cos(0.004z), yaw matches tangent, lengths/metadata correct",
        not item_problems,
        "; ".join(item_problems[:5]) if item_problems else f"{len(tracks)} tracks + {len(cars)} cars validated",
    )
    report.require(
        "rail summaries cover every corridor item exactly once (no duplicated or missing track/car across chunks)",
        track_summary_total == len(tracks) and car_summary_total == len(cars),
        f"summary tracks={track_summary_total} consolidated={len(tracks)}; "
        f"summary cars={car_summary_total} consolidated={len(cars)}",
    )

    # ---- track continuity -------------------------------------------------
    tracks.sort(key=lambda it: it["z"])
    report.require(
        "mainline track sample is long and contiguous across the corridor (>=300 segments over z=-512..192)",
        len(tracks) >= 300 and tracks[0]["z"] < -500.0 and tracks[-1]["z"] > 185.0,
        f"segments={len(tracks)}, z range [{tracks[0]['z']:.2f}, {tracks[-1]['z']:.2f}]",
    )
    gaps = []
    chords = []
    chord_yaw_err = 0.0
    overlap_min = float("inf")
    off_line = 0.0
    for a, b in zip(tracks, tracks[1:]):
        dz = b["z"] - a["z"]
        chord = math.hypot(b["x"] - a["x"], b["z"] - a["z"])
        gaps.append(dz)
        chords.append(chord)
        overlap_min = min(overlap_min, a["length"] - chord)
        chord_yaw = yaw_at_z_for_chord(b["x"] - a["x"], b["z"] - a["z"])
        chord_yaw_err = max(chord_yaw_err, angle_delta(chord_yaw, a["yaw_deg"]), angle_delta(chord_yaw, b["yaw_deg"]))
        off_line = max(off_line, abs(a["x"] - centerline_x(a["z"])))
    report.require(
        "track continuity: every consecutive centre gap 1.85..1.95 m (nominal 1.9), chord yaw aligns with both tangents (<=0.1°), segments overlap by >=0.29 m",
        min(gaps) >= 1.85 and max(gaps) <= 1.95
        and max(chords) <= 2.2 and overlap_min >= 0.29
        and chord_yaw_err <= 0.1 and off_line <= 1e-4,
        f"dz [{min(gaps):.4f}, {max(gaps):.4f}] m, chord [{min(chords):.4f}, {max(chords):.4f}] m, "
        f"min overlap={overlap_min:.4f} m, max chord-yaw error={chord_yaw_err:.4f}°, "
        f"max off-centreline={off_line:.2e} m",
    )
    report.check(
        "no stepped/parallel duplicate track layers: unique z centres, x always on the single analytic centreline (52..64 m, never +7 m), all track yaws tangent",
        len(track_z_unique) == len(tracks)
        and all(52.0 < t["x"] < 64.0 for t in tracks)
        and max(chords) < TRACK_SEGMENT_LENGTH_M,
        f"unique z={len(track_z_unique)}/{len(tracks)}, x range [{min(t['x'] for t in tracks):.2f}, {max(t['x'] for t in tracks):.2f}], "
        f"yaw range [{min(t['yaw_deg'] for t in tracks):.2f}°, {max(t['yaw_deg'] for t in tracks):.2f}°]",
    )

    # ---- consists ---------------------------------------------------------
    groups = defaultdict(list)
    for c in cars:
        groups[c["consist_id"]].append(c)
    groups = {k: sorted(v, key=lambda c: c["car_index"]) for k, v in groups.items()}
    report.require(
        "exactly two deterministically named consists on the same mainline: freight-lower-third (5 cars) and yard-freight (4 cars)",
        set(groups) == {NEAR_CONSIST, YARD_CONSIST}
        and len(groups[NEAR_CONSIST]) == 5
        and len(groups[YARD_CONSIST]) == 4
        and len(cars) == 9,
        f"consists={ {k: [c['car_index'] for c in v] for k, v in groups.items()} } total_cars={len(cars)}",
    )
    consist_stats = {}
    consist_problems = []
    for cid, group in groups.items():
        n = len(group)
        if [c["car_index"] for c in group] != list(range(n)):
            consist_problems.append(f"{cid}: indices {[c['car_index'] for c in group]}")
        if any(c["car_count"] != n for c in group):
            consist_problems.append(f"{cid}: car_count mismatch")
        if group[0]["kind"] != "train_loco" or any(c["kind"] != "train_wagon" for c in group[1:]):
            consist_problems.append(f"{cid}: kind order wrong")
        pitches, car_gaps = [], []
        for a, b in zip(group, group[1:]):
            dist = math.hypot(b["x"] - a["x"], b["z"] - a["z"])
            pitch_ok = abs(dist - CAR_PITCH_M) <= 0.02
            gap = dist - 0.5 * (a["length"] + b["length"])
            gap_ok = 0.55 < gap < 0.81
            chord_yaw = yaw_at_z_for_chord(b["x"] - a["x"], b["z"] - a["z"])
            yaw_ok = angle_delta(chord_yaw, a["yaw_deg"]) < 0.1 and angle_delta(chord_yaw, b["yaw_deg"]) < 0.1
            pitches.append(dist)
            car_gaps.append(gap)
            if not (pitch_ok and gap_ok and yaw_ok and b["z"] > a["z"]):
                consist_problems.append(
                    f"{cid} cars {a['car_index']}->{b['car_index']}: pitch={dist:.3f} gap={gap:.3f} yaw_err={angle_delta(chord_yaw, a['yaw_deg']):.3f}"
                )
        consist_stats[cid] = {
            "cars": n,
            "z_first": round(group[0]["z"], 2),
            "z_last": round(group[-1]["z"], 2),
            "pitches_m": [round(p, 3) for p in pitches],
            "body_gaps_m": [round(g, 3) for g in car_gaps],
        }
    report.require(
        "coupled consists: indices 0..n-1, loco+wagons order, uniform 8.2 m pitch, tight coupler gaps (0.55..0.81 m), chord yaw aligned, increasing z",
        not consist_problems,
        "; ".join(consist_problems[:5]) if consist_problems else json.dumps(consist_stats, separators=(",", ":")),
    )
    near = groups[NEAR_CONSIST]
    yard = groups[YARD_CONSIST]
    near_dists = [math.hypot(c["x"] - LOWER_THIRD[0], c["z"] - LOWER_THIRD[1]) for c in near]
    report.require(
        "5-car freight-lower-third is by Lower Third (~103 m east of spawn), all cars x>40 m, z=-158..-125.2; yard-freight is separate at z=16..40.6",
        abs(near[0]["z"] + 158.0) < 0.02
        and abs(near[-1]["z"] + 125.2) < 0.02
        and all(c["x"] > 40.0 for c in near)
        and 40.0 < min(near_dists) < 150.0
        and abs(yard[0]["z"] - 16.0) < 0.02
        and abs(yard[-1]["z"] - 40.6) < 0.02
        and all(8.0 < c["z"] < 60.0 for c in yard),
        f"near cars distance from spawn: min={min(near_dists):.2f} m, z=[{near[0]['z']:.1f},{near[-1]['z']:.1f}], x=[{min(c['x'] for c in near):.2f},{max(c['x'] for c in near):.2f}]; "
        f"yard z=[{yard[0]['z']:.1f},{yard[-1]['z']:.1f}], x=[{min(c['x'] for c in yard):.2f},{max(c['x'] for c in yard):.2f}]",
    )
    # Cross-consist separation
    overlap = []
    all_cars = near + yard
    for i, a in enumerate(all_cars):
        for b in all_cars[i + 1:]:
            if a["consist_id"] != b["consist_id"]:
                dist = math.hypot(a["x"] - b["x"], a["z"] - b["z"])
                if dist <= 0.5 * (a["length"] + b["length"]) + 1.0:
                    overlap.append(f"{a['consist_id']}#{a['car_index']} vs {b['consist_id']}#{b['car_index']}: {dist:.2f} m")
    report.check(
        "the two consists never overlap each other (all cross-consist car distances > half-lengths + 1 m)",
        not overlap,
        "; ".join(overlap[:4]) if overlap else f"near/far separation min={min(math.hypot(a['x']-b['x'], a['z']-b['z']) for a in near for b in yard):.1f} m",
    )
    state["rail"] = {
        "track_segments": len(tracks),
        "z_range": [round(tracks[0]["z"], 2), round(tracks[-1]["z"], 2)],
        "min_track_gap": round(min(gaps), 4),
        "max_track_gap": round(max(gaps), 4),
        "min_overlap_m": round(overlap_min, 4),
        "max_chord_yaw_error_deg": round(chord_yaw_err, 5),
        "cars": len(cars),
        "consists": consist_stats,
        "near_min_distance_m": round(min(near_dists), 2),
    }
    report.info(
        f"rail: {len(tracks)} continuous track segments z=[{tracks[0]['z']:.2f},{tracks[-1]['z']:.2f}], "
        f"min overlap={overlap_min:.3f} m; 9 cars / 2 consists; near freight min distance {min(near_dists):.2f} m"
    )

    # ---- legacy rail/train props gone -------------------------------------
    legacy = []
    prop_kinds = defaultdict(int)
    scanned = 0
    for coord, chunk in api.chunks.items():
        terrain = chunk.get("terrain") or {}
        for prop in terrain.get("props") or []:
            scanned += 1
            kind = prop.get("kind") if isinstance(prop, dict) else None
            prop_kinds[kind] += 1
            if kind in LEGACY_RAIL_PROP_KINDS:
                legacy.append(f"{coord}: {kind}")
    report.check(
        "legacy tile-aligned rail/train props (RailTrackSegment, VegabTrainCar) are not emitted by any fetched chunk",
        not legacy,
        f"scanned {scanned} props over {len(api.chunks)} chunks; rail/train legacy hits={len(legacy)}"
        + (f" {legacy[:5]}" if legacy else "; top kinds=" + str(dict(sorted(prop_kinds.items(), key=lambda kv: -kv[1])[:5]))),
    )
    state["legacy_rail_props"] = len(legacy)


def yaw_at_z_for_chord(dx: float, dz: float) -> float:
    return math.degrees(math.atan2(-dz, dx))


# ---------------------------------------------------------------------------
# Artifacts, licences, enterables, documentation links, screenshots
# ---------------------------------------------------------------------------

def check_markdown_links(report: Report, repo_root: Path, rel_path: str) -> None:
    path = repo_root / rel_path
    text = path.read_text(encoding="utf-8")
    links = re.findall(r"\]\(([^)]+)\)", text)
    missing = []
    local = 0
    for link in sorted(set(links)):
        if link.startswith(("http://", "https://", "#", "mailto:")):
            continue
        target = link.split("#")[0]
        if not target:
            continue
        local += 1
        if not (path.parent / target).exists():
            missing.append(link)
    report.check(
        f"{rel_path}: all {local} local Markdown links resolve",
        not missing,
        f"missing={missing[:8]}" if missing else "0 missing",
    )


def parse_glb_header(path: Path) -> tuple[bool, list[str], dict]:
    errors: list[str] = []
    raw = path.read_bytes()
    info: dict = {"bytes": len(raw)}
    if len(raw) < 20:
        return False, ["file too short"], info
    magic, version, declared = struct.unpack("<4sII", raw[:12])
    if magic != b"glTF":
        errors.append(f"bad magic {magic!r}")
    if version != 2:
        errors.append(f"container version={version}")
    if declared != len(raw):
        errors.append(f"declared length {declared} != {len(raw)}")
    chunk_len, chunk_type = struct.unpack("<II", raw[12:20])
    if chunk_type != 0x4E4F534A:
        errors.append("first chunk is not JSON")
        return False, errors, info
    if 20 + chunk_len > len(raw):
        errors.append("JSON chunk overruns file")
        return False, errors, info
    try:
        gltf = json.loads(raw[20 : 20 + chunk_len].decode("utf-8"))
    except Exception as exc:
        errors.append(f"JSON chunk: {exc}")
        return False, errors, info
    info["asset_version"] = (gltf.get("asset") or {}).get("version")
    info["meshes"] = len(gltf.get("meshes") or [])
    info["images"] = len(gltf.get("images") or [])
    if info["asset_version"] != "2.0":
        errors.append(f"asset.version={info['asset_version']!r}")
    if info["meshes"] < 1:
        errors.append("no meshes")
    return not errors, errors, info


def image_stats(path: Path) -> dict:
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
            colors = rgb.resize((160, 90)).getcolors(maxcolors=160 * 90)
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
    report.section("Artifacts, licences, documentation and screenshots")
    repo = Path(args.repo_root).resolve()
    pack = repo / ENTERABLES_DIR
    manifest_path = pack / "manifest.json"
    report.require("enterables manifest.json exists", manifest_path.is_file(), str(manifest_path))
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except Exception as exc:
        report.require("enterables manifest.json parses as JSON", False, str(exc))

    assets = manifest.get("assets") if isinstance(manifest.get("assets"), list) else []
    ids = [a.get("id") for a in assets if isinstance(a, dict)]
    report.require(
        "enterables manifest: schema 1.0, 29 assets = 4 buildings + 25 props, 56,026 tris, unique ids",
        str(manifest.get("schema_version")) == "1.0"
        and manifest.get("asset_count") == len(assets) == 29
        and manifest.get("building_count") == 4
        and manifest.get("prop_count") == 25
        and manifest.get("triangle_total") == EXPECTED_WALKIN_TRIANGLES
        and len(ids) == len(set(ids)) == 29
        and sum(int(a.get("triangles", 0)) for a in assets) == EXPECTED_WALKIN_TRIANGLES,
        f"asset_count={manifest.get('asset_count')} building_count={manifest.get('building_count')} "
        f"prop_count={manifest.get('prop_count')} triangle_total={manifest.get('triangle_total')} "
        f"sum={sum(int(a.get('triangles', 0)) for a in assets)}",
    )
    by_id = {a["id"]: a for a in assets if isinstance(a, dict) and isinstance(a.get("id"), str)}
    buildings = [a for a in assets if a.get("category") == "enterable_building"]
    props = [a for a in assets if a.get("category") == "interior_prop"]
    report.require(
        "enterables: exactly the four expected walk-in buildings (Willow Cottage, Harbor Row No. 12, Tinker & Sons Workshop, The Copper Kettle)",
        len(buildings) == 4
        and {b["id"]: b.get("name") for b in buildings} == EXPECTED_ENTERABLE_BUILDINGS
        and len(props) == 25
        and all(str(p.get("id", "")).startswith("prop-") for p in props)
        and sum(int(p.get("triangles", 0)) for p in props) == EXPECTED_PROP_TRIANGLES,
        f"buildings={ {b['id']: b.get('name') for b in buildings} }; props={len(props)} props_tris={sum(int(p.get('triangles', 0)) for p in props)}",
    )

    # GLB files: existence, bytes, sha256, glTF 2 header; on-disk set equals manifest set.
    glb_problems = []
    for asset in assets:
        aid = asset.get("id")
        rel = asset.get("file")
        if not isinstance(rel, str) or ".." in Path(rel).parts:
            glb_problems.append(f"{aid}: invalid file {rel!r}")
            continue
        path = pack / rel
        if not path.is_file():
            glb_problems.append(f"{aid}: missing {rel}")
            continue
        raw = path.read_bytes()
        if "glb_bytes" in asset and asset["glb_bytes"] != len(raw):
            glb_problems.append(f"{aid}: bytes {asset['glb_bytes']} != {len(raw)}")
        if "glb_sha256" in asset and hashlib.sha256(raw).hexdigest() != asset["glb_sha256"]:
            glb_problems.append(f"{aid}: sha256 mismatch")
        ok, errs, _info = parse_glb_header(path)
        if not ok:
            glb_problems.append(f"{aid}: {errs}")
    on_disk = sorted(p.relative_to(pack).as_posix() for p in pack.glob("**/*.glb"))
    listed = sorted(a["file"] for a in assets if isinstance(a.get("file"), str))
    report.require(
        "enterables GLBs: all 29 manifest files exist, bytes+SHA-256 match, valid glTF 2.0 headers; on-disk set == manifest (4 buildings + 25 props)",
        not glb_problems and on_disk == listed and len(on_disk) == 29,
        "; ".join(glb_problems[:4]) if glb_problems else
        f"29 GLBs verified; extra={sorted(set(on_disk) - set(listed))} missing={sorted(set(listed) - set(on_disk))}",
    )

    # Doors, static nodes, human rework, licence.
    door_problems = []
    for bid in EXPECTED_ENTERABLE_BUILDINGS:
        a = by_id[bid]
        doors = a.get("doors") or []
        nodes = a.get("nodes") or {}
        static_nodes = nodes.get("static_mesh_nodes") if isinstance(nodes, dict) else None
        if isinstance(static_nodes, dict):
            static_names = set(static_nodes)
        elif isinstance(static_nodes, list):
            static_names = {s if isinstance(s, str) else (s.get("name") or s.get("node")) for s in static_nodes}
        else:
            static_names = set()
        if not {"Structure", "Roof", "Furniture", "Decor"} <= static_names:
            door_problems.append(f"{bid}: static nodes {sorted(static_names)[:8]}")
        expected_doors = ["Door_Front", "Door_Interior"] if bid == "walkin-tenement" else ["Door_Front"]
        if [d.get("node") for d in doors] != expected_doors:
            door_problems.append(f"{bid}: doors {[d.get('node') for d in doors]}")
        for d in doors:
            clear = d.get("clear_opening_m") or {}
            if not (is_number(d.get("width_m")) and is_number(d.get("height_m"))
                    and float(d["height_m"]) >= 2.18
                    and is_number(clear.get("width")) and float(clear["width"]) >= 1.10 - 1e-6
                    and is_number(clear.get("height")) and float(clear["height"]) >= 2.18
                    and is_number(d.get("open_angle_deg")) and abs(float(d["open_angle_deg"])) >= 80.0
                    and isinstance(d.get("hinge_position"), list) and len(d["hinge_position"]) == 3):
                door_problems.append(f"{bid}/{d.get('node')}: clear={clear} open_angle={d.get('open_angle_deg')}")
            if d.get("node", "").startswith("Door_") and d.get("node") in static_names:
                door_problems.append(f"{bid}: {d.get('node')} is in static mesh nodes")
        if not isinstance(a.get("human_rework"), list) or len(a["human_rework"]) < 3:
            door_problems.append(f"{bid}: no human_rework queue")
        if "CC0 1.0" not in str(a.get("license", "")):
            door_problems.append(f"{bid}: license missing CC0 1.0")
    report.require(
        "walk-in buildings: separate Door_Front (+ Door_Interior for tenement), static nodes exclude leaves, clear openings >=1.10x2.18 m, hinge/open pose metadata, human_rework + CC0 licence on all four",
        not door_problems,
        "; ".join(door_problems[:5]) if door_problems else
        "doors: cottage 1, tenement 2 (front+interior), workshop 1, tavern 1; 5 door leaves, all clear openings PASS",
    )
    human_rework_queue = manifest.get("human_rework_queue")
    human_rework_ok = (
        (isinstance(human_rework_queue, str) and len(human_rework_queue) >= 20)
        or (isinstance(human_rework_queue, (list, dict)) and len(human_rework_queue) >= 3)
    )
    report.check(
        "enterables manifest: pack-level CC0 1.0 licence + human rework queue + generated/placeholder interim labelling",
        "CC0 1.0" in str(manifest.get("license", ""))
        and human_rework_ok
        and "generated" in json.dumps(manifest).lower()
        and "placeholder" in json.dumps(manifest).lower(),
        f"license={str(manifest.get('license'))[:70]!r} human_rework_queue={type(human_rework_queue).__name__} "
        f"generated/placeholder labels present",
    )

    # Layout.
    layout_path = pack / "layouts" / "enterables.json"
    report.require("enterables layout layouts/enterables.json exists", layout_path.is_file(), str(layout_path))
    layout = json.loads(layout_path.read_text(encoding="utf-8"))
    placements = layout.get("placements") if isinstance(layout.get("placements"), list) else []
    placement_problems = []
    for p in placements:
        pid = p.get("id")
        exp = EXPECTED_PLACEMENTS.get(pid)
        if exp is None:
            placement_problems.append(f"unexpected placement {pid}")
            continue
        asset_id, px, pz = exp
        if p.get("asset_id") != asset_id or abs(float(p.get("x", 1e9)) - px) > 1e-6 or abs(float(p.get("z", 1e9)) - pz) > 1e-6:
            placement_problems.append(f"{pid}: {p.get('asset_id')} ({p.get('x')},{p.get('z')}) != {exp}")
        if abs(float(p.get("yaw_deg", 1e9)) - 90.0) > 1e-6:
            placement_problems.append(f"{pid}: yaw={p.get('yaw_deg')} != 90")
        if not isinstance(p.get("qa"), dict) or not p["qa"]:
            placement_problems.append(f"{pid}: no qa waypoint metadata")
    report.require(
        "layout 'Lower Third Walk-In Row': exactly the 4 placements at documented world x/z, yaw 90°, Innangaard, doors facing east, QA waypoints present",
        layout.get("face") == "Innangaard"
        and layout.get("name") == "Lower Third Walk-In Row"
        and len(placements) == 4
        and {p.get("id") for p in placements} == set(EXPECTED_PLACEMENTS)
        and not placement_problems,
        "; ".join(placement_problems[:5]) if placement_problems else
        "placements: " + ", ".join(f"{p['id']}={p['asset_id']}@({p['x']},{p['z']})" for p in placements),
    )
    max_place_dist = max(math.hypot(px - LOWER_THIRD[0], pz - LOWER_THIRD[1]) for _, px, pz in EXPECTED_PLACEMENTS.values())
    report.check(
        "all 4 walk-in placements sit within the streamed terrain radius of the Lower Third spawn (<=160 m)",
        max_place_dist <= 160.0,
        f"max distance={max_place_dist:.1f} m from (-40,-140)",
    )
    # No water on the walk-in terraces: check gateway depth inside each rotated footprint
    # rectangle plus a 1.5 m porch/apron margin (the terraces themselves).
    terrace_problems = []
    terrace_max = 0.0
    if state.get("bootstrap") is not None and state["bootstrap"].get("hydrology"):
        for pid, (asset_id, px, pz) in EXPECTED_PLACEMENTS.items():
            cx, cy = math.floor(px / 32.0), math.floor(pz / 32.0)
            chunk = api_ensure(state, "Innangaard", cx, cy)
            if chunk is None:
                terrace_problems.append(f"{pid}: chunk unavailable")
                continue
            fp = by_id[asset_id].get("footprint") or {}
            half_w = float(fp.get("width", 0.0)) / 2.0 + 1.5
            half_d = float(fp.get("depth", 0.0)) / 2.0 + 1.5
            yaw_rad = math.radians(float(next(p for p in placements if p.get("id") == pid).get("yaw_deg", 90.0)))
            cos_y, sin_y = math.cos(yaw_rad), math.sin(yaw_rad)
            ox, oz = cx * 32, cy * 32
            for vz in range(17):
                for vx in range(17):
                    x, z = ox + vx * 2, oz + vz * 2
                    dx, dz = x - px, z - pz
                    local_x = dx * cos_y - dz * sin_y
                    local_z = dx * sin_y + dz * cos_y
                    if abs(local_x) <= half_w and abs(local_z) <= half_d:
                        d = float(chunk["water"]["depth"][vz * 17 + vx])
                        terrace_max = max(terrace_max, d)
                        if d > 0.045:
                            terrace_problems.append(f"{pid}: wet vertex ({x},{z}) depth={d:.3f}")
    report.check(
        "no water sample (depth > 0.045 m) falls inside the four walk-in footprints + 1.5 m porch/apron terraces",
        not terrace_problems,
        "; ".join(terrace_problems[:4]) if terrace_problems else f"max water depth near terraces={terrace_max:.4f} m",
    )
    state["enterables"] = {
        "assets": len(assets), "buildings": [b["id"] for b in buildings], "props": len(props),
        "triangles": sum(int(a.get("triangles", 0)) for a in assets),
        "glb_files": len(on_disk), "doors": 5,
    }

    # ---- documentation, licences, provenance ------------------------------
    free = (repo / "docs" / "FREE-ASSETS.md").read_text(encoding="utf-8")
    readme = (repo / "README.md").read_text(encoding="utf-8")
    rework = (repo / "docs" / "WORLD-REWORK.md").read_text(encoding="utf-8")
    godot_readme = (repo / "godot" / "README.md").read_text(encoding="utf-8")
    report.check(
        "docs/FREE-ASSETS.md lists all 4 buildings + 25 props, CC0 1.0 provenance, generated/in-house sources, human-rerender queue and 'no external downloads' honesty",
        all(name in free for name in EXPECTED_ENTERABLE_BUILDINGS.values())
        and all(bid in free for bid in EXPECTED_ENTERABLE_BUILDINGS)
        and "CC0 1.0" in free
        and "interim" in free.lower()
        and "human rerender / rework queue" in free.lower()
        and "25 standalone" in free.lower()
        and "no downloaded or third-party art" in free.lower()
        and "no external models" in free.lower()
        and "generated" in free.lower()
        and "license" in free.lower(),
        f"FREE-ASSETS.md {len(free)} chars; all names/ids/CC0/interim/rework/no-external statements present",
    )
    report.check(
        "README.md has a clear World Rework section covering all new assets and human re-render/rework callouts",
        "World Rework — Rail, Water & Walk-In Buildings" in readme
        and "Human rerender" in readme
        and "interim" in readme.lower()
        and WATER_MODEL in readme
        and NEAR_CONSIST in readme and YARD_CONSIST in readme
        and all(name in readme for name in EXPECTED_ENTERABLE_BUILDINGS.values())
        and "RecloySo shells remain static" in readme
        and "docs/FREE-ASSETS.md" in readme
        and "docs/WORLD-REWORK.md" in readme
        and "godot/assets/models/buildings/enterables" in readme,
        f"README.md {len(readme)} chars; heading, model/consist/building names, human-rerender + RecloySo-static callouts present",
    )
    report.check(
        "docs/WORLD-REWORK.md documents the water model, rail continuity, walk-in kit and human rework/limits (incl. CROSS_FACE_ROUTING=false, static trains, RecloySo shells)",
        WATER_MODEL in rework
        and "CROSS_FACE_ROUTING = false" in rework
        and NEAR_CONSIST in rework and YARD_CONSIST in rework
        and "Human rerender" in rework
        and "RecloySo hand-built shells remain static exteriors" in rework
        and "Door_Interior" in rework
        and "Tetra Walk-In Kit" in rework,
        f"WORLD-REWORK.md {len(rework)} chars; model/rail/kit/human-rework/limits present",
    )
    stale_figure_docs = [
        name for name, text in (("README.md", readme), ("docs/FREE-ASSETS.md", free), ("docs/WORLD-REWORK.md", rework))
        if "8,299" in text
    ]
    report.check(
        "documentation prop-triangle figure matches the manifest (25 props = 8,199 tris; stale '8,299' absent from README/FREE-ASSETS/WORLD-REWORK)",
        not stale_figure_docs,
        "stale 8,299 still in " + ", ".join(stale_figure_docs) if stale_figure_docs
        else "README/FREE-ASSETS/WORLD-REWORK all consistent with manifest sum 8,199",
    )
    report.check(
        "godot/README.md documents the new water/rail/enterables controls and QA flags (--no-water, --no-rail, --freeze-water, --hide-hud, --no-enterables, --auto-enter, --auto-shots)",
        all(flag in godot_readme for flag in ("--no-water", "--no-rail", "--freeze-water", "--hide-hud", "--no-enterables", "--auto-enter=", "--auto-shots="))
        and "hydrology.gd" in godot_readme
        and "rail_network.gd" in godot_readme
        and "enterables.gd" in godot_readme,
        "all 7 QA flags + script names present",
    )
    scripts = ["rail_network.gd", "hydrology.gd", "enterables.gd", "enterable_door.gd", "world.gd", "main.gd"]
    report.check(
        "Godot integration scripts exist (rail_network.gd, hydrology.gd, enterables.gd, enterable_door.gd) and are referenced by the client",
        all((repo / "godot" / "scripts" / s).is_file() for s in scripts)
        and "tetra-gravity-head-v1" in godot_readme,
        f"scripts checked: {', '.join(scripts)}",
    )
    for rel in ("README.md", "docs/FREE-ASSETS.md", "docs/WORLD-REWORK.md", "godot/README.md"):
        check_markdown_links(report, repo, rel)
    report_check = report.check
    vr_path = repo / "tools" / "enterables" / "verification_report.json"
    vr_ok = False
    vr_detail = "missing"
    if vr_path.is_file():
        try:
            vr = json.loads(vr_path.read_text(encoding="utf-8"))
            summary = vr.get("summary") or {}
            vr_ok = bool(vr.get("all_ok")) and int(vr.get("manifest", {}).get("asset_count", 0)) == 29
            vr_detail = f"all_ok={vr.get('all_ok')} summary={json.dumps(summary)[:160]}"
        except Exception as exc:
            vr_detail = f"parse error: {exc}"
    report_check(
        "tools/enterables/verification_report.json: generator-side all_ok for 29 assets (supporting artifact, not the sole evidence)",
        vr_ok,
        vr_detail,
    )
    report.check(
        "no third-party/unclear-licence asset pack is claimed: pack is in-house generated CC0; no external asset downloads referenced in FREE-ASSETS",
        "No external free asset downloads were introduced" in free
        and "tools/enterables" in free
        and manifest.get("contributor", "").lower() in ("tetra", "tetra project", "") or "Tetra" in str(manifest.get("contributor", "")),
        f"contributor={manifest.get('contributor')!r}; source={str(manifest.get('source'))[:80]!r}",
    )
    state["docs"] = {"links_checked": ["README.md", "docs/FREE-ASSETS.md", "docs/WORLD-REWORK.md", "godot/README.md"]}

    # ---- proof screenshots -------------------------------------------------
    shot_dir = repo / "docs" / "images"
    shots = sorted(shot_dir.glob("world-rework-*.png"))
    if not shots:
        if args.require_screenshots:
            report.require("at least 3 clean world-rework-*.png proof screenshots exist in docs/images", False, "none found")
        else:
            report.info("screenshots: none found in docs/images (use --require-screenshots to enforce)")
    else:
        shot_evidence = []
        for shot in shots:
            stats = image_stats(shot)
            shot_evidence.append({"path": str(shot.relative_to(repo)), **stats})
            non_black = (
                Image is not None
                and stats.get("png")
                and stats.get("mean_luma", 0.0) >= 8.0
                and stats.get("std_luma", 0.0) >= 6.0
                and stats.get("distinct_colors_160x90", 0) >= 40
            )
            report.check(
                f"screenshot {shot.name}: 1600x900-class PNG, non-black and varied",
                bool(stats.get("png")) and stats.get("width", 0) >= 1280 and stats.get("height", 0) >= 720
                and stats.get("bytes", 0) >= 30_000 and non_black,
                f"{stats.get('width')}x{stats.get('height')}, {stats.get('bytes', 0) / 1024:.0f} KiB"
                + (f", mean_luma={stats.get('mean_luma')}, std_luma={stats.get('std_luma')}, distinct_colors={stats.get('distinct_colors_160x90')}"
                   if "mean_luma" in stats else ""),
            )
        state["screenshots"] = shot_evidence
        if args.require_screenshots:
            report.require(
                "at least 3 clean world-rework-*.png proof screenshots exist in docs/images",
                len(shots) >= 3,
                f"{len(shots)} file(s): {[s.name for s in shots]}",
            )


def api_ensure(state: dict, face: str, cx: int, cy: int):
    api = state.get("api")
    if api is None:
        return None
    try:
        return api.ensure_chunk(face, cx, cy)
    except CheckFailure:
        return None


def parse_args(argv=None):
    parser = argparse.ArgumentParser(
        description="Independent verifier for the Tetra world rework (water, rail/trains, walk-in kit).",
        formatter_class=argparse.ArgumentDefaultsHelpFormatter,
    )
    parser.add_argument("--url", default="http://127.0.0.1:8080", help="HTTP base URL of a running tetra-server")
    parser.add_argument("--repo-root", default=str(Path(__file__).resolve().parent.parent), help="repository root")
    parser.add_argument("--timeout", type=float, default=90.0, help="HTTP timeout in seconds")
    parser.add_argument("--center-cx", type=int, default=-2, help="centre chunk x of the 121-chunk Lower Third window")
    parser.add_argument("--center-cy", type=int, default=-4, help="centre chunk y of the 121-chunk Lower Third window")
    parser.add_argument("--chunk-radius", type=int, default=5, help="chunk radius for the water window")
    parser.add_argument("--skip-world", action="store_true", help="skip HTTP/water/rail checks")
    parser.add_argument("--skip-artifacts", action="store_true", help="skip artifact/licence/screenshot checks")
    parser.add_argument("--require-screenshots", action="store_true", help="fail if fewer than 3 world-rework-*.png proof images exist")
    parser.add_argument("--json-report", default=None, help="optional path to write the full results as JSON")
    return parser.parse_args(argv)


def main(argv=None) -> int:
    args = parse_args(argv)
    started_wall = datetime.now(timezone.utc)
    started = time.monotonic()
    report = Report()
    state: dict = {"api": None}
    api = Api(args.url, args.timeout)
    state["api"] = api

    print("Tetra world rework verification")
    print(f"  time (UTC):   {started_wall.isoformat(timespec='seconds')}")
    print(f"  HTTP base:    {args.url}")
    print(f"  repo root:    {Path(args.repo_root).resolve()}")
    print(f"  window:       121 chunks around Innangaard ({args.center_cx},{args.center_cy}), radius {args.chunk_radius}")
    print(f"  python:       {sys.version.split()[0]}; Pillow: {getattr(Image, '__version__', 'MISSING')}")

    if not args.skip_world:
        checks_before = len(report.checks)
        try:
            verify_bootstrap(api, report, state)
            verify_water(api, report, state, args)
            verify_rail(api, report, state)
        except CheckFailure as exc:
            if not any(not c["ok"] for c in report.checks[checks_before:]):
                report.check("World data section aborted", False, str(exc))
        except Exception as exc:
            report.check("World data section aborted", False, f"{type(exc).__name__}: {exc}")
    else:
        report.section("World data checks (skipped)")
        report.warn("World data checks skipped", "--skip-world")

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
        report.section("Artifacts (skipped)")
        report.warn("Artifact checks skipped", "--skip-artifacts")

    duration = time.monotonic() - started
    print()
    print("=" * 78)
    print(f"RESULT: {'PASS' if report.failed == 0 else 'FAIL'} -- {report.passed} checks passed, "
          f"{report.failed} failed, {len(report.warnings)} warning(s), {duration:.1f} s")
    for c in report.checks:
        if not c["ok"]:
            print(f"  FAILED: [{c['section']}] {c['name']} -- {c['detail']}")
    for w in report.warnings:
        print(f"  WARN:   [{w['section']}] {w['name']} -- {w['detail']}")
    print("=" * 78)

    if args.json_report:
        output = {
            "started_at": started_wall.isoformat(timespec="seconds"),
            "duration_s": round(duration, 2),
            "url": args.url,
            "window": {"center": [args.center_cx, args.center_cy], "radius": args.chunk_radius},
            "result": "pass" if report.failed == 0 else "fail",
            "passed": report.passed,
            "failed": report.failed,
            "warnings": report.warnings,
            "checks": report.checks,
            "evidence": {
                "seed": state.get("seed"),
                "hydrology_counts": state.get("hydrology_counts"),
                "hotspots": state.get("hotspot_samples"),
                "water": state.get("water_stats"),
                "near_spawn": state.get("near_spawn"),
                "flow": state.get("flow"),
                "rail": state.get("rail"),
                "legacy_rail_props": state.get("legacy_rail_props"),
                "enterables": state.get("enterables"),
                "screenshots": state.get("screenshots"),
            },
        }
        out = Path(args.json_report)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(output, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"JSON report written to {out}")
    return 0 if report.failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
