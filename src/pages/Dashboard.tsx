import {useEffect,useMemo,useState,type ReactNode} from 'react'
import {GripVertical,EyeOff,Plus,Info} from 'lucide-react'
import {useApp,WIDGETS,type WidgetCfg} from '../lib/store'
import {MailWidget} from '../widgets/Mail'
import {CalWidget} from '../widgets/Cal'
import {TasksWidget} from '../widgets/Tasks'
import {NotesWidget} from '../widgets/Notes'
import {ActionsWidget} from '../widgets/Actions'
import {DockWidget} from '../widgets/Dock'
import {WallStrip} from '../widgets/WallStrip'
import {FocusWidget,DatesWidget,BookmarksWidget,RecentWidget,ClipboardWidget,DriveWidget} from '../widgets/Extras'
import {cn} from '../lib/util'
const REG:Record<string,{C:()=>ReactNode;w:number;fixed?:number}>={mail:{C:MailWidget,w:4.4},calendar:{C:CalWidget,w:3.6},tasks:{C:TasksWidget,w:3.8},dock:{C:DockWidget,w:1.3,fixed:86},notes:{C:NotesWidget,w:2.8},actions:{C:ActionsWidget,w:2.2},focus:{C:FocusWidget,w:2},dates:{C:DatesWidget,w:2.6},bookmarks:{C:BookmarksWidget,w:2.6},recent:{C:RecentWidget,w:3},clipboard:{C:ClipboardWidget,w:3},drive:{C:DriveWidget,w:3}}
const useCols=()=>{const f=()=>window.innerWidth>=1240?3:2;const [n,setN]=useState(f);useEffect(()=>{const h=()=>setN(f());window.addEventListener('resize',h);return()=>window.removeEventListener('resize',h)},[]);return n}
export function Dashboard(){
  const {widgets,setWidgets,toast}=useApp();const n=useCols();const [edit,setEdit]=useState(false),[drag,setDrag]=useState<string|null>(null),[over,setOver]=useState<string|null>(null)
  const name=(id:string)=>WIDGETS.find(w=>w.id===id)?.name??id
  const cols=useMemo(()=>{const c:string[][]=Array.from({length:n},()=>[]);const h=Array(n).fill(0);h[0]=-1.5;for(const w of widgets.filter(w=>w.on&&REG[w.id])){let k=0;for(let i=1;i<n;i++)if(h[i]<h[k]-0.01)k=i;c[k].push(w.id);h[k]+=REG[w.id].w||1.3}return c},[widgets,n])
  const move=(from:string,to:string)=>{if(from===to)return;const a=widgets.filter(w=>w.id!==from);const f=widgets.find(w=>w.id===from)!;a.splice(a.findIndex(w=>w.id===to),0,f);setWidgets(a)}
  const toggle=(id:string,on:boolean)=>setWidgets(widgets.map(w=>w.id===id?{...w,on}:w))
  const strip=widgets.find(w=>w.id==='wallpapers')?.on
  const cell=(id:string)=>{const R=REG[id];return <div key={id} className={cn('relative min-h-0 transition-[outline]',over===id&&drag!==id&&'drag-over rounded-2xl')} style={R.fixed?{flex:'none',height:R.fixed}:{flex:`${R.w} 1 0`,minHeight:150}} draggable={edit} onDragStart={e=>{setDrag(id);e.dataTransfer.effectAllowed='move'}} onDragOver={e=>{if(edit){e.preventDefault();setOver(id)}}} onDragLeave={()=>setOver(null)} onDrop={e=>{e.preventDefault();drag&&move(drag,id);setDrag(null);setOver(null)}} onDragEnd={()=>{setDrag(null);setOver(null)}}>
    <R.C/>{edit&&<div className="absolute inset-0 z-10 flex cursor-grab items-start justify-between rounded-2xl bg-black/35 p-2 backdrop-blur-[1px]"><span className="solid flex items-center gap-1.5 !rounded-lg px-2 py-1 text-[12px]"><GripVertical size={15}/>{name(id)}</span><button className="solid grid h-7 w-7 place-items-center !rounded-lg" aria-label={`Hide ${name(id)}`} onClick={()=>toggle(id,false)}><EyeOff size={15}/></button></div>}</div>}
  useEffect(()=>{const h=()=>setEdit(e=>{e&&toast('Layout saved','ok');return!e});window.addEventListener('toggle-customize',h);return()=>window.removeEventListener('toggle-customize',h)},[])
  const off=widgets.filter(w=>!w.on)
  return <div className="scroll flex min-h-0 flex-1 flex-col gap-3 px-6 pb-4 max-[1100px]:px-4">
    <div className="grid min-h-[380px] flex-1 gap-3" style={{gridTemplateColumns:n===3?'minmax(0,1.55fr) minmax(0,1fr) minmax(0,1fr)':'minmax(0,1.25fr) minmax(0,1fr)'}}>{cols.map((c,i)=><div key={i} className="flex min-h-0 flex-col gap-3">{c.map(cell)}</div>)}</div>
    {strip&&<div className="relative flex-none" style={{height:128}} draggable={edit} onDragStart={()=>setDrag('wallpapers')} onDragOver={e=>edit&&e.preventDefault()}><WallStrip/>{edit&&<button className="solid absolute top-2 right-2 z-10 grid h-7 w-7 place-items-center !rounded-lg" aria-label="Hide wallpaper strip" onClick={()=>toggle('wallpapers',false)}><EyeOff size={15}/></button>}</div>}
    {edit&&<div className="glass flex flex-none flex-wrap items-center gap-2 p-3 text-[13px]"><Info size={15} className="t2"/><span className="t2">Drag cards to reorder. Hidden widgets:</span>{off.length===0&&<span className="t3">none</span>}{off.map(w=><button key={w.id} className="chip" onClick={()=>toggle(w.id,true)}><Plus size={13}/>{name(w.id)}</button>)}</div>}
  </div>}
