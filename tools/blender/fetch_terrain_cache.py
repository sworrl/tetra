"""Cache the Rust gateway heightfield around the quarter for offline layout QA.

  python tools/blender/fetch_terrain_cache.py \
      [--base-url http://127.0.0.1:8080] [--face Innangaard] \
      [--x0 -140 --x1 90 --z0 -260 --z1 20] [--out .tools/recloyso-terrain.json]

Reads GET /api/godot/chunks/{face}/{cx}/{cy} for every chunk overlapping the
box and writes a compact dev-only cache `{ "cx,cy": [289 heights], ... }`.
`build_quarter_layout.py` and `validate_recloyso.py` use it to sample footprint
relief and to cross-check the `terrain_y` reference values in quarter.json.
The cache lives under .tools/ (git-ignored) and is never needed at runtime -
the Godot client always samples the live gateway itself.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
DEFAULT_OUT = os.path.join(REPO_ROOT, ".tools", "recloyso-terrain.json")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base-url", default="http://127.0.0.1:8080")
    ap.add_argument("--face", default="Innangaard")
    ap.add_argument("--x0", type=float, default=-140.0)
    ap.add_argument("--x1", type=float, default=90.0)
    ap.add_argument("--z0", type=float, default=-260.0)
    ap.add_argument("--z1", type=float, default=20.0)
    ap.add_argument("--out", default=DEFAULT_OUT)
    args = ap.parse_args()

    cx0, cx1 = math.floor(args.x0 / 32.0), math.floor(args.x1 / 32.0)
    cy0, cy1 = math.floor(args.z0 / 32.0), math.floor(args.z1 / 32.0)
    cache = {}
    failed = 0
    for cx in range(cx0, cx1 + 1):
        for cy in range(cy0, cy1 + 1):
            url = f"{args.base_url.rstrip('/')}/api/godot/chunks/{args.face}/{cx}/{cy}"
            try:
                with urllib.request.urlopen(url, timeout=30) as resp:
                    data = json.load(resp)
                h = data["terrain"]["heights"]
                if len(h) != 289:
                    raise ValueError(f"expected 289 heights, got {len(h)}")
                cache[f"{cx},{cy}"] = h
            except Exception as exc:  # pragma: no cover - network diagnostics
                failed += 1
                print(f"  FAIL {url}: {exc}")
            time.sleep(0.01)
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    with open(args.out, "w", encoding="utf-8") as fh:
        json.dump(cache, fh)
    print(f"wrote {args.out}: {len(cache)} chunks ({len(cache)*289} height samples), {failed} failed")
    if failed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
