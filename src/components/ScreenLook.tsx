import {Rich} from './ui'
import {OwnAi} from './OwnAi'
import {useEffect,useState} from 'react'
import {api,listen,type AiReply} from '../lib/api'
import {useApp} from '../lib/store'

export interface Control{name:string;kind:string;x:number;y:number;w:number;h:number}
export interface Capture{title:string;app:string;png:string;text:string;blocked:boolean;controls:Control[]}
const EV='ultra-look'
/** Assistant button: minimises this window, captures the window behind, opens the preview. */
export async function lookNow(toast:(m:string,k?:any)=>void){
  try{const c=await api.screenLook();window.dispatchEvent(new CustomEvent(EV,{detail:c}))}catch(e:any){toast(String(e?.msg??e),'err')}
}

export function ScreenLook(){
  const {toast}=useApp()
  const [c,setC]=useState<Capture|null>(null),[text,setText]=useState(''),[q,setQ]=useState(''),[busy,setBusy]=useState(false),[ans,setAns]=useState<AiReply|null>(null),[pt,setPt]=useState('')
  const open=(x:Capture)=>{setC(x);setText(x.text);setQ('');setAns(null);setPt('')}
  useEffect(()=>{
    const h=(e:Event)=>open((e as CustomEvent).detail)
    window.addEventListener(EV,h)
    const off=listen('screen-look',(p:any)=>p?.error?toast(p.error,'err'):p?.capture&&open(p.capture))
    return()=>{window.removeEventListener(EV,h);off()}
  },[toast])
  if(!c)return null
  const close=()=>{setC(null);setText('');setAns(null)}
  const ask=async()=>{setBusy(true);try{setAns(await api.screenAsk(c.app,c.title,text,q))}catch(e:any){toast(String(e?.msg??e),'err')}finally{setBusy(false)}}
  const point=async()=>{if(!q.trim()){toast('Type what you want to do first','err');return}setBusy(true);try{const r=await api.screenPoint(c.app,c.title,c.controls,q);setPt(r.found?`Look for the blue box: ${r.say}`:r.say)}catch(e:any){toast(String(e?.msg??e),'err')}finally{setBusy(false)}}
  return <div className="fixed inset-0 z-[66] grid place-items-center bg-black/60 backdrop-blur-sm fade" onKeyDown={e=>e.key==='Escape'&&close()}>
    <div className="solid pop scroll max-h-[92vh] w-[min(720px,95vw)] overflow-auto p-6" role="dialog" aria-modal="true" aria-label="Look at my screen">
      <h2 className="text-lg font-semibold">Look at my screen <span className="text-xs opacity-60">Ultra · Beta</span></h2>
      {c.blocked?<p className="mt-3">This looks like a private window (passwords, banking or sign-in), so nothing was captured.</p>:<>
        <p className="mt-1 text-[13px] opacity-70">{c.app} · {c.title}</p>
        {c.png&&<img src={`data:image/png;base64,${c.png}`} alt="Captured window" className="mt-3 max-h-[220px] w-full rounded object-contain"/>}
        <p className="mt-3 text-[13px]">Only this text is sent to AI, or copied to your own AI. The picture stays on this PC and isn't saved. Delete anything private first.</p>
        <textarea aria-label="Text from the screen" className="input mt-1 h-28 w-full" value={text} onChange={e=>setText(e.target.value)} placeholder="No text was found in this window."/>
        <input aria-label="Your question" className="input mt-2 w-full" value={q} onChange={e=>setQ(e.target.value)} placeholder="What is this, and what should I do?" onKeyDown={e=>e.key==='Enter'&&!busy&&ask()}/>
        {pt&&<p className="mt-2 text-[14px]" aria-label="Pointer result">{pt}</p>}
        {ans&&<div className="mt-3 whitespace-pre-wrap rounded bg-black/10 p-3 text-[14px]" aria-label="Answer"><Rich t={ans.text}/></div>}
      </>}
      <div className="mt-4 flex justify-end gap-2">
        <button className="btn" onClick={close}>Close</button>
        {!c.blocked&&<OwnAi text={(q.trim()?q.trim()+'\n\n':'')+text}/>}
        {!c.blocked&&c.controls?.length>0&&<button className="btn" disabled={busy} onClick={point} title="Draws a box around the button. You click it yourself.">Show me where</button>}
        {!c.blocked&&<button className="btn btn-p" disabled={busy||!text.trim()} onClick={ask}>{busy?'Asking…':'Send text to AI'}</button>}
      </div>
    </div></div>
}
