# Tetra Windows desktop launchers

This directory contains the small native Windows launchers that replaced the old ~150 MB Bevy
clients on the desktop, plus their source, reproducible build/install/test scripts, and the
evidence/backup locations from the 2026-12-17 replacement.

**Status: installed and verified on the real desktop.**

- Desktop folder: `C:\Users\JustinEarl\OneDrive - Falcon Technix\Desktop`
  (resolved with `[Environment]::GetFolderPath('Desktop')`).
- Repo root baked into the launchers: `E:\Dev\GitHub\Tetra`.
- Backup of the old entries: `E:\Dev\GitHub\Tetra\.tools\desktop-backup-20261217-112429\`.
- Full launcher test run: **27 passed / 0 failed** —
  evidence in `E:\Dev\GitHub\Tetra\.tools\desktop-launcher-test-20261217-113604\summary.txt`.

---

## 1. What was replaced

| Desktop entry | Before | After |
|---|---|---|
| `Tetra.exe` | old Bevy client, 159,125,567 bytes, SHA-256 `A807A2F91998543696F81AA418D1157B7DFA8ABA2EAC3D42E3C3C6C4E9C862E0` | Tetra Dev Launcher, **431,616 bytes**, SHA-256 `D5A9D890113BFC1E9215274EF0E004AD21FA4E788F0BFB02A7C4340FCC25BCBD` |
| `Tetra-new.exe` | old Bevy client, 155,931,944 bytes, SHA-256 `96072B4B9FC76D5F1B43600F5A69368784B27866A42C1F5019A77B957D37CB41` | identical Tetra Dev Launcher build, **431,616 bytes**, same SHA-256 `D5A9D8…25BCBD` |
| `Tetra Admin.lnk` | old link, 2,194 bytes, SHA-256 `8529F15D67AA2B2B366AC6601A1434F9B34FE3992C4ACDAD1E7308E93705080D` | recreated link, 2,194 bytes, SHA-256 `B947CB1FFE092044C80E3EACDA452FDA4EF9020A9206D85CEBCFFD212C267BFB` |

The recreated admin shortcut resolves to:

- Target: `C:\Users\JustinEarl\AppData\Local\TetraAdmin\TetraAdmin.exe`
- Arguments: none
- Working directory: `C:\Users\JustinEarl\AppData\Local\TetraAdmin`
- Icon: `C:\Users\JustinEarl\AppData\Local\TetraAdmin\tetra-icon.ico,0`
- Description: `Tetra Private Device-Bound Admin Console`
- Window style: 1 (normal)

### Admin binary

The repo's `tetra-admin` was rebuilt in release mode in an isolated target dir
(`.tools\desktop-admin-release-target`) and installed after the fresh binary passed its own
`--smoke-test` from staging. The existing known-working admin exe passed the same smoke test
before replacement as a baseline.

| Admin exe | Size | SHA-256 |
|---|---|---|
| Old (backed up) | 15,627,206 bytes | `93E75F162317452B1800BA28EB41E214988D76CDD1F8FE6CC6428555224A528C` |
| Fresh release build (installed) | 15,673,837 bytes | `9ACED98588E239F4D78711F6B99B5D0DDE25299F9254D715796F19A8B17EBAE7` |

`config.json`, `device.key.dpapi`, `known_hosts`, `tetra-icon.ico`, `tunnel_ed25519`,
`tunnel_ed25519.pub` were **not modified** — their pre/post SHA-256 values match (see
`post-state.json`).

### Intentionally untouched

- `Desktop\data\local_identity.txt` (64 bytes, mtime 2026-12-02T04:26:43Z) and
  `Desktop\data\local_profile.json` (341 bytes, mtime 2026-12-07T00:06:36Z) were not written.
  Current hashes are recorded in `post-state.json` under `desktopDataFiles`.
- All other 22 top-level desktop entries (other shortcuts, `desktop.ini`, `data`) are unchanged:
  name, size and last-write time in `post-state.json` vs `pre-state.json` show 0 differences.
  No entries were added or removed.
- Only these paths were written: the two desktop launchers, `Tetra Admin.lnk`,
  `%LOCALAPPDATA%\TetraAdmin\TetraAdmin.exe`, repo `tools\windows\**`, repo `data\*` logs/data
  created by launcher runs, and `.tools\` backup/evidence/build dirs.

---

## 2. Backup

`E:\Dev\GitHub\Tetra\.tools\desktop-backup-20261217-112429\` (git-ignored via `.tools/`):

| File | What it is |
|---|---|
| `Tetra.exe` | original 159,125,567-byte desktop exe |
| `Tetra-new.exe` | original 155,931,944-byte desktop exe |
| `Tetra Admin.lnk` | original shortcut |
| `TetraAdmin.exe` | original 15,627,206-byte admin exe |
| `SHA256SUMS.txt` | SHA-256 of the four backed-up originals |
| `pre-state.json` | timestamped snapshot before replacement: hashes/sizes, shortcut fields, full desktop listing, full admin-dir listing with hashes |
| `post-state.json` | snapshot after replacement: new hashes/sizes, shortcut fields, verification that other desktop/admin files did not change |
| `admin-release-build.log` | `cargo build --release -p tetra-admin` output |
| `admin-smoke-before.json` | smoke result of the old admin exe (exit 0) |
| `admin-smoke-fresh-staged.json` | smoke result of the new exe run from its build dir before install (exit 0) |
| `post-install\admin-smoke-installed.json` | smoke result of the installed new admin exe (exit 0) |
| `post-install\Tetra.exe.check.report.txt`, `Tetra-new.exe.check.report.txt` | `--check` reports from the two installed desktop exes |
| `post-install\error-paths\` | evidence for missing-server and unhealthy-port error handling |

`SHA256SUMS.txt` of the backup:

```
A807A2F91998543696F81AA418D1157B7DFA8ABA2EAC3D42E3C3C6C4E9C862E0  Tetra.exe
96072B4B9FC76D5F1B43600F5A69368784B27866A42C1F5019A77B957D37CB41  Tetra-new.exe
8529F15D67AA2B2B366AC6601A1434F9B34FE3992C4ACDAD1E7308E93705080D  Tetra Admin.lnk
93E75F162317452B1800BA28EB41E214988D76CDD1F8FE6CC6428555224A528C  TetraAdmin.exe
```

---

## 3. How the launcher behaves

Double-clicking `Tetra.exe` **or** `Tetra-new.exe` (identical builds; default handle `TetraDev`)
runs this sequence, with no console window (Windows GUI subsystem):

1. Resolve the repo root (baked-in compile-time default `E:\Dev\GitHub\Tetra`, overridable with
   `--root=<dir>` or env `TETRA_REPO_ROOT`; falls back to auto-detection from the exe/cwd).
2. Probe `http://127.0.0.1:<port>/api/godot/bootstrap` (default port `8080`).
   - **Healthy Tetra gateway already answering → reuse it.** Never kills/restarts a server.
     (If the current 8080 server is the root-run integration instance, it is simply reused.)
   - Port listening but *not* a healthy gateway → waits a 3 s grace window for a mid-startup
     gateway, then shows an actionable native error box/log and **does not kill the unknown
     process**.
   - Nothing listening → validate and start the dev server (step 3).
3. Start the server **detached/hidden** with `CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP`:
   - exe: `<root>\target\debug\tetra-server.exe`
   - cwd: `<root>`
   - env: `TETRA_BIND=127.0.0.1:<port>`, `TETRA_DB=<data-dir>\tetra.db`,
     `TETRA_DEV_MODE=true`, `TETRA_WEB_DIR=<root>\web`
     (ambient `TETRA_SEED` / `TETRA_ADMIN_*` are removed so the local dev server is deterministic;
     `RUST_LOG` defaults to `info` if unset)
   - stdout → `<data-dir>\dev-server.stdout.log`, stderr → `<data-dir>\dev-server.stderr.log`
     (both appended; `data\` is created if missing)
   - waits up to `--timeout` seconds (default 45) for the gateway to become ready, checking the
     child for early exit; on early exit it re-probes for up to 6 s in case a simultaneous second
     launcher won the port (double-click race) and reuses that gateway. On timeout it terminates
     only the server process it spawned and reports the log tails.
4. Launch the Godot 4.8 client from `<root>\godot`:

   ```
   <root>\.tools\godot\Godot_v4.8-stable_win64.exe --path <root>\godot --
       --autoconnect --name=TetraDev --region=LowerThird
       --server-url=ws://127.0.0.1:<port>/ws --http-url=http://127.0.0.1:<port>
       --log-file=<data-dir>\godot-dev.log
   ```

   (`--name` / `--region` are overridable; `--headless`, `--quit-after=<secs>` and
   `--no-mouse-capture` are passed through for unattended tests.)
5. The launcher waits 1.2 s and reports an error box if Godot exited immediately with a
   non-zero status; otherwise it logs the Godot PID and exits 0. The Godot window and the
   detached dev server keep running independently.

The spawned dev server **keeps running after the launcher / game exits** (normal dev-server
behaviour). Stop it from Task Manager or `Stop-Process -Name tetra-server` when needed.

### Failures

Native `MessageBoxW` error box (title "Tetra Dev Launcher") with the specific problem, likely
cause and log paths, plus the same detail in `<data-dir>\dev-launcher.log`. `--check` and
`--no-message-box` never show a box. Exit codes: `0` success, `1` launch/check failure,
`2` argument error.

### Logs (default data dir = `E:\Dev\GitHub\Tetra\data`)

| Log | Contents |
|---|---|
| `data\dev-launcher.log` | timestamped launcher decisions, probe results, PIDs, errors |
| `data\dev-server.stdout.log` | detached server stdout (including tracing `INFO` lines, appended) |
| `data\dev-server.stderr.log` | detached server stderr (appended) |
| `data\godot-dev.log` | Godot client `[TETRA]` event log (passed via `--log-file`) |
| `data\godot.stdout.log`, `data\godot.stderr.log` | Godot engine stdout/stderr (appended) |

`--data-dir=<dir>` moves all of the above (and the default DB) to another directory; used by
tests so they never touch the real DB/logs.

---

## 4. CLI

Run `Tetra.exe --help` for the full text. Summary:

| Option | Meaning |
|---|---|
| `--check`, `--dry-run` | Validate paths + endpoint and print the launch plan. Does **not** start the server or Godot or open a window. Exit 0 = ready, 1 = problem. May create the data dir + launcher log. |
| `--check-out=<file>` | Also write the `--check` key=value report to a file. |
| `--port=<n>` | Server port, default 8080. |
| `--name=<handle>` | Handle passed to Godot, default `TetraDev` (letters/digits/`_-.`, ≤24 chars). |
| `--region=<r>` | `LowerThird` (default), `MolstadtOutskirts`, `RailCorridor`, `ChasmaFrontier`. |
| `--root=<dir>` | Repo root override (env `TETRA_REPO_ROOT` also works). |
| `--server=<exe>` / `--godot=<exe>` / `--project=<dir>` | Override the server / Godot exe / project dir. |
| `--db=<file>` / `--web=<dir>` / `--data-dir=<dir>` / `--log=<file>` | Override DB, web dir, data dir, launcher log. |
| `--timeout=<secs>` | Gateway wait after starting the server, default 45. |
| `--headless`, `--quit-after=<secs>`, `--no-mouse-capture` | Test-friendly Godot flags (headless engine / auto-quit / don't capture mouse). |
| `--no-client` | Ensure the server is ready, then exit without launching Godot. |
| `--no-message-box` | Suppress error message boxes (automation). |
| `-h`, `--help`, `--version` | Usage / version. |

Notes for scripting: a GUI-subsystem exe's stdout is not attached to a PowerShell console by
default, so use `--check-out=<file>` (or `Start-Process -RedirectStandardOutput`). In
PowerShell, `Start-Process -Wait` waits for **descendant** processes too; because a real launch
detaches a long-lived server, tests should use `Start-Process -PassThru` and
`$p.WaitForExit(...)` instead (as `test-launcher.ps1` does).

---

## 5. Build (reproducible, offline, no crates)

Requirements: Windows 10/11 and a Rust toolchain (`rustc` tested with **1.100.0**). The launcher
only uses `std` plus `user32.dll` (for `MessageBoxW`); there are **no Cargo dependencies** and
no network access is needed.

```powershell
pwsh -File E:\Dev\GitHub\Tetra\tools\windows\build.ps1
```

- Invokes `rustc --edition=2021 -C opt-level=s -C lto=yes -C codegen-units=1 -C panic=abort -C strip=symbols`.
- Bakes the repo root into the binary (`TETRA_DEFAULT_REPO_ROOT`) and writes
  `tools\windows\bin\Tetra.exe` plus an identical `tools\windows\bin\Tetra-new.exe`
  (431,616 bytes each, SHA-256 `D5A9D890…25BCBD` at the time of install).
- `-OutDir`, `-RepoRoot`, `-Version` are available for other build locations / repo roots.
- The binaries are git-ignored (`*.exe` in `.gitignore`); rebuild with the command above.

Alternative raw command:
`$env:TETRA_DEFAULT_REPO_ROOT='E:\Dev\GitHub\Tetra'; rustc --edition=2021 -C opt-level=s -C lto=yes -C codegen-units=1 -C panic=abort -C strip=symbols -o tools\windows\bin\Tetra.exe tools\windows\src\main.rs`

### Install on the desktop / recreate the Admin shortcut

```powershell
# Full install (back up current entries, copy both launchers, recreate the Admin shortcut):
pwsh -File tools\windows\install-desktop.ps1

# Same, pinning the backup directory and replacing the admin exe with a fresh build:
pwsh -File tools\windows\install-desktop.ps1 `
  -BackupDir .tools\desktop-backup-20261217-112429 `
  -AdminExe .tools\desktop-admin-release-target\release\tetra-admin.exe
```

`install-desktop.ps1` only touches the three authorized desktop entries (and
`TetraAdmin.exe` when `-AdminExe` is given). It backs up first, verifies SHA-256 after every
copy, recreates `Tetra Admin.lnk` via `WScript.Shell` (restoring the backup link if creation
fails), and verifies shortcut target/working dir/icon exist. Re-running with the same
`-BackupDir` verifies rather than overwrites the existing backup. `-SkipDesktopLaunchers`,
`-SkipAdminLink`, `-SkipAdminExe` allow partial runs.

---

## 6. Tests and evidence

`tools\windows\test-launcher.ps1` is safe to run: it never touches the live 8080 server (only
read-only `--check` probes), never opens an interactive Godot window (client runs with
`--headless --no-mouse-capture --quit-after=N`), uses port **18089** with an isolated
`--data-dir` (temp DB/logs under `.tools\desktop-launcher-test-<timestamp>\`), verifies the
spawned test server's PID/command line, and stops only that test server at the end.

```powershell
pwsh -File E:\Dev\GitHub\Tetra\tools\windows\test-launcher.ps1
```

### Final run — 27/27 pass (2026-12-17)

Evidence: `E:\Dev\GitHub\Tetra\.tools\desktop-launcher-test-20261217-113604\`
(`summary.txt`, `check-live.report.txt`, `check-free-port.report.txt`, `launch-headless.*`,
`reuse-no-client.*`, `data\dev-launcher.log`, `data\dev-server.*.log`, `data\godot-dev.log`, temp DB).

| Check | Result |
|---|---|
| `--check` on live port 8080 | exit 0, `result=OK`, `action=reuse-server`, `gateway_probe=healthy (HTTP 200, protocol_version=1)` |
| `--check` on free override port 18089 | exit 0, `result=OK`, `action=would-start-server`, `port_bind_test=available`, no listener left |
| Real launch on 18089 (isolated data dir) | launcher exit 0; spawned dev server pid 30772; gateway ready; spawned headless Godot pid 37772 |
| Dev server log | `starting public listener on 127.0.0.1:18089 (seed=4207374, db=<temp>…)` |
| Headless Godot log | `WebSocket open`, `Welcome received … name=LauncherSmoke`, `Bootstrap`, `World ready in 0.86s`, `Shutdown: … world_ready=true`, `ticks_received=119`, `gate_requests=122 gate_failures=0` (connected to overridden `ws://127.0.0.1:18089/ws`) |
| Second invocation (`--no-client` on 18089) | exit 0; log `reusing healthy Tetra dev gateway`; no second server spawned; original pid 30772 still alive and reused |
| Cleanup | only test server pid 30772 stopped (verified command line); port 18089 closed; live port 8080 still up and untouched |

Earlier harness iterations (kept for audit under `.tools\`): `desktop-launcher-test-20261217-112808`
and `-113240` — the launcher itself succeeded there (server ready in 504 ms, Godot `Welcome
received`/`World ready`/`Shutdown` at 12 s), but the test harness hung waiting on process
stdout/descendants; fixed in `test-launcher.ps1` by using `Start-Process -PassThru` +
`WaitForExit(ms)` with file redirection. The clean `-113604` run is the authoritative result.

### Installed-entry checks (directly against the desktop files)

Evidence: backup `post-install\`.

| Check | Result |
|---|---|
| Desktop `Tetra.exe --check` | exit 0, `result=OK`, `action=reuse-server` |
| Desktop `Tetra-new.exe --check` | exit 0, `result=OK`, `action=reuse-server` |
| Installed admin `TetraAdmin.exe --smoke-test <out>` (cwd = admin dir) | exit 0, JSON `status=ok`, `device_id=tetra-pc-af079e3f4071`, `seed=4207374`, `season=Bloom`, `weather=Blistering Clear`, `global_vilhaelmite_pct=18.5`, `accounts_count=0`, `online_players=0`, `modified_chunks=0` |
| `WScript.Shell` shortcut fields | target/wd/icon/description/window style as listed in §1; target and icon files exist |
| File hashes | desktop launchers == `tools\windows\bin\*` == `D5A9D890…25BCBD`; admin == fresh release build `9ACED985…7EBAE7` |
| Untouched files | 22 other desktop entries unchanged; 6 non-exe admin files unchanged; `Desktop\data\local_identity.txt` and `local_profile.json` unchanged |

Admin smoke-test runs: old exe exit 0 (`admin-smoke-before.json`), new exe from staging exit 0
(`admin-smoke-fresh-staged.json`), installed new exe exit 0 (`post-install\admin-smoke-installed.json`).

### Error-path checks (installed desktop `Tetra.exe`, isolated data dir)

Evidence: backup `post-install\error-paths\`.

| Scenario | Result |
|---|---|
| `--check --port=18090 --server=C:\NoSuchDir\tetra-server.exe` (free port) | exit 1, `result=FAIL`, issue: `Dev server binary not found: … build it with: cargo build -p tetra-server` |
| `--check --port=18091` with a non-Tetra HTTP listener | exit 1, `action=blocked-unhealthy-gateway`, issue explains port is in use by a non-healthy gateway |
| Real launch attempt on 18091 (`--no-message-box`) | exit 1 with actionable stderr/log; dummy listener process was **still alive** (launcher did not kill it) |
| Cleanup | dummy listener was stopped by the test itself; port 18091 closed; live 8080 remained healthy (`200`) |

### Live-server safety during all tests

The root-run server on `127.0.0.1:8080` was only ever probed read-only. Test servers were started
only on override port `18089`, with temp DB under `.tools\…\data\tetra.db`, and the only PIDs
ever stopped were those two test servers (recorded and verified by the launcher/test script:
pids 40680 from the aborted first run, 48508 from the aborted second run, 30772 from the clean
run). Root-owned/other `tetra-server.exe` processes were never signalled.

---

## 7. Admin rebuild details

```powershell
$env:CARGO_TARGET_DIR = 'E:\Dev\GitHub\Tetra\.tools\desktop-admin-release-target'
cargo build --release -p tetra-admin
# -> .tools\desktop-admin-release-target\release\tetra-admin.exe   (15,673,837 bytes)
```

- Build finished in 39 s; full log: backup `admin-release-build.log`.
- The fresh binary was smoke-tested from its build path first, then installed via
  `install-desktop.ps1 -AdminExe …`, then smoke-tested again from the admin dir.
- If a future rebuild fails, leave the installed exe alone (or restore
  `.tools\desktop-backup-20261217-112429\TetraAdmin.exe`) and only recreate the shortcut with
  `install-desktop.ps1 -SkipDesktopLaunchers -SkipAdminExe`.
- The isolated target dir `.tools\desktop-admin-release-target` is kept for audit and can be
  deleted at any time (it is git-ignored).

---

## 8. Caveats / notes

- **Both desktop launchers are byte-identical.** They open the same local dev client with handle
  `TetraDev` on `127.0.0.1:8080`. Use `--name=<other>` if you want a distinct handle.
- The launcher **reuses whatever healthy Tetra gateway is on the port**, including root's
  current server using `.tools\integration\tetra.db`. Only when no healthy gateway answers does
  it start `target\debug\tetra-server.exe` on the canonical local dev DB `data\tetra.db`. If
  root restarts 8080 with the canonical DB before handoff, double-click just reuses it.
- The launcher does not start the server with an admin listener (`TETRA_ADMIN_*` are stripped);
  the private admin console still uses its own SSH tunnel via `Tetra Admin.lnk`.
- If something else owns 8080, the launcher refuses to kill it and shows an error; pass
  `--port=<n>` to run the dev client on another port instead.
- A server spawned by the launcher is detached and intentionally outlives the launcher/Godot.
  Use Task Manager or `Stop-Process -Name tetra-server` to stop it.
- The old launchers are only preserved in the backup directory above (not on the desktop).
- Desktop folder is OneDrive-backed; files are written locally and sync as usual.
- `Tetra.exe` / `Tetra-new.exe` source is `src\main.rs`; editing the repo root requires rebuilding
  (or use `--root=` / `TETRA_REPO_ROOT`).
