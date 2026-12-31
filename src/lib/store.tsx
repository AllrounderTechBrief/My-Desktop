import {createContext,useCallback,useContext,useEffect,useMemo,useRef,useState,type ReactNode} from 'react'
import {setQuickAsk} from './quickask'
import {api,listen,errMsg,type Item,type Kind,type Task,type Note,type Category,type ImportantDate,type Shortcut,type Bookmark,type WallItem,type Account,type CalInfo,type Mail,type SyncStatus,type Settings} from './api'
export type Page='home'|'assistant'|'mail'|'calendar'|'tasks'|'notes'|'files'|'wallpapers'|'focus'|'sites'|'layouts'|'creator'|'settings'
export interface Toast{id:number;msg:string;kind:'ok'|'err'|'info'}
export interface WidgetCfg{id:string;on:boolean;gap?:boolean}
export const WIDGETS:{id:string;name:string;on:boolean}[]=[
 {id:'mail',name:'Mail (all accounts)',on:true},{id:'calendar',name:'Calendar & reminders',on:true},{id:'tasks',name:'Tasks',on:true},
 {id:'dock',name:'Shortcuts dock',on:true},{id:'notes',name:'Quick notes',on:true},{id:'actions',name:'Quick actions',on:true},
 {id:'focus',name:'Focus timer',on:false},{id:'dates',name:'Important dates',on:false},{id:'bookmarks',name:'Bookmarks',on:false},{id:'sites',name:'My websites (live check)',on:false},{id:'recent',name:'Recent files',on:false},{id:'clipboard',name:'Clipboard history',on:false},{id:'drive',name:'Drive search',on:false},{id:'day',name:'My day (meeting prep, end of day)',on:false}]
/** Pages hidden by the chosen profile. Existing users have no profile set, which shows everything. */
export const PROFILE_HIDE:Record<string,Page[]>={everything:[],simple:['focus','sites','layouts','creator'],office:['creator'],student:['creator','layouts'],creator:[]}
const col=(f:string,title:string):WallItem=>({provider:'builtin',url:`${import.meta.env.BASE_URL}wallpapers/${f}.svg`,thumb:`${import.meta.env.BASE_URL}wallpapers/${f}.svg`,title})
/** The two everyday looks: Aurora is the dark one, Sky is the light one. No saved background means "follow the look". */
export const AURORA=col('c-aurora','Aurora'),SKY=col('c-sky','Sky')
export const COLOURS:{w:WallItem;theme:'dark'|'light'}[]=[{w:col('c-sunset','Sunset'),theme:'dark'},{w:col('c-lagoon','Lagoon'),theme:'dark'},{w:col('c-orchid','Orchid'),theme:'dark'},{w:col('c-ember','Ember'),theme:'dark'},{w:col('c-blossom','Blossom'),theme:'light'},{w:col('midnight','Midnight'),theme:'dark'}]
export const isColour=(w:WallItem)=>w.provider==='builtin'&&w.url.endsWith('.svg')
export const BUILTIN:WallItem[]=[['sunset-lake','Sunset lake'],['alpine-dawn','Alpine dawn'],['lavender','Lavender fields'],['ocean-cliffs','Ocean cliffs'],['autumn','Autumn road'],['snow-peaks','Snow peaks'],['aurora','Northern lights']].map(([f,t])=>({provider:'builtin' as const,url:`${import.meta.env.BASE_URL}wallpapers/${f}.jpg`,thumb:`${import.meta.env.BASE_URL}wallpapers/${f}.jpg`,title:t}))
interface Ctx{
 ready:boolean;settings:Settings;set:(k:string,v:any)=>void
 tasks:Item<Task>[];notes:Item<Note>[];cats:Item<Category>[];dates:Item<ImportantDate>[];shortcuts:Item<Shortcut>[];bookmarks:Item<Bookmark>[];wallfavs:Item<WallItem>[]
 accounts:Account[];gAccounts:Account[];cals:CalInfo[];reloadCals:()=>Promise<void>;mails:Mail[];sync:SyncStatus;gOk:boolean;msOk:boolean
 settingsTab:string;goSettings:(tab:string)=>void
 reload:(k?:Kind)=>Promise<void>;reloadAccounts:()=>Promise<void>;reloadMail:()=>Promise<void>
 toasts:Toast[];toast:(m:string,k?:Toast['kind'])=>void;dismiss:(id:number)=>void
 run:<T>(p:Promise<T>,okMsg?:string)=>Promise<T|undefined>
 page:Page;go:(p:Page)=>void;palette:boolean;setPalette:(b:boolean)=>void
 editTask:string|null|'new';setEditTask:(v:string|null|'new')=>void;newTaskText:string;openNewTask:(t?:string)=>void
 openNote:string|null;setOpenNote:(v:string|null)=>void
 theme:'dark'|'light';setLook:(t:'dark'|'light')=>void;bg:WallItem;widgets:WidgetCfg[];setWidgets:(w:WidgetCfg[])=>void
 notifs:{id:string;msg:string;go:Page}[]
}
const C=createContext<Ctx>(null!)
export const useApp=()=>useContext(C)
const KINDS:Kind[]=['task','note','category','date','shortcut','bookmark','wallfav']
export function mergeWidgets(saved:any):WidgetCfg[]{const s:WidgetCfg[]=Array.isArray(saved)?saved.filter(x=>x&&typeof x.id==='string'):[];const known=new Set(WIDGETS.map(w=>w.id));const out=s.filter(x=>known.has(x.id));for(const w of WIDGETS)if(!out.find(x=>x.id===w.id))out.push({id:w.id,on:w.on});return out}
export function Provider({children}:{children:ReactNode}){
 const [ready,setReady]=useState(false),[settings,setSettings]=useState<Settings>({})
 const [data,setData]=useState<Record<string,Item[]>>({})
 const [accounts,setAccounts]=useState<Account[]>([]),[mails,setMails]=useState<Mail[]>([]),[gOk,setGOk]=useState(false),[msOk,setMsOk]=useState(false),[cals,setCals]=useState<CalInfo[]>([]),[settingsTab,setSettingsTab]=useState('profile')
 const [sync,setSync]=useState<SyncStatus>({state:'off',pending:0})
 const [toasts,setToasts]=useState<Toast[]>([]),[page,setPage]=useState<Page>('home'),[palette,setPalette]=useState(false)
 const [editTask,setEditTask]=useState<string|null|'new'>(null),[newTaskText,setNTT]=useState(''),[openNote,setOpenNote]=useState<string|null>(null)
 const tid=useRef(0)
 const toast=useCallback((msg:string,kind:Toast['kind']='info')=>{const id=++tid.current;setToasts(t=>[...t.slice(-3),{id,msg,kind}]);setTimeout(()=>setToasts(t=>t.filter(x=>x.id!==id)),kind==='err'?9000:3500)},[])
 const dismiss=useCallback((id:number)=>setToasts(t=>t.filter(x=>x.id!==id)),[])
 const run=useCallback(async<T,>(p:Promise<T>,okMsg?:string)=>{try{const r=await p;if(okMsg)toast(okMsg,'ok');return r}catch(e){toast(errMsg(e),'err')}},[toast])
 const reload=useCallback(async(k?:Kind)=>{for(const kind of k?[k]:KINDS){try{const l=await api.list(kind);setData(d=>({...d,[kind]:l}))}catch(e){toast(errMsg(e),'err')}}},[toast])
 const reloadAccounts=useCallback(async()=>{try{setAccounts(await api.accounts());setGOk(await api.gConfigured());setMsOk(await api.msConfigured().catch(()=>false))}catch(e){toast(errMsg(e),'err')}},[toast])
 const reloadCals=useCallback(async()=>{try{setCals(await api.calendars())}catch(e){toast(errMsg(e),'err')}},[toast])
 const reloadMail=useCallback(async()=>{try{setMails(await api.mails(null))}catch(e){toast(errMsg(e),'err')}},[toast])
 const set=useCallback((k:string,v:any)=>{setSettings(s=>({...s,[k]:v}));api.set(k,v).catch(e=>toast(errMsg(e),'err'))},[toast])
 useEffect(()=>{(async()=>{try{setSettings(await api.settings())}catch(e){toast(errMsg(e),'err')}
  await Promise.all([reload(),reloadAccounts(),reloadMail(),reloadCals()]);api.syncStatus().then(setSync).catch(()=>{});setReady(true)})()
  const offs=[listen('items-changed',e=>reload(e?.kind)),listen('mail-changed',()=>{reloadMail();reloadAccounts()}),listen('accounts-changed',()=>{reloadAccounts();reloadCals()}),listen('cal-changed',reloadCals),listen('sync-status',setSync),
   listen('wallpaper-changed',w=>setSettings(s=>({...s,background:w}))),listen('open-item',e=>{if(e?.kind==='task'){setPage('tasks');setEditTask(e.id)}else if(e?.kind==='note'){setPage('notes');setOpenNote(e.id)}}),listen('desktop-mode',v=>setSettings(s=>({...s,desktopMode:v}))),listen('tray-new-task',()=>{setNTT('');setEditTask('new')}),listen('quick-ask',e=>{setPage('assistant');setQuickAsk(e?.text)})]
  return()=>offs.forEach(o=>o())},[])// eslint-disable-line
 const [sysDark,setSysDark]=useState(()=>window.matchMedia?.('(prefers-color-scheme: dark)').matches??true)
 useEffect(()=>{const m=window.matchMedia?.('(prefers-color-scheme: dark)');if(!m)return;const h=(e:MediaQueryListEvent)=>setSysDark(e.matches);m.addEventListener('change',h);return()=>m.removeEventListener('change',h)},[])
 const theme:'dark'|'light'=settings.theme==='light'||(settings.theme==='auto'&&!sysDark)?'light':'dark'
 useEffect(()=>{document.documentElement.dataset.theme=theme;document.documentElement.dataset.tone=settings.theme==='dusk'?'dusk':''},[theme,settings.theme])
 const bg:WallItem=(settings.background as WallItem)||(theme==='light'?SKY:AURORA)
 const colour=settings.bgStyle!=='solid'&&isColour(bg)
 useEffect(()=>{document.documentElement.dataset.colour=colour?'on':''},[colour])
 /** One click between Aurora and Sky. A photo or solid colour the user chose stays. */
 const setLook=(t:'dark'|'light')=>{set('theme',t);if(colour&&settings.background)set('background',null)}
 const widgets=useMemo(()=>mergeWidgets(settings.widgets),[settings.widgets])
 const tasks=(data.task??[]) as Item<Task>[]
 const notifs=useMemo(()=>{const out:Ctx['notifs']=[];const now=new Date()
  const od=tasks.filter(t=>!t.data.done&&t.data.due&&(t.data.hasTime?new Date(t.data.due)<now:t.data.due.slice(0,10)<`${now.getFullYear()}-${String(now.getMonth()+1).padStart(2,'0')}-${String(now.getDate()).padStart(2,'0')}`))
  if(od.length)out.push({id:'od',msg:`${od.length} overdue task${od.length>1?'s':''}`,go:'tasks'})
  for(const a of accounts){if(a.status==='reconnect')out.push({id:'rc'+a.id,msg:`${a.label||a.email}: reconnect needed`,go:'settings'});else if(a.status==='error')out.push({id:'er'+a.id,msg:`${a.label||a.email}: ${a.error||'sync error'}`,go:'settings'})}
  for(const a of accounts){const n=a.label||a.email;if(a.calStatus==='consent')out.push({id:'cc'+a.id,msg:`${n}: needs administrator approval`,go:'settings'});else if(a.calStatus==='reconnect'&&a.status!=='reconnect')out.push({id:'cr'+a.id,msg:`${n}: calendar needs reconnecting`,go:'settings'});else if(a.calStatus==='error')out.push({id:'ce'+a.id,msg:`${n}: ${a.calError||'calendar sync error'}`,go:'settings'})}
  if(sync.state==='failed')out.push({id:'sync',msg:`Sync failed: ${sync.error??'unknown error'}`,go:'settings'})
  return out},[tasks,accounts,sync])
 const v:Ctx={ready,settings,set,tasks,notes:(data.note??[]) as any,cats:(data.category??[]) as any,dates:(data.date??[]) as any,shortcuts:(data.shortcut??[]) as any,bookmarks:(data.bookmark??[]) as any,wallfavs:(data.wallfav??[]) as any,
  accounts,gAccounts:useMemo(()=>accounts.filter(a=>a.provider==='google'),[accounts]),cals,reloadCals,msOk,settingsTab,goSettings:t=>{setSettingsTab(t);setPage('settings')},mails,sync,gOk,reload,reloadAccounts,reloadMail,toasts,toast,dismiss,run,page,go:setPage,palette,setPalette,editTask,setEditTask,newTaskText,openNewTask:t=>{setNTT(t??'');setEditTask('new')},openNote,setOpenNote,
  theme,setLook,bg,widgets,setWidgets:w=>set('widgets',w),notifs}
 return <C.Provider value={v}>{children}</C.Provider>
}
