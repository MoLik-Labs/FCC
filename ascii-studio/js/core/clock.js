// Scene time advances only while ticking. RAF timestamps never become scene time.
export class FrameClock {
  constructor(){ this.time=0; this.last=null; }
  resume(){ this.last=null; }
  tick(ms){
    const dt=this.last===null ? 0 : Math.max(0,Math.min(.05,(ms-this.last)/1000));
    this.last=ms; this.time+=dt;
    return {time:this.time,dt};
  }
}
