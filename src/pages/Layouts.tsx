import {useEffect,useMemo,useState} from 'react'
import {LayoutPanelLeft,RefreshCw,Play,Save,X,Undo2,Search} from 'lucide-react'
import {Card} from '../components/ui'
import {useApp} from '../lib/store'
import {api,errMsg} from '../lib/api'
import {cn} from '../lib/util'
type Kind='split'|'split-bottom'|'three'|'stack'|'main-side'
type Win={hwnd:number;title:string;exe:string}
interface Saved{name?:string;kind:Kind;r:number;b:number;exes:string[]}
interface Zone{label:string;x:number;y:number;w:number;h:number}
const COLORS=['#3b82f6','#10b981','#f59e0b','#a855f7']
export const KINDS:[Kind,string][]=[['split','Side by side'],['split-bottom','2 + bottom'],['three','3 columns'],['stack','Top + bottom'],['main-side','Main + 2 side']]
export function zones(k:Kind,r:number,b:number):Zone[]{const t=1-b
 return k==='split'?[{label:'Left',x:0,y:0,w:r,h:1},{label:'Right',x:r,y:0,w:1-r,h:1}]
 :k==='split-bottom'?[{label:'Left',x:0,y:0,w:r,h:t},{label:'Right',x:r,y:0,w:1-r,h:t},{label:'Bottom',x:0,y:t,w:1,h:b}]
 :k==='three'?[0,1,2].map(i=>({label:['Left','Middle','Right'][i],x:i/3,y:0,w:1/3,h:1}))
 :k==='stack'?[{label:'Top',x:0,y:0,w:1,h:t},{label:'Bottom',x:0,y:t,w:1,h:b}]
 :[{label:'Main',x:0,y:0,w:r,h:1},{label:'Right top',x:r,y:0,w:1-r,h:.5},{label:'Right bottom',x:r,y:.5,w:1-r,h:.5}]}
function Preview({z,names,small}:{z:Zone[];names?:string[];small?:boolean}){
 return <div className={cn('relative w-full overflow-hidden rounded-xl',small?'aspect-[16/10]':'aspect-[16/9]')} style={{background:'var(--inp)',border:'1px solid var(--bd)'}}>
  {z.map((q,i)=><div key={i} className="absolute grid place-items-center overflow-hidden rounded-lg text-center text-white" style={{left:`calc(${q.x*100}% + 3px)`,top:`calc(${q.y*100}% + 3px)`,width:`calc(${q.w*100}% - 6px)`,height:`calc(${q.h*100}% - 6px)`,background:COLORS[i]+(small?'cc':'b3')}}>
   {!small&&<div className="px-2 leading-tight"><div className="text-[13px] font-semibold">{i+1}. {q.label}</div><div className="mt-0.5 line-clamp-2 text-[12px] opacity-90">{names?.[i]||'Choose an app'}</div></div>}</div>)}</div>}
export function LayoutsPage(){
 const {settings,set,toast}=useApp();const cur=(settings.layoutCur as Saved)||{kind:'split-bottom',r:.5,b:.4,exes:[]};const presets=(settings.layoutPresets as Saved[])||[]
 const [kind,setKind]=useState<Kind>(cur.kind),[r,setR]=useState(cur.r),[b,setB]=useState(cur.b),[wins,setWins]=useState<Win[]>([]),[pick,setPick]=useState<string[]>([]),[busy,setBusy]=useState(false),[name,setName]=useState(''),[apps,setApps]=useState<[string,string][]>([]),[q,setQ]=useState(''),[stat,setStat]=useState<string[]>([])
 const z=useMemo(()=>zones(kind,r,b),[kind,r,b])
 const matchExes=(ws:Win[],exes:string[])=>{const used=new Set<number>();return exes.map(e=>{if(e?.startsWith('app:'))return e;const w=e&&ws.find(x=>x.exe===e&&!used.has(x.hwnd));if(w){used.add(w.hwnd);return String(w.hwnd)}return ''})}
 const load=async(exes=cur.exes)=>{try{const ws=await api.windowsList();setWins(ws);setPick(matchExes(ws,exes));return ws}catch(e){toast(errMsg(e),'err');return []}}
 useEffect(()=>{load();api.startApps().then(setApps).catch(()=>{});return()=>{api.appFill().catch(()=>{})}},[])// eslint-disable-line
 useEffect(()=>{let n:string|null=null;try{n=sessionStorage.getItem('mdh_apply_preset');sessionStorage.removeItem('mdh_apply_preset')}catch{};const p=n&&presets.find(x=>x.name===n);if(p)setTimeout(()=>usePreset(p),700)},[])// eslint-disable-line
 const nameOf=(h:string):Win|undefined=>h?.startsWith('app:')?{hwnd:0,title:h.split('|').slice(1).join('|'),exe:h}:wins.find(w=>String(w.hwnd)===h)
 const shown=useMemo(()=>{const k=q.trim().toLowerCase();return apps.filter(a=>!k||a[0].toLowerCase().includes(k)).slice(0,k?80:400)},[apps,q])
 const apply=async(k=kind,rr=r,bb=b,p=pick)=>{const zs=zones(k,rr,bb)
  if(!zs.some((_,i)=>p[i]))return toast('Choose an app for at least one area','err')
  setBusy(true);try{const hs:number[]=[],st:string[]=[];for(let i=0;i<zs.length;i++){const v=p[i]||'';if(v.startsWith('app:')){const [id,...nm]=v.slice(4).split('|');const n=nm.join('|');const was=wins.some(w=>w.title.toLowerCase().includes(n.toLowerCase().split(' ')[0]));try{hs[i]=(await api.appWindow(id,n,settings.layoutLaunch!==false)).hwnd;st[i]=`${n}: ${was?'already running, reused':'started'}`}catch(e){st[i]=`${n}: ${errMsg(e)}`}}else if(v){hs[i]=Number(v);st[i]='Open window reused'}}
   setStat(st)
   const pl=zs.map((q,i)=>({hwnd:hs[i],x:q.x,y:q.y,w:q.w,h:q.h})).filter(x=>x.hwnd)
   const o=await api.windowsArrange(pl);api.windowsList().then(setWins).catch(()=>{});toast(o.too_big.length?`${o.too_big[0].slice(0,40)} can't get that small, so its neighbour was made narrower. Try a wider area.`:`Arranged ${o.done} window${o.done>1?'s':''}`,o.too_big.length?'err':'ok');set('layoutCur',{kind:k,r:rr,b:bb,exes:zs.map((_,i)=>nameOf(p[i])?.exe||'')})}catch(e){toast(errMsg(e),'err')}finally{setBusy(false)}}
 const usePreset=async(s:Saved)=>{setKind(s.kind);setR(s.r);setB(s.b);const ws=await load(s.exes);const p=matchExes(ws,s.exes);if(p.some(Boolean))apply(s.kind,s.r,s.b,p);else toast('None of the apps in this layout are open. Pick them again and save.','err')}
 const savePreset=()=>{const n=name.trim();if(!n)return toast('Give the layout a name','err');set('layoutPresets',[...presets.filter(p=>p.name!==n),{name:n,kind,r,b,exes:z.map((_,i)=>nameOf(pick[i])?.exe||'')}]);setName('');toast(`Saved "${n}"`,'ok')}
 const bottom=kind==='split-bottom'||kind==='stack',side=kind==='split'||kind==='split-bottom'||kind==='main-side'
 return <div className="scroll flex min-h-0 flex-1 flex-col gap-4 px-6 pt-2 pb-6 max-[1100px]:px-4">
  {presets.length>0&&<div className="flex flex-wrap items-center gap-2"><span className="t2 text-[13px]">My layouts:</span>{presets.map(p=><span key={p.name} className="chip flex items-center gap-1.5 !py-1"><button className="flex items-center gap-1.5 border-0 bg-transparent p-0 text-inherit" onClick={()=>usePreset(p)} title="Load and apply"><Play size={13}/>{p.name}</button><button className="border-0 bg-transparent p-0 text-inherit opacity-60 hover:opacity-100" aria-label={`Delete ${p.name}`} onClick={()=>set('layoutPresets',presets.filter(x=>x.name!==p.name))}><X size={13}/></button></span>)}</div>}
  <div className="grid grid-cols-5 gap-3 max-[1100px]:grid-cols-3">{KINDS.map(([k,l])=><button key={k} className={cn('glass flex flex-col gap-2 !rounded-2xl p-2.5 text-[13px] font-medium transition',kind===k?'ring-2 ring-blue-500':'opacity-85 hover:opacity-100')} aria-pressed={kind===k} onClick={()=>setKind(k)}><Preview z={zones(k,k==='main-side'?.62:.5,.4)} small/>{l}</button>)}</div>
  <div className="grid min-h-0 grid-cols-[1.35fr_1fr] gap-4 max-[1100px]:grid-cols-1">
   <Card title="Preview" icon={<LayoutPanelLeft size={20} className="text-blue-400"/>}><Preview z={z} names={z.map((_,i)=>nameOf(pick[i])?.title||'')}/>
    <div className="mt-3 grid grid-cols-2 gap-4 text-[13px]">{side&&<label className="flex flex-col gap-1">Left width: {Math.round(r*100)}%<input type="range" min={20} max={80} value={Math.round(r*100)} onChange={e=>setR(+e.target.value/100)}/></label>}
     {bottom&&<label className="flex flex-col gap-1">Bottom height: {Math.round(b*100)}%<input type="range" min={20} max={70} value={Math.round(b*100)} onChange={e=>setB(+e.target.value/100)}/></label>}</div></Card>
   <Card title="Apps in each area" icon={<span className="t3 text-[12px]">{wins.length} open</span>} actions={<button className="ib" aria-label="Refresh open apps" title="Refresh open apps" onClick={()=>load(z.map((_,i)=>nameOf(pick[i])?.exe||''))}><RefreshCw size={16}/></button>}>
    <div className="flex flex-col gap-2.5"><label className="input flex items-center gap-2 !py-1.5"><Search size={15} className="t3"/><input className="min-w-0 flex-1 border-0 bg-transparent outline-none" placeholder={`Find an installed app (${apps.length})`} value={q} onChange={e=>setQ(e.target.value)}/></label>{z.map((q,i)=><label key={q.label} className="flex items-center gap-2.5 text-[13px]"><span className="grid h-7 w-7 flex-none place-items-center rounded-lg text-[12px] font-bold text-white" style={{background:COLORS[i]}}>{i+1}</span><span className="w-[92px] flex-none">{q.label}</span>
     <select className="input min-w-0 flex-1" value={pick[i]||''} onChange={e=>setPick(p=>{const n=[...p];n[i]=e.target.value;return n})}><option value="">Leave empty</option><optgroup label="Open now">{wins.map(w=><option key={w.hwnd} value={w.hwnd}>{w.title.length>48?w.title.slice(0,47)+'…':w.title}{w.exe?` (${w.exe.replace(/\.exe$/i,'')})`:''}</option>)}</optgroup>
      <optgroup label="Installed apps (starts it)">{pick[i]?.startsWith('app:')&&!shown.some(a=>pick[i]===`app:${a[1]}|${a[0]}`)&&<option value={pick[i]}>{nameOf(pick[i])?.title}</option>}{shown.map(a=><option key={a[1]} value={`app:${a[1]}|${a[0]}`}>{a[0]}</option>)}</optgroup></select></label>)}
     <p className="t3 m-0 text-[12px]">Pick an open window, or any installed app and it will be started for you. Saved layouts open and place the same apps next time.</p>
     <label className="flex items-center gap-2 text-[13px]"><input type="checkbox" checked={settings.layoutLaunch!==false} onChange={e=>set('layoutLaunch',e.target.checked)}/>Launch missing apps (off = arrange already-open apps only)</label>
     {stat.filter(Boolean).map((t,i)=><div key={i} className="t3 text-[12px]">{t}</div>)}
     <button className="btn btn-p mt-1 justify-center !py-2.5 text-[14px]" disabled={busy} onClick={()=>apply()}><Play size={16}/>{busy?'Arranging…':'Apply layout'}</button>
     <button className="btn justify-center" disabled={busy} onClick={async()=>{try{const n=await api.windowsUndo();api.appFill().catch(()=>{});toast(`Put back ${n} window${n>1?'s':''}`,'ok')}catch(e){toast(errMsg(e),'err')}}}><Undo2 size={15}/>Undo last layout</button>
     <div className="flex gap-2"><input className="input flex-1" placeholder="Name this layout, e.g. Testing" value={name} onChange={e=>setName(e.target.value)} onKeyDown={e=>e.key==='Enter'&&savePreset()}/><button className="btn" onClick={savePreset}><Save size={15}/>Save</button></div></div></Card></div></div>}
