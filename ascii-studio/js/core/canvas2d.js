// Canvas2D fallback backend — same grid contract as the WebGPU backend:
// bright cells get a soft radial glow sprite behind the glyph, then the
// glyph itself is drawn from the atlas (drawImage keeps this fast enough
// for ~10k cells).

function makeGlowSprite(size) {
  const c = document.createElement('canvas');
  c.width = c.height = size;
  const ctx = c.getContext('2d');
  const g = ctx.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
  g.addColorStop(0, 'rgba(255,255,255,0.85)');
  g.addColorStop(0.35, 'rgba(160,210,255,0.35)');
  g.addColorStop(1, 'rgba(120,180,255,0)');
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, size, size);
  return c;
}

export class Canvas2DBackend {
  constructor(canvas, atlas) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d');
    this.atlas = atlas;
    this.glow = makeGlowSprite(64);
  }

  resize(cols, rows, cellW, cellH, dpr) {
    this.cols = cols;
    this.rows = rows;
    this.cellW = cellW;
    this.cellH = cellH;
    this.dpr = dpr;
    this.ctx.imageSmoothingEnabled = true;
  }

  render(grid, cols, rows, cellW, cellH) {
    const { ctx, atlas, glow } = this;
    const { char, color, glow: glowArr } = grid;
    ctx.fillStyle = '#04080f';
    ctx.fillRect(0, 0, this.canvas.width, this.canvas.height);
    ctx.globalCompositeOperation = 'lighter';
    for (let i = 0; i < cols * rows; i++) {
      const g = glowArr[i];
      if (g > 0.22) {
        const x = (i % cols) * cellW;
        const y = Math.floor(i / cols) * cellH;
        const s = cellW * 6 * (0.55 + g * 0.8);
        ctx.globalAlpha = Math.min(0.8, g * 0.75);
        ctx.drawImage(glow, x + cellW / 2 - s / 2, y + cellH / 2 - s / 2, s, s);
      }
    }
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = 'source-over';
    const cell = atlas.cell;
    for (let i = 0; i < cols * rows; i++) {
      const ci = char[i];
      if (ci <= 0) continue;
      const c = color[i] >>> 0;
      const r = c & 255;
      const gg = (c >>> 8) & 255;
      const b = (c >>> 16) & 255;
      ctx.fillStyle = `rgb(${r},${gg},${b})`;
      const ax = (ci % atlas.cols) * cell;
      const ay = Math.floor(ci / atlas.cols) * cell;
      const x = (i % cols) * cellW;
      const y = Math.floor(i / cols) * cellH;
      // Draw the atlas glyph scaled into the cell, horizontally centered.
      const w = cellW * 1.12;
      const h = cellH * 1.06;
      ctx.drawImage(atlas.canvas, ax, ay, cell, cell, x + (cellW - w) / 2, y + (cellH - h) / 2, w, h);
    }
  }
}
