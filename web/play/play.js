import init from "/play/pkg/tetra-client.js";

const statusEl = document.getElementById("loading-status");
const pillEl = document.getElementById("play-net-pill");
const barEl = document.getElementById("loading-bar-fill");
const overlayEl = document.getElementById("loading-overlay");
const canvasEl = document.getElementById("tetra-canvas");

function hasWebGL2() {
  try {
    const testCanvas = document.createElement("canvas");
    return !!(window.WebGL2RenderingContext && testCanvas.getContext("webgl2"));
  } catch {
    return false;
  }
}

async function boot() {
  if (!hasWebGL2()) {
    statusEl.textContent = "WebGL2 is disabled or unavailable in this browser. Use Chrome/Edge/Firefox with hardware acceleration, or download Tetra.exe below.";
    pillEl.textContent = "WebGL2 Unavailable";
    barEl.style.width = "0%";
    return;
  }

  barEl.style.width = "48%";
  statusEl.textContent = "Fetching Tetra WebAssembly runtime (~18-30 MB compressed)...";

  try {
    await init({ module_or_path: "/play/pkg/tetra-client_bg.wasm" });
  } catch (err) {
    const msg = String(err && err.message ? err.message : err);
    if (!msg.includes("Using exceptions for control flow")) {
      console.error("Tetra WASM boot error:", err);
      statusEl.textContent = "Failed to initialize Tetra WebGL2 client: " + msg;
      pillEl.textContent = "Boot Error";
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

canvasEl.addEventListener("click", () => {
  canvasEl.focus();
});

boot();
