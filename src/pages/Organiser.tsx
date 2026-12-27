import {useEffect,useMemo,useState,type ReactNode} from 'react'
import {Sun,Receipt,ShoppingCart,ClipboardList,FolderTree,FileOutput,Stethoscope,Plus,Trash2,Loader2,Undo2,FolderOpen,ScanText,CheckCircle2,AlertCircle,StickyNote,CheckSquare,Eraser,Table2,Copy} from 'lucide-react'
import {open as pick} from '@tauri-apps/plugin-dialog'
import {useApp,type Page} from '../lib/store'
import {api,errMsg,pickFile,type Clip,type Finding,type ImportantDate,type OrgPlan} from '../lib/api'
import {Confirm,Empty,Field,Modal} from '../components/ui'
import {ago,addDays,cn,fmtDay,ymd} from '../lib/util'
import {addToList,billFromText,cleanText,CUR,dayReport,daysTo,followUp,isTable,money,monthly,repeatOf,reportText,toCsv,upcoming,type Cat,type Section} from '../lib/organiser'

const TABS:[string,string,any][]=[['today','Briefing',Sun],['bills','Bills & dates',Receipt],['lists','Lists',ShoppingCart],['clipboard','Clipboard',ClipboardList],['files','Tidy files',FolderTree],['convert','Convert files',FileOutput],['check','PC check',Stethoscope]]
let wanted=''
/** Opens the page on one tab, from the Assistant. */
export const openOrganiser=(tab:string,go:(p:Page)=>void)=>{wanted=tab;go('organiser')}
const Box=({title,sub,children}:{title:string;sub?:string;children:ReactNode})=><section aria-label={title} className="glass mb-3 p-4"><h2 className="m-0 text-[17px] font-semibold">{title}</h2>{sub&&<p className="t2 mt-1 mb-3 text-[13px]">{sub}</p>}{children}</section>
const base=(p:string)=>p.split(/[\\/]/).pop()??p
const kb=(n:number)=>n>1048576?`${(n/1048576).toFixed(1)} MB`:`${Math.max(1,Math.round(n/1024))} KB`

export function OrganiserPage(){
  const [tab,setTab]=useState(()=>{const t=wanted||'today';wanted='';return t})
  return <div className="scroll min-h-0 flex-1 px-6 pb-6"><div className="mb-3 flex flex-wrap gap-2" role="tablist" aria-label="Organiser">{TABS.map(([k,l,I])=><button key={k} role="tab" aria-selected={tab===k} className={cn('chip',tab===k&&'on')} onClick={()=>setTab(k)}><I size={14}/>{l}</button>)}</div>
    {tab==='today'&&<Today/>}{tab==='bills'&&<Bills/>}{tab==='lists'&&<Lists/>}{tab==='clipboard'&&<Clips/>}{tab==='files'&&<Tidy/>}{tab==='convert'&&<Convert/>}{tab==='check'&&<Check/>}</div>}

function Today(){
  const {tasks,dates,notes,accounts,settings,toast}=useApp();const [mode,setMode]=useState<'morning'|'evening'|'tomorrow'>(new Date().getHours()<16?'morning':'evening'),[r,setR]=useState<Section[]|null>(null)
  useEffect(()=>{let on=true;setR(null);dayReport({tasks,dates,notes,accounts,settings},mode).then(x=>on&&setR(x)).catch(e=>toast(errMsg(e),'err'));return()=>{on=false}},[mode,tasks,dates,accounts,settings.city])
  return <Box title="Briefing" sub="Made on this PC from your calendar, tasks, bills and mail count. No AI is used.">
    <div className="mb-3 flex flex-wrap gap-2">{([['morning','Morning briefing'],['evening','End of day'],['tomorrow','Tomorrow']] as const).map(([k,l])=><button key={k} className={cn('btn',mode===k&&'btn-p')} onClick={()=>setMode(k)}>{l}</button>)}<button className="btn" disabled={!r} onClick={()=>r&&navigator.clipboard.writeText(reportText(r)).then(()=>toast('Copied','ok'),e=>toast(errMsg(e),'err'))}><Copy size={14}/>Copy</button></div>
    {!r?<Loader2 size={18} className="animate-spin"/>:<div className="grid gap-3 sm:grid-cols-2">{r.map(s=><div key={s.title} className="rounded-xl p-3" style={{background:'var(--card2)'}}><b className="text-[14px]">{s.title}</b>{s.lines.length?<ul className="my-1 pl-5 text-[13.5px]">{s.lines.map((l,i)=><li key={i}>{l}</li>)}</ul>:<div className="t3 text-[13px]">Nothing</div>}</div>)}</div>}
    {!settings.city&&<p className="t3 text-[12.5px]">Add your city in Settings → Profile to see the weather here.</p>}</Box>}

type Draft={id?:string;title:string;date:string;repeat:'none'|'monthly'|'yearly';category:Cat;amount:string;currency:string}
function Bills(){
  const {dates,run,reload,toast,settings}=useApp();const [d,setD]=useState<Draft|null>(null),[del,setDel]=useState<string|null>(null),[scan,setScan]=useState(false)
  const cur=settings.currency||'EUR',blank=(category:Cat):Draft=>({title:'',date:ymd(new Date()),repeat:category==='birthday'?'yearly':'monthly',category,amount:'',currency:cur})
  const l=useMemo(()=>upcoming(dates,['bill','renewal','birthday'],400),[dates]),past=dates.filter(i=>i.data.category&&!l.some(x=>x.i.id===i.id)),m=monthly(dates)
  const read=async()=>{const p=await pickFile({title:'Choose a bill or receipt',filters:[{name:'Bill or receipt',extensions:['pdf','png','jpg','jpeg','webp','docx','txt']}]});if(!p)return;setScan(true)
    try{const a=await api.attachRead(p),b=billFromText(a.text);setD({...blank('bill'),repeat:'none',title:b.title||base(p),date:b.date??'',amount:b.amount==null?'':String(b.amount),currency:b.currency??cur});if(!b.date||b.amount==null)toast('Not everything was found. Fill in the rest.','info')}catch(e){toast(errMsg(e),'err')}setScan(false)}
  const amt=d&&d.amount.trim()?Number(d.amount.replace(',','.')):null,ok=!!d&&!!d.title.trim()&&!!d.date&&(amt===null||(Number.isFinite(amt)&&amt>=0))
  const save=async()=>{if(!d||!ok)return;const old=dates.find(x=>x.id===d.id)?.data
    const v:ImportantDate={...old,title:d.title.trim(),date:d.date,yearly:d.repeat==='yearly',repeat:d.repeat,category:d.category,amount:d.category==='birthday'?null:amt,currency:d.currency}
    if(await run(api.save('date',v,d.id),'Saved')){reload('date');setD(null)}}
  return <Box title="Bills & dates" sub="A reminder 2 days before and on the day, from 9:00 while the app is running. This only organises your dates: it never pays anything or connects to a bank, and it is not financial advice.">
    <div className="mb-3 flex flex-wrap gap-2"><button className="btn btn-p" onClick={()=>setD(blank('bill'))}><Plus size={15}/>Add bill</button><button className="btn" onClick={()=>setD(blank('renewal'))}><Plus size={15}/>Add renewal</button><button className="btn" onClick={()=>setD(blank('birthday'))}><Plus size={15}/>Add birthday</button><button className="btn" onClick={read} disabled={scan}>{scan?<Loader2 size={15} className="animate-spin"/>:<ScanText size={15}/>}Read a bill or receipt</button></div>
    {Object.keys(m).length>0&&<p className="t2 text-[13px]">Repeating costs: about {Object.entries(m).map(([c,n])=>money(n,c)).join(' + ')} a month.</p>}
    {!l.length&&!past.length?<Empty title="Nothing here yet" text="Add rent, electricity, insurance, subscriptions or birthdays."/>:[...l,...past.map(i=>({i,d:null}))].map(({i,d:dt})=><div key={i.id} className="row"><div className="min-w-0 flex-1"><div className="truncate">{i.data.title}{i.data.amount!=null&&<b> · {money(i.data.amount,i.data.currency)}</b>}</div><div className="t3 text-[12px]">{dt?fmtDay(dt):`Past (${i.data.date})`} · {i.data.category}{repeatOf(i.data)==='none'?'':` · ${repeatOf(i.data)}`}</div></div>{dt&&<span className="chip">{daysTo(dt)===0?'Today':`${daysTo(dt)} d`}</span>}<button className="btn !py-1 text-[12.5px]" aria-label={`Edit ${i.data.title}`} onClick={()=>setD({id:i.id,title:i.data.title,date:i.data.date,repeat:repeatOf(i.data) as Draft['repeat'],category:i.data.category as Cat,amount:i.data.amount==null?'':String(i.data.amount),currency:i.data.currency??cur})}>Edit</button><button className="ib" aria-label={`Delete ${i.data.title}`} onClick={()=>setDel(i.id)}><Trash2 size={15}/></button></div>)}
    {del&&<Confirm msg="Remove this from your list?" yes="Remove" onNo={()=>setDel(null)} onYes={async()=>{await run(api.del(del));setDel(null);reload('date')}}/>}
    {d&&<Modal title={d.id?'Edit':`Add ${d.category}`} onClose={()=>setD(null)} w={420} foot={<><button className="btn" onClick={()=>setD(null)}>Cancel</button><button className="btn btn-p" disabled={!ok} onClick={save}>Save</button></>}>
      <Field label="Name"><input className="input" value={d.title} onChange={e=>setD({...d,title:e.target.value})}/></Field>
      <Field label={d.category==='birthday'?'Date':'Due date'}><input type="date" className="input" value={d.date} onChange={e=>setD({...d,date:e.target.value})}/></Field>
      {d.category!=='birthday'&&<div className="grid grid-cols-2 gap-3"><Field label="Amount (optional)"><input className="input" inputMode="decimal" value={d.amount} onChange={e=>setD({...d,amount:e.target.value})}/></Field><Field label="Currency"><select className="input" value={d.currency} onChange={e=>setD({...d,currency:e.target.value})}>{Object.entries(CUR).map(([c,s])=><option key={c} value={c}>{s} {c}</option>)}</select></Field></div>}
      <Field label="Repeats"><select className="input" value={d.repeat} onChange={e=>setD({...d,repeat:e.target.value as Draft['repeat']})}><option value="none">Does not repeat</option><option value="monthly">Every month</option><option value="yearly">Every year</option></select></Field></Modal>}</Box>}

function Lists(){
  const {notes,run,reload}=useApp();const [name,setName]=useState('Shopping list'),[t,setT]=useState('')
  const n=notes.find(x=>x.data.title.trim().toLowerCase()===name.toLowerCase()),l=n?.data.checklist??[]
  const put=async(checklist:typeof l)=>{if(n&&await run(api.save('note',{...n.data,checklist},n.id)))reload('note')}
  const add=async()=>{if(!t.trim())return;await run(addToList(notes,name,t.split(',')));setT('');reload('note')}
  return <Box title="Lists" sub={'Saved as notes, so they follow your phone sync. In the Assistant you can type "add milk to shopping list".'}>
    <div className="mb-3 flex gap-2">{['Shopping list','Household list'].map(x=><button key={x} className={cn('btn',name===x&&'btn-p')} onClick={()=>setName(x)}>{x}</button>)}</div>
    <div className="mb-2 flex gap-2"><input className="input" aria-label="Add items" placeholder="Milk, bread, eggs" value={t} onChange={e=>setT(e.target.value)} onKeyDown={e=>e.key==='Enter'&&add()}/><button className="btn btn-p" onClick={add}>Add</button></div>
    {!l.length?<Empty title="The list is empty"/>:l.map((x,i)=><label key={i} className="row"><input type="checkbox" className="cb" checked={x.done} onChange={()=>put(l.map((y,j)=>j===i?{...y,done:!y.done}:y))}/><span className={cn('flex-1',x.done&&'t3 line-through')}>{x.text}</span></label>)}
    {l.some(x=>x.done)&&<button className="btn mt-2" onClick={()=>put(l.filter(x=>!x.done))}>Clear ticked items</button>}</Box>}

function Clips(){
  const {settings,set,toast,run,reload}=useApp();const on=!!settings.clipboardOn,[l,setL]=useState<Clip[]>([])
  const load=()=>api.clips().then(setL).catch(()=>{});useEffect(()=>{if(!on)return;load();const t=setInterval(load,3000);return()=>clearInterval(t)},[on])
  const copy=(s:string,m:string)=>navigator.clipboard.writeText(s).then(()=>toast(m,'ok'),e=>toast(errMsg(e),'err'))
  return <Box title="Clipboard helper" sub="The last 50 texts you copied, kept only in memory and gone when you close the app. Passwords you copy would show here too, so clear the list or turn it off when you need to. Pictures are not kept.">
    {!on?<button className="btn btn-p" onClick={()=>set('clipboardOn',true)}>Turn on</button>:<><div className="mb-2 flex gap-2"><button className="btn" onClick={()=>run(api.clipsClear()).then(load)}><Trash2 size={14}/>Clear</button><button className="btn" onClick={()=>{set('clipboardOn',false);setL([])}}>Turn off</button></div>
      {!l.length?<Empty title="Copy some text and it appears here"/>:l.map(c=><div key={c.id} className="row !items-start"><div className="min-w-0 flex-1"><div className="line-clamp-2 whitespace-pre-wrap text-[13.5px]">{c.text.slice(0,300)}</div><div className="t3 text-[12px]">{ago(c.at)}</div></div>
        <div className="flex flex-none flex-wrap gap-1"><button className="chip" onClick={async()=>{if(await run(api.save('task',{title:followUp(c.text),notes:c.text.slice(0,5000),due:ymd(addDays(new Date(),1)),hasTime:false,priority:'M',done:false}),'Follow-up task added for tomorrow'))reload('task')}}><CheckSquare size={13}/>Follow-up task</button>
          <button className="chip" onClick={async()=>{if(await run(api.save('note',{title:c.text.trim().split('\n')[0].slice(0,60),body:c.text,tags:['clipboard'],pinned:false,color:'yellow'}),'Saved to Notes'))reload('note')}}><StickyNote size={13}/>Note</button>
          <button className="chip" onClick={()=>copy(cleanText(c.text),'Cleaned text copied')}><Eraser size={13}/>Clean</button>{isTable(c.text)&&<button className="chip" onClick={()=>copy(toCsv(c.text),'Table copied as CSV')}><Table2 size={13}/>CSV</button>}</div></div>)}</>}</Box>}

function Tidy(){
  const {toast,settings}=useApp();const [dir,setDir]=useState(''),[mode,setMode]=useState('type'),[word,setWord]=useState(''),[find,setFind]=useState(''),[to,setTo]=useState(''),[name,setName]=useState(''),[plan,setPlan]=useState<OrgPlan|null>(null),[busy,setBusy]=useState(false),[can,setCan]=useState(Array.isArray(settings.organiserUndo)&&settings.organiserUndo.length>0)
  const go=async<T,>(p:()=>Promise<T>)=>{setBusy(true);try{return await p()}catch(e){toast(errMsg(e),'err')}finally{setBusy(false)}}
  const preview=()=>go(async()=>{const p=mode==='rename'?await api.orgRename(dir,find,to,name):await api.orgTidy(dir,mode,word);setPlan(p);if(!p.moves.length)toast('Nothing to change in this folder.','info')})
  const report=(r:{done:number;failed:string[]},w:string)=>{toast(`${r.done} file${r.done===1?'':'s'} ${w}${r.failed.length?`, ${r.failed.length} left alone: ${r.failed[0]}`:''}`,r.failed.length?'err':'ok')}
  const ch=(f:()=>void)=>{f();setPlan(null)}
  return <Box title="Tidy files" sub="You see every change before it happens. Files are moved or renamed, never deleted and never overwritten. Windows folders, app folders and software projects are refused.">
    <div className="mb-3 flex flex-wrap items-center gap-2"><button className="btn" onClick={async()=>{const p=await pickFile({directory:true,title:'Choose a folder to tidy'});if(p)ch(()=>setDir(p))}}><FolderOpen size={15}/>Choose folder</button><span className="t2 truncate text-[13px]">{dir||'No folder chosen'}</span></div>
    <div className="mb-3 grid gap-3 sm:grid-cols-2"><Field label="What to do"><select className="input" value={mode} onChange={e=>ch(()=>setMode(e.target.value))}><option value="type">Sort into Images, Documents, Videos…</option><option value="month">Sort into month folders</option><option value="dated">Move into one folder with today’s date</option><option value="rename">Rename files</option></select></Field>
      {mode!=='rename'?<Field label="Only names containing (optional)"><input className="input" placeholder="report" value={word} onChange={e=>ch(()=>setWord(e.target.value))}/></Field>:<Field label="New name with numbers (optional)"><input className="input" placeholder="Holiday" value={name} onChange={e=>ch(()=>setName(e.target.value))}/></Field>}
      {mode==='rename'&&!name.trim()&&<><Field label="Replace this text"><input className="input" value={find} onChange={e=>ch(()=>setFind(e.target.value))}/></Field><Field label="With this text"><input className="input" value={to} onChange={e=>ch(()=>setTo(e.target.value))}/></Field></>}</div>
    <div className="flex gap-2"><button className="btn btn-p" disabled={!dir||busy} onClick={preview}>{busy&&<Loader2 size={14} className="animate-spin"/>}Preview</button>{can&&<button className="btn" disabled={busy} onClick={()=>go(async()=>{report(await api.orgUndo(),'put back');setCan(false);setPlan(null)})}><Undo2 size={15}/>Undo last change</button>}</div>
    {!!plan?.moves.length&&<div className="mt-3"><b>{plan.moves.length} file{plan.moves.length===1?'':'s'} will change</b>{plan.skipped>0&&<span className="t3 text-[12.5px]"> · {plan.skipped} shortcuts or unfinished downloads skipped</span>}
      <div className="scroll my-2 max-h-[260px] overflow-auto rounded-xl p-2 text-[13px]" style={{background:'var(--card2)'}}>{plan.moves.map(m=><div key={m.from} className="truncate py-0.5">{base(m.from)} → <b>{m.to.split(/[\\/]/).slice(mode==='rename'?-1:-2).join(' / ')}</b></div>)}</div>
      <button className="btn btn-p" disabled={busy} onClick={()=>go(async()=>{const r=await api.orgApply(plan.id);report(r,'changed');if(r.done)setCan(true);setPlan(null)})}>Yes, change {plan.moves.length} file{plan.moves.length===1?'':'s'}</button></div>}</Box>}

const FMT:[string,string,string[]][]=[['webp','WebP picture (small)',['png','jpg','jpeg','webp','bmp','gif','tif','tiff']],['jpg','JPG picture',['png','jpg','jpeg','webp','bmp','gif','tif','tiff']],['png','PNG picture',['png','jpg','jpeg','webp','bmp','gif','tif','tiff']],['txt','Text from PDF, Word or a photo',['pdf','docx','xlsx','pptx','png','jpg','jpeg','webp']],['mp3','MP3 sound',['mp4','mov','mkv','webm','wav','m4a','flac','ogg','aac','mp3']],['wav','WAV sound',['mp4','mov','mkv','webm','mp3','m4a','flac','ogg','aac']],['mp4small','Smaller MP4 video',['mp4','mov','mkv','avi','webm','m4v']]]
function Convert(){
  const {toast,run}=useApp();const [to,setTo]=useState('webp'),[w,setW]=useState(0),[q,setQ]=useState(80),[ff,setFf]=useState(false),[busy,setBusy]=useState(false),[r,setR]=useState<Awaited<ReturnType<typeof api.orgConvert>>|null>(null)
  useEffect(()=>{api.orgHasFfmpeg().then(setFf).catch(()=>{})},[])
  const media=['mp3','wav','mp4small'].includes(to),pic=['webp','jpg','png'].includes(to),ext=FMT.find(f=>f[0]===to)![2]
  const go=async()=>{const s=await pick({multiple:true,filters:[{name:'Files to convert',extensions:ext}]}),ps=Array.isArray(s)?s:s?[s]:[];if(!ps.length)return;setBusy(true);setR(null);try{setR(await api.orgConvert(ps,to,w,q))}catch(e){toast(errMsg(e),'err')}setBusy(false)}
  return <Box title="Convert files" sub={'Works on this PC, nothing is uploaded. Results go into a "Converted" folder next to the originals, which are never changed.'}>
    <div className="grid gap-3 sm:grid-cols-3"><Field label="Convert to"><select className="input" value={to} onChange={e=>{setTo(e.target.value);setR(null)}}>{FMT.map(([k,l])=><option key={k} value={k}>{l}</option>)}</select></Field>
      {pic&&<Field label="Largest width"><select className="input" value={w} onChange={e=>setW(+e.target.value)}><option value={0}>Keep size</option><option value={1920}>1920 px</option><option value={1280}>1280 px</option><option value={800}>800 px</option></select></Field>}{(to==='webp'||to==='jpg')&&<Field label="Quality"><select className="input" value={q} onChange={e=>setQ(+e.target.value)}><option value={90}>High</option><option value={80}>Good</option><option value={60}>Small file</option></select></Field>}</div>
    {media&&!ff?<p className="text-[13px]">Sound and video need the free FFmpeg program, which is separate from this app and has its own licence. To install it: open Start, type <b>terminal</b>, press Enter, paste <code>winget install Gyan.FFmpeg</code>, then restart this app.</p>:<button className="btn btn-p" disabled={busy} onClick={go}>{busy&&<Loader2 size={14} className="animate-spin"/>}{busy?'Converting…':'Choose files'}</button>}
    {r&&<div className="mt-3 text-[13px]">{r.done.map(x=><div key={x.to} className="row"><CheckCircle2 size={15} className="text-emerald-400"/><span className="min-w-0 flex-1 truncate">{base(x.to)}</span><span className="t3">{kb(x.before)} → {kb(x.after)}</span></div>)}{r.failed.map(x=><div key={x} className="row"><AlertCircle size={15} className="text-red-400"/>{x}</div>)}{r.done[0]&&<button className="btn mt-2" onClick={()=>run(api.open(r.done[0].to.replace(/[\\/][^\\/]+$/,'')))}><FolderOpen size={15}/>Open folder</button>}</div>}</Box>}

function Check(){
  const {toast}=useApp();const [f,setF]=useState<Finding[]|null>(null),[busy,setBusy]=useState(false)
  const go=async()=>{setBusy(true);try{setF(await api.orgPcCheck())}catch(e){toast(errMsg(e),'err')}setBusy(false)}
  return <Box title="PC check" sub="Looks at printers, disk space, memory, network and waiting restarts. It only reads; it changes nothing.">
    <button className="btn btn-p" disabled={busy} onClick={go}>{busy&&<Loader2 size={14} className="animate-spin"/>}{busy?'Checking…':'Check my PC'}</button>
    {f&&<div className="mt-3">{f.map((x,i)=><div key={i} className="row !items-start">{x.ok?<CheckCircle2 size={17} className="mt-0.5 flex-none text-emerald-400"/>:<AlertCircle size={17} className="mt-0.5 flex-none text-amber-400"/>}<div><div>{x.title}</div>{x.fix&&<div className="t2 text-[13px]">{x.fix}</div>}</div></div>)}</div>}</Box>}
