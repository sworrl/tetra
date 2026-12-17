"""Run the isolated Godot 4.8 import/load check for the Tetra Walk-In Kit.

    python tools/enterables/run_godot_check.py [--godot PATH] [--keep]

Copies the exported enterables folder into `.tools/enterables-preview/godotcheck/`
(together with `godot_check/project.godot` + `check.gd`), imports the GLBs with
the real Godot importer, runs check.gd headless, and copies the report to
`.tools/enterables-preview/godot_report.json`.  Stdlib only.
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

TOOL_DIR = Path(__file__).resolve().parent
REPO_ROOT = TOOL_DIR.parents[1]
SRC = REPO_ROOT / "godot" / "assets" / "models" / "buildings" / "enterables"
CHECK_SRC = TOOL_DIR / "godot_check"
WORK = REPO_ROOT / ".tools" / "enterables-preview" / "godotcheck"
REPORT_OUT = REPO_ROOT / ".tools" / "enterables-preview" / "godot_report.json"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--godot", default=None)
    ap.add_argument("--keep", action="store_true")
    args = ap.parse_args()
    godot = args.godot
    if not godot:
        for cand in (REPO_ROOT / ".tools" / "godot" / "Godot_v4.8-stable_win64_console.exe",
                     REPO_ROOT / ".tools" / "godot" / "Godot_v4.8-stable_win64.exe"):
            if cand.exists():
                godot = str(cand)
                break
    if not godot or not Path(godot).exists():
        print("Godot 4.8 executable not found; pass --godot PATH")
        return 2

    if WORK.exists():
        shutil.rmtree(WORK)
    WORK.mkdir(parents=True)
    shutil.copy2(CHECK_SRC / "project.godot", WORK / "project.godot")
    shutil.copy2(CHECK_SRC / "check.gd", WORK / "check.gd")
    shutil.copytree(SRC, WORK / "assets" / "enterables")

    env = dict(os.environ)
    env["GODOT_SILENCE_ROOT_WARNING"] = "1"
    print("[godot] importing assets ...")
    r1 = subprocess.run([godot, "--headless", "--path", str(WORK), "--import"], capture_output=True, text=True, timeout=600, env=env)
    tail1 = (r1.stdout or "")[-600:] + (r1.stderr or "")[-600:]
    print("  import exit", r1.returncode)
    if r1.returncode != 0:
        print(tail1)
    print("[godot] running check.gd ...")
    r2 = subprocess.run([godot, "--headless", "--path", str(WORK), "--script", "res://check.gd"], capture_output=True, text=True, timeout=600, env=env)
    out = (r2.stdout or "") + "\n" + (r2.stderr or "")
    for line in out.splitlines():
        if "[godot]" in line or "failed:" in line or "ERROR" in line or "SCRIPT ERROR" in line or "godot report" in line:
            print(" ", line.strip())
    rep = WORK / "godot_report.json"
    if rep.exists():
        REPORT_OUT.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(rep, REPORT_OUT)
        data = json.loads(rep.read_text(encoding="utf-8"))
        print("[godot] report:", REPORT_OUT, "| assets_ok", data.get("assets_ok"), "/", data.get("assets_total"), "| all_ok", data.get("all_ok"))
        ok = r2.returncode == 0 and bool(data.get("all_ok"))
    else:
        print("[godot] no report written; exit", r2.returncode)
        print(out[-2000:])
        ok = False
    if not args.keep:
        pass
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
