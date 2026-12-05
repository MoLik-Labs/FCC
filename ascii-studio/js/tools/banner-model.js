import { glyph, supportsGlyph } from '../data/font5x7.js';
export const BANNER_STYLES = Object.freeze({
  solid:{on:'█',off:' '}, shade:{on:'▓',off:'░'}, outline:{on:'#',off:' '},
  retro:{on:'▛',off:' ',alt:'▜'}, dots:{on:'●',off:'·'},
});
export function buildBanner(text, {style='solid', align='left', spacing=1, lineGap=1, gradient=true}={}) {
  const source = String(text).replace(/\r\n?/g,'\n').split('\n').slice(0,4).map(l=>[...l].slice(0,32).join(''));
  const unknown = [...new Set([...source.join('')].filter(c=>!supportsGlyph(c)))];
  const width = Math.max(0,...source.map(l=>[...l].length));
  spacing = Math.max(0,Math.min(4,Math.round(Number(spacing)||0)));
  lineGap = Math.max(0,Math.min(4,Math.round(Number(lineGap)||0)));
  const cols = Math.max(1,width*5 + Math.max(0,width-1)*spacing);
  const ink = BANNER_STYLES[style] || BANNER_STYLES.solid;
  const lines=[];
  source.forEach((line,index)=>{
    const chars=[...line];
    const lineWidth=chars.length ? chars.length*5+(chars.length-1)*spacing : 0;
    const pad=align==='right' ? cols-lineWidth : align==='center' ? Math.floor((cols-lineWidth)/2) : 0;
    for(let row=0;row<5;row++) {
      let rendered=' '.repeat(pad);
      chars.forEach((ch,i)=>{
        const bits=glyph(ch)[row];
        for(let x=0;x<5;x++) rendered += bits & (1<<(4-x)) ? (ink.alt && (rendered.length%2) ? ink.alt : ink.on) : ink.off;
        if(i<chars.length-1) rendered+=' '.repeat(spacing);
      });
      lines.push(rendered.padEnd(cols,' '));
    }
    if(index<source.length-1) for(let gap=0;gap<lineGap;gap++) lines.push(' '.repeat(cols));
  });
  const cells=lines.flatMap((line,y)=>[...line].map(ch=>({ch,color:gradient ? [120+Math.round(y/Math.max(1,lines.length-1)*60),190+Math.round(y/Math.max(1,lines.length-1)*40),255] : [194,214,214]})));
  return {text:lines.join('\n'),lines,cells,cols,rows:lines.length,unknown,truncated:text.replace(/\r\n?/g,'\n').split('\n').length>4 || text.split('\n').some(l=>[...l].length>32)};
}
