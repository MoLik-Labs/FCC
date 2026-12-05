import { initializeOnce } from './core/lifecycle.js';
// ASCII STUDIO — view switching + engine lifecycle + the chrome around the
// engine: boot sequence, HUD (backend · grid · fps), keyboard shortcuts and
// pause-on-hidden. Scenes get a live WebGPU (fallback Canvas2D) glyph
// engine; tools are DOM-driven except the shader playground.

import { Canvas2DBackend } from './core/canvas2d.js';
import { AsciiEngine, REDUCED_MOTION } from './core/engine.js';
import { abyssFrame } from './scenes/abyss.js';
import { reignFrame } from './scenes/reign.js';
import { halftoneFrame, halftoneControls } from './scenes/halftone.js';
import { mountImage2Ascii } from './tools/image2ascii.js';
import { mountPfp } from './tools/pfp.js';
import { mountBanner } from './tools/textbanner.js';
import { mountShaderPlay } from './tools/shaderplay.js';

const VIEWS = ['abyss', 'reign', 'halftone', 'image', 'pfp', 'banner', 'shader'];
const SCENES = { abyss: abyssFrame, reign: reignFrame, halftone: halftoneFrame };

const state = new Map(); // view -> {engine?, stop?, mounted?, resume?}
let activeView = null;
let userPaused = false;

const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => [...document.querySelectorAll(sel)];

function section(id) {
  return $(`section[data-view="${id}"]`);
}

async function ensureEngine(id, canvas, fontSize = 15) {
  const entry = state.get(id);
  if (entry.engine) {
    if (!section(id).hidden) entry.engine.resize();
    return entry.engine;
  }
  return initializeOnce(entry, async () => {
    const engine = new AsciiEngine(canvas, { fontSize: +$('#render-quality').value || fontSize });
    await engine.init();
    engine.attachPointer();
    window.addEventListener('resize', () => {
      if (!section(id).hidden) engine.resize();
    });
    return engine;
  });
}

function startScene(id) {
  const entry = state.get(id);
  if (!entry.engine || entry.stop) return;
  const { engine } = entry;
  entry.stop = engine.start((g, t) => SCENES[id](engine, g, t));
}

function stopScene(id) {
  const entry = state.get(id);
  if (entry?.stop) {
    entry.stop();
    entry.stop = null;
  }
}

async function activate(id) {
  try { return await activateView(id); }
  catch (error) {
    console.error("View initialization failed", error);
    const el = $("#studio-notice");
    el.textContent = "Renderer unavailable. Select this tab to retry, or use the image tools.";
    el.classList.add("visible");
  }
}

async function activateView(id) {
  if (!VIEWS.includes(id)) return;
  if (activeView && activeView !== id) stopScene(activeView);
  userPaused = false;
  const names = ['THE ABYSS', 'TO REIGN', 'HALFTONE STUDIES', 'IMAGE TO ASCII', 'PROFILE STUDIO', 'TEXT BANNERS', 'SHADER LAB'];
  $('#workspace-title').textContent = `0${VIEWS.indexOf(id) + 1} / ${names[VIEWS.indexOf(id)]}`;
  $('.render-actions').hidden = !(SCENES[id] || id === 'shader');
  $('#pause-render').textContent = 'Ⅱ Pause';
  const existingEngine = state.get(id)?.engine;
  if (existingEngine) { existingEngine.fontSize = +$('#render-quality').value; }
  $$('.tab').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.view === id)));
  for (const v of VIEWS) {
    section(v).hidden = v !== id;
  }
  $$('.tab').forEach((b) => b.classList.toggle('active', b.dataset.view === id));

  const entry = state.get(id) ?? {};
  state.set(id, entry);
  activeView = id;

  if (SCENES[id]) {
    const canvas = section(id).querySelector('canvas');
    await ensureEngine(id, canvas, id === 'abyss' ? 16 : 15);
    if (activeView !== id || document.hidden || userPaused) return;
    $('#backend-badge').textContent = `renderer: ${entry.engine.backendName}`;
    startScene(id);
    return;
  }
  if (id === 'shader') {
    const canvas = section(id).querySelector('canvas');
    const engine = await ensureEngine(id, canvas, 15);
    if (activeView !== id || document.hidden || userPaused) return;
    $('#backend-badge').textContent = `renderer: ${engine.backendName}`;
    if (!entry.mounted) {
      const originalStart = engine.start.bind(engine);
      mountShaderPlay(engine, canvas, section(id).querySelector('.shader-mount'), (cb) => {
        entry.draw = cb;
        const resume = () => {
          entry.stop = originalStart((g, t) => cb(g, t));
        };
        resume();
        entry.resume = resume;
      });
      entry.mounted = true;
    } else if (entry.resume && !entry.stop) {
      entry.resume();
    }
    return;
  }
  if (!entry.mounted) {
    if (id === 'image') mountImage2Ascii(section(id));
    if (id === 'pfp') mountPfp(section(id));
    if (id === 'banner') mountBanner(section(id));
    entry.mounted = true;
  }
}

// ── boot sequence ────────────────────────────────────────────
const BOOT_FRAMES = ['▖▘▝▗', '▘▝▗▖', '▝▗▖▘', '▗▖▘▝'];

function runBoot() {
  const boot = $('#boot');
  if (!boot) return;
  const art = $('#boot-art');
  let timer = 0;
  if (!REDUCED_MOTION && art) {
    let i = 0;
    timer = setInterval(() => {
      art.textContent = BOOT_FRAMES[++i % BOOT_FRAMES.length];
    }, 110);
  }
  const finish = () => {
    clearInterval(timer);
    boot.classList.add('done');
    setTimeout(() => boot.remove(), 700);
  };
  // safety net: never trap the user behind the curtain
  setTimeout(finish, 6000);
  return finish;
}

// ── HUD ──────────────────────────────────────────────────────
function runHud() {
  const hud = $('#hud');
  if (!hud) return;
  const paint = () => {
    const entry = state.get(activeView);
    const e = entry?.engine;
    if (e && (SCENES[activeView] !== undefined || activeView === 'shader')) {
      hud.textContent =
        `${e.backendName} · ${e.cols}×${e.rows} cells · ${Math.round(e.fps)} fps`;
      hud.classList.add('on');
    } else {
      hud.classList.remove('on');
    }
  };
  setInterval(paint, 500);
}

// ── wiring ───────────────────────────────────────────────────
async function boot() {
  const finishBoot = runBoot();
  const notice = (text) => {
    const el = $('#studio-notice');
    el.textContent = text;
    el.classList.add('visible');
    clearTimeout(notice.timer);
    notice.timer = setTimeout(() => el.classList.remove('visible'), 3000);
  };
  $$('[data-go]').forEach(button => button.addEventListener('click', () => {
    activate(button.dataset.go);
    $('.workspace-bar').scrollIntoView({ behavior: REDUCED_MOTION ? 'instant' : 'smooth', block: 'start' });
  }));
  $('#render-quality').addEventListener('change', () => {
    const engine = state.get(activeView)?.engine;
    if (!engine) return;
    engine.fontSize = +$('#render-quality').value;
    engine.resize();
    if (userPaused) {
      // Render one frame at the frozen clock without restarting the loop.
      if (SCENES[activeView]) SCENES[activeView](engine, engine.grid, engine.clock.time);
      else state.get(activeView)?.draw?.(engine.grid, engine.clock.time);
      engine.backend.render(engine.grid, engine.cols, engine.rows, engine.cellW, engine.cellH);
    }
    notice('Density updated. Cell budget remains capped.');
  });
  $('#pause-render').addEventListener('click', () => {
    const entry = state.get(activeView);
    if (!entry?.engine) return;
    userPaused = !userPaused;
    if (userPaused) stopScene(activeView);
    else if (entry.resume) entry.resume();
    else startScene(activeView);
    $('#pause-render').textContent = userPaused ? '▷ Resume' : 'Ⅱ Pause';
    notice(userPaused ? 'Canvas paused. Take a closer look.' : 'Back in motion.');
  });
  $('#export-frame').addEventListener('click', () => {
    const canvas = section(activeView).querySelector('canvas');
    if (!canvas) return;
    // Re-render the retained cell grid: GPU presentation buffers are transient.
    const snapshot = document.createElement('canvas');
    snapshot.width = canvas.width; snapshot.height = canvas.height;
    const engine = state.get(activeView)?.engine;
    if (!engine) return;
    const renderer = new Canvas2DBackend(snapshot, engine.atlas);
    renderer.resize(engine.cols, engine.rows, engine.cellW, engine.cellH, engine.dpr);
    renderer.render(engine.grid, engine.cols, engine.rows, engine.cellW, engine.cellH);
    snapshot.toBlob(blob => {
      if (!blob) return notice('Could not save this frame. Please try again.');
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url; a.download = `ascii-studio-${activeView}.png`; a.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
      notice('Frame saved. A little piece of the studio, yours.');
    });
  });
  $$('.tab').forEach((btn) => {
    btn.addEventListener('click', () => {
      if (activeView && activeView !== btn.dataset.view) stopScene(activeView);
      activate(btn.dataset.view);
    });
  });
  $('#halftone-swap')?.addEventListener('click', () => {
    halftoneControls().swapped = !halftoneControls().swapped;
  });
  $('#halftone-density')?.addEventListener('input', (e) => {
    halftoneControls().density = +e.target.value / 100;
  });
  // keyboard: 1..7 switch views (ignored while typing in tool inputs)
  window.addEventListener('keydown', (e) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const tag = e.target?.tagName;
    if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;
    const n = parseInt(e.key, 10);
    if (n >= 1 && n <= VIEWS.length) {
      if (activeView && activeView !== VIEWS[n - 1]) stopScene(activeView);
      activate(VIEWS[n - 1]);
    }
  });
  // pause the loops while the tab is hidden
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      if (activeView) stopScene(activeView);
    } else if (activeView && !userPaused) {
      activate(activeView);
    }
  });
  await activate('abyss');
  // let the first frames land, then lift the curtain
  requestAnimationFrame(() => setTimeout(finishBoot, 350));
  runHud();
}

boot().catch(error => {
  console.error('Studio initialization failed', error);
  $('#boot')?.remove();
  const el = $('#studio-notice');
  el.textContent = 'Renderer unavailable. Try the image or banner tools above.';
  el.classList.add('visible');
});
