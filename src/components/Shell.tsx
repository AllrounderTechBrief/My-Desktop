import {TAGLINE} from './EarlyAccess'
import {useEffect,useMemo,useRef,useState} from 'react'
import {Image as ImageIcon,Home,Sparkles,Mail,CalendarDays,CheckSquare,StickyNote,FolderOpen,Image as Img,Timer,Globe,Settings,Search,Bell,Minus,Square,X,Cloud,CloudOff,RefreshCw,AlertTriangle,Check,Plus,Smartphone,Monitor,Sun,Moon,CloudSun,CloudRain,Snowflake,CloudFog,Zap,Command,SlidersHorizontal,LayoutPanelLeft,Clapperboard} from 'lucide-react'
import {useApp,type Page,PROFILE_HIDE,isColour} from '../lib/store'
import {api,win,errMsg,type Weather} from '../lib/api'
import {ago,cn,greeting,fmtDayLong,pad} from '../lib/util'
import {Avatar,useEsc} from './ui'
import {WinMenu,ThemeMenu} from './TopMenus'
export const NAV:{id:Page;label:string;icon:any;color:string}[]=[
 {id:'home',label:'Home',icon:Home,color:'#3b82f6'},{id:'assistant',label:'Assistant',icon:Sparkles,color:'#6366f1'},{id:'mail',label:'Mail',icon:Mail,color:'#ef4444'},{id:'calendar',label:'Calendar',icon:CalendarDays,color:'#0ea5e9'},{id:'tasks',label:'Tasks',icon:CheckSquare,color:'#2563eb'},
 {id:'notes',label:'Notes',icon:StickyNote,color:'#f59e0b'},{id:'files',label:'Files',icon:FolderOpen,color:'#eab308'},{id:'focus',label:'Focus',icon:Timer,color:'#10b981'},{id:'layouts',label:'Layouts',icon:LayoutPanelLeft,color:'#0ea5e9'},{id:'creator',label:'Creator',icon:Clapperboard,color:'#f43f5e'},{id:'sites',label:'Websites',icon:Globe,color:'#14b8a6'},{id:'settings',label:'Settings',icon:Settings,color:'#64748b'}]
export function Sidebar(){
 const {page,go,sync,run,settings,toast}=useApp()
 const st={off:['Sync: Google only','t3',Cloud],signedout:['Cloud sync: signed out','t3',CloudOff],syncing:['Syncing...','t2',RefreshCw],synced:['Sync: up to date','ok',Check],offline:['Offline','t2',CloudOff],failed:['Sync failed','err',AlertTriangle]}[sync.state] as [string,string,any]
 const Ic=st[2]
 return <nav aria-label="Main" className="flex h-full w-[208px] flex-none flex-col border-r px-3 pt-3 pb-3 max-[1100px]:w-[184px]" style={{background:'var(--side)',borderColor:'var(--bd)',backdropFilter:'blur(24px)'}}>
  <div className="drag-region mb-4 flex items-center gap-2.5 px-1.5 pt-1"><img src={`${import.meta.env.BASE_URL}app-icon.svg`} alt="" width={38} height={38} className="flex-none"/><span className="min-w-0 leading-tight"><span className="block whitespace-nowrap text-[16px] font-semibold max-[1100px]:text-[13.5px]">My Desktop Hub</span><span className="t2 block whitespace-nowrap text-[12px] max-[1100px]:text-[11px]">{TAGLINE}</span></span></div>
  <div className="scroll flex min-h-0 flex-1 flex-col gap-0.5">{NAV.filter(n=>n.id==='home'||n.id==='settings'||n.id===page||!(PROFILE_HIDE[(settings as any).profile??'everything']??[]).includes(n.id)).filter(n=>n.id!=='sites'||(Array.isArray(settings.sites)&&settings.sites.length>0)||page==='sites').map(n=><button key={n.id} className={cn('nav',page===n.id&&'on')} aria-current={page===n.id?'page':undefined} onClick={()=>go(n.id)}><span className="tile" style={{background:page===n.id?'rgba(255,255,255,.22)':n.color}}><n.icon size={16}/></span>{n.label}</button>)}</div>
  <div className="mt-2 flex flex-none flex-col gap-2">
   <button className="glass flex items-center gap-2.5 !rounded-xl p-2.5 text-left" onClick={()=>sync.state==='off'||sync.state==='signedout'?go('settings'):run(api.syncNow())} title="Sync status" aria-label={`${st[0]}. Click to sync`}>
    <Ic size={20} className={cn(st[1]==='ok'&&'text-emerald-400',st[1]==='err'&&'text-red-400',sync.state==='syncing'&&'animate-spin')}/><div className="min-w-0 text-[12px]"><div className="truncate font-medium">{st[0]}</div><div className="t3 truncate">{sync.state==='failed'?sync.error:sync.lastSync?`Last: ${ago(sync.lastSync)}`:sync.state!=='off'&&sync.pending?`${sync.pending} pending`:'Optional'}</div></div></button>
   <PairCard/></div></nav>}
function PairCard(){const {go,sync}=useApp();const on=sync.state!=='off'&&sync.state!=='signedout'
 return <div className="glass !rounded-xl p-2.5 text-[12px]"><div className="flex items-center gap-2"><Monitor size={16} className="t2"/>This PC<Check size={15} className="ml-auto text-emerald-400"/></div>
  <button className="mt-1.5 flex w-full items-center gap-2 border-0 bg-transparent p-0 text-left" onClick={()=>go('settings')} aria-label="Phone pairing in settings"><Smartphone size={16} className="t2"/>{on?'Phone: pair in Settings':'Pair your phone'}{!on&&<Plus size={15} className="t2 ml-auto"/>}</button></div>}
const wIcon=(c:number,day:boolean)=>c===0?(day?Sun:Moon):c<=3?CloudSun:c<=48?CloudFog:c<=67||(c>=80&&c<=82)?CloudRain:c<=77?Snowflake:c>=95?Zap:CloudRain
const wText=(c:number)=>c===0?'Clear':c<=2?'Partly cloudy':c===3?'Overcast':c<=48?'Fog':c<=57?'Drizzle':c<=67?'Rain':c<=77?'Snow':c<=82?'Showers':c>=95?'Thunderstorm':'Showers'
export function WeatherBox(){
 const {settings,go,toast}=useApp();const [w,setW]=useState<Weather|null>(null),[err,setErr]=useState('');const city=settings.city as {name:string;lat:number;lon:number}|undefined
 useEffect(()=>{if(!city)return;let dead=false;const f=()=>api.weather(city.lat,city.lon).then(x=>{if(!dead){setW(x);setErr('')}}).catch(e=>{if(!dead)setErr(errMsg(e))});f();const t=setInterval(f,20*60e3);return()=>{dead=true;clearInterval(t)}},[city?.lat,city?.lon])
 if(!city)return <button className="btn max-[1340px]:hidden" onClick={()=>go('settings')}><CloudSun size={16}/>Set city</button>
 const I=w?wIcon(w.code,w.isDay):CloudSun
 return <div className="flex items-center gap-3 max-[1340px]:hidden flex-none" title={err||undefined}><I size={44} strokeWidth={1.4} className="text-amber-300"/><div className="leading-tight"><div className="t2 whitespace-nowrap text-[13px] max-[1100px]:hidden">{city.name}</div>{w?<><div className="text-[26px] font-semibold">{Math.round(w.temp)}°C</div><div className="t2 whitespace-nowrap text-[13px] max-[1100px]:hidden">{wText(w.code)} · {Math.round(w.high)}°/{Math.round(w.low)}°</div></>:<div className="t2 text-[13px] pt-1">{err?'Weather unavailable':'Loading...'}</div>}</div></div>}
export function useNow(sec=false){const [n,setN]=useState(new Date());useEffect(()=>{const t=setInterval(()=>setN(new Date()),sec?1000:15000);return()=>clearInterval(t)},[sec]);return n}
/** A plain pale background with the light theme needs dark text and no shade at the top. */
const paleBg=(s:Record<string,any>,theme:string)=>{const c=String(s.bgColor||'');return theme==='light'&&s.bgStyle==='solid'&&/^#[0-9a-f]{6}$/i.test(c)&&[1,3,5].reduce((a,k)=>a+parseInt(c.slice(k,k+2),16),0)>540&&(s.bgDim??0)<.2}
export function TopBar({title}:{title?:string}){
 const {page,settings,setPalette,notifs,go,theme,bg}=useApp();const now=useNow();const big=page==='home'&&!title
 const name=((settings.userName as string)||'').trim()
 const [bell,setBell]=useState(false)
 const lite=paleBg(settings,theme)||(theme==='light'&&settings.bgStyle!=='solid'&&isColour(bg)&&(settings.bgDim??0)<.2)
 return <header data-theme={lite?'light':'dark'} className={`${settings.desktopMode?'':'drag-region'} relative flex flex-none items-center px-6 pt-3 pb-2 pr-3 gap-3 max-[1100px]:gap-3 max-[1100px]:px-4`} style={{minHeight:big?96:56,background:lite?'transparent':'linear-gradient(180deg,rgba(5,8,20,.5),rgba(5,8,20,0))',color:'var(--tx)'}}>
  {big?<><div className="flex flex-none items-center gap-5"><div className="leading-none"><div className="text-[52px] font-semibold tracking-tight max-[1100px]:text-[40px]" style={{textShadow:lite?'none':'0 2px 12px rgba(0,0,0,.35)'}}>{pad(now.getHours())}:{pad(now.getMinutes())}</div><div className="t2 mt-1 text-[16px]">{fmtDayLong(now)}</div></div>
   <div className="h-14 w-px max-[1100px]:hidden" style={{background:'var(--bd)'}}/></div>
   <div className="min-w-0 shrink max-[1760px]:hidden"><div className="truncate text-[22px] font-semibold max-[1100px]:text-[17px]">{greeting()}{name?`, ${name}`:''}</div><div className="t2 truncate text-[15px] max-[1100px]:hidden">{name?'Here is your day at a glance':'Set your name in Settings'}</div></div></>
  :<h1 className="m-0 text-[22px] font-semibold">{title??NAV.find(n=>n.id===page)?.label}</h1>}
  <div className="flex-1"/>{big&&<WeatherBox/>}
  <button className="no-drag glass flex w-[210px] flex-none items-center gap-2 !rounded-full px-4 py-2 text-left max-[1250px]:w-[170px] max-[1000px]:w-[44px] max-[1000px]:justify-center max-[1000px]:px-0" onClick={()=>setPalette(true)} aria-label="Search (Ctrl+K)"><Search size={18}/><span className="t2 flex-1 truncate max-[1000px]:hidden">Search items, run actions...</span><kbd className="t3 text-[11px] max-[1000px]:hidden">Ctrl K</kbd></button>
  {!import.meta.env.VITE_DEMO&&<button className={`btn no-drag flex-none !rounded-xl ${page==='layouts'?'btn-p':''} max-[1250px]:!px-2`} title="Arrange apps side by side" onClick={()=>go('layouts')}><LayoutPanelLeft size={17}/><span className="max-[1250px]:hidden">Layouts</span></button>}
  {!import.meta.env.VITE_DEMO&&<WinMenu/>}
  <div className="no-drag relative"><button className="ib !h-9 !w-9" aria-label={`Notifications${notifs.length?` (${notifs.length})`:''}`} onClick={()=>setBell(b=>!b)}><Bell size={21}/>{notifs.length>0&&<span className="absolute top-1 right-1 h-2.5 w-2.5 rounded-full bg-red-500"/>}</button>
   {bell&&<BellMenu onClose={()=>setBell(false)}/>}</div>
  {big&&<button className="ib no-drag !h-9 !w-9 max-[1100px]:hidden" aria-label="Show wallpaper" title="Show only the wallpaper" onClick={()=>window.dispatchEvent(new Event('toggle-clear'))}><ImageIcon size={19}/></button>}
  {big&&<button className="btn no-drag max-[1580px]:!px-2" aria-label="Customize dashboard" title="Customize" onClick={()=>window.dispatchEvent(new Event('toggle-customize'))}><SlidersHorizontal size={16}/><span className="max-[1580px]:hidden">Customize</span></button>}
  <button className="no-drag flex-none max-[1100px]:hidden" aria-label="Open profile settings" onClick={()=>go('settings')}><Avatar name={name||'Me'} color="#6366f1" size={36}/></button>
  <ThemeMenu/>
  {!settings.desktopMode&&!import.meta.env.VITE_DEMO&&<div className="no-drag flex flex-none items-center gap-0.5 self-start"><button className="ib" aria-label="Minimize" onClick={()=>win.min()}><Minus size={16}/></button><button className="ib" aria-label="Maximize" onClick={()=>win.max()}><Square size={13}/></button><button className="ib hover:!bg-red-600 hover:!text-white" aria-label="Close" onClick={()=>win.close()}><X size={17}/></button></div>}
 </header>}
function BellMenu({onClose}:{onClose:()=>void}){const {notifs,go}=useApp();useEsc(onClose)
 return <><div className="fixed inset-0 z-30" onClick={onClose}/><div className="solid pop absolute right-0 z-40 mt-2 w-[320px] p-2" role="menu"><div className="px-2 py-1 text-[13px] font-semibold">Notifications</div>
  {notifs.length===0?<div className="t2 px-2 py-4 text-center text-[13px]">All clear. Nothing needs attention.</div>:notifs.map(n=><button key={n.id} className="row w-full border-0 bg-transparent text-left text-[13px]" onClick={()=>{go(n.go);onClose()}}><AlertTriangle size={16} className="flex-none text-amber-400"/><span>{n.msg}</span></button>)}</div></>}
export function Toasts(){const {toasts,dismiss}=useApp()
 return <div className="fixed right-4 bottom-4 z-[70] flex w-[340px] flex-col gap-2" aria-live="polite">{toasts.map(t=><div key={t.id} role={t.kind==='err'?'alert':'status'} className="solid pop flex items-start gap-2.5 p-3 text-[13px]" style={{borderLeft:`4px solid ${t.kind==='err'?'#ef4444':t.kind==='ok'?'#10b981':'#3b82f6'}`}}><span className="min-w-0 flex-1 break-words">{t.msg}</span><button className="ib !h-5 !w-5" aria-label="Dismiss" onClick={()=>dismiss(t.id)}><X size={14}/></button></div>)}</div>}
export function Palette(){
 const app=useApp();const {setPalette,go,openNewTask,setLook,theme,run,toast}=app;const [q,setQ]=useState(''),[hits,setHits]=useState<{id:string;kind:string;title:string;snippet:string}[]>([]),[sel,setSel]=useState(0);const ref=useRef<HTMLInputElement>(null)
 const close=()=>setPalette(false);useEsc(close);useEffect(()=>ref.current?.focus(),[])
 useEffect(()=>{if(!q.trim()){setHits([]);return}const t=setTimeout(()=>api.search(q).then(setHits).catch(e=>toast(errMsg(e),'err')),150);return()=>clearTimeout(t)},[q])
 const acts=useMemo(()=>[
  {l:'New task',f:()=>openNewTask()},{l:'New note',f:()=>{go('notes');setTimeout(()=>window.dispatchEvent(new Event('new-note')),50)}},{l:'New email (opens Gmail)',f:()=>run(api.open('https://mail.google.com/mail/?view=cm'))},
  {l:'New event',f:()=>{go('calendar');setTimeout(()=>window.dispatchEvent(new Event('new-event')),50)}},
  ...(['home','assistant','mail','calendar','tasks','notes','files','focus','settings'] as Page[]).map(p=>({l:`Go to ${p==='home'?'dashboard':p}`,f:()=>go(p)})),
  {l:theme==='dark'?'Switch to light (Sky)':'Switch to dark (Aurora)',f:()=>setLook(theme==='dark'?'light':'dark')},{l:'Open Downloads',f:()=>run(api.downloads())},{l:'Search this computer',f:()=>run(api.searchComputer())},
  {l:'Refresh mail & calendar',f:()=>run(Promise.all([api.mailRefresh(),api.calRefresh()]),'Refreshed')},{l:'Sync now',f:()=>run(api.syncNow(),'Sync started')}],[theme])
 const fa=acts.filter(a=>a.l.toLowerCase().includes(q.toLowerCase())).slice(0,q?5:9)
 const items=[...hits.map(h=>({l:h.title||h.snippet,s:`${h.kind}${h.snippet&&h.title?' · '+h.snippet:''}`,f:()=>{h.kind==='task'?(go('tasks'),app.setEditTask(h.id)):h.kind==='note'?(go('notes'),app.setOpenNote(h.id)):go('files')}})),...fa.map(a=>({l:a.l,s:'action',f:a.f}))]
 const pick=(i:number)=>{const it=items[i];if(it){close();it.f()}}
 return <div className="fixed inset-0 z-[60] grid place-items-start justify-center bg-black/50 pt-[12vh] fade" onMouseDown={e=>e.target===e.currentTarget&&close()}>
  <div className="solid pop w-[min(620px,94vw)] overflow-hidden" role="dialog" aria-label="Command palette"><div className="flex items-center gap-2.5 border-b px-4 py-3" style={{borderColor:'var(--bd)'}}><Command size={18} className="t2"/><input ref={ref} className="w-full border-0 bg-transparent outline-none" placeholder="Search tasks, notes, files or type an action..." value={q} onChange={e=>{setQ(e.target.value);setSel(0)}} aria-label="Search" onKeyDown={e=>{if(e.key==='ArrowDown'){e.preventDefault();setSel(s=>Math.min(s+1,items.length-1))}else if(e.key==='ArrowUp'){e.preventDefault();setSel(s=>Math.max(s-1,0))}else if(e.key==='Enter')pick(sel)}}/></div>
  <div className="scroll max-h-[50vh] p-2" role="listbox">{items.length===0?<div className="t2 p-4 text-center">{q?'No matches':'Start typing'}</div>:items.map((it,i)=><button key={i} role="option" aria-selected={i===sel} className="row w-full border-0 text-left" style={{background:i===sel?'var(--card3)':'transparent'}} onMouseEnter={()=>setSel(i)} onClick={()=>pick(i)}><span className="min-w-0 flex-1 truncate">{it.l}</span><span className="t3 max-w-[45%] truncate text-[12px]">{it.s}</span></button>)}</div></div></div>}
