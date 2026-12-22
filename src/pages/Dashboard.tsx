import {OfficeRow} from '../widgets/Office'
import {useEffect,useMemo,useState,type ReactNode} from 'react'
import {GripVertical,EyeOff,Plus,Info,X,LayoutGrid} from 'lucide-react'
import {useApp,WIDGETS,type WidgetCfg} from '../lib/store'
import {MailWidget} from '../widgets/Mail'
import {CalWidget} from '../widgets/Cal'
import {TasksWidget} from '../widgets/Tasks'
import {NotesWidget} from '../widgets/Notes'
import {ActionsWidget} from '../widgets/Actions'
import {DockWidget} from '../widgets/Dock'
import {WallStrip} from '../widgets/WallStrip'
import {FocusWidget,DatesWidget,BookmarksWidget,RecentWidget,ClipboardWidget,DriveWidget} from '../widgets/Extras'
import {SitesWidget} from '../widgets/Sites'
import {cn} from '../lib/util'
const REG:Record<string,{C:()=>ReactNode;w:number;fixed?:number}>={mail:{C:MailWidget,w:4.4},calendar:{C:CalWidget,w:3.6},tasks:{C:TasksWidget,w:3.8},dock:{C:DockWidget,w:1.3,fixed:86},notes:{C:NotesWidget,w:2.8},actions:{C:ActionsWidget,w:2.2},focus:{C:FocusWidget,w:2},dates:{C:DatesWidget,w:2.6},bookmarks:{C:BookmarksWidget,w:2.6},sites:{C:SitesWidget,w:3.4},recent:{C:RecentWidget,w:3},clipboard:{C:ClipboardWidget,w:3},drive:{C:DriveWidget,w:3}}
const useCols=()=>{const f=()=>window.innerWidth>=1240?3:2;const [n,setN]=useState(f);useEffect(()=>{const h=()=>setN(f());window.addEventListener('resize',h);return()=>window.removeEventListener('resize',h)},[]);return n}
export function Dashboard(){
  const {widgets,setWidgets,toast}=useApp();const n=useCols();const [edit,setEdit]=useState(false),[clear,setClear]=useState(false),[menu,setMenu]=useState(false),[drag,setDrag]=useState<string|null>(null),[over,setOver]=useState<string|null>(null)
  const name=(id:string)=>WIDGETS.find(w=>w.id===id)?.name??id
  const cols=useMemo(()=>{const c:string[][]=Array.from({length:n},()=>[]);const h=Array(n).fill(0);h[0]=-1.5;for(const w of widgets.filter(w=>(w.on||w.gap)&&REG[w.id])){let k=0;for(let i=1;i<n;i++)if(h[i]<h[k]-0.01)k=i;c[k].push(w.id);h[k]+=REG[w.id].w||1.3}return c},[widgets,n])
  const move=(from:string,to:string)=>{if(from===to)return;const a=widgets.filter(w=>w.id!==from);const f=widgets.find(w=>w.id===from)!;a.splice(a.findIndex(w=>w.id===to),0,f);setWidgets(a)}
  const toggle=(id:string,on:boolean)=>setWidgets(widgets.map(w=>w.id===id?{id,on}:w))
  const shut=(id:string)=>{setWidgets(widgets.map(w=>w.id===id?{id,on:false,gap:true}:w));toast(`${name(id)} closed. Bring it back with the button at the bottom right.`,'ok')}
  const isGap=(id:string)=>!widgets.find(w=>w.id===id)?.on
  const closeBtn=(id:string)=>!edit&&<button className="solid absolute -top-1.5 -right-1.5 z-10 grid h-[26px] w-[26px] place-items-center !rounded-full opacity-75 transition-opacity hover:opacity-100 focus-visible:opacity-100" aria-label={`Close ${name(id)}`} title={`Close ${name(id)}`} onClick={()=>shut(id)}><X size={15}/></button>
  const strip=widgets.find(w=>w.id==='wallpapers')?.on
  const cell=(id:string)=>{const R=REG[id];return <div key={id} className={cn('relative min-h-0 transition-[outline]',over===id&&drag!==id&&'drag-over rounded-2xl')} style={R.fixed?{flex:'none',height:R.fixed}:{flex:`${R.w} 1 0`,minHeight:150}} draggable={edit} onDragStart={e=>{setDrag(id);e.dataTransfer.effectAllowed='move'}} onDragOver={e=>{if(edit){e.preventDefault();setOver(id)}}} onDragLeave={()=>setOver(null)} onDrop={e=>{e.preventDefault();drag&&move(drag,id);setDrag(null);setOver(null)}} onDragEnd={()=>{setDrag(null);setOver(null)}}>
    {isGap(id)?<button className="group grid h-full w-full place-items-center rounded-2xl border-2 border-dashed border-transparent bg-transparent p-0 hover:border-white/50 focus-visible:border-white/50" aria-label={`Bring back ${name(id)}`} onClick={()=>toggle(id,true)}><span className="solid flex items-center gap-1.5 !rounded-full px-3 py-1.5 text-[13px] opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100"><Plus size={14}/>{name(id)}</span></button>:<><R.C/>{closeBtn(id)}</>}{edit&&!isGap(id)&&<div className="absolute inset-0 z-10 flex cursor-grab items-start justify-between rounded-2xl bg-black/35 p-2 backdrop-blur-[1px]"><span className="solid flex items-center gap-1.5 !rounded-lg px-2 py-1 text-[12px]"><GripVertical size={15}/>{name(id)}</span><button className="solid grid h-7 w-7 place-items-center !rounded-lg" aria-label={`Hide ${name(id)}`} onClick={()=>toggle(id,false)}><EyeOff size={15}/></button></div>}</div>}
  useEffect(()=>{const h=()=>setEdit(e=>{e&&toast('Layout saved','ok');return!e});window.addEventListener('toggle-customize',h);return()=>window.removeEventListener('toggle-customize',h)},[])
  useEffect(()=>{const h=()=>setClear(c=>!c),k=(e:KeyboardEvent)=>{if(e.key==='Escape'){setClear(false);setMenu(false)}};window.addEventListener('toggle-clear',h);window.addEventListener('keydown',k);return()=>{window.removeEventListener('toggle-clear',h);window.removeEventListener('keydown',k)}},[])
  const off=widgets.filter(w=>!w.on),shutN=off.filter(w=>w.gap)
  if(clear)return <div className="flex min-h-0 flex-1 items-end justify-center pb-8"><button className="solid flex items-center gap-2 !rounded-full px-4 py-2 text-[14px] font-medium shadow-lg" onClick={()=>setClear(false)} autoFocus><LayoutGrid size={16}/>Show my boxes</button></div>
  return <div className="relative flex min-h-0 flex-1 flex-col"><div className="scroll flex min-h-0 flex-1 flex-col gap-3 px-6 pt-2 pb-4 max-[1100px]:px-4"><OfficeRow/>
    <div className="grid min-h-[380px] flex-1 gap-3" style={{gridTemplateColumns:n===3?'minmax(0,1.55fr) minmax(0,1fr) minmax(0,1fr)':'minmax(0,1.25fr) minmax(0,1fr)'}}>{cols.map((c,i)=><div key={i} className="flex min-h-0 flex-col gap-3">{c.map(cell)}</div>)}</div>
    {strip&&<div className="relative flex-none" style={{height:128}} draggable={edit} onDragStart={()=>setDrag('wallpapers')} onDragOver={e=>edit&&e.preventDefault()}><WallStrip/>{closeBtn('wallpapers')}{edit&&<button className="solid absolute top-2 right-2 z-10 grid h-7 w-7 place-items-center !rounded-lg" aria-label="Hide wallpaper strip" onClick={()=>toggle('wallpapers',false)}><EyeOff size={15}/></button>}</div>}
    {edit&&<div className="glass flex flex-none flex-wrap items-center gap-2 p-3 text-[13px]"><Info size={15} className="t2"/><span className="t2">Drag cards to reorder. Hidden widgets:</span>{off.length===0&&<span className="t3">none</span>}{off.map(w=><button key={w.id} className="chip" onClick={()=>toggle(w.id,true)}><Plus size={13}/>{name(w.id)}</button>)}{shutN.length>0&&<button className="btn ml-auto" onClick={()=>setWidgets(widgets.map(w=>({id:w.id,on:w.on})))}>Fill the empty space</button>}</div>}
   </div>
   {shutN.length>0&&!edit&&<div className="absolute right-6 bottom-3 z-20 flex flex-col items-end gap-2">
     {menu&&<div className="solid flex w-[230px] flex-col gap-0.5 !rounded-xl p-1.5 shadow-xl">{shutN.map(w=><button key={w.id} className="flex items-center gap-2 rounded-lg border-0 bg-transparent px-2.5 py-2 text-left text-[13.5px] text-inherit hover:bg-blue-500/20" onClick={()=>{toggle(w.id,true);if(shutN.length===1)setMenu(false)}}><Plus size={14}/>{name(w.id)}</button>)}{shutN.length>1&&<button className="btn mt-1" onClick={()=>{setWidgets(widgets.map(w=>w.gap?{id:w.id,on:true}:w));setMenu(false)}}>Bring back all</button>}</div>}
     <button className="solid flex items-center gap-1.5 !rounded-full px-3.5 py-1.5 text-[13px] font-medium shadow-lg" aria-expanded={menu} onClick={()=>setMenu(m=>!m)}><Plus size={14}/>{shutN.length} closed</button></div>}
  </div>}
