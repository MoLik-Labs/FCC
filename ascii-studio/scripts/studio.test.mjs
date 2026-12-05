import test from 'node:test';
import assert from 'node:assert/strict';
import { initializeOnce } from '../js/core/lifecycle.js';
import { sampleGrid, buildAsciiGrid, cellsToSVG } from '../js/tools/common.js';
import { DEFAULTS, PRESETS, createHistory, parseRecipe, recipe, validateSettings } from '../js/tools/image-state.js';

test('initializer shares complete registration and can retry after failure',async()=>{
  const entry={}; let attempts=0;
  const init=async()=>{attempts++; await Promise.resolve(); return {ready:true};};
  const [a,b]=await Promise.all([initializeOnce(entry,init),initializeOnce(entry,init)]);
  assert.equal(attempts,1);assert.equal(a,b);assert.equal(entry.engine,a);assert.equal(entry.loading,null);
  const failed={};await assert.rejects(initializeOnce(failed,()=>{throw new Error('failure');}));
  assert.equal(failed.loading,null);assert.equal((await initializeOnce(failed,init)).ready,true);
});
test('alpha composites against matte before sampling',()=>{
  const image={width:1,height:1,data:new Uint8ClampedArray([255,0,0,0])};
  assert.equal(sampleGrid(image,1,1,[255,255,255]).lum[0],255);
  assert.equal(sampleGrid(image,1,1,[0,0,0]).lum[0],0);
  image.data[3]=128;
  assert.ok(sampleGrid(image,1,1,[0,0,0]).rgb[0] > .49);
  assert.throws(()=>sampleGrid(image,0,1));
});
test('tiny source can be enlarged without nonfinite output',()=>{
  const image={width:1,height:1,data:new Uint8ClampedArray([90,120,200,255])};
  const cells=buildAsciiGrid(image,40,20,{gamma:0.5,ditherStrength:.5});
  assert.equal(cells.length,800);assert.ok(cells.every(c=>Number.isFinite(c.bright)&&c.color.every(Number.isFinite)));
});
test('settings validate and recipes round-trip without source media',()=>{
  for(const s of Object.values(PRESETS)) assert.deepEqual(parseRecipe(recipe(s)),s);
  assert.throws(()=>parseRecipe('{"version":2,"tool":"image"}'));
  assert.throws(()=>parseRecipe('x'.repeat(40000)));
  const s=validateSettings({cols:Infinity,contrast:999,matte:'<script>',invert:'true',source:'secret'});
  assert.equal(s.cols,120);assert.equal(s.contrast,220);assert.equal(s.matte,DEFAULTS.matte);assert.equal(s.invert,false);assert.equal('source' in s,false);
});
test('undo/redo branches and history remains bounded',()=>{
  const h=createHistory(DEFAULTS,2);
  h.commit({...h.value,cols:80});h.commit({...h.value,cols:90});h.commit({...h.value,cols:100});
  h.undo();assert.equal(h.value.cols,90);h.undo();assert.equal(h.value.cols,80);assert.equal(h.canUndo,false);
  h.redo();assert.equal(h.value.cols,90);h.commit({...h.value,cols:110});assert.equal(h.canRedo,false);
  const value=h.value;value.cols=7;assert.equal(h.value.cols,110);
});
test('SVG accepts export cell metrics and escapes glyph markup',()=>{
  const svg=cellsToSVG([{ch:'<',color:[255,255,255]}],1,1,{fontSize:10,cellW:6,cellH:12});
  assert.match(svg,/width="6" height="12"/);assert.match(svg,/&lt;/);
});

import { buildBanner } from '../js/tools/banner-model.js';
import { FrameClock } from '../js/core/clock.js';
test('banner alignment, spacing and line breaks share a rectangular export grid',()=>{
  const b=buildBanner('AB\nA',{align:'right',spacing:2,lineGap:3});
  assert.equal(b.cols,12); assert.equal(b.rows,13); assert.equal(b.cells.length,156);
  assert.ok(b.lines.every(l=>l.length===12));
  assert.ok(b.lines[8].startsWith(' '.repeat(7)));
  assert.equal(b.text.split('\n').length,13);
});
test('banner warns on unsupported text, caps workload and keeps markup as text',()=>{
  const b=buildBanner('A😀\n'+'B'.repeat(40)+'\nC\nD\nE');
  assert.deepEqual(b.unknown,['😀']); assert.equal(b.truncated,true);
  assert.equal(b.cols,191); assert.equal(b.rows,23);
  assert.equal(buildBanner('').cells.length,5);
});
test('scene clock excludes paused time and clamps stalls',()=>{
  const c=new FrameClock(); c.tick(1000);c.tick(1016);
  assert.equal(c.time,.016);c.resume();c.tick(100000);
  assert.equal(c.time,.016); c.tick(100016);assert.equal(c.time,.032);
  c.tick(200000);assert.equal(c.time,.082);
});
