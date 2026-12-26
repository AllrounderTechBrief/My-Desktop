import {useState} from 'react'
import {ChevronDown,LayoutGrid,Columns2,PanelsTopLeft,MonitorPlay,Settings,Sun,Moon,SunMoon,Sunset,Check} from 'lucide-react'
import {api,errMsg} from '../lib/api'
import {useApp} from '../lib/store'
import {cn} from '../lib/util'
import {useEsc} from './ui'
function Menu({label,icon,children,wide}:{label:string;icon:React.ReactNode;children:(close:()=>void)=>React.ReactNode;wide?:boolean}){
 const [o,setO]=useState(false);const close=()=>setO(false);useEsc(close)
 return <div className="no-drag relative flex-none"><button className={cn('ib !h-9 gap-1',wide?'!w-auto !rounded-xl px-2.5':'!w-9')} aria-label={label} title={label} aria-haspopup="menu" aria-expanded={o} onClick={()=>setO(x=>!x)}>{icon}{wide&&<ChevronDown size={14}/>}</button>
  {o&&<><div className="fixed inset-0 z-30" onClick={close}/><div className="solid pop absolute right-0 z-40 mt-2 w-[230px] p-1.5" role="menu">{children(close)}</div></>}</div>}
const WinLogo=()=><svg width="17" height="17" viewBox="0 0 16 16" aria-hidden><path fill="#38bdf8" d="M0 0h7.5v7.5H0zM8.5 0H16v7.5H8.5zM0 8.5h7.5V16H0zM8.5 8.5H16V16H8.5z"/></svg>
const WIN=[['start','Start menu','Win',LayoutGrid],['snap','Snap layouts','Win+Z',Columns2],['taskview','Task view','Win+Tab',PanelsTopLeft],['newdesktop','New virtual desktop','Win+Ctrl+D',MonitorPlay],['settings','Windows settings','Win+I',Settings]] as const
export function WinMenu(){const {toast,go}=useApp()
 return <Menu label="Windows" icon={<WinLogo/>} wide>{close=><><div className="t3 px-2.5 pt-1 pb-1.5 text-[12px] font-semibold">Windows</div>
  <button role="menuitem" className="row w-full border-0 bg-transparent text-left text-[13px] font-medium text-sky-400" onClick={()=>{close();go('layouts')}}><Columns2 size={16} className="flex-none"/><span className="flex-1">MyDesktop Ultra layouts…</span></button>{WIN.map(([k,l,kb,I])=><button key={k} role="menuitem" className="row w-full border-0 bg-transparent text-left text-[13px]" onClick={()=>{close();setTimeout(()=>api.winShell(k).catch(e=>toast(errMsg(e),'err')),120)}}><I size={16} className="t2 flex-none"/><span className="flex-1">{l}</span><kbd className="t3 text-[11px]">{kb}</kbd></button>)}</>}</Menu>}
const THEMES=[['light','Light',Sun],['dark','Dark',Moon],['dusk','Dusk',Sunset],['auto','Auto (follow Windows)',SunMoon]] as const
export function ThemeMenu(){const {settings,set}=useApp();const cur=(settings.theme as string)||'dark';const I=(THEMES.find(t=>t[0]===cur)??THEMES[1])[2]
 return <Menu label="Theme" icon={<I size={17}/>}>{close=>THEMES.map(([k,l,T])=><button key={k} role="menuitemradio" aria-checked={cur===k} className="row w-full border-0 bg-transparent text-left text-[13px]" onClick={()=>{set('theme',k);close()}}><T size={16} className="t2 flex-none"/><span className="flex-1">{l}</span>{cur===k&&<Check size={15} className="text-emerald-400"/>}</button>)}</Menu>}
