// Serializable settings only. Source media never enters localStorage or recipes.
import { CHARSETS } from '../core/charsets.js';
import { ditherNames } from '../core/dither.js';
export const DEFAULTS = Object.freeze({ cols:120, charset:'standard', dither:'none', color:'palette', palette:'abyss', contrast:100, brightness:0, gamma:100, strength:100, invert:false, matte:'#04080f', format:'png', scale:1 });
export const PRESETS = Object.freeze({
  clean: { ...DEFAULTS },
  detailed: { ...DEFAULTS, cols:160, charset:'detailed', dither:'floyd-steinberg', contrast:115 },
  terminal: { ...DEFAULTS, palette:'matrix', dither:'bayer', cols:100, contrast:125 },
  photo: { ...DEFAULTS, color:'original', cols:140, dither:'atkinson', contrast:110 },
  print: { ...DEFAULTS, color:'mono', matte:'#ffffff', invert:true, cols:100 },
});
const enums = { charset:Object.keys(CHARSETS), dither:ditherNames(), color:['mono','palette','original'], palette:['abyss','ice','matrix','amber','coral','mono'], format:['png','svg','txt'] };
const ranges = { cols:[40,200], contrast:[30,220], brightness:[-80,80], gamma:[30,250], strength:[0,100], scale:[1,3] };
export function validateSettings(raw = {}) {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) throw new Error('Invalid settings');
  const result = { ...DEFAULTS };
  for (const [key, values] of Object.entries(enums)) if (values.includes(raw[key])) result[key] = raw[key];
  for (const [key, [min,max]] of Object.entries(ranges)) {
    if (typeof raw[key] === 'number' && Number.isFinite(raw[key])) result[key] = Math.round(Math.max(min,Math.min(max,raw[key])));
  }
  if (typeof raw.invert === 'boolean') result.invert = raw.invert;
  if (typeof raw.matte === 'string' && /^#[0-9a-f]{6}$/i.test(raw.matte)) result.matte = raw.matte;
  return result;
}
export function parseRecipe(text) {
  if (text.length > 32768) throw new Error('Recipe exceeds 32 KB');
  const doc = JSON.parse(text);
  if (doc?.version !== 1 || doc?.tool !== 'image') throw new Error('Unsupported recipe version or tool');
  return validateSettings(doc.settings);
}
export function recipe(settings) { return JSON.stringify({version:1,tool:'image',settings:validateSettings(settings)},null,2); }
export function createHistory(initial, limit = 60) {
  let past = [], future = [], value = validateSettings(initial);
  return {
    get value(){ return {...value}; },
    get canUndo(){ return past.length > 0; }, get canRedo(){ return future.length > 0; },
    commit(next){ next = validateSettings(next); if(JSON.stringify(next) === JSON.stringify(value)) return false; past.push(value); if(past.length > limit) past.shift(); value=next; future=[]; return true; },
    undo(){ if(!past.length) return; future.push(value); value=past.pop(); },
    redo(){ if(!future.length) return; past.push(value); value=future.pop(); },
  };
}
