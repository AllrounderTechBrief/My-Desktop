import {useRef} from 'react'
import {ChevronLeft,ChevronRight,Check,Image as Img} from 'lucide-react'
import {useApp,BUILTIN} from '../lib/store'
import {wallSrc} from '../lib/api'
import {Thumb} from '../components/Thumb'
export function WallStrip(){
  const {bg,set,wallfavs,go}=useApp();const r=useRef<HTMLDivElement>(null);const items=[...BUILTIN,...wallfavs.map(f=>f.data)]
  const sc=(d:number)=>r.current?.scrollBy({left:d*400,behavior:'smooth'})
  return <section aria-label="Wallpapers" className="glass flex h-full min-h-0 flex-col px-3 py-2"><div className="flex items-center gap-2 px-1"><Img size={17}/><h3 className="m-0 flex-1 text-[14px] font-semibold">Wallpapers</h3><button className="t2 border-0 bg-transparent text-[12px] underline" onClick={()=>go('wallpapers')}>Browse more</button></div>
   <div className="flex min-h-0 flex-1 items-center gap-1"><button className="ib" aria-label="Previous" onClick={()=>sc(-1)}><ChevronLeft size={20}/></button>
   <div ref={r} className="scroll flex h-full min-w-0 flex-1 items-center gap-2.5 !overflow-y-hidden py-1">{items.map((w,i)=>{const cur=bg.url===w.url;return <button key={i} className="relative h-full max-h-[78px] w-[150px] flex-none overflow-hidden rounded-lg border-0 p-0 transition hover:scale-[1.03]" style={{outline:cur?'2px solid #fff':'none',outlineOffset:1}} aria-label={`Use ${w.title} as background`} aria-pressed={cur} onClick={()=>set('background',w)}><Thumb w={w}/>{cur&&<span className="absolute top-1 right-1 grid h-5 w-5 place-items-center rounded-full bg-black/70 text-white"><Check size={13}/></span>}</button>})}</div>
   <button className="ib" aria-label="Next" onClick={()=>sc(1)}><ChevronRight size={20}/></button></div></section>}
