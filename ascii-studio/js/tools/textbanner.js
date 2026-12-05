import { BANNER_STYLES, buildBanner } from './banner-model.js';
import { cellsToCanvas, cellsToSVG } from './common.js';
import { downloadText, downloadBlob } from '../core/util.js';

export function mountBanner(panel) {
  panel.innerHTML=`<div class="tool-grid"><div class="tool-controls">
    <p class="eyebrow">03 / WORDS → CHARACTERS</p>
    <label>Quick start<select id="bn-preset"><option value="hello">Hello world</option><option value="readme">README header</option><option value="terminal">Terminal sign</option></select></label>
    <label>Text · up to 4 lines × 32 characters<textarea id="bn-text" rows="4" maxlength="512" spellcheck="false">HELLO\nWORLD</textarea></label>
    <label>Style<select id="bn-style">${Object.keys(BANNER_STYLES).map(s=>`<option>${s}</option>`).join('')}</select></label>
    <label>Alignment<select id="bn-align"><option>left</option><option>center</option><option>right</option></select></label>
    <details class="fine-tune"><summary>[ + FINE TUNE ]</summary>
      <label>Character spacing<select id="bn-spacing">${[0,1,2,3,4].map(n=>`<option ${n===1?'selected':''}>${n}</option>`).join('')}</select></label>
      <label>Line gap<select id="bn-gap">${[0,1,2,3,4].map(n=>`<option ${n===1?'selected':''}>${n}</option>`).join('')}</select></label>
      <label class="check"><input id="bn-grad" type="checkbox" checked>Gradient color</label>
    </details>
    <label>Download as<select id="bn-format"><option>png</option><option>svg</option><option>txt</option></select></label>
    <button id="bn-download" class="primary-action">[ ↓ DOWNLOAD PNG ]</button>
    <div class="btn-row"><button id="bn-copy">Copy text</button><button id="bn-markdown">Copy Markdown</button></div>
    <p class="hint">A–Z, 0–9 and basic punctuation. Unsupported characters are marked with ? and reported below. Plain text has no color.</p>
    <p id="bn-status" class="hint" role="status" aria-live="polite"></p>
  </div><div class="tool-stage" id="bn-stage"><div class="preview-toolbar"><span id="bn-info"></span><span>preserves whitespace</span></div><div class="preview-viewport"><pre id="bn-out" class="ascii-out"></pre></div></div></div>`;
  const $=id=>panel.querySelector('#bn-'+id);
  let current;
  const status=text=>{$('status').textContent=text;};
  const escape=s=>s.replace(/[&<>]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;'}[c]));
  function render(){
    current=buildBanner($('text').value,{style:$('style').value,align:$('align').value,spacing:+$('spacing').value,lineGap:+$('gap').value,gradient:$('grad').checked});
    $('out').innerHTML=current.lines.map((line,y)=>`<span style="color:rgb(${current.cells[y*current.cols].color.join(',')})">${escape(line)}</span>`).join('\n');
    $('info').textContent=`${current.cols} × ${current.rows} cells`;
    $('download').textContent=`[ ↓ DOWNLOAD ${$('format').value.toUpperCase()} ]`;
    status([current.truncated?'Output limited to 4 lines × 32 characters.':'',current.unknown.length?'Unsupported (rendered as ?): '+current.unknown.join(' '):''].filter(Boolean).join(' '));
  }
  for(const id of ['text','style','align','spacing','gap','grad','format']) $(id).addEventListener('input',render);
  $('preset').addEventListener('change',()=>{
    $('text').value={hello:'HELLO\nWORLD',readme:'MY PROJECT',terminal:'SYSTEM\nONLINE'}[$('preset').value];
    $('align').value=$('preset').value==='hello'?'left':'center';render();
  });
  const copy=async markdown=>{
    render();
    try{await navigator.clipboard.writeText(markdown?'```text\n'+current.text+'\n```':current.text);status(markdown?'Markdown copied.':'Text copied.');}
    catch{status('Clipboard blocked. Select TXT and download instead.');}
  };
  $('copy').addEventListener('click',()=>copy(false));
  $('markdown').addEventListener('click',()=>copy(true));
  $('download').addEventListener('click',()=>{
    render();const {cells,cols,rows,text}=current;
    const opts={fontSize:12,cellW:8,cellH:14,background:'#05090d'};
    if($('format').value==='txt') downloadText(text,'banner.txt');
    if($('format').value==='svg') downloadText(cellsToSVG(cells,cols,rows,opts),'banner.svg','image/svg+xml');
    if($('format').value==='png') cellsToCanvas(cells,cols,rows,opts).toBlob(b=>{if(b){downloadBlob(b,'banner.png');status('PNG download requested.');}else status('PNG encoding failed. Try SVG.');});
  });
  render();
}
