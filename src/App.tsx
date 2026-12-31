import {useEffect} from 'react'
import {RoutineScheduler} from './components/Routines'
import {EarlyAccessRecord,PlanNotice} from './components/EarlyAccess'
import {can} from './lib/plans'
import {ExternalLink} from 'lucide-react'
import {useApp,Provider} from './lib/store'
import {api,wallSrc} from './lib/api'
import {focus} from './lib/hooks'
import {Sidebar,TopBar,Toasts,Palette,NAV} from './components/Shell'
import {TaskEditor} from './components/TaskEditor'
import {VoiceOverlay} from './components/Voice'
import {Welcome} from './components/Welcome'
import {StarterToolkit} from './components/Toolkit'
import {Tour} from './components/Tour'
import {LegalGate,needsLegal} from './components/LegalGate'
import {Dashboard} from './pages/Dashboard'
import {AssistantPage} from './pages/Assistant'
import {Tasks} from './pages/Tasks'
import {Calendar} from './pages/Calendar'
import {MailPage} from './pages/Mail'
import {Notes} from './pages/Notes'
import {Files} from './pages/Files'
import {Wallpapers} from './pages/Wallpapers'
import {FocusPage} from './pages/Focus'
import {SitesPage} from './pages/Sites'
import {LayoutsPage} from './pages/Layouts'
import {CreatorPage} from './pages/Creator'
import {SettingsPage} from './pages/Settings'
import {colorFor} from './lib/util'
import {isColour} from './lib/store'
function Shell(){
  const {page,go,bg,ready,settings,palette,setPalette,openNewTask,toast,run,goSettings}=useApp()
  useEffect(()=>{if(page==='wallpapers')goSettings('appearance')},[page])
  useEffect(()=>{const h=(e:KeyboardEvent)=>{const k=e.key.toLowerCase();if((e.ctrlKey||e.metaKey)&&k==='k'){e.preventDefault();setPalette(!palette)}else if((e.ctrlKey||e.metaKey)&&k==='j'){e.preventDefault();go('assistant')}else if((e.ctrlKey||e.metaKey)&&k==='n'&&!e.shiftKey){e.preventDefault();openNewTask()}};window.addEventListener('keydown',h);return()=>window.removeEventListener('keydown',h)},[palette,go])
  useEffect(()=>{focus.setOnDone(m=>{toast(m,'ok');try{new Notification('My Desktop Hub',{body:m})}catch{}})},[])
  const src=wallSrc(bg),attr=bg.provider!=='builtin'&&(bg.author||bg.source)
  const P={home:Dashboard,assistant:AssistantPage,mail:MailPage,calendar:Calendar,tasks:Tasks,notes:Notes,files:Files,wallpapers:Wallpapers,focus:FocusPage,sites:SitesPage,layouts:LayoutsPage,creator:CreatorPage,settings:SettingsPage}[page]
  const c=colorFor(bg.title||'x')
  return <div className="flex h-full">
   <div className="bg" style={{background:`linear-gradient(135deg,${c},#0f172a)`}}/>{settings.bgStyle==='solid'?<div className="bg" style={{background:settings.bgColor||'#0f172a'}}/>:<div className="bg" style={{backgroundImage:`url("${src}")`}} aria-hidden/>}<div className="scrim"/><div className="bg" style={{background:`rgba(0,0,0,${settings.bgDim??(isColour(bg)?0:.3)})`}} aria-hidden/>
   <div className="relative z-10 flex h-full w-full"><Sidebar/><main className="flex min-w-0 flex-1 flex-col" aria-label={NAV.find(n=>n.id===page)?.label}><TopBar/>{ready?<div key={page} className="fade flex min-h-0 flex-1 flex-col">{can(page,settings)?<P/>:<PlanNotice/>}</div>:null}
    {page==='home'&&attr&&<div className="absolute bottom-1 left-[220px] z-10 flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] text-white" style={{background:'rgba(0,0,0,.5)'}}>{bg.author?`Photo: ${bg.author}`:''}{bg.source?` - ${bg.source.replace(/^https?:\/\//,'').split('/')[0]}`:''}{bg.license?` (${bg.license})`:''}{(bg.licenseUrl||bg.source?.startsWith('http'))&&<button className="ib !h-4 !w-4 !text-white" aria-label="Open attribution link" onClick={()=>run(api.open((bg.licenseUrl||bg.source)!))}><ExternalLink size={11}/></button>}</div>}</main></div>
   <TaskEditor/><VoiceOverlay/>{palette&&<Palette/>}{ready&&needsLegal(settings.legalAccepted)?<LegalGate/>:<>{ready&&<EarlyAccessRecord/>}{ready&&<RoutineScheduler/>}{ready&&!settings.welcomed&&<Welcome/>}{ready&&settings.welcomed&&settings.toolkitShown!==true&&!import.meta.env.VITE_DEMO&&<StarterToolkit/>}{ready&&settings.welcomed&&(settings.toolkitShown===true||!!import.meta.env.VITE_DEMO)&&<Tour/>}</>}<Toasts/>{import.meta.env.VITE_DEMO&&<div className="solid fixed bottom-3 left-1/2 z-[60] flex -translate-x-1/2 items-center gap-3 !rounded-full py-1.5 pr-1.5 pl-4 text-[13px] shadow-xl"><span><b>Live demo</b> with made-up data. Nothing you do here is saved.</span><a className="btn btn-p !rounded-full no-underline" href="../#get">Get the free app</a></div>}</div>}
export default function App(){return <Provider><Shell/></Provider>}
