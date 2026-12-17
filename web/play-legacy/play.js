import init from "/play-legacy/pkg/tetra-client.js";

const statusEl = document.getElementById("loading-status");
const pillEl = document.getElementById("play-net-pill");
const barBgEl = document.getElementById("loading-bar-bg");
const barEl = document.getElementById("loading-bar-fill");
const overlayEl = document.getElementById("loading-overlay");
const canvasEl = document.getElementById("tetra-canvas");
const warnEl = document.getElementById("compat-warning");
const launchBtn = document.getElementById("launch-btn");

const capBrowserEl = document.getElementById("cap-browser");
const capWasmEl = document.getElementById("cap-wasm");
const capWebglEl = document.getElementById("cap-webgl");
const capCoresEl = document.getElementById("cap-cores");

let booted = false;
let reloadNeeded = false;

function setCap(el, text, cls) {
  el.textContent = text;
  el.classList.remove("cap-ok", "cap-warn", "cap-bad");
  if (cls) el.classList.add(cls);
}

function showWarning(level, htmlText) {
  warnEl.classList.remove("hidden", "warn-amber", "warn-red");
  warnEl.classList.add(level === "red" ? "warn-red" : "warn-amber");
  warnEl.textContent = htmlText;
}

function detectBrowserProfile() {
  const ua = navigator.userAgent || "";
  const brands = (navigator.userAgentData && Array.isArray(navigator.userAgentData.brands))
    ? navigator.userAgentData.brands.map((b) => b.brand).join(" ")
    : "";
  const isGecko = /firefox|fxios|waterfox|librewolf|floorp|mullvad/i.test(ua) ||
    typeof InstallTrigger !== "undefined";
  const isEdge = /edg\//i.test(ua) || /edge/i.test(brands);
  const isChromium = !isGecko && (/chrome|chromium|crios|brave|vivaldi|opera|opr\//i.test(ua) ||
    /chromium|google chrome|microsoft edge/i.test(brands));
  const isSafari = !isGecko && !isChromium && /safari/i.test(ua);
  const isMobile = /android|iphone|ipad|ipod/i.test(ua) ||
    (window.matchMedia && window.matchMedia("(pointer: coarse)").matches);

  let label = "Unknown Browser";
  if (isGecko) {
    label = /librewolf/i.test(ua) ? "LibreWolf (Gecko)" : "Firefox / LibreWolf (Gecko)";
  } else if (isEdge) {
    label = "Microsoft Edge (Chromium)";
  } else if (isChromium) {
    label = "Chrome / Chromium";
  } else if (isSafari) {
    label = "Safari (WebKit)";
  }

  return { label, isGecko, isChromium, isSafari, isMobile };
}

function inspectEnvironment() {
  const profile = detectBrowserProfile();
  const hasWasm = typeof WebAssembly === "object" && typeof WebAssembly.instantiate === "function";
  const hasWebgl2Api = typeof window.WebGL2RenderingContext !== "undefined";
  const cores = typeof navigator.hardwareConcurrency === "number" ? navigator.hardwareConcurrency : null;

  if (profile.isGecko) {
    setCap(capBrowserEl, profile.label, "cap-warn");
  } else if (profile.isChromium) {
    setCap(capBrowserEl, profile.label, "cap-ok");
  } else {
    setCap(capBrowserEl, profile.label, "cap-warn");
  }

  setCap(capWasmEl, hasWasm ? "Supported" : "Missing", hasWasm ? "cap-ok" : "cap-bad");
  setCap(
    capWebglEl,
    hasWebgl2Api ? "API Present (click Launch to probe)" : "Missing",
    hasWebgl2Api ? "cap-ok" : "cap-bad"
  );
  setCap(
    capCoresEl,
    cores ? String(cores) + " logical cores" : "Restricted / Masked",
    cores && cores >= 4 ? "cap-ok" : "cap-warn"
  );

  if (!hasWasm || !hasWebgl2Api) {
    showWarning(
      "red",
      "This browser is missing WebAssembly or WebGL2 support. Enable WebGL2 / hardware acceleration, try Chrome/Edge/Brave, or download native Windows Tetra.exe below."
    );
    launchBtn.disabled = true;
    launchBtn.textContent = "WebGL2 / WASM Unsupported";
    pillEl.textContent = "Unsupported Browser";
    statusEl.textContent = "WebGL2/WASM API check failed.";
    return;
  }

  if (profile.isMobile) {
    showWarning(
      "amber",
      "Mobile / touch browser detected: Tetra requires desktop keyboard + mouse pointer lock and a desktop GPU. Chrome/Edge/Brave on desktop or Windows Tetra.exe is strongly recommended."
    );
    launchBtn.textContent = "Launch Anyway (Desktop Recommended)";
    pillEl.textContent = "Mobile Warning · Ready";
  } else if (profile.isGecko) {
    showWarning(
      "amber",
      "Firefox / LibreWolf detected: privacy forks like LibreWolf often block or prompt for WebGL2 and throttle performance under ResistFingerprinting. Allow WebGL for this site before clicking Launch, or use Chromium / native Tetra.exe for best FPS."
    );
    launchBtn.textContent = "Launch Anyway (WebGL2)";
    pillEl.textContent = "Gecko Warning · Ready";
  } else if (profile.isSafari) {
    showWarning(
      "amber",
      "Safari / WebKit detected: WebGL2 works best on Chromium (Chrome/Edge/Brave) or native Windows Tetra.exe."
    );
    launchBtn.textContent = "Launch Anyway (WebGL2)";
    pillEl.textContent = "WebKit Warning · Ready";
  } else {
    pillEl.textContent = "Ready to Launch (WebGL2)";
  }
}

function probeWebGL2Context() {
  let probeCanvas = null;
  let gl = null;
  try {
    probeCanvas = document.createElement("canvas");
    probeCanvas.width = 2;
    probeCanvas.height = 2;
    gl = probeCanvas.getContext("webgl2", {
      powerPreference: "high-performance",
      failIfMajorPerformanceCaveat: false,
    });
    if (!gl) {
      return { ok: false, software: false, renderer: "Blocked or Disabled" };
    }

    let renderer = "WebGL2 Active";
    const dbg = gl.getExtension("WEBGL_debug_renderer_info");
    if (dbg) {
      const raw = gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL);
      if (raw) renderer = String(raw);
    }
    const maxTex = gl.getParameter(gl.MAX_TEXTURE_SIZE) || 0;
    const isSoftware = /swiftshader|llvmpipe|software|basic render driver|mesa offscreen/i.test(renderer);

    const lose = gl.getExtension("WEBGL_lose_context");
    if (lose) lose.loseContext();

    return { ok: true, software: isSoftware, renderer, maxTex };
  } catch (err) {
    return { ok: false, software: false, renderer: String(err) };
  }
}

canvasEl.addEventListener("webglcontextlost", (e) => {
  e.preventDefault();
  reloadNeeded = true;
  overlayEl.classList.remove("hidden");
  showWarning(
    "red",
    "WebGL2 context was lost by the browser GPU process. Reload the page, verify WebGL permissions, or switch to Chromium / Tetra.exe."
  );
  pillEl.textContent = "WebGL2 Context Lost";
  statusEl.textContent = "WebGL2 context lost.";
  launchBtn.disabled = false;
  launchBtn.textContent = "Reload Page";
});

async function boot() {
  if (reloadNeeded) {
    window.location.reload();
    return;
  }
  if (booted) return;
  launchBtn.disabled = true;
  statusEl.textContent = "Probing WebGL2 GPU adapter...";

  const probe = probeWebGL2Context();
  if (!probe.ok) {
    setCap(capWebglEl, "Blocked / Disabled", "cap-bad");
    showWarning(
      "red",
      "WebGL2 context creation was blocked or failed. In LibreWolf, click the WebGL shield/permission icon in the address bar (or set webgl.disabled = false), enable hardware acceleration, or download Tetra.exe."
    );
    pillEl.textContent = "WebGL2 Blocked";
    statusEl.textContent = "Allow WebGL2 in your browser, then click Launch again.";
    launchBtn.disabled = false;
    return;
  }

  if (probe.software) {
    setCap(capWebglEl, "Software WebGL2 (Slow)", "cap-warn");
    showWarning(
      "amber",
      "Software WebGL2 renderer detected (" + probe.renderer + "). Expect low FPS unless browser hardware acceleration is turned on, or use native Windows Tetra.exe."
    );
  } else {
    setCap(capWebglEl, "Hardware WebGL2 (" + (probe.maxTex || "OK") + ")", "cap-ok");
  }

  booted = true;
  barBgEl.classList.remove("hidden");
  barEl.style.width = "48%";
  statusEl.textContent = "Fetching Tetra WebAssembly runtime (~29 MB)...";
  pillEl.textContent = "Loading WASM...";

  try {
    await init({ module_or_path: "/play-legacy/pkg/tetra-client_bg.wasm" });
  } catch (err) {
    const msg = String(err && err.message ? err.message : err);
    if (!msg.includes("Using exceptions for control flow")) {
      console.error("Tetra WASM boot error:", err);
      showWarning(
        "red",
        "Failed to initialize Tetra WebGL2 client: " + msg + ". Try Chromium or native Tetra.exe."
      );
      statusEl.textContent = "Initialization error.";
      pillEl.textContent = "Boot Error";
      booted = false;
      launchBtn.disabled = false;
      return;
    }
  }

  barEl.style.width = "100%";
  pillEl.textContent = "Live WebGL2 · wss://tetra.falcontechnix.com/ws";
  setTimeout(() => {
    overlayEl.classList.add("hidden");
    canvasEl.focus();
  }, 250);
}

launchBtn.addEventListener("click", boot);
canvasEl.addEventListener("click", () => {
  canvasEl.focus();
});

inspectEnvironment();
