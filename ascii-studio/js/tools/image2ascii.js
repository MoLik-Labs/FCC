import { CHARSETS, charsetList } from '../core/charsets.js';
import { ditherNames } from '../core/dither.js';
import { buildAsciiGrid, cellsToText, cellsToCanvas, cellsToSVG, demoImage } from './common.js';
import { downloadText, downloadBlob } from '../core/util.js';
import { readLocalImage } from '../core/image-import.js';
import { DEFAULTS, PRESETS, createHistory, parseRecipe, recipe } from './image-state.js';

const STORAGE = 'ascii-studio.image.settings.v1';
export function mountImage2Ascii(panel) {
  const options = values => values.map(v => `<option value="${v}">${v}</option>`).join('');
  const slider = (id, name, min, max) => `<label>${name} <output id="i2a-${id}-v"></output><input id="i2a-${id}" type="range" min="${min}" max="${max}"></label>`;
  panel.innerHTML = `<div class="tool-grid">
    <div class="tool-controls">
      <p class="eyebrow">01 / SOURCE → STYLE → EXPORT</p>
      <label class="file-label">[ OPEN IMAGE ]<input type="file" id="i2a-file" accept="image/*"></label>
      <button class="ghost" id="i2a-demo" type="button">[ use demo ]</button>
      <p class="hint">Drop here or paste an image while this tool is open. Local processing. Max 20 MB.</p>
      <label>One-click look<select id="i2a-preset">${options(Object.keys(PRESETS))}<option value="custom" disabled>custom / modified</option></select></label>
      ${slider('cols','Width · columns',40,200)}
      <label>Color<select id="i2a-color">${options(['mono','palette','original'])}</select></label>
      <label>Palette<select id="i2a-palette">${options(['abyss','ice','matrix','amber','coral','mono'])}</select></label>
      <div class="btn-row"><button id="i2a-undo">Undo</button><button id="i2a-redo">Redo</button><button id="i2a-reset">Reset look</button></div>
      <details class="fine-tune"><summary>[ + FINE TUNE ]</summary>
        <label>Charset<select id="i2a-charset">${options(charsetList())}</select></label>
        <label>Dithering<select id="i2a-dither">${options(ditherNames())}</select></label>
        ${slider('strength','Dither strength · %',0,100)}
        ${slider('contrast','Contrast · %',30,220)}
        ${slider('brightness','Brightness',-80,80)}
        ${slider('gamma','Gamma · %',30,250)}
        <label class="check"><input type="checkbox" id="i2a-invert">Invert ramp</label>
        <label>Background / alpha matte<input id="i2a-matte" type="color"></label>
        <p class="hint">Transparent source pixels blend onto this background before conversion.</p>
      </details>
      <div class="export-group"><label>Download as<select id="i2a-format">${options(['png','svg','txt'])}</select></label>
      <label>PNG scale<select id="i2a-scale"><option value="1">1×</option><option value="2">2×</option><option value="3">3×</option></select></label>
      <button class="primary-action" id="i2a-download">[ ↓ DOWNLOAD PNG ]</button>
      <button id="i2a-copy">[ copy text ]</button></div>
      <details class="fine-tune"><summary>[ RECIPE / SETTINGS ]</summary>
        <p class="hint">Saves settings only, not the source image. Reselect your image after reopening.</p>
        <div class="btn-row"><button id="i2a-recipe-save">Export recipe</button><button id="i2a-recipe-open">Import recipe</button></div>
        <input id="i2a-recipe-file" type="file" accept=".json,application/json" hidden>
        <button id="i2a-forget">Clear saved settings</button>
      </details>
      <p class="hint" id="i2a-status" role="status" aria-live="polite"></p>
    </div>
    <div class="tool-stage" id="i2a-stage"><div class="preview-toolbar"><span id="i2a-info">preview</span><label>Zoom <select id="i2a-zoom"><option value="fit">fit</option><option value="1">100%</option><option value="1.5">150%</option><option value="2">200%</option></select></label></div><div class="preview-viewport"><canvas id="i2a-canvas" aria-label="ASCII image preview"></canvas></div></div>
  </div>`;
  const $ = id => panel.querySelector('#i2a-' + id);
  const status = text => { $('status').textContent = text; };
  let initial = DEFAULTS;
  try { const saved = localStorage.getItem(STORAGE); if(saved) initial = parseRecipe(saved); }
  catch { status('Saved settings unavailable. Starting with defaults.'); }
  const history = createHistory(initial);
  let image = demoImage(), current = null, loadVersion = 0, timer = null;
  const keys = Object.keys(DEFAULTS);
  const controls = () => Object.fromEntries(keys.map(key => {
    const el = $(key);
    return [key, el.type === 'checkbox' ? el.checked : ['cols','contrast','brightness','gamma','strength','scale'].includes(key) ? +el.value : el.value];
  }));
  function persist() {
    try { localStorage.setItem(STORAGE, recipe(history.value)); status('Settings saved locally · source image is not saved.'); }
    catch { status('Local storage unavailable. Export a recipe to keep your settings.'); }
  }
  function sync() {
    const value = history.value;
    for(const key of keys) { const el=$(key); if(el.type==='checkbox') el.checked=value[key]; else el.value=value[key]; }
    $('preset').value = Object.keys(PRESETS).find(k => {
      const p = PRESETS[k];
      return keys.filter(key=>!['format','scale'].includes(key)).every(key=>p[key]===value[key]);
    }) || 'custom';
    $('undo').disabled=!history.canUndo; $('redo').disabled=!history.canRedo;
    for(const key of ['cols','contrast','brightness','gamma','strength']) $(key+'-v').textContent=value[key];
    $('download').textContent=`[ ↓ DOWNLOAD ${value.format.toUpperCase()} ]`;
  }
  function zoom() {
    const canvas=$('canvas');
    if($('zoom').value==='fit') { canvas.style.width='100%'; canvas.style.maxWidth=canvas.width+'px'; }
    else { canvas.style.width=canvas.width * +$('zoom').value+'px'; canvas.style.maxWidth='none'; }
  }
  function render() {
    clearTimeout(timer); timer=null;
    const s=controls(), cols=s.cols;
    const rows=Math.max(1,Math.min(300,Math.round(image.height/image.width*cols*0.5)));
    const matte=[1,3,5].map(i=>parseInt(s.matte.slice(i,i+2),16));
    const cells=buildAsciiGrid(image,cols,rows,{charset:CHARSETS[s.charset],ditherName:s.dither,colorMode:s.color,palette:s.palette,contrast:s.contrast/100,brightness:s.brightness/100,gamma:s.gamma/100,ditherStrength:s.strength/100,invert:s.invert,matte});
    // White-matte print preset: neutral dark glyphs, not pale tinted terminal ink.
    if(s.color==='mono') for(const c of cells) c.color = s.matte==='#ffffff' ? [16,22,26] : [190,214,218];
    const snapshot=cellsToCanvas(cells,cols,rows,{fontSize:10,cellW:6,cellH:12,background:s.matte});
    const canvas=$('canvas'); canvas.width=snapshot.width; canvas.height=snapshot.height;
    canvas.getContext('2d').drawImage(snapshot,0,0);
    current={cells,cols,rows,settings:s,text:cellsToText(cells,cols,rows)};
    $('info').textContent=`${cols} × ${rows} cells · ${cols*rows} glyph slots`;
    zoom();
  }
  function commit() { clearTimeout(timer); history.commit(controls()); sync(); persist(); render(); }
  for(const key of keys) {
    const el=$(key);
    el.addEventListener('input',()=>{
      if($(key+'-v')) $(key+'-v').textContent=el.value;
      clearTimeout(timer); timer=setTimeout(render,90);
    });
    // change groups a full slider drag into one undo step.
    el.addEventListener('change',commit);
  }
  $('preset').addEventListener('change',()=>{ if(PRESETS[$('preset').value]) { history.commit({...PRESETS[$('preset').value],format:history.value.format,scale:history.value.scale}); sync();persist();render(); } });
  $('reset').addEventListener('click',()=>{ history.commit({...DEFAULTS,format:history.value.format,scale:history.value.scale});sync();persist();render(); });
  for(const method of ['undo','redo']) $(method).addEventListener('click',()=>{history[method]();sync();persist();render();});
  $('zoom').addEventListener('change',zoom);
  const loadFile=async file=>{
    const version=++loadVersion;status('Reading image locally…');
    try { const decoded=await readLocalImage(file); if(version!==loadVersion) return; image=decoded;render();status('Image ready. Choose a look or download now.'); }
    catch(error) { if(version===loadVersion) status(error.message); }
  };
  $('file').addEventListener('change',e=>{if(e.target.files[0]) loadFile(e.target.files[0]);e.target.value='';});
  $('demo').addEventListener('click',()=>{++loadVersion;image=demoImage();render();status('Demo ready. Your settings are unchanged.');});
  panel.addEventListener('dragover',e=>e.preventDefault());
  panel.addEventListener('drop',e=>{e.preventDefault();const f=[...e.dataTransfer.files].find(f=>f.type.startsWith('image/'));if(f) loadFile(f);});
  document.addEventListener('paste',e=>{if(panel.hidden || /INPUT|TEXTAREA/.test(e.target.tagName)) return;const item=[...(e.clipboardData?.items || [])].find(i=>i.type.startsWith('image/'));if(item){e.preventDefault();loadFile(item.getAsFile());}});
  $('copy').addEventListener('click',async()=>{render();try{await navigator.clipboard.writeText(current.text);status('ASCII copied.');}catch{status('Clipboard blocked. Download TXT instead.');}});
  $('download').addEventListener('click',()=>{
    render(); const {cells,cols,rows,settings:s,text}=current;
    if(s.format==='txt') {downloadText(text,'ascii.txt');status('TXT download requested.');}
    if(s.format==='svg') {downloadText(cellsToSVG(cells,cols,rows,{fontSize:10,cellW:6,cellH:12,background:s.matte}),'ascii.svg','image/svg+xml');status('SVG download requested.');}
    if(s.format==='png') cellsToCanvas(cells,cols,rows,{fontSize:10*s.scale,cellW:6*s.scale,cellH:12*s.scale,background:s.matte}).toBlob(blob=>{if(blob){downloadBlob(blob,'ascii.png');status('PNG download requested.');}else status('PNG encoding failed. Try SVG.');});
  });
  $('recipe-save').addEventListener('click',()=>{history.commit(controls());downloadText(recipe(history.value),'ascii-recipe.json','application/json');sync();});
  $('recipe-open').addEventListener('click',()=>$('recipe-file').click());
  $('recipe-file').addEventListener('change',async e=>{
    const f=e.target.files[0]; e.target.value=''; if(!f) return;
    try { if(f.size>32768) throw new Error('Recipe exceeds 32 KB');history.commit(parseRecipe(await f.text()));sync();persist();render();status('Recipe applied. Source image is unchanged.'); }
    catch(error){status('Cannot import recipe: '+error.message);}
  });
  $('forget').addEventListener('click',()=>{try{localStorage.removeItem(STORAGE);status('Saved settings cleared. Current work is unchanged; future edits save again.');}catch{status('Storage unavailable.');}});
  sync();render();
}
