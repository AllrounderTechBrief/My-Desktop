import {useEffect,useRef,useState} from 'react'
import {Pin,PinOff,Sparkles,Video} from 'lucide-react'
import {emit} from '@tauri-apps/api/event'
import {api,errMsg,type CalEvent,type Note,type Task} from '../lib/api'
import {parseQuick} from '../lib/util'
import {joinLabel,joinNow} from '../lib/calx'

/** Floating quick bar (Labs). Notes and tasks are saved here; anything else goes to the Assistant in the main window. */
export default function QuickBar(){
  const [t,setT]=useState(''),[pin,setPin]=useState(false),[msg,setMsg]=useState(''),[next,setNext]=useState<CalEvent|null>(null),[now,setNow]=useState(Date.now())
  const inp=useRef<HTMLInputElement>(null),pinR=useRef(false)
  const loadNext=()=>{const a=new Date(),b=new Date(a);b.setHours(23,59,59,999);api.cal(a.toISOString(),b.toISOString()).then(l=>setNext((l??[]).filter(x=>!x.allDay&&+new Date(x.end)>Date.now()).sort((x,y)=>+new Date(x.start)-+new Date(y.start))[0]??null)).catch(()=>setNext(null))}
  useEffect(()=>{
    const dark=window.matchMedia?.('(prefers-color-scheme: dark)').matches??true
    api.settings().then(s=>{document.documentElement.dataset.theme=s.theme==='light'||(s.theme==='auto'&&!dark)?'light':'dark'}).catch(()=>{document.documentElement.dataset.theme='dark'})
    loadNext();inp.current?.focus()
    const f=()=>{setNow(Date.now());inp.current?.focus();loadNext()},b=()=>{if(!pinR.current)api.quickHide().catch(()=>{})},k=(e:KeyboardEvent)=>{if(e.key==='Escape')api.quickHide().catch(()=>{})}
    window.addEventListener('focus',f);window.addEventListener('blur',b);window.addEventListener('keydown',k);const i=setInterval(()=>setNow(Date.now()),30000)
    return()=>{window.removeEventListener('focus',f);window.removeEventListener('blur',b);window.removeEventListener('keydown',k);clearInterval(i)}},[])
  const togglePin=()=>{pinR.current=!pinR.current;setPin(pinR.current)}
  const go=async()=>{const s=t.trim();if(!s)return;const m=s.match(/^(note|task|todo)\s*[:-]?\s+(.+)$/i)
    try{
      if(m&&m[1].toLowerCase()==='note'){await api.save('note',{title:m[2].slice(0,60),body:m[2],checklist:[],tags:[],pinned:false,color:'yellow'} as Note);await emit('items-changed',{kind:'note'}).catch(()=>{});setMsg('Saved to Notes')}
      else if(m){const p=parseQuick(m[2]);await api.save('task',{title:p.title||m[2],due:p.due,hasTime:p.hasTime,priority:p.priority,category:p.category,recur:p.recur,done:false} as Task);await emit('items-changed',{kind:'task'}).catch(()=>{});setMsg('Added to Tasks')}
      else{await api.quickAsk(s);setMsg('Sent to the Assistant')}
      setT('')}catch(e){setMsg(errMsg(e))}}
  const time=(e:CalEvent)=>new Date(e.start).toLocaleTimeString([],{hour:'2-digit',minute:'2-digit'})
  return <div className="glass m-2 flex h-[calc(100vh-16px)] flex-col gap-2 p-3" style={{background:'var(--solid)'}}>
    <div className="flex items-center gap-2" data-tauri-drag-region><Sparkles size={18} className="shrink-0" style={{color:'var(--acc)'}}/>
      <input ref={inp} className="input flex-1 !py-2.5 text-[15px]" aria-label="Quick bar" placeholder='Ask, open an app, or start with "note" or "task"' value={t} onChange={e=>setT(e.target.value)} onKeyDown={e=>{if(e.key==='Enter')go()}}/>
      <button className="btn !px-2" aria-label={pin?'Unpin':'Pin open'} title={pin?'Unpin (closes when you click away)':'Pin open (stays on top)'} onClick={togglePin}>{pin?<PinOff size={15}/>:<Pin size={15}/>}</button></div>
    {next?<div className="row !px-1"><Video size={15} className="t3"/><span className="flex-1 truncate text-[13px]">Next: {next.title} · {time(next)}</span>{joinNow(next,now)&&<button className="btn btn-p !py-1 text-[12.5px]" onClick={()=>api.joinOpen(next.joinUrl!).catch(e=>setMsg(errMsg(e)))}>{joinLabel(next)}</button>}</div>:<div className="t3 px-1 text-[12.5px]">No more meetings today.</div>}
    {msg&&<div role="status" className="px-1 text-[13px]">{msg}</div>}
    <div className="t3 mt-auto px-1 text-[12px]">Enter to run · "note buy milk" saves a note · "task call bank tomorrow 5pm" adds a task · Esc closes</div>
  </div>}
