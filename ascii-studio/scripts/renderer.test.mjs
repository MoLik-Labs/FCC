import test from 'node:test';
import assert from 'node:assert/strict';
import { WebGPUBackend } from '../js/core/webgpu.js';

test('GPU frame uploads actual matrix at byte 32 and preserves float glow bits', () => {
  const writes = [];
  const pass = { setBindGroup(){}, setPipeline(){}, draw(){}, end(){} };
  let binds = 0;
  const gpu = new WebGPUBackend({}, { cols: 16, rows: 8 });
  gpu.device = {
    queue: { writeBuffer(buffer, offset, data, start = 0, length = data.byteLength) {
      writes.push({buffer, bytes: data.slice(start, start + length)});
    }, submit(){} },
    createBindGroup(){ binds++; return {}; },
    createCommandEncoder(){ return { beginRenderPass(){ return pass; }, finish(){ return {}; } }; },
  };
  gpu.buffers = { cells: 'cells', uni: 'uni' };
  gpu.ctx = { getCurrentTexture(){ return { createView(){ return {}; } }; } };
  gpu.atlasTex = gpu.glowTex = { createView(){ return {}; } };
  gpu.view.set([1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]);
  const grid = { char: new Int16Array([4]), color: new Uint32Array([0xff112233]), glow: new Float32Array([0.75]) };
  gpu.render(grid, 1, 1, 10, 12);
  const uniform = writes.find(w => w.buffer === 'uni').bytes;
  assert.equal(uniform.byteLength, 96);
  assert.deepEqual([...new Float32Array(uniform, 32, 16)], [...gpu.view]);
  assert.deepEqual([...new Float32Array(uniform, 8, 4)], [10,12,16,8]);
  const cells = writes.find(w => w.buffer === 'cells').bytes;
  assert.equal(new Uint32Array(cells)[0], 4);
  assert.equal(new Float32Array(cells)[2], 0.75);
  gpu.render(grid, 1, 1, 10, 12);
  assert.equal(binds, 1, 'bind groups should be reused between frames');
});

test('GPU imports request render-attachment usage and validate before claiming canvas', async () => {
  const original = Object.fromEntries(['navigator','document','GPUTextureUsage','GPUBufferUsage','GPUShaderStage'].map(key=>[key,Object.getOwnPropertyDescriptor(globalThis,key)]));
  let claims=0, validationError=null;
  const textures=[];
  const device={
    pushErrorScope(){},async popErrorScope(){return validationError;},
    createTexture(desc){textures.push(desc);return {};},
    queue:{copyExternalImageToTexture(){}},createSampler(){return {};},
    createShaderModule(){return {async getCompilationInfo(){return {messages:[]};}};},
    addEventListener(){},createBuffer(){return {};},createBindGroupLayout(){return {};},
    createPipelineLayout(){return {};},async createRenderPipelineAsync(){return {};},
  };
  const globals={
    navigator:{gpu:{async requestAdapter(){return {async requestDevice(){return device;}};},getPreferredCanvasFormat(){return 'bgra8unorm';}}},
    document:{createElement(){return {getContext(){return {createRadialGradient(){return {addColorStop(){}};},fillRect(){}};}};}},
    GPUTextureUsage:{TEXTURE_BINDING:1,COPY_DST:2,RENDER_ATTACHMENT:4},
    GPUBufferUsage:{UNIFORM:1,COPY_DST:2,STORAGE:4},GPUShaderStage:{VERTEX:1,FRAGMENT:2},
  };
  for(const [key,value] of Object.entries(globals)) Object.defineProperty(globalThis,key,{value,configurable:true});
  try {
    const canvas={getContext(){claims++;return {};}};
    const atlas={canvas:{width:32,height:32}};
    await new WebGPUBackend(canvas,atlas).init();
    assert.equal(claims,1);assert.ok(textures.every(t=>(t.usage&4)!==0));
    validationError={message:'invalid texture'};
    await assert.rejects(new WebGPUBackend(canvas,atlas).init(),/invalid texture/);
    assert.equal(claims,1,'validation failure must not lock the canvas context');
  } finally {
    for(const [key,desc] of Object.entries(original)) {
      if(desc) Object.defineProperty(globalThis,key,desc); else delete globalThis[key];
    }
  }
});
