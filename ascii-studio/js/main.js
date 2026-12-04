// ASCII STUDIO — view switching + engine lifecycle. Scenes get a live
// WebGPU (fallback Canvas2D) glyph engine; tools are DOM-driven except the
// shader playground which reuses the engine loop.

import { AsciiEngine } from './core/engine.js';
import { abyssFrame } from './scenes/abyss.js';
import { reignFrame } from './scenes/reign.js';
import { halftoneFrame, halftoneControls } from './scenes/halftone.js';
import { mountImage2Ascii } from './tools/image2ascii.js';
import { mountPfp } from './tools/pfp.js';
import { mountBanner } from './tools/textbanner.js';
import { mountShaderPlay } from './tools/shaderplay.js';

const VIEWS = ['abyss', 'reign', 'halftone', 'image', 'pfp', 'banner', 'shader'];

const state = new Map(); // view -> {engine?, stop?, mounted?}

const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => [...document.querySelectorAll(sel)];

function section(id) {
  return $(`section[data-view="${id}"]`);
}

async function ensureEngine(id, canvas, fontSize = 15) {
  const entry = state.get(id);
  if (entry.engine) return entry.engine;
  const engine = new AsciiEngine(canvas, { fontSize });
  await engine.init();
  engine.attachPointer();
  entry.engine = engine;
  const badge = $('#backend-badge');
  if (badge) badge.textContent = `renderer: ${engine.backendName}`;
  window.addEventListener('resize', () => {
    if (!section(id).hidden) {
      engine.resize();
    }
  });
  return engine;
}

function startScene(id, frameFn) {
  const entry = state.get(id);
  if (entry.stop) return;
  const { engine } = entry;
  entry.stop = engine.start((g, t) => frameFn(engine, g, t));
}

function stopScene(id) {
  const entry = state.get(id);
  if (entry.stop) {
    entry.stop();
    entry.stop = null;
  }
}

async function activate(id) {
  for (const v of VIEWS) {
    section(v).hidden = v !== id;
  }
  $$('.tab').forEach((b) => b.classList.toggle('active', b.dataset.view === id));

  const entry = state.get(id) ?? { stop: null, mounted: false };
  state.set(id, entry);

  if (['abyss', 'reign', 'halftone'].includes(id)) {
    const canvas = section(id).querySelector('canvas');
    await ensureEngine(id, canvas, id === 'abyss' ? 16 : 15);
    startScene(id, id === 'abyss' ? abyssFrame : id === 'reign' ? reignFrame : halftoneFrame);
    return;
  }
  if (id === 'shader') {
    const canvas = section(id).querySelector('canvas');
    const engine = await ensureEngine(id, canvas, 15);
    if (!entry.mounted) {
      const originalStart = engine.start.bind(engine);
      mountShaderPlay(engine, canvas, section(id).querySelector('.shader-mount'), (cb) => {
        const resume = () => {
          entry.stop = originalStart((g, t) => cb(g, t));
        };
        resume();
        entry.resume = resume;
      });
      entry.mounted = true;
      return;
    }
    if (entry.resume && !entry.stop) entry.resume();
    return;
  }
  if (!entry.mounted) {
    if (id === 'image') mountImage2Ascii(section(id));
    if (id === 'pfp') mountPfp(section(id));
    if (id === 'banner') mountBanner(section(id));
    entry.mounted = true;
  }
}

function deactivate(id) {
  stopScene(id);
}

async function boot() {
  // Prime the first view; others mount lazily on first visit.
  $$('.tab').forEach((btn) => {
    btn.addEventListener('click', () => {
      const current = $$('.tab').find((b) => b.classList.contains('active'))?.dataset.view;
      if (current && current !== btn.dataset.view) deactivate(current);
      activate(btn.dataset.view);
    });
  });
  // halftone controls
  $('#halftone-swap')?.addEventListener('click', () => {
    halftoneControls().swapped = !halftoneControls().swapped;
  });
  $('#halftone-density')?.addEventListener('input', (e) => {
    halftoneControls().density = +e.target.value / 100;
  });
  await activate('abyss');
}

boot();
