import {useEffect,useState} from 'react'
import {Sparkles,Home,Mail,CalendarDays,Video,LayoutPanelLeft,FolderOpen,CheckSquare,Bot,Workflow,Clapperboard,Plug,Smartphone,Palette,PartyPopper,ArrowRight,ArrowLeft,X,MapPin} from 'lucide-react'
import {useApp,type Page} from '../lib/store'
import {api} from '../lib/api'

interface Step{icon:any;color:string;title:string;lines:string[];go?:{label:string;page?:Page;settings?:string};beta?:boolean}
const STEPS:Step[]=[
 {icon:Sparkles,color:'#6366f1',title:'Welcome to MyDesktop Ultra',lines:['Your mail, calendar, tasks, files and apps in one calm screen.','This short tour shows every feature. Press “Take me there” to try it for real, then “Next”.','You can close the tour any time.']},
 {icon:Home,color:'#3b82f6',title:'Home: your day at a glance',lines:['Boxes for mail, calendar, tasks and notes. Close any box with ×; bring it back in Settings → Widgets.','Top row: New Document, Sheet, Presentation, Open Outlook, Join Meeting, AI Research, Arrange Apps.','Ctrl+K searches everything.'],go:{label:'Take me there',page:'home'}},
 {icon:Mail,color:'#ef4444',title:'Connect Gmail or Google Calendar',lines:['Settings → Accounts. First time only: paste your Google app details (guide: “Set up Google”).','Click “Add Google account”. Your browser opens Google’s own sign-in.','You can press Cancel in the browser at any time; nothing is saved until you allow it.'],go:{label:'Open Accounts',settings:'accounts'}},
 {icon:Mail,color:'#0ea5e9',title:'Outlook / Microsoft 365 calendar and iCloud',lines:['Same place: Settings → Accounts → “Add Microsoft account”. Sign in on Microsoft’s own page; Cancel any time.','Microsoft gives your calendar and Teams meeting links. Mail in the app is Gmail, read-only.','iCloud or another calendar: paste its private link under “Calendar link”.'],go:{label:'Open Accounts',settings:'accounts'}},
 {icon:CalendarDays,color:'#0ea5e9',title:'Calendar and reminders',lines:['All your calendars in one view, with colours per account.','Click a time to add an event; tasks with a time show here too.'],go:{label:'Open Calendar',page:'calendar'}},
 {icon:Video,color:'#4f52b2',title:'Join Zoom, Teams or Meet calls',lines:['Events with a meeting link get a blue “Join” button.','Test it: add an event to your calendar with the link https://zoom.us/test, then press Join. Zoom opens its own test meeting so you can check camera and sound.','Home → Join Meeting takes you to the calendar.'],go:{label:'Open Calendar',page:'calendar'}},
 {icon:LayoutPanelLeft,color:'#0ea5e9',title:'Layouts: 2 or 3 apps side by side',lines:['Pick a shape, e.g. “3 columns”. For each area choose an open app (or any installed app, it starts for you).','Press Apply. Check: the 3 windows fill the screen and the taskbar stays visible.','Save it with a name; Undo puts windows back.'],go:{label:'Open Layouts',page:'layouts'}},
 {icon:FolderOpen,color:'#eab308',title:'Files on your PC',lines:['Search your PC, see recent downloads and documents.','“How big is my Downloads folder?” shows size, file count and the largest files.'],go:{label:'Open Files',page:'files'}},
 {icon:CheckSquare,color:'#2563eb',title:'Tasks, notes and focus',lines:['Tasks with due dates and priorities; quick notes; a 25-minute focus timer.','Everything stays on this PC unless you turn on Phone sync.'],go:{label:'Open Tasks',page:'tasks'}},
 {icon:Bot,color:'#6366f1',title:'Assistant: just type',lines:['Try “open Spotify”, “recent downloads”, “remind me to call Mum at 6”. These work without AI.','Things that change data wait for your Confirm, and most have Undo.','Paperclip: read PDF, Word, Excel, PowerPoint or photos (read on your PC).'],go:{label:'Open Assistant',page:'assistant'}},
 {icon:Sparkles,color:'#7c3aed',title:'AI (Beta) with your free Groq key',lines:['Settings → AI (Beta): turn on, tick the privacy box, paste a free Groq key, press Test.','Then ask anything, search the web for news or weather, summarise copied text, draft emails (they open as drafts, never sent).','The chip at the top shows how many free AI requests are left today.'],go:{label:'Open AI settings',settings:'ai'},beta:true},
 {icon:Workflow,color:'#10b981',title:'Routines: one click, many steps',lines:['Settings → Routines → New routine. Add apps, websites, folders, a saved layout or a focus timer.','Run it with one click, or type “run start work” in Assistant.'],go:{label:'Open Routines',settings:'routines'}},
 {icon:Clapperboard,color:'#f43f5e',title:'Creator (Beta): your video apps',lines:['Vault Studio, Vistora, ClipForge and AssetVista Pro in one place.','Not installed? Settings → App Toolkit → Our Creator Apps (Beta) → Download installer.','Pick a clips folder or a long video; nothing starts until you click.'],go:{label:'Open Creator',page:'creator'},beta:true},
 {icon:Plug,color:'#d97706',title:'Claude & MCP (Beta)',lines:['Let Claude Desktop read your day, tasks and documents, and add tasks or notes.','Settings → Claude & MCP → Connect to Claude Desktop, then restart Claude.','It can never delete, move, send or run anything.'],go:{label:'Open Claude & MCP',settings:'mcp'},beta:true},
 {icon:Smartphone,color:'#14b8a6',title:'Phone, look and backup',lines:['Phone sync: scan a code to see tasks and notes on your phone.','Appearance: dark or light, background picture.','Backup: save everything to one file.'],go:{label:'Open Appearance',settings:'appearance'}},
 {icon:PartyPopper,color:'#22c55e',title:'You are ready',lines:['Open this tour again from Settings → Help & About.','Full help with pictures: the “Open help” button there.']},
]

export function Tour(){
  const {settings,set,go,goSettings}=useApp()
  const [open,setOpen]=useState(()=>{try{return sessionStorage.getItem('mdh_tour_closed')!=='1'}catch{return true}})
  const [i,setI]=useState(()=>{try{return Math.min(STEPS.length-1,Number(sessionStorage.getItem('mdh_tour_step')||0))}catch{return 0}})
  const [mini,setMini]=useState(false),[hide,setHide]=useState(false)
  useEffect(()=>{try{sessionStorage.setItem('mdh_tour_step',String(i))}catch{}},[i])
  useEffect(()=>{const f=()=>{setI(0);setMini(false);setOpen(true)};window.addEventListener('mdh-tour',f);return()=>window.removeEventListener('mdh-tour',f)},[])
  if(!open||(settings.tourHide===true&&!(window as any).__mdhTourForced))return null
  const s=STEPS[i],last=i===STEPS.length-1
  const close=()=>{if(hide)set('tourHide',true);try{sessionStorage.setItem('mdh_tour_closed','1')}catch{};(window as any).__mdhTourForced=false;setOpen(false)}
  const tryIt=()=>{if(!s.go)return;if(s.go.settings)goSettings(s.go.settings);else if(s.go.page)go(s.go.page);setMini(true)}
  if(mini)return <div className="solid pop fixed bottom-4 left-1/2 z-[70] flex -translate-x-1/2 items-center gap-2 !rounded-full py-1.5 pr-1.5 pl-4 text-[13px] shadow-2xl" role="status">
    <MapPin size={14} className="text-blue-400"/><span>Tour {i+1}/{STEPS.length}: <b>{s.title}</b></span>
    <button className="btn !rounded-full !py-1 text-[12.5px]" onClick={()=>setMini(false)}>Back to tour</button>
    {!last&&<button className="btn btn-p !rounded-full !py-1 text-[12.5px]" onClick={()=>{setI(i+1);setMini(false)}}>Next<ArrowRight size={13}/></button>}
    <button className="ib" aria-label="Close tour" onClick={close}><X size={15}/></button></div>
  return <div className="fixed inset-0 z-[70] grid place-items-center bg-black/50 backdrop-blur-sm fade" role="dialog" aria-modal="true" aria-label="Guided tour">
    <div className="solid pop w-[min(560px,94vw)] p-6">
      <div className="mb-4 flex items-center gap-3"><span className="grid h-12 w-12 flex-none place-items-center rounded-2xl text-white shadow-lg" style={{background:s.color}}><s.icon size={24}/></span>
        <div className="min-w-0 flex-1"><div className="t3 text-[12px]">Guided tour · {i+1} of {STEPS.length}</div><h2 className="m-0 flex items-center gap-2 text-[19px] font-semibold">{s.title}{s.beta&&<span className="chip !py-0 text-[11px] text-amber-400">Beta</span>}</h2></div>
        <button className="ib" aria-label="Close tour" onClick={close}><X size={17}/></button></div>
      <ul className="m-0 mb-4 space-y-2 pl-5 text-[14px] leading-relaxed">{s.lines.map(l=><li key={l}>{l}</li>)}</ul>
      <div className="mb-4 h-1.5 overflow-hidden rounded-full" style={{background:'var(--card2)'}}><div className="h-full rounded-full bg-blue-500 transition-all" style={{width:`${((i+1)/STEPS.length)*100}%`}}/></div>
      <div className="flex flex-wrap items-center gap-2">
        <label className="t2 mr-auto flex items-center gap-2 text-[12.5px]"><input type="checkbox" className="h-4 w-4 accent-blue-600" checked={hide} onChange={e=>setHide(e.target.checked)}/>Don’t show me again</label>
        {i>0&&<button className="btn" onClick={()=>setI(i-1)}><ArrowLeft size={14}/>Back</button>}
        {s.go&&<button className="btn" onClick={tryIt}>{s.go.label}</button>}
        {last?<button className="btn btn-p" onClick={close}>Finish</button>:<button className="btn btn-p" onClick={()=>setI(i+1)}>Next<ArrowRight size={14}/></button>}
      </div>
    </div></div>
}

/** Opens the tour again (Settings → Help & About). */
export function startTour(){(window as any).__mdhTourForced=true;try{sessionStorage.removeItem('mdh_tour_closed');sessionStorage.setItem('mdh_tour_step','0')}catch{};window.dispatchEvent(new Event('mdh-tour'))}
export const openHelp=()=>api.openHelp().catch(()=>{})
