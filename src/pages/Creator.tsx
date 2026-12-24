import {useEffect,useState} from 'react'
import {Clapperboard,Film,Scissors,Library,Wand2,FolderSearch,CheckCircle2,AlertCircle,Loader2,ArrowRight} from 'lucide-react'
import {open as pick} from '@tauri-apps/plugin-dialog'
import {useApp} from '../lib/store'
import {api,errMsg,type CreatorApp} from '../lib/api'
import {cn} from '../lib/util'

const demo=!!import.meta.env.VITE_DEMO
const INFO:Record<string,{icon:any;color:string;what:string;steps:string[]}>={
  vault_studio:{icon:Wand2,color:'#f59e0b',what:'Turns a folder of trip clips into a finished rough cut, YouTube title, description and thumbnails.',steps:['Pick the folder with your clips','Vault Studio works in the background (it can take a while); this quick mode does not change your channel’s SEO history','Open the result folder, or open the project in Vistora']},
  vistora:{icon:Film,color:'#6e5bff',what:'Video editor: trim, titles, music, 9:16 reframe, scene detection, export.',steps:['Open Vistora, or open a .vistora.json project','Tools → Detect Scenes marks every shot change']},
  clipforge:{icon:Scissors,color:'#ef4444',what:'One long video or podcast in, ready-to-post Shorts with captions and a YouTube package out.',steps:['Pick the long video','Press Generate in ClipForge','Export the Shorts you like']},
  assetvista:{icon:Library,color:'#0ea5e9',what:'Your media library: scans footage folders, sorts by date, searches transcripts and scenes.',steps:['Open AssetVista Pro','Add your footage folder once']},
}
const ORDER=['vault_studio','vistora','clipforge','assetvista']

export function CreatorPage(){
  const {toast,run}=useApp()
  const [apps,setApps]=useState<CreatorApp[]|null>(null),[busy,setBusy]=useState(''),[job,setJob]=useState<{out:string;line:string}|null>(null)
  const focusId=(()=>{try{const v=sessionStorage.getItem('mdh_creator_app');sessionStorage.removeItem('mdh_creator_app');return v}catch{return null}})()
  const [hi]=useState(focusId)
  const load=()=>api.creatorStatus().then(setApps).catch(e=>toast(errMsg(e),'err'))
  useEffect(()=>{if(!demo)load();else setApps(ORDER.map(id=>({id,name:{vault_studio:'Vault Studio',vistora:'Vistora',clipforge:'ClipForge',assetvista:'AssetVista Pro'}[id]!,exe:'',path:null})))},[])
  useEffect(()=>{if(!job)return;const t=setInterval(()=>api.creatorProgress(job.out).then(l=>l&&setJob(j=>j&&{...j,line:l})).catch(()=>{}),3000);return()=>clearInterval(t)},[job?.out])
  const go=async(id:string,req:Record<string,string>,label:string)=>{setBusy(id+label);try{const r=await api.creatorLaunch(id,req);toast(`${r.app} started`,'ok');if(r.out)setJob({out:r.out,line:'Starting…'})}catch(e){toast(errMsg(e),'err')}setBusy('')}
  const locate=async(a:CreatorApp)=>{const p=await pick({filters:[{name:a.exe,extensions:['exe']}]});if(typeof p==='string'&&await run(api.creatorSetPath(a.id,p),`${a.name} found`)!==undefined)load()}
  const pickThen=async(id:string,kind:'video'|'folder'|'project')=>{
    const p=kind==='folder'?await pick({directory:true}):await pick({filters:kind==='video'?[{name:'Video, audio or transcript',extensions:['mp4','mov','mkv','m4v','avi','webm','mp3','wav','m4a','srt','vtt','txt']}]:[{name:'Vistora project',extensions:['json']}]})
    if(typeof p==='string')go(id,{[kind]:p},kind)
  }
  const B=({id,label,onClick,primary}:{id:string;label:string;onClick:()=>void;primary?:boolean})=><button className={cn('btn !py-1.5 text-[13px]',primary&&'btn-p')} disabled={demo||!!busy||!apps?.find(x=>x.id===id)?.path} title={apps?.find(x=>x.id===id)?.path?undefined:'Click Locate… first'} onClick={onClick}>{busy===id+label?<Loader2 size={14} className="animate-spin"/>:null}{label}</button>
  return <div className="scroll flex min-h-0 flex-1 flex-col gap-4 px-6 pb-6 max-[1100px]:px-4">
    <div className="glass flex flex-wrap items-center gap-3 px-5 py-4">
      <Clapperboard size={22} className="text-rose-400"/>
      <div className="flex-1"><div className="text-[16px] font-semibold">Creator</div><div className="t2 text-[13px]">Your video apps in one place: clips → rough cut → edit → Shorts. Everything runs on this PC. Nothing starts until you click.</div></div>
      <div className="t3 flex items-center gap-1.5 text-[12px]">{ORDER.map((id,i)=><span key={id} className="flex items-center gap-1.5">{i>0&&<ArrowRight size={12}/>}{apps?.find(a=>a.id===id)?.name??id}</span>)}</div>
    </div>
    {job&&<div className="glass flex items-center gap-3 px-5 py-3 text-[13px]"><Loader2 size={16} className="animate-spin text-amber-400"/><div className="flex-1"><b>Vault Studio is making your video.</b> <span className="t2">{job.line}</span><div className="t3 text-[12px]">Output: {job.out}</div></div><button className="btn !py-1 text-[12.5px]" onClick={()=>run(api.open(job.out))}>Open folder</button><button className="btn !py-1 text-[12.5px]" onClick={()=>setJob(null)}>Hide</button></div>}
    {!apps?<Loader2 className="animate-spin"/>:<div className="grid gap-4 md:grid-cols-2">
      {ORDER.map(id=>{const a=apps.find(x=>x.id===id);if(!a)return null;const I=INFO[id];return <section key={id} className={cn('glass flex flex-col gap-3 p-5',hi===id&&'ring-2 ring-blue-500')}>
        <div className="flex items-center gap-3"><span className="grid h-11 w-11 place-items-center rounded-2xl text-white" style={{background:I.color}}><I.icon size={22}/></span>
          <div className="min-w-0 flex-1"><div className="text-[15px] font-semibold">{a.name}</div>
            {demo?<div className="t3 text-[12px]">Available in the Windows app</div>:a.path?<div className="flex items-center gap-1 text-[12px] text-emerald-500"><CheckCircle2 size={13}/>Found</div>:<div className="flex items-center gap-1 text-[12px] text-amber-500"><AlertCircle size={13}/>Not found on this PC</div>}</div>
          {!demo&&<button className="btn !py-1 text-[12px]" title={a.path??`Pick ${a.exe}`} onClick={()=>locate(a)}><FolderSearch size={13}/>{a.path?'Change…':'Locate…'}</button>}</div>
        <p className="t2 m-0 text-[13px]">{I.what}</p>
        <ol className="t3 m-0 pl-5 text-[12.5px]">{I.steps.map(s=><li key={s}>{s}</li>)}</ol>
        <div className="mt-auto flex flex-wrap gap-2">
          {id==='vault_studio'&&<><B id={id} label="Make a video from a folder…" primary onClick={()=>pickThen(id,'folder')}/><B id={id} label="Open Vault Studio" onClick={()=>go(id,{},'open')}/></>}
          {id==='vistora'&&<><B id={id} label="Open Vistora" primary onClick={()=>go(id,{},'open')}/><B id={id} label="Open a project…" onClick={()=>pickThen(id,'project')}/></>}
          {id==='clipforge'&&<><B id={id} label="Make Shorts from a video…" primary onClick={()=>pickThen(id,'video')}/><B id={id} label="Open ClipForge" onClick={()=>go(id,{},'open')}/></>}
          {id==='assetvista'&&<B id={id} label="Open AssetVista Pro" primary onClick={()=>go(id,{},'open')}/>}
        </div>
      </section>})}
    </div>}
    <div className="t3 text-[12px]">Tip: in Assistant, type “make Shorts from my podcast” or “edit my video” and it brings you here.</div>
  </div>
}
