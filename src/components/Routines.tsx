import {useEffect,useState} from 'react'
import {Play,Pencil,Trash2,Plus,ArrowUp,ArrowDown,Loader2,AppWindow,Globe,FolderOpen,LayoutPanelLeft,Timer,Workflow} from 'lucide-react'
import {open as pick} from '@tauri-apps/plugin-dialog'
import {useApp,type Page} from '../lib/store'
import {api,errMsg} from '../lib/api'
import {runRoutine,type Routine,type RStep} from '../lib/routines'
import {Switch} from './ui'
import {cn} from '../lib/util'

const ICON:Record<string,any>={app:AppWindow,site:Globe,path:FolderOpen,layout:LayoutPanelLeft,focus:Timer,page:Workflow}

const DAYS=['Sun','Mon','Tue','Wed','Thu','Fri','Sat']
const hhmm=(d:Date)=>`${String(d.getHours()).padStart(2,'0')}:${String(d.getMinutes()).padStart(2,'0')}`
/** Runs scheduled routines while the app is open. Shows a 10-second notice with Skip; never runs a missed time later. */
export function RoutineScheduler(){
  const {settings,set,go,toast}=useApp();const list=((settings.routines as Routine[])||[]).filter(r=>r.at?.on&&r.at.days.length)
  const [due,setDue]=useState<{r:Routine;left:number}|null>(null)
  const check=()=>{const n=new Date(),ok=[hhmm(n),hhmm(new Date(+n-60000))],last=(settings.routineLastRun as Record<string,string>)||{}
    const r=list.find(r=>ok.includes(r.at!.time)&&r.at!.days.includes(n.getDay())&&last[r.id]!==`${n.toDateString()} ${r.at!.time}`)
    if(r&&!due){set('routineLastRun',{...last,[r.id]:`${n.toDateString()} ${r.at!.time}`});setDue({r,left:10})}}
  useEffect(()=>{check();const i=setInterval(check,15000);return()=>clearInterval(i)})
  useEffect(()=>{if(!due)return;if(due.left<=0){const r=due.r;setDue(null);runRoutine(r,{go,toast});return}const t=setTimeout(()=>setDue(d=>d&&{...d,left:d.left-1}),1000);return()=>clearTimeout(t)},[due])
  if(!due)return null
  return <div role="status" className="solid fixed right-5 bottom-5 z-50 flex items-center gap-3 rounded-xl px-4 py-3 shadow-lg"><Workflow size={16} className="text-blue-400"/><span className="text-[13.5px]">“{due.r.name}” starts in {due.left} s</span><button className="btn !py-1 text-[12.5px]" onClick={()=>setDue(null)}>Skip</button><button className="btn btn-p !py-1 text-[12.5px]" onClick={()=>setDue(d=>d&&{...d,left:0})}>Run now</button></div>}
export function RoutinesView(){
  const {settings,set,go,toast}=useApp()
  const list=(settings.routines as Routine[])||[]
  const presets=((settings.layoutPresets as {name?:string}[])||[]).map(p=>p.name).filter(Boolean) as string[]
  const [ed,setEd]=useState<Routine|null>(null),[apps,setApps]=useState<[string,string][]>([]),[q,setQ]=useState(''),[url,setUrl]=useState(''),[busy,setBusy]=useState('')
  useEffect(()=>{if(ed&&!apps.length)api.startApps().then(r=>setApps(Array.isArray(r)?r:[])).catch(()=>{})},[ed])
  const save=()=>{if(!ed)return;const name=ed.name.trim();if(!name)return toast('Give the routine a name','err');if(!ed.steps.length)return toast('Add at least one step','err');set('routines',[...list.filter(r=>r.id!==ed.id),{...ed,name}]);setEd(null);toast(`Saved "${name}"`,'ok')}
  const add=(s:RStep)=>setEd(e=>e&&{...e,steps:[...e.steps,s].slice(0,12)})
  const move=(i:number,d:number)=>setEd(e=>{if(!e)return e;const st=[...e.steps];const j=i+d;if(j<0||j>=st.length)return e;[st[i],st[j]]=[st[j],st[i]];return {...e,steps:st}})
  const run=async(r:Routine)=>{setBusy(r.id);await runRoutine(r,{go,toast});setBusy('')}
  const shown=apps.filter(a=>q.trim()&&a[0].toLowerCase().includes(q.trim().toLowerCase())).slice(0,8)
  return <div>
    {!ed?<div className="space-y-3">
      <p className="t2 m-0 text-[13px]">One click (or type “run &lt;name&gt;” in Assistant) opens your apps, sites and folders, then arranges them. Nothing is closed or deleted.</p>
      {list.length===0&&<div className="glass rounded-lg p-3 text-[13px]"><Workflow size={16} className="mb-1 text-blue-400"/>No routines yet. Example: <b>Start work</b> = Outlook + Teams + your “Work” layout + 25 min focus.</div>}
      {list.map(r=><div key={r.id} className="glass flex items-center gap-2 rounded-lg p-3">
        <div className="min-w-0 flex-1"><div className="truncate font-medium">{r.name}</div><div className="t3 truncate text-[12px]">{r.at?.on?`Runs ${r.at.time} ${r.at.days.map(d=>DAYS[d]).join(' ')} · `:''}{r.steps.map(x=>x.label).join(' → ')}</div></div>
        <button className="btn btn-p !py-1 text-[12.5px]" disabled={!!busy} onClick={()=>run(r)}>{busy===r.id?<Loader2 size={13} className="animate-spin"/>:<Play size={13}/>}Run</button>
        <button className="ib" aria-label={`Edit ${r.name}`} onClick={()=>setEd(r)}><Pencil size={14}/></button>
        <button className="ib" aria-label={`Delete ${r.name}`} onClick={()=>{if(window.confirm(`Delete the routine "${r.name}"? Your apps and files are not touched.`))set('routines',list.filter(x=>x.id!==r.id))}}><Trash2 size={14}/></button>
      </div>)}
      <button className="btn btn-p" onClick={()=>setEd({id:String(Date.now()),name:'',steps:[]})}><Plus size={15}/>New routine</button>
    </div>:<div className="space-y-3">
      <input className="input w-full" placeholder="Name, e.g. Start work" value={ed.name} onChange={e=>setEd({...ed,name:e.target.value})}/>
      <ol className="m-0 space-y-1.5 pl-0">{ed.steps.map((s,i)=>{const I=ICON[s.kind];return <li key={i} className="glass flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-[13px]"><span className="t3 w-4">{i+1}</span><I size={14} className="text-blue-400"/><span className="min-w-0 flex-1 truncate">{s.label}</span>
        <button className="ib" aria-label="Move up" onClick={()=>move(i,-1)}><ArrowUp size={13}/></button><button className="ib" aria-label="Move down" onClick={()=>move(i,1)}><ArrowDown size={13}/></button><button className="ib" aria-label="Remove step" onClick={()=>setEd({...ed,steps:ed.steps.filter((_,k)=>k!==i)})}><Trash2 size={13}/></button></li>})}</ol>
      <div className="glass space-y-2 rounded-lg p-3 text-[13px]"><b>Add a step</b>
        <div><input className="input w-full" placeholder="App: type a name, e.g. Outlook" value={q} onChange={e=>setQ(e.target.value)}/>
          {shown.map(a=><button key={a[1]} className="row w-full text-left text-[13px]" onClick={()=>{add({kind:'app',target:'startapp:'+a[1],label:a[0]});setQ('')}}><AppWindow size={14}/>{a[0]}</button>)}</div>
        <div className="flex gap-2"><input className="input flex-1" placeholder="Website, e.g. https://outlook.office.com" value={url} onChange={e=>setUrl(e.target.value)}/><button className="btn" disabled={!/^https?:\/\/\S+\.\S+/.test(url.trim())} onClick={()=>{const u=url.trim();add({kind:'site',target:u,label:u.replace(/^https?:\/\//,'').split('/')[0]});setUrl('')}}><Globe size={14}/>Add</button></div>
        <div className="flex flex-wrap gap-2">
          <button className="btn" onClick={async()=>{const p=await pick({directory:true});if(typeof p==='string')add({kind:'path',target:p,label:p.split(/[\\/]/).pop()||p})}}><FolderOpen size={14}/>Folder</button>
          <button className="btn" onClick={async()=>{const p=await pick({});if(typeof p==='string')add({kind:'path',target:p,label:p.split(/[\\/]/).pop()||p})}}><FolderOpen size={14}/>File</button>
          {presets.length>0&&<select className="input !w-auto" value="" onChange={e=>{if(e.target.value)add({kind:'layout',target:e.target.value,label:`Layout: ${e.target.value}`})}}><option value="">Saved layout…</option>{presets.map(p=><option key={p}>{p}</option>)}</select>}
          <button className="btn" onClick={()=>add({kind:'focus',target:'25',label:'Focus timer'})}><Timer size={14}/>Focus timer</button>
        </div>
        {!presets.length&&<div className="t3 text-[12px]">Tip: save a layout on the Layouts page to use it here.</div>}
      </div>
      <div className="glass space-y-2 rounded-lg p-3 text-[13px]"><div className="flex items-center gap-2"><b className="flex-1">Run by itself <span className="chip !px-2 !py-0 !text-[11px]">Pro · free in early access</span></b><Switch on={!!ed.at?.on} label="Run this routine by itself" onChange={on=>setEd({...ed,at:{time:ed.at?.time??'09:00',days:ed.at?.days??[1,2,3,4,5],on}})}/></div>
        {ed.at?.on&&<div className="flex flex-wrap items-center gap-2"><input type="time" className="input !w-auto" aria-label="Time" value={ed.at.time} onChange={e=>setEd({...ed,at:{...ed.at!,time:e.target.value}})}/>{DAYS.map((d,i)=><button key={d} role="checkbox" aria-checked={ed.at!.days.includes(i)} aria-label={d} className={cn('chip',ed.at!.days.includes(i)&&'on')} onClick={()=>{const ds=ed.at!.days;setEd({...ed,at:{...ed.at!,days:ds.includes(i)?ds.filter(x=>x!==i):[...ds,i].sort()}})}}>{d}</button>)}</div>}
        {ed.at?.on&&<div className="t3 text-[12px]">While MyDesktop Ultra is running. You get 10 seconds to skip it each time.</div>}</div>
      <div className="flex justify-end gap-2"><button className="btn" onClick={()=>setEd(null)}>Cancel</button><button className="btn btn-p" onClick={save}>Save routine</button></div>
    </div>}
  </div>
}
