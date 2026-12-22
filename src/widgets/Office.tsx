import {FileText,Sheet,Presentation,Mail,Video,Sparkles,LayoutPanelLeft} from 'lucide-react'
import {api,errMsg} from '../lib/api'
import {useApp} from '../lib/store'
const OFFICE=[['word','New Document',FileText,'#2b7cd3'],['excel','New Sheet',Sheet,'#21a366'],['powerpoint','New Presentation',Presentation,'#d35230'],['outlook','Open Outlook',Mail,'#0f78d4']] as const
export function OfficeRow(){const {go,toast}=useApp()
 const open=(k:typeof OFFICE[number][0])=>api.openOffice(k).then(n=>toast(`Opening ${n}`,'ok')).catch(e=>toast(errMsg(e),'err'))
 const tile=(key:string,label:string,I:any,color:string,f:()=>void)=><button key={key} className="glass flex min-w-0 flex-1 flex-col items-center gap-1.5 !rounded-2xl px-2 py-3 text-[13.5px] font-medium hover:-translate-y-0.5 transition-transform" onClick={f}><span className="grid h-10 w-10 place-items-center rounded-xl text-white" style={{background:color}}><I size={21}/></span><span className="truncate">{label}</span></button>
 return <div className="flex flex-none gap-3 max-[1000px]:gap-2" role="toolbar" aria-label="Quick launch">
  {OFFICE.map(([k,l,I,c])=>tile(k,l,I,c,()=>open(k)))}
  {tile('meet','Join Meeting',Video,'#4f52b2',()=>go('calendar'))}
  {tile('ai','AI Research',Sparkles,'#7c3aed',()=>go('assistant'))}
  {tile('lay','Arrange Apps',LayoutPanelLeft,'#0ea5e9',()=>go('layouts'))}</div>}
