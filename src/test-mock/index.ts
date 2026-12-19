// In-browser IPC mock for screenshots/tests. Only loaded when VITE_MOCK is set. All data is fictional.
import {mockIPC} from '@tauri-apps/api/mocks'
import {emit} from '@tauri-apps/api/event'
const now=new Date(),pad=(n:number)=>String(n).padStart(2,'0')
const ymd=(d:Date)=>`${d.getFullYear()}-${pad(d.getMonth()+1)}-${pad(d.getDate())}`
const at=(dd:number,h:number,m=0)=>{const d=new Date(now.getFullYear(),now.getMonth(),now.getDate()+dd,h,m);return d.toISOString()}
const ago=(min:number)=>new Date(Date.now()-min*6e4).toISOString()
let n=0;const id=()=>`id-${++n}-${Math.random().toString(16).slice(2,8)}`
const item=(kind:string,data:any)=>({id:id(),kind,data,updated_at:new Date().toISOString(),deleted_at:null})
const db:Record<string,any[]>={task:[],note:[],category:[],date:[],shortcut:[],bookmark:[],wallfav:[]}
const add=(k:string,d:any)=>{const i=item(k,d);db[k].push(i);return i}
;[['work','#3b82f6'],['home','#10b981'],['travel','#f59e0b']].forEach(([name,color])=>add('category',{name,color}))
add('task',{title:'Draft project outline',priority:'H',category:'work',due:ymd(now),hasTime:false,done:false})
add('task',{title:'Book train tickets',priority:'M',category:'travel',due:at(0,17,30),hasTime:true,done:false})
add('task',{title:'Send invoice',priority:'H',category:'work',due:ymd(new Date(now.getTime()-864e5)),hasTime:false,done:false})
add('task',{title:'Water the plants',priority:'L',category:'home',due:ymd(new Date(now.getTime()+864e5)),hasTime:false,done:false,recur:'weekly'})
add('task',{title:'Review notes',priority:'M',done:true,doneAt:ago(60)})
add('task',{title:'Plan next sprint',priority:'L',done:false})
add('note',{title:'Quick notes',body:'',checklist:[{text:'Check hotel booking',done:false},{text:'Update app store listing',done:false},{text:'Prepare Monday post',done:true},{text:'Buy cables',done:false}],tags:['todo'],pinned:true,color:'yellow'})
add('note',{title:'Ideas',body:'A short video series about slow travel.\nCollect b-roll from the coast trip.',checklist:[],tags:['video'],pinned:false,color:'blue'})
add('note',{title:'Packing',body:'',checklist:[{text:'Passport',done:true},{text:'Charger',done:false}],tags:['travel'],pinned:false,color:'green'})
add('date',{title:'Sam birthday',date:ymd(new Date(now.getFullYear(),now.getMonth(),now.getDate()+9)),yearly:true})
add('bookmark',{title:'Example docs',url:'https://example.com/docs'})
;[['Work','folder','work'],['Projects','code','work'],['Video','video','work'],['Photos','image','Personal'],['Travel','plane','Personal'],['Backup','cloud','Tools'],['Tools','wrench','Tools']].forEach(([name,icon,group],i)=>add('shortcut',{name,icon,group:group==='work'?'Work':group,target:'C:\\Sample\\'+name,order:i}))
let settings:Record<string,any>={userName:'Sam',theme:'dark',welcomed:!!new URLSearchParams(location.search).get('welcomed')||!new URLSearchParams(location.search).has('welcome'),city:{name:'Springfield, US',lat:39.8,lon:-89.6},clipboardOn:false}
const th=new URLSearchParams(location.search).get('theme');if(th)settings.theme=th
const accounts=[{id:'a1',email:'sam.sample@example.com',label:'Personal',color:'#ef4444',unread:8,status:'ok',lastSync:ago(2)},{id:'a2',email:'sam.work@example.org',label:'Work',color:'#3b82f6',unread:14,status:'ok',lastSync:ago(2)},{id:'a3',email:'sam.news@example.net',label:'Newsletter',color:'#f59e0b',unread:10,status:'reconnect',lastSync:ago(9000)}]
const M=(a:string,from:string,subject:string,snippet:string,min:number,unread=true)=>({id:id(),threadId:id(),accountId:a,from,subject,snippet,date:ago(min),unread,starred:false})
const mails=[M('a1','Northwind Tools <hello@example.com>','Release notes for version 2.4','New features are ready to try',40),M('a2','Lena Park <lena@example.org>','Planning meeting notes','Attached are the notes from today',95),M('a1','City Library <noreply@example.net>','Your books are due soon','Three items are due on Friday',160,false),M('a2','Ravi Kumar <ravi@example.org>','Design review feedback','Thanks for the quick turnaround on the mockups',240),M('a3','Weekly Digest <digest@example.net>','Top stories this week','Ten articles you may have missed',330),M('a2','Build Bot <ci@example.org>','Build #482 passed','All checks completed successfully',420,false)]
const evs=[{id:'e1',accountId:'a1',title:'Team stand-up',start:at(0,9,30),end:at(0,10),allDay:false},{id:'e2',accountId:'a2',title:'Review draft with Lena',start:at(0,15),end:at(0,16),allDay:false,location:'Room 2'},{id:'e3',accountId:'a1',title:'Gym',start:at(0,19),end:at(0,20),allDay:false},{id:'e4',accountId:'a2',title:'Prepare travel pack',start:at(1,10),end:at(1,11),allDay:false},{id:'e5',accountId:'a1',title:'Dentist',start:at(3,14),end:at(3,15),allDay:false},{id:'e6',accountId:'a2',title:'Conference',start:ymd(new Date(now.getTime()+5*864e5)),end:ymd(new Date(now.getTime()+7*864e5)),allDay:true}]
const BUILT=['sunset-lake','alpine-dawn'];void BUILT
export async function installMock(){
  mockIPC((cmd,a:any)=>{
    switch(cmd){
      case 'items_list':return db[a.kind]??[]
      case 'item_save':{const k=a.kind;if(a.id){const i=db[k].find(x=>x.id===a.id);if(i){i.data=a.data;i.updated_at=new Date().toISOString();return i}}return add(k,a.data)}
      case 'item_delete':for(const k in db)db[k]=db[k].filter(x=>x.id!==a.id);return
      case 'task_complete':{const i=db.task.find(x=>x.id===a.id);i.data.done=a.done;i.data.doneAt=a.done?new Date().toISOString():null;return i}
      case 'search':{const q=(a.q as string).toLowerCase();return [...db.task,...db.note].filter(i=>(i.data.title+i.data.body).toLowerCase().includes(q)).map(i=>({id:i.id,kind:i.kind,title:i.data.title,snippet:i.data.notes??i.data.body??''}))}
      case 'settings_get':return settings
      case 'setting_set':settings={...settings,[a.key]:a.value};return
      case 'accounts_list':return accounts
      case 'google_configured':return true
      case 'gmail_list':return a.accountId?mails.filter(m=>m.accountId===a.accountId):mails
      case 'gmail_search':return mails.filter(m=>(m.subject+m.from).toLowerCase().includes(a.q.toLowerCase()))
      case 'gmail_refresh':return [{accountId:'a3',error:'Google sign-in expired. Please reconnect.'}]
      case 'cal_list':return evs
      case 'cal_save':{const e={...a.event,id:a.event.id??id()};const i=evs.findIndex(x=>x.id===e.id);i>=0?evs[i]=e:evs.push(e);return e}
      case 'cal_delete':{const i=evs.findIndex(x=>x.id===a.id);if(i>=0)evs.splice(i,1);return}
      case 'sync_status':return {state:'synced',email:'sam.sample@example.com',lastSync:ago(1),pending:0}
      case 'pairing_code':return 'eyJ1IjoiaHR0cHM6Ly9leGFtcGxlLnN1cGFiYXNlLmNvIiwiayI6ImV4YW1wbGUifQ'
      case 'weather':return {temp:14,code:2,isDay:true,high:17,low:9}
      case 'city_search':return [{name:'Springfield',country:'US',lat:39.8,lon:-89.6},{name:'Springfield',country:'GB',lat:51.7,lon:0.5}]
      case 'recent_files':return [{name:'project-outline.docx',path:'C:\\Sample\\project-outline.docx',modified:ago(30)},{name:'budget.xlsx',path:'C:\\Sample\\budget.xlsx',modified:ago(300)}]
      case 'wp_search':return Array.from({length:8},(_,i)=>({provider:a.provider,url:`/wallpapers/x${i}.jpg`,thumb:`/wallpapers/x${i}.jpg`,title:`Sample ${a.category} ${i+1}`,author:'Sample Author',source:'https://example.com',license:'CC BY'}))
      case 'autostart_get':return false
      case 'clipboard_list':return []
      case 'drive_search':return [{accountId:'a1',name:'Sample document',url:'https://example.com',icon:'',modified:ago(100)}]
      case 'sync_status_':return
      default:return null
    }
  },{shouldMockEvents:true});void emit
}
