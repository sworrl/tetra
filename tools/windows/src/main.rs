//! Tetra Dev Launcher — tiny native Windows launcher for the local Godot dev client.
//!
//! Built with plain `rustc` (std only, no crates) so it can be reproduced offline:
//!   tools\windows\build.ps1
//!
//! Behaviour (normal double-click):
//!   1. If `http://127.0.0.1:<port>/api/godot/bootstrap` is already a healthy Tetra gateway,
//!      reuse it (never kills or restarts a running server).
//!   2. Otherwise start `<repo>\target\debug\tetra-server.exe` detached/hidden with the local dev
//!      environment (TETRA_BIND / TETRA_DB / TETRA_DEV_MODE / TETRA_WEB_DIR), logging to
//!      `<data>\dev-server.stdout.log` and `<data>\dev-server.stderr.log`, then wait for the
//!      gateway to become ready.
//!   3. Launch the Godot 4.8 client from `<repo>\godot` with
//!      `--autoconnect --name=<handle> --region=<region> --server-url=ws://127.0.0.1:<port>/ws`.
//!   Errors are written to `<data>\dev-launcher.log` and shown in a native message box.
//!
//! `--check` / `--dry-run` validates paths, the endpoint and the planned launch without
//! starting a server or opening any window (only the data dir + launcher log are touched).

#![windows_subsystem = "windows"]

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const APP_NAME: &str = "Tetra Dev Launcher";
const VERSION: &str = match option_env!("TETRA_LAUNCHER_VERSION") {
    Some(v) => v,
    None => "1.0.0",
};
const DEFAULT_REPO_ROOT: &str = match option_env!("TETRA_DEFAULT_REPO_ROOT") {
    Some(v) => v,
    None => "",
};

const DEFAULT_PORT: u16 = 8080;
const DEFAULT_HANDLE: &str = "TetraDev";
const DEFAULT_REGION: &str = "LowerThird";
const DEFAULT_TIMEOUT_SECS: u64 = 45;
const REGIONS: [&str; 4] = ["LowerThird", "MolstadtOutskirts", "RailCorridor", "ChasmaFrontier"];

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

// ---------------------------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct Parsed {
    check: bool,
    no_message_box: bool,
    no_client: bool,
    headless: bool,
    no_mouse_capture: bool,
    root: Option<PathBuf>,
    port: Option<u16>,
    name: Option<String>,
    region: Option<String>,
    server_exe: Option<PathBuf>,
    godot_exe: Option<PathBuf>,
    project_dir: Option<PathBuf>,
    db_path: Option<PathBuf>,
    web_dir: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    log_path: Option<PathBuf>,
    check_out: Option<PathBuf>,
    timeout: Option<u64>,
    quit_after: Option<u64>,
}

struct Options {
    check: bool,
    no_message_box: bool,
    no_client: bool,
    headless: bool,
    no_mouse_capture: bool,
    root: PathBuf,
    port: u16,
    name: String,
    region: String,
    server_exe: PathBuf,
    godot_exe: PathBuf,
    project_dir: PathBuf,
    db_path: PathBuf,
    web_dir: PathBuf,
    data_dir: PathBuf,
    log_path: PathBuf,
    check_out: Option<PathBuf>,
    timeout: Duration,
    quit_after: Option<u64>,
    raw_args: Vec<String>,
    invocation: String,
}

impl Options {
    fn server_stdout_log(&self) -> PathBuf {
        self.data_dir.join("dev-server.stdout.log")
    }
    fn server_stderr_log(&self) -> PathBuf {
        self.data_dir.join("dev-server.stderr.log")
    }
    fn godot_stdout_log(&self) -> PathBuf {
        self.data_dir.join("godot.stdout.log")
    }
    fn godot_stderr_log(&self) -> PathBuf {
        self.data_dir.join("godot.stderr.log")
    }
    fn godot_event_log(&self) -> PathBuf {
        self.data_dir.join("godot-dev.log")
    }
}

fn usage_text() -> String {
    format!(
        "{APP_NAME} {VERSION}\n\
Tiny native launcher for the local Tetra Godot dev client (no console window).\n\
\n\
USAGE\n\
  Tetra.exe [options]\n\
\n\
NORMAL DOUBLE-CLICK BEHAVIOUR\n\
  1. Reuse http://127.0.0.1:8080/api/godot/bootstrap if it is already a healthy Tetra gateway.\n\
  2. Otherwise start target\\debug\\tetra-server.exe detached with the local dev DB/web dir\n\
     and wait for the gateway to become ready.\n\
  3. Launch Godot 4.8 on godot\\ with --autoconnect (handle TetraDev, region LowerThird).\n\
  Failures appear in a native message box and in data\\dev-launcher.log.\n\
\n\
OPTIONS\n\
  --check, --dry-run       Validate paths + endpoint and print the launch plan. Never starts\n\
                           the server or Godot and never opens a window (may create the\n\
                           data dir and launcher log). Exit 0 = ready, 1 = problem.\n\
  --check-out=<file>       Also write the --check report to <file> (stable machine-readable\n\
                           key=value lines; useful from PowerShell where a GUI exe's stdout\n\
                           is not attached to the console).\n\
  --port=<n>               Dev server port (default {DEFAULT_PORT}).\n\
  --name=<handle>          Character handle passed to Godot (default {DEFAULT_HANDLE}).\n\
  --region=<name>          LowerThird | MolstadtOutskirts | RailCorridor | ChasmaFrontier.\n\
  --root=<dir>             Tetra repo root (default: baked-in repo path; env TETRA_REPO_ROOT).\n\
  --server=<exe>           Override target\\debug\\tetra-server.exe.\n\
  --godot=<exe>            Override .tools\\godot\\Godot_v4.8-stable_win64.exe.\n\
  --project=<dir>          Override the Godot project dir (default <root>\\godot).\n\
  --db=<file>              Override the local dev DB (default <data-dir>\\tetra.db).\n\
  --web=<dir>              Override the web dir passed as TETRA_WEB_DIR (default <root>\\web).\n\
  --data-dir=<dir>         Override the data dir used for logs + default DB (default <root>\\data).\n\
  --log=<file>             Override the launcher log (default <data-dir>\\dev-launcher.log).\n\
  --timeout=<secs>         Seconds to wait for the gateway after starting it (default {DEFAULT_TIMEOUT_SECS}).\n\
  --headless               Add Godot's --headless engine flag (safe unattended smoke tests).\n\
  --quit-after=<secs>      Pass --quit-after=<secs> to Godot's client args (test convenience).\n\
  --no-mouse-capture       Pass --no-mouse-capture to Godot (unattended checks).\n\
  --no-client              Ensure the server is ready but do not launch Godot.\n\
  --no-message-box         Suppress error message boxes (automation / tests).\n\
  -h, --help               Show this help and exit.\n\
  --version                Show version and exit.\n\
\n\
LOGS\n\
  <data-dir>\\dev-launcher.log        launcher decisions and errors\n\
  <data-dir>\\dev-server.stdout.log   detached server stdout (appended)\n\
  <data-dir>\\dev-server.stderr.log   detached server stderr (appended)\n\
  <data-dir>\\godot.stdout.log / godot.stderr.log / godot-dev.log   client logs\n\
\n\
ENVIRONMENT (server child only)\n\
  TETRA_BIND=127.0.0.1:<port>  TETRA_DB=<db>  TETRA_DEV_MODE=true  TETRA_WEB_DIR=<web>\n\
\n\
NOTES\n\
  * A healthy gateway is always reused; the launcher never kills or restarts a server.\n\
  * The spawned dev server is detached and keeps running after the launcher exits (expected\n\
    for a dev server). Stop it from Task Manager or: Stop-Process -Name tetra-server.\n\
  * If the port is held by something that is not a healthy Tetra gateway, the launcher shows\n\
    an actionable error instead of killing the unknown process.\n"
    )
}

fn take_value(
    key: &str,
    inline: Option<String>,
    args: &[String],
    i: &mut usize,
) -> Result<String, String> {
    match inline {
        Some(v) => {
            if v.is_empty() {
                Err(format!("Missing value for {key}"))
            } else {
                Ok(v)
            }
        }
        None => {
            *i += 1;
            if *i >= args.len() {
                Err(format!("Missing value for {key}"))
            } else {
                Ok(args[*i].clone())
            }
        }
    }
}

fn reject_inline(key: &str, inline: &Option<String>) -> Result<(), String> {
    if inline.is_some() {
        Err(format!("{key} does not take a value"))
    } else {
        Ok(())
    }
}

fn parse_args(args: &[String]) -> Result<Parsed, String> {
    let mut p = Parsed::default();
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        let (key, inline) = match arg.split_once('=') {
            Some((k, v)) => (k, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        match key {
            "--check" | "--dry-run" => {
                reject_inline(key, &inline)?;
                p.check = true;
            }
            "--no-message-box" => {
                reject_inline(key, &inline)?;
                p.no_message_box = true;
            }
            "--no-client" => {
                reject_inline(key, &inline)?;
                p.no_client = true;
            }
            "--headless" => {
                reject_inline(key, &inline)?;
                p.headless = true;
            }
            "--no-mouse-capture" => {
                reject_inline(key, &inline)?;
                p.no_mouse_capture = true;
            }
            "--root" | "--repo-root" => {
                let v = take_value(key, inline, args, &mut i)?;
                p.root = Some(PathBuf::from(v));
            }
            "--port" => {
                let v = take_value(key, inline, args, &mut i)?;
                let port: u16 = v
                    .trim()
                    .parse()
                    .map_err(|_| format!("Invalid --port '{v}' (expected 1-65535)"))?;
                if port == 0 {
                    return Err("Invalid --port 0 (expected 1-65535)".to_string());
                }
                p.port = Some(port);
            }
            "--name" => {
                let v = take_value(key, inline, args, &mut i)?;
                let name = v.trim().to_string();
                if name.is_empty() {
                    return Err("--name must not be empty".to_string());
                }
                if name.chars().count() > 24 {
                    return Err("--name must be 24 characters or fewer".to_string());
                }
                if !name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
                {
                    return Err(format!(
                        "Invalid --name '{name}' (use letters, digits, '_', '-', '.')"
                    ));
                }
                p.name = Some(name);
            }
            "--region" => {
                let v = take_value(key, inline, args, &mut i)?;
                let region = REGIONS
                    .iter()
                    .find(|r| r.eq_ignore_ascii_case(v.trim()))
                    .ok_or_else(|| {
                        format!(
                            "Invalid --region '{v}' (expected one of: {})",
                            REGIONS.join(", ")
                        )
                    })?;
                p.region = Some((*region).to_string());
            }
            "--server" => {
                let v = take_value(key, inline, args, &mut i)?;
                p.server_exe = Some(PathBuf::from(v));
            }
            "--godot" => {
                let v = take_value(key, inline, args, &mut i)?;
                p.godot_exe = Some(PathBuf::from(v));
            }
            "--project" => {
                let v = take_value(key, inline, args, &mut i)?;
                p.project_dir = Some(PathBuf::from(v));
            }
            "--db" => {
                let v = take_value(key, inline, args, &mut i)?;
                p.db_path = Some(PathBuf::from(v));
            }
            "--web" => {
                let v = take_value(key, inline, args, &mut i)?;
                p.web_dir = Some(PathBuf::from(v));
            }
            "--data-dir" => {
                let v = take_value(key, inline, args, &mut i)?;
                p.data_dir = Some(PathBuf::from(v));
            }
            "--log" => {
                let v = take_value(key, inline, args, &mut i)?;
                p.log_path = Some(PathBuf::from(v));
            }
            "--check-out" | "--report" => {
                let v = take_value(key, inline, args, &mut i)?;
                p.check_out = Some(PathBuf::from(v));
            }
            "--timeout" => {
                let v = take_value(key, inline, args, &mut i)?;
                let secs: u64 = v
                    .trim()
                    .parse()
                    .map_err(|_| format!("Invalid --timeout '{v}' (expected seconds)"))?;
                if !(1..=600).contains(&secs) {
                    return Err("--timeout must be between 1 and 600 seconds".to_string());
                }
                p.timeout = Some(secs);
            }
            "--quit-after" => {
                let v = take_value(key, inline, args, &mut i)?;
                let secs: u64 = v
                    .trim()
                    .parse()
                    .map_err(|_| format!("Invalid --quit-after '{v}' (expected seconds)"))?;
                if secs > 86_400 {
                    return Err("--quit-after must be 86400 seconds or fewer".to_string());
                }
                p.quit_after = Some(secs);
            }
            _ => {
                return Err(format!(
                    "Unknown argument: {arg}\nRun with --help for usage."
                ));
            }
        }
        i += 1;
    }
    Ok(p)
}

fn absolutize(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        match env::current_dir() {
            Ok(cwd) => cwd.join(p),
            Err(_) => p.to_path_buf(),
        }
    }
}

fn auto_detect_root() -> Option<PathBuf> {
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            starts.push(dir.to_path_buf());
        }
    }
    if let Ok(cwd) = env::current_dir() {
        starts.push(cwd);
    }
    for start in starts {
        let mut cur: Option<&Path> = Some(start.as_path());
        for _ in 0..8 {
            if let Some(d) = cur {
                if d.join("godot").join("project.godot").is_file()
                    && d.join("target").join("debug").join("tetra-server.exe").is_file()
                {
                    return Some(d.to_path_buf());
                }
                cur = d.parent();
            } else {
                break;
            }
        }
    }
    None
}

fn choose_root(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(r) = explicit {
        return absolutize(&r);
    }
    if let Ok(r) = env::var("TETRA_REPO_ROOT") {
        if !r.trim().is_empty() {
            return absolutize(Path::new(r.trim()));
        }
    }
    if !DEFAULT_REPO_ROOT.is_empty() {
        let baked = PathBuf::from(DEFAULT_REPO_ROOT);
        if baked.is_dir() {
            return baked;
        }
    }
    if let Some(found) = auto_detect_root() {
        return found;
    }
    if !DEFAULT_REPO_ROOT.is_empty() {
        return PathBuf::from(DEFAULT_REPO_ROOT);
    }
    absolutize(Path::new("."))
}

fn resolve_options(p: Parsed, raw_args: &[String], invocation: &str) -> Result<Options, String> {
    let root = choose_root(p.root);
    let data_dir = p
        .data_dir
        .map(|x| absolutize(&x))
        .unwrap_or_else(|| root.join("data"));
    let db_path = p
        .db_path
        .map(|x| absolutize(&x))
        .unwrap_or_else(|| data_dir.join("tetra.db"));
    let web_dir = p.web_dir.map(|x| absolutize(&x)).unwrap_or_else(|| root.join("web"));
    let server_exe = p
        .server_exe
        .map(|x| absolutize(&x))
        .unwrap_or_else(|| root.join("target").join("debug").join("tetra-server.exe"));
    let godot_exe = p.godot_exe.map(|x| absolutize(&x)).unwrap_or_else(|| {
        root.join(".tools")
            .join("godot")
            .join("Godot_v4.8-stable_win64.exe")
    });
    let project_dir = p
        .project_dir
        .map(|x| absolutize(&x))
        .unwrap_or_else(|| root.join("godot"));
    let log_path = p
        .log_path
        .map(|x| absolutize(&x))
        .unwrap_or_else(|| data_dir.join("dev-launcher.log"));
    let check_out = p.check_out.map(|x| absolutize(&x));

    Ok(Options {
        check: p.check,
        no_message_box: p.no_message_box,
        no_client: p.no_client,
        headless: p.headless,
        no_mouse_capture: p.no_mouse_capture,
        root,
        port: p.port.unwrap_or(DEFAULT_PORT),
        name: p.name.unwrap_or_else(|| DEFAULT_HANDLE.to_string()),
        region: p.region.unwrap_or_else(|| DEFAULT_REGION.to_string()),
        server_exe,
        godot_exe,
        project_dir,
        db_path,
        web_dir,
        data_dir,
        log_path,
        check_out,
        timeout: Duration::from_secs(p.timeout.unwrap_or(DEFAULT_TIMEOUT_SECS)),
        quit_after: p.quit_after,
        raw_args: raw_args.to_vec(),
        invocation: invocation.to_string(),
    })
}

// ---------------------------------------------------------------------------------------------
// Tiny std-only logging / time helpers
// ---------------------------------------------------------------------------------------------

fn utc_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y,
        m,
        d,
        sod / 3600,
        (sod % 3600) / 60,
        sod % 60
    )
}

/// Howard Hinnant's civil-from-days (UTC, proleptic Gregorian).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

struct Logger {
    file: Option<fs::File>,
}

impl Logger {
    fn new(path: &Path) -> Logger {
        let file = OpenOptions::new().create(true).append(true).open(path).ok();
        Logger { file }
    }
    fn is_writable(&self) -> bool {
        self.file.is_some()
    }
    fn log(&mut self, msg: &str) {
        if let Some(f) = self.file.as_mut() {
            let _ = writeln!(f, "[{}] {}", utc_timestamp(), msg);
            let _ = f.flush();
        }
    }
}

fn read_tail(path: &Path, max_bytes: usize) -> String {
    let Ok(bytes) = fs::read(path) else {
        return String::new();
    };
    let start = bytes.len().saturating_sub(max_bytes);
    let text = String::from_utf8_lossy(&bytes[start..]).to_string();
    text.trim().to_string()
}

fn write_stdout(text: &str) {
    let mut out = std::io::stdout();
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

fn write_stderr(text: &str) {
    let mut err = std::io::stderr();
    let _ = err.write_all(text.as_bytes());
    let _ = err.flush();
}

fn quote_arg(a: &str) -> String {
    if a.is_empty() {
        "\"\"".to_string()
    } else if a.chars().any(|c| c.is_whitespace() || c == '"') {
        format!("\"{}\"", a.replace('"', "\\\""))
    } else {
        a.to_string()
    }
}

fn join_argv(program: &str, args: &[String]) -> String {
    let mut parts = vec![quote_arg(program)];
    parts.extend(args.iter().map(|a| quote_arg(a)));
    parts.join(" ")
}

// ---------------------------------------------------------------------------------------------
// Message box (user32, no external crates)
// ---------------------------------------------------------------------------------------------

#[cfg(windows)]
fn show_error_box(text: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            hwnd: *mut core::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            utype: u32,
        ) -> i32;
    }

    let wide = |s: &str| -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    let body = wide(text);
    let caption = wide(APP_NAME);
    const MB_OK: u32 = 0x0000_0000;
    const MB_ICONERROR: u32 = 0x0000_0010;
    const MB_SETFOREGROUND: u32 = 0x0001_0000;
    const MB_TOPMOST: u32 = 0x0004_0000;
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            caption.as_ptr(),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST,
        );
    }
}

#[cfg(not(windows))]
fn show_error_box(text: &str) {
    write_stderr(&format!("{text}\n"));
}

// ---------------------------------------------------------------------------------------------
// Gateway probe: GET http://127.0.0.1:<port>/api/godot/bootstrap over a raw TcpStream
// ---------------------------------------------------------------------------------------------

#[derive(Debug)]
enum Probe {
    Healthy { protocol_version: Option<u32> },
    NotListening { detail: String },
    Unhealthy { detail: String },
}

impl Probe {
    fn is_healthy(&self) -> bool {
        matches!(self, Probe::Healthy { .. })
    }
    fn is_listening(&self) -> bool {
        !matches!(self, Probe::NotListening { .. })
    }
    fn describe(&self) -> String {
        match self {
            Probe::Healthy { protocol_version } => match protocol_version {
                Some(v) => format!("healthy (HTTP 200, protocol_version={v})"),
                None => "healthy (HTTP 200, Tetra bootstrap payload)".to_string(),
            },
            Probe::NotListening { detail } => format!("not listening ({detail})"),
            Probe::Unhealthy { detail } => format!("unhealthy ({detail})"),
        }
    }
}

fn json_u32(body: &str, key: &str) -> Option<u32> {
    let needle = format!("\"{key}\"");
    let at = body.find(&needle)?;
    let rest = &body[at + needle.len()..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn probe_gateway(port: u16, timeout: Duration) -> Probe {
    let addr: SocketAddr = match format!("127.0.0.1:{port}").parse() {
        Ok(a) => a,
        Err(e) => {
            return Probe::Unhealthy {
                detail: format!("invalid address: {e}"),
            }
        }
    };
    let mut stream = match TcpStream::connect_timeout(&addr, timeout) {
        Ok(s) => s,
        Err(e) => {
            return Probe::NotListening {
                detail: e.to_string(),
            }
        }
    };
    let _ = stream.set_write_timeout(Some(timeout));
    let _ = stream.set_read_timeout(Some(timeout));
    let request = format!(
        "GET /api/godot/bootstrap HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\nUser-Agent: TetraDevLauncher/{VERSION}\r\nConnection: close\r\n\r\n"
    );
    if let Err(e) = stream.write_all(request.as_bytes()) {
        return Probe::Unhealthy {
            detail: format!("connected but request write failed: {e}"),
        };
    }
    let deadline = Instant::now() + timeout;
    let mut buf: Vec<u8> = Vec::with_capacity(8192);
    let mut chunk = [0u8; 4096];
    loop {
        if buf.len() > 512 * 1024 {
            break;
        }
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let _ = stream.set_read_timeout(Some(deadline - now));
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) => {
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) {
                    break;
                }
                break;
            }
        }
    }
    let text = String::from_utf8_lossy(&buf);
    if text.is_empty() {
        return Probe::Unhealthy {
            detail: "connected but no HTTP response (timeout)".to_string(),
        };
    }
    let Some((head, _body)) = text.split_once("\r\n\r\n") else {
        return Probe::Unhealthy {
            detail: format!(
                "connected but response was not HTTP ({} bytes)",
                buf.len()
            ),
        };
    };
    let status_line = head.lines().next().unwrap_or("").trim();
    let code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    if code != 200 {
        return Probe::Unhealthy {
            detail: format!("unexpected HTTP status '{}' from /api/godot/bootstrap", status_line),
        };
    }
    // Parse across the full response so this also works if a proxy re-chunks the body.
    let has_protocol = text.contains("\"protocol_version\"");
    let has_spawns = text.contains("\"spawn_points\"");
    if has_protocol && has_spawns {
        Probe::Healthy {
            protocol_version: json_u32(&text, "protocol_version"),
        }
    } else {
        Probe::Unhealthy {
            detail: "HTTP 200 but body is not a Tetra Godot bootstrap payload".to_string(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Process launching
// ---------------------------------------------------------------------------------------------

fn godot_args(opts: &Options) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    if opts.headless {
        args.push("--headless".to_string());
    }
    args.push("--path".to_string());
    args.push(opts.project_dir.display().to_string());
    args.push("--".to_string());
    args.push("--autoconnect".to_string());
    args.push(format!("--name={}", opts.name));
    args.push(format!("--region={}", opts.region));
    args.push(format!("--server-url=ws://127.0.0.1:{}/ws", opts.port));
    args.push(format!("--http-url=http://127.0.0.1:{}", opts.port));
    args.push(format!("--log-file={}", opts.godot_event_log().display()));
    if let Some(q) = opts.quit_after {
        args.push(format!("--quit-after={q}"));
    }
    if opts.no_mouse_capture {
        args.push("--no-mouse-capture".to_string());
    }
    args
}

fn open_append(path: &Path) -> Result<fs::File, String> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("cannot open log {}: {e}", path.display()))
}

fn spawn_server(opts: &Options) -> Result<Child, String> {
    let stdout = open_append(&opts.server_stdout_log())?;
    let stderr = open_append(&opts.server_stderr_log())?;
    let mut cmd = Command::new(&opts.server_exe);
    cmd.current_dir(&opts.root);
    cmd.env("TETRA_BIND", format!("127.0.0.1:{}", opts.port));
    cmd.env("TETRA_DB", &opts.db_path);
    cmd.env("TETRA_DEV_MODE", "true");
    cmd.env("TETRA_WEB_DIR", &opts.web_dir);
    // Never let an ambient shell environment silently change this canonical local dev server.
    for key in [
        "TETRA_SEED",
        "TETRA_ADMIN_BIND",
        "TETRA_ADMIN_PUBKEY",
        "TETRA_ADMIN_DEVICE_ID",
    ] {
        cmd.env_remove(key);
    }
    if env::var_os("RUST_LOG").is_none() {
        cmd.env("RUST_LOG", "info");
    }
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::from(stdout));
    cmd.stderr(Stdio::from(stderr));
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    cmd.spawn()
        .map_err(|e| format!("cannot spawn {}: {e}", opts.server_exe.display()))
}

fn spawn_godot(opts: &Options) -> Result<Child, String> {
    let stdout = open_append(&opts.godot_stdout_log())?;
    let stderr = open_append(&opts.godot_stderr_log())?;
    let mut cmd = Command::new(&opts.godot_exe);
    cmd.args(godot_args(opts));
    cmd.current_dir(&opts.root);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::from(stdout));
    cmd.stderr(Stdio::from(stderr));
    cmd.spawn()
        .map_err(|e| format!("cannot spawn {}: {e}", opts.godot_exe.display()))
}

// ---------------------------------------------------------------------------------------------
// Failure reporting
// ---------------------------------------------------------------------------------------------

fn fail(opts: &Options, log: &mut Logger, msg: &str) -> i32 {
    let flat = msg.replace(['\r', '\n'], " | ");
    log.log(&format!("ERROR: {flat}"));
    let mut body = msg.to_string();
    body.push_str(&format!("\n\nLauncher log: {}", opts.log_path.display()));
    if !opts.no_message_box {
        show_error_box(&body);
    } else {
        write_stderr(&format!("{APP_NAME}: {msg}\n"));
    }
    1
}

// ---------------------------------------------------------------------------------------------
// --check / --dry-run
// ---------------------------------------------------------------------------------------------

struct Report {
    lines: Vec<String>,
    issues: Vec<String>,
}

impl Report {
    fn new() -> Report {
        Report {
            lines: Vec::new(),
            issues: Vec::new(),
        }
    }
    fn line(&mut self, s: impl Into<String>) {
        self.lines.push(s.into());
    }
    fn issue(&mut self, s: impl Into<String>) {
        self.issues.push(s.into());
    }
}

fn run_check(opts: &Options, log: &mut Logger) -> i32 {
    log.log(&format!(
        "check/dry-run started: port={} root={} handle={} region={}",
        opts.port,
        opts.root.display(),
        opts.name,
        opts.region
    ));
    let mut r = Report::new();
    r.line(format!("{APP_NAME} {VERSION} - check/dry-run"));
    r.line(format!("invocation={}", opts.invocation));
    r.line(format!("mode=check (no server or Godot will be started)"));
    let root_ok = opts.root.is_dir();
    r.line(format!("root={} exists={root_ok}", opts.root.display()));
    r.line(format!("port={}", opts.port));
    r.line(format!(
        "gateway_url=http://127.0.0.1:{}/api/godot/bootstrap",
        opts.port
    ));
    r.line(format!("websocket_url=ws://127.0.0.1:{}/ws", opts.port));
    r.line(format!("handle={}", opts.name));
    r.line(format!("region={}", opts.region));

    let server_exists = opts.server_exe.is_file();
    let godot_exists = opts.godot_exe.is_file();
    let project_godot = opts.project_dir.join("project.godot");
    let project_exists = project_godot.is_file();
    let web_exists = opts.web_dir.is_dir();
    r.line(format!(
        "server_exe={} exists={server_exists}",
        opts.server_exe.display()
    ));
    r.line(format!(
        "godot_exe={} exists={godot_exists}",
        opts.godot_exe.display()
    ));
    r.line(format!(
        "godot_project={} project_godot_exists={project_exists}",
        opts.project_dir.display()
    ));
    r.line(format!(
        "web_dir={} exists={web_exists}",
        opts.web_dir.display()
    ));
    r.line(format!(
        "data_dir={} exists={}",
        opts.data_dir.display(),
        opts.data_dir.is_dir()
    ));
    r.line(format!("db_path={}", opts.db_path.display()));
    r.line(format!("launcher_log={}", opts.log_path.display()));
    r.line(format!(
        "server_stdout_log={}",
        opts.server_stdout_log().display()
    ));
    r.line(format!(
        "server_stderr_log={}",
        opts.server_stderr_log().display()
    ));
    r.line(format!(
        "godot_event_log={}",
        opts.godot_event_log().display()
    ));
    r.line(format!(
        "planned_server_env=TETRA_BIND=127.0.0.1:{}; TETRA_DB={}; TETRA_DEV_MODE=true; TETRA_WEB_DIR={}",
        opts.port,
        opts.db_path.display(),
        opts.web_dir.display()
    ));
    r.line(format!(
        "planned_godot_argv={}",
        join_argv(&opts.godot_exe.display().to_string(), &godot_args(opts))
    ));

    if !root_ok {
        r.issue(format!(
            "Tetra repository root not found: {} (pass --root=<repo>, or set TETRA_REPO_ROOT)",
            opts.root.display()
        ));
    }

    // Data dir / log / DB parent writability (the same things a real launch needs).
    let data_ok = match fs::create_dir_all(&opts.data_dir) {
        Ok(()) => true,
        Err(_) => false,
    };
    let db_parent_ok = opts
        .db_path
        .parent()
        .map(|p| fs::create_dir_all(p).is_ok())
        .unwrap_or(true);
    let log_ok = if data_ok { log.is_writable() } else { false };
    if !data_ok {
        r.issue(format!(
            "Cannot create data directory: {}",
            opts.data_dir.display()
        ));
    }
    if !db_parent_ok {
        r.issue(format!(
            "Cannot create DB parent directory: {}",
            opts.db_path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "(none)".to_string())
        ));
    }
    if data_ok && !log_ok {
        r.issue(format!(
            "Cannot write launcher log: {}",
            opts.log_path.display()
        ));
    }
    r.line(format!(
        "data_dir_creatable={data_ok} db_parent_creatable={db_parent_ok} launcher_log_writable={log_ok}"
    ));

    // Endpoint validation.
    let probe = probe_gateway(opts.port, Duration::from_millis(1500));
    r.line(format!("gateway_probe={}", probe.describe()));
    let action;
    if probe.is_healthy() {
        action = "reuse-server";
        if !opts.no_client {
            if !godot_exists {
                r.issue(format!(
                    "Godot executable not found: {} (expected Godot 4.8 at .tools\\godot\\; pass --godot=<exe>)",
                    opts.godot_exe.display()
                ));
            }
            if !project_exists {
                r.issue(format!(
                    "Godot project not found: {} (expected project.godot; pass --project=<dir>)",
                    opts.project_dir.display()
                ));
            }
        }
        if root_ok && !server_exists {
            r.line(format!(
                "warning=server_exe missing but not required while the gateway is healthy: {}",
                opts.server_exe.display()
            ));
        }
    } else if probe.is_listening() {
        action = "blocked-unhealthy-gateway";
        r.issue(format!(
            "Port 127.0.0.1:{} is in use by a process that is not a healthy Tetra dev gateway ({}). Close that process or pass --port=<other>.",
            opts.port,
            probe.describe()
        ));
    } else {
        action = "would-start-server";
        if !opts.no_client {
            if !godot_exists {
                r.issue(format!(
                    "Godot executable not found: {} (expected Godot 4.8 at .tools\\godot\\; pass --godot=<exe>)",
                    opts.godot_exe.display()
                ));
            }
            if !project_exists {
                r.issue(format!(
                    "Godot project not found: {} (expected project.godot; pass --project=<dir>)",
                    opts.project_dir.display()
                ));
            }
        }
        if !server_exists {
            r.issue(format!(
                "Dev server binary not found: {} - build it with: cargo build -p tetra-server (or pass --server=<exe>)",
                opts.server_exe.display()
            ));
        }
        if !web_exists {
            r.issue(format!(
                "Web directory not found: {} (pass --web=<dir>)",
                opts.web_dir.display()
            ));
        }
        match TcpListener::bind(("127.0.0.1", opts.port)) {
            Ok(listener) => {
                drop(listener);
                r.line(format!(
                    "port_bind_test=available on 127.0.0.1:{}",
                    opts.port
                ));
            }
            Err(e) => {
                r.issue(format!(
                    "Port 127.0.0.1:{} cannot be bound: {e}",
                    opts.port
                ));
            }
        }
    }
    r.line(format!("action={action}"));

    let ok = r.issues.is_empty();
    let issues_snapshot = r.issues.clone();
    for issue in &issues_snapshot {
        r.line(format!("issue={issue}"));
    }
    r.line(format!("result={}", if ok { "OK" } else { "FAIL" }));

    log.log(&format!(
        "check result={} action={} issues={}",
        if ok { "OK" } else { "FAIL" },
        action,
        r.issues.len()
    ));
    for issue in &r.issues {
        log.log(&format!("check issue: {issue}"));
    }

    let text = format!("{}\r\n", r.lines.join("\r\n"));
    let mut report_ok = true;
    if let Some(path) = &opts.check_out {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = fs::write(path, text.as_bytes()) {
            log.log(&format!(
                "ERROR: cannot write --check-out {}: {e}",
                path.display()
            ));
            report_ok = false;
        }
    }
    write_stdout(&text);
    if ok && report_ok {
        0
    } else {
        1
    }
}

// ---------------------------------------------------------------------------------------------
// Real launch
// ---------------------------------------------------------------------------------------------

fn wait_for_gateway(opts: &Options, log: &mut Logger, child: &mut Child) -> Result<(), String> {
    let started = Instant::now();
    let deadline = Instant::now() + opts.timeout;
    let mut next_progress_note = Instant::now() + Duration::from_secs(5);
    loop {
        let probe = probe_gateway(opts.port, Duration::from_millis(1000));
        if probe.is_healthy() {
            log.log(&format!(
                "dev server ready: {} ({}) after {}ms",
                format!("http://127.0.0.1:{}/api/godot/bootstrap", opts.port),
                probe.describe(),
                started.elapsed().as_millis()
            ));
            return Ok(());
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                log.log(&format!(
                    "spawned dev server pid={} exited before becoming ready: {status}",
                    child.id()
                ));
                // Double-click race: another launcher may have won the port and its server may
                // still be warming up. Give that gateway a short grace window before failing.
                let grace = Instant::now() + Duration::from_secs(6);
                loop {
                    let p = probe_gateway(opts.port, Duration::from_millis(1000));
                    if p.is_healthy() {
                        log.log(&format!(
                            "another dev server became healthy on the port; reusing it: {}",
                            p.describe()
                        ));
                        return Ok(());
                    }
                    if Instant::now() >= grace {
                        break;
                    }
                    thread::sleep(Duration::from_millis(300));
                }
                let err_tail = read_tail(&opts.server_stderr_log(), 2000);
                let out_tail = read_tail(&opts.server_stdout_log(), 1200);
                let mut msg = format!(
                    "The Tetra development server exited before its gateway became ready ({status}).\n\nServer: {}\nPort: 127.0.0.1:{}",
                    opts.server_exe.display(),
                    opts.port
                );
                if !err_tail.is_empty() {
                    msg.push_str(&format!("\n\nServer stderr (tail):\n{err_tail}"));
                }
                if !out_tail.is_empty() {
                    msg.push_str(&format!("\n\nServer stdout (tail):\n{out_tail}"));
                }
                msg.push_str(&format!(
                    "\n\nServer logs:\n  {}\n  {}\n\nCommon causes: the server binary is stale or failed to start, or another process already owns port {}.\nRebuild the server with: cargo build -p tetra-server",
                    opts.server_stderr_log().display(),
                    opts.server_stdout_log().display(),
                    opts.port
                ));
                return Err(msg);
            }
            Ok(None) => {}
            Err(e) => {
                log.log(&format!("warning: could not poll server process: {e}"));
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            log.log(&format!(
                "timed out after {}s waiting for gateway; terminated spawned server pid={}",
                opts.timeout.as_secs(),
                child.id()
            ));
            let err_tail = read_tail(&opts.server_stderr_log(), 2000);
            let out_tail = read_tail(&opts.server_stdout_log(), 1200);
            let mut msg = format!(
                "Timed out after {}s waiting for the Tetra dev gateway at http://127.0.0.1:{}/api/godot/bootstrap.\n\nThe launcher stopped the server process it started (pid {}).",
                opts.timeout.as_secs(),
                opts.port,
                child.id()
            );
            if !err_tail.is_empty() {
                msg.push_str(&format!("\n\nServer stderr (tail):\n{err_tail}"));
            }
            if !out_tail.is_empty() {
                msg.push_str(&format!("\n\nServer stdout (tail):\n{out_tail}"));
            }
            msg.push_str(&format!(
                "\n\nServer logs:\n  {}\n  {}\n\nCheck the logs above, then retry. You can raise the wait with --timeout=<secs>.",
                opts.server_stderr_log().display(),
                opts.server_stdout_log().display()
            ));
            return Err(msg);
        }
        if Instant::now() >= next_progress_note {
            log.log(&format!(
                "still waiting for gateway on 127.0.0.1:{} (server pid={} alive)",
                opts.port,
                child.id()
            ));
            next_progress_note = Instant::now() + Duration::from_secs(5);
        }
        thread::sleep(Duration::from_millis(250));
    }
}

fn run_launch(opts: &Options, log: &mut Logger) -> i32 {
    log.log(&format!(
        "launch mode: port={} handle={} region={} root={}",
        opts.port,
        opts.name,
        opts.region,
        opts.root.display()
    ));

    if !opts.root.is_dir() {
        return fail(
            opts,
            log,
            &format!(
                "Tetra repository root not found:\n  {}\n\nPass --root=<path to the Tetra repo>, or set TETRA_REPO_ROOT.\nThis launcher was built for: {}",
                opts.root.display(),
                if DEFAULT_REPO_ROOT.is_empty() {
                    "(auto-detect)"
                } else {
                    DEFAULT_REPO_ROOT
                }
            ),
        );
    }

    // Validate everything needed for the client before possibly starting a server.
    if !opts.no_client {
        if !opts.godot_exe.is_file() {
            return fail(
                opts,
                log,
                &format!(
                    "The Godot client executable was not found:\n  {}\n\nExpected Godot 4.8 at .tools\\godot\\Godot_v4.8-stable_win64.exe inside the Tetra repo.\nRestore/build that file, or pass --godot=<path to Godot exe>.\nIf the repo lives somewhere else, pass --root=<path to the Tetra repo>.",
                    opts.godot_exe.display()
                ),
            );
        }
        if !opts.project_dir.join("project.godot").is_file() {
            return fail(
                opts,
                log,
                &format!(
                    "The Godot project was not found:\n  {}\n\nExpected project.godot in the repo's godot\\ directory. Pass --project=<dir> to override.",
                    opts.project_dir.display()
                ),
            );
        }
    }
    if let Some(parent) = opts.db_path.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            return fail(
                opts,
                log,
                &format!(
                    "Cannot create the database directory:\n  {}\n\n{e}",
                    parent.display()
                ),
            );
        }
    }

    // 1. Reuse a healthy gateway if one is already up.
    let mut probe = probe_gateway(opts.port, Duration::from_millis(1500));
    log.log(&format!("gateway probe: {}", probe.describe()));
    if !probe.is_healthy() && probe.is_listening() {
        // A gateway may be mid-startup (e.g. a second double-click). Wait briefly before deciding
        // the port belongs to an unrelated process.
        log.log(
            "port is listening but not a healthy gateway yet; waiting up to 3s for it to become ready",
        );
        let grace = Instant::now() + Duration::from_secs(3);
        loop {
            thread::sleep(Duration::from_millis(400));
            probe = probe_gateway(opts.port, Duration::from_millis(1200));
            if probe.is_healthy() || Instant::now() >= grace {
                break;
            }
        }
        log.log(&format!("gateway probe after grace: {}", probe.describe()));
    }

    if probe.is_healthy() {
        log.log(&format!(
            "reusing healthy Tetra dev gateway at http://127.0.0.1:{}/api/godot/bootstrap ({})",
            opts.port,
            probe.describe()
        ));
    } else if probe.is_listening() {
        return fail(
            opts,
            log,
            &format!(
                "Port 127.0.0.1:{} is already in use by a process that is not a healthy Tetra development gateway.\n\nProbe result: {}\n\nThe launcher will not kill unknown processes. Close the program using that port (for example an old, live or non-Tetra server), or start the dev client on another port with --port=<n> (the server will be started there automatically).",
                opts.port,
                probe.describe()
            ),
        );
    }

    // 2. Start the local dev server if needed.
    let reused = probe.is_healthy();
    if !reused {
        if !opts.server_exe.is_file() {
            return fail(
                opts,
                log,
                &format!(
                    "The Tetra dev server binary was not found:\n  {}\n\nNo healthy gateway is running on 127.0.0.1:{}, so the launcher needs to start it.\nBuild it with:\n  cargo build -p tetra-server\n(or pass --server=<path to tetra-server.exe>).",
                    opts.server_exe.display(),
                    opts.port
                ),
            );
        }
        if !opts.web_dir.is_dir() {
            return fail(
                opts,
                log,
                &format!(
                    "The web directory was not found:\n  {}\n\nThe dev server is started with TETRA_WEB_DIR pointing there. Restore the web\\ directory or pass --web=<dir>.",
                    opts.web_dir.display()
                ),
            );
        }
        log.log(&format!(
            "no healthy gateway on 127.0.0.1:{}; spawning dev server: {}",
            opts.port,
            opts.server_exe.display()
        ));
        match spawn_server(opts) {
            Ok(mut child) => {
                log.log(&format!(
                    "spawned dev server pid={} exe={} db={} web={} bind=127.0.0.1:{} (detached, hidden)",
                    child.id(),
                    opts.server_exe.display(),
                    opts.db_path.display(),
                    opts.web_dir.display(),
                    opts.port
                ));
                if let Err(msg) = wait_for_gateway(opts, log, &mut child) {
                    return fail(opts, log, &msg);
                }
            }
            Err(e) => {
                return fail(
                    opts,
                    log,
                    &format!(
                        "Failed to start the Tetra dev server:\n  {}\n\n{e}\n\nCheck that the file exists and is executable, then try again. Build it with: cargo build -p tetra-server",
                        opts.server_exe.display()
                    ),
                );
            }
        }
    }
    log.log(&format!(
        "gateway is ready ({}): http://127.0.0.1:{}/api/godot/bootstrap",
        if reused { "reused existing server" } else { "started by this launcher" },
        opts.port
    ));

    if opts.no_client {
        log.log("--no-client: server is ready; not launching Godot");
        log.log("launch complete (server only)");
        return 0;
    }

    // 3. Launch the Godot dev client.
    let args = godot_args(opts);
    log.log(&format!(
        "launching Godot: {}",
        join_argv(&opts.godot_exe.display().to_string(), &args)
    ));
    match spawn_godot(opts) {
        Ok(mut child) => {
            let pid = child.id();
            log.log(&format!(
                "launched Godot pid={pid} (stdout={}, stderr={}, event_log={})",
                opts.godot_stdout_log().display(),
                opts.godot_stderr_log().display(),
                opts.godot_event_log().display()
            ));
            // Brief liveness check so an immediate crash is surfaced instead of silently lost.
            thread::sleep(Duration::from_millis(1200));
            match child.try_wait() {
                Ok(Some(status)) => {
                    if status.success() {
                        log.log(&format!(
                            "Godot pid={pid} exited quickly with success ({status}); launch complete"
                        ));
                        return 0;
                    }
                    let err_tail = read_tail(&opts.godot_stderr_log(), 1200);
                    let out_tail = read_tail(&opts.godot_stdout_log(), 1200);
                    let mut msg = format!(
                        "The Godot client exited immediately after launch with {status}.\n\nGodot: {}\nProject: {}",
                        opts.godot_exe.display(),
                        opts.project_dir.display()
                    );
                    if !err_tail.is_empty() {
                        msg.push_str(&format!("\n\nGodot stderr (tail):\n{err_tail}"));
                    }
                    if !out_tail.is_empty() {
                        msg.push_str(&format!("\n\nGodot stdout (tail):\n{out_tail}"));
                    }
                    msg.push_str(&format!(
                        "\n\nLogs:\n  {}\n  {}\n  {}\n\nTry running the client from a terminal to see the full error, and check that Godot 4.8 + the project import are intact.",
                        opts.godot_event_log().display(),
                        opts.godot_stderr_log().display(),
                        opts.godot_stdout_log().display()
                    ));
                    return fail(opts, log, &msg);
                }
                Ok(None) => {
                    log.log(&format!(
                        "Godot pid={pid} is running; launcher exiting normally (exit code 0)"
                    ));
                    return 0;
                }
                Err(e) => {
                    log.log(&format!(
                        "warning: could not check Godot liveness ({e}); treating launch as successful"
                    ));
                    return 0;
                }
            }
        }
        Err(e) => {
            return fail(
                opts,
                log,
                &format!(
                    "Failed to launch the Godot dev client:\n  {}\n\n{e}\n\nThe dev server is ready; fix the client path (--godot=<exe>) or restore the Godot files, then try again.",
                    opts.godot_exe.display()
                ),
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------------------------

fn invocation_name() -> String {
    env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "Tetra.exe".to_string())
}

fn report_early_error(args: &[String], invocation: &str, msg: &str) -> i32 {
    // Best effort: log parse errors to the default data dir so there is an audit trail.
    let parsed_root = args
        .iter()
        .position(|a| a == "--root" || a == "--repo-root")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
        .or_else(|| {
            args.iter().find_map(|a| {
                a.strip_prefix("--root=")
                    .or_else(|| a.strip_prefix("--repo-root="))
                    .map(PathBuf::from)
            })
        });
    let root = choose_root(parsed_root);
    let data_dir = args
        .iter()
        .find_map(|a| a.strip_prefix("--data-dir=").map(PathBuf::from))
        .map(|p| absolutize(&p))
        .unwrap_or_else(|| root.join("data"));
    let log_path = data_dir.join("dev-launcher.log");
    let _ = fs::create_dir_all(&data_dir);
    let mut log = Logger::new(&log_path);
    log.log(&format!(
        "{APP_NAME} {VERSION} ({invocation}) argument error: {}",
        msg.replace(['\r', '\n'], " | ")
    ));
    let check = args.iter().any(|a| a == "--check" || a == "--dry-run");
    let no_box = args.iter().any(|a| a == "--no-message-box");
    write_stderr(&format!("{APP_NAME}: {msg}\nRun with --help for usage.\n"));
    if !check && !no_box {
        show_error_box(&format!(
            "{msg}\n\nLauncher log: {}\n\nRun Tetra.exe --help for usage.",
            log_path.display()
        ));
    }
    2
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let invocation = invocation_name();

    if args.iter().any(|a| a == "--help" || a == "-h" || a == "/?") {
        write_stdout(&usage_text());
        return;
    }
    if args.iter().any(|a| a == "--version") {
        write_stdout(&format!("{APP_NAME} {VERSION}\n"));
        return;
    }

    let parsed = match parse_args(&args) {
        Ok(p) => p,
        Err(e) => {
            std::process::exit(report_early_error(&args, &invocation, &e));
        }
    };
    let opts = match resolve_options(parsed, &args, &invocation) {
        Ok(o) => o,
        Err(e) => {
            std::process::exit(report_early_error(&args, &invocation, &e));
        }
    };

    // Data dir + logger first; both modes use <data-dir>\dev-launcher.log.
    if let Err(e) = fs::create_dir_all(&opts.data_dir) {
        let msg = format!(
            "Cannot create the Tetra launcher data directory:\n  {}\n\n{e}\n\nCheck permissions on the repo directory, or pass --data-dir=<writable dir>.",
            opts.data_dir.display()
        );
        write_stderr(&format!("{APP_NAME}: {msg}\n"));
        if !opts.check && !opts.no_message_box {
            show_error_box(&msg);
        }
        std::process::exit(1);
    }
    let mut log = Logger::new(&opts.log_path);
    if !log.is_writable() {
        let msg = format!(
            "Cannot write the Tetra launcher log:\n  {}\n\nThe launcher needs a writable data directory for logs. Check permissions, or pass --data-dir=<writable dir>.",
            opts.log_path.display()
        );
        write_stderr(&format!("{APP_NAME}: {msg}\n"));
        if !opts.check && !opts.no_message_box {
            show_error_box(&msg);
        }
        std::process::exit(1);
    }

    if opts.check {
        log.log(&format!(
            "==== {APP_NAME} {VERSION} check/dry-run ({}) ====",
            opts.invocation
        ));
        log.log(&format!("args: {}", opts.raw_args.join(" ")));
        let code = run_check(&opts, &mut log);
        std::process::exit(code);
    }

    log.log(&format!(
        "==== {APP_NAME} {VERSION} ({}) ====",
        opts.invocation
    ));
    log.log(&format!("args: {}", opts.raw_args.join(" ")));
    let code = run_launch(&opts, &mut log);
    std::process::exit(code);
}
