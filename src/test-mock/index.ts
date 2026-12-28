// In-browser IPC mock for screenshots/tests. Only loaded when VITE_MOCK is set. All data is fictional.
import {mockIPC} from '@tauri-apps/api/mocks'
import toolkitCat from '../../shared/toolkit-apps.json'
import {emit} from '@tauri-apps/api/event'
import {ymdOf,addYmd,fromWall,weekStart} from '../lib/tz'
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
let settings:Record<string,any>={userName:'Sam',theme:'dark',welcomed:!!new URLSearchParams(location.search).get('welcomed')||!new URLSearchParams(location.search).has('welcome'),calTz:'Europe/Dublin',city:{name:'Springfield, US',lat:39.8,lon:-89.6},clipboardOn:false,toolkitShown:!new URLSearchParams(location.search).has('toolkit'),tourHide:new URLSearchParams(location.search).has('notour'),...(new URLSearchParams(location.search).has('legal')?{}:{legalAccepted:{version:'2.2',at:'2026-12-25T08:00:00Z',region:'eu',lang:'en',adult:true,privacy:true,updates:false}}),routines:[{id:'r1',name:'Start work',steps:[{kind:'app',target:'startapp:outlook',label:'Outlook'},{kind:'app',target:'startapp:teams',label:'Microsoft Teams'},{kind:'site',target:'https://github.com',label:'github.com'},{kind:'focus',target:'25',label:'Focus timer'}]}]}
const th=new URLSearchParams(location.search).get('theme');if(th)settings.theme=th
const accounts:any[]=[{id:'a1',provider:'google',email:'sam.sample@example.com',label:'Personal',color:'#ef4444',unread:8,status:'ok',lastSync:ago(2),calStatus:'ok',calLastSync:ago(2)},{id:'a2',provider:'google',email:'sam.work@example.org',label:'Project',color:'#10b981',unread:14,status:'ok',lastSync:ago(2),calStatus:'ok',calLastSync:ago(4)},{id:'a3',provider:'microsoft',email:'sam@contoso-example.com',label:'Work (M365)',color:'#3b82f6',unread:0,status:'ok',calStatus:'ok',calLastSync:ago(1)},{id:'a4',provider:'ics',email:'iCloud family link',label:'Family (iCloud)',color:'#f59e0b',unread:0,status:'ok',calStatus:'ok',calLastSync:ago(35)},{id:'a5',provider:'microsoft',email:'sam@fabrikam-example.net',label:'Client B',color:'#8b5cf6',unread:0,status:'ok',calStatus:'consent',calLastSync:null}]
const cals:any[]=[{accountId:'a1',id:'c1',provider:'google',name:'Sam (primary)',editable:true,visible:true,primary:true},{accountId:'a1',id:'c1b',provider:'google',name:'Holidays',editable:false,visible:true,primary:false},{accountId:'a2',id:'c2',provider:'google',name:'Project Atlas',editable:true,visible:true,primary:true},{accountId:'a3',id:'c3',provider:'microsoft',name:'Calendar',editable:true,visible:true,primary:true},{accountId:'a4',id:'c4',provider:'ics',name:'Family',editable:false,visible:true,primary:true},{accountId:'a5',id:'c5',provider:'microsoft',name:'Calendar',editable:true,visible:false,primary:true}].map(c=>({...c,color:accounts.find(a=>a.id===c.accountId).color}))
const M=(a:string,from:string,subject:string,snippet:string,min:number,unread=true)=>({id:id(),threadId:id(),accountId:a,from,subject,snippet,date:ago(min),unread,starred:false})
const mails=[M('a1','Northwind Tools <hello@example.com>','Release notes for version 2.4','New features are ready to try',40),M('a2','Lena Park <lena@example.org>','Planning meeting notes','Attached are the notes from today',95),M('a1','City Library <noreply@example.net>','Your books are due soon','Three items are due on Friday',160,false),M('a2','Ravi Kumar <ravi@example.org>','Design review feedback','Thanks for the quick turnaround on the mockups',240),M('a1','Weekly Digest <digest@example.net>','Top stories this week','Ten articles you may have missed',330),M('a2','Build Bot <ci@example.org>','Build #482 passed','All checks completed successfully',420,false)]
const TZ='Europe/Dublin',td=ymdOf(Date.now(),TZ),mon=weekStart(td)
const hmS=(h:number,m:number)=>`${pad(h)}:${pad(m)}`
const W=(dd:number,h:number,m=0)=>fromWall(addYmd(mon,dd),hmS(h,m),TZ).toISOString()
const T=(dd:number,h:number,m=0)=>fromWall(addYmd(td,dd),hmS(h,m),TZ).toISOString()
const E=(o:any)=>({categories:[],editable:true,recurring:false,also:[],tz:TZ,calendarId:o.accountId==='a1'?'c1':o.accountId==='a2'?'c2':o.accountId==='a3'?'c3':o.accountId==='a4'?'c4':'c5',provider:accounts.find(a=>a.id===o.accountId).provider,...o})
const TEAMS='https://teams.microsoft.com/l/meetup-join/example'
const soon=new Date(Date.now()+5*6e4),soonEnd=new Date(Date.now()+35*6e4)
const evs:any[]=[
 E({id:'e1',accountId:'a3',title:'Team stand-up',start:W(0,9,30),end:W(0,9,45),recurring:true,recur:'weekdays',joinUrl:TEAMS,joinKind:'teams',categories:['Meetings'],organizer:'Lena Park',also:[{accountId:'a1',calendarId:'c1'}]}),
 E({id:'e1b',accountId:'a3',title:'Team stand-up',start:W(1,9,30),end:W(1,9,45),recurring:true,recur:'weekdays',joinUrl:TEAMS,joinKind:'teams',categories:['Meetings']}),
 E({id:'e1c',accountId:'a3',title:'Team stand-up',start:W(2,9,30),end:W(2,9,45),recurring:true,recur:'weekdays',joinUrl:TEAMS,joinKind:'teams',categories:['Meetings']}),
 E({id:'e1d',accountId:'a3',title:'Team stand-up',start:W(3,9,30),end:W(3,9,45),recurring:true,recur:'weekdays',joinUrl:TEAMS,joinKind:'teams',categories:['Meetings']}),
 E({id:'e1e',accountId:'a3',title:'Team stand-up',start:W(4,9,30),end:W(4,9,45),recurring:true,recur:'weekdays',joinUrl:TEAMS,joinKind:'teams',categories:['Meetings']}),
 E({id:'e2',accountId:'a3',title:'Quarterly planning',start:W(1,10),end:W(1,11,30),joinUrl:TEAMS,joinKind:'teams',categories:['Meetings','Planning'],organizer:'Ravi Kumar',location:'Microsoft Teams Meeting',notes:'<p>Agenda:</p><p>1. Roadmap</p><p>2. Budget</p>',status:'tentative',editable:false,readOnlyReason:'You are not the organiser of this meeting'}),
 E({id:'e3',accountId:'a2',title:'Design review',start:W(1,10,30),end:W(1,11,15),joinUrl:'https://meet.google.com/abc-defg-hij',joinKind:'meet',categories:['Project'],location:'Room 2'}),
 E({id:'e4',accountId:'a1',title:'Dentist',start:W(1,10,45),end:W(1,11,45),location:'High Street Dental'}),
 E({id:'e5',accountId:'a2',title:'Write launch post',start:W(2,13),end:W(2,15),categories:['Project'],reminderMins:30}),
 E({id:'e6',accountId:'a4',title:'School concert',start:W(2,18),end:W(2,19,30),editable:false,readOnlyReason:'Calendar links are read-only',location:'Town hall'}),
 E({id:'e7',accountId:'a1',title:'Gym',start:W(3,18),end:W(3,19),recurring:true,recur:'weekly',categories:['Personal']}),
 E({id:'e8',accountId:'a3',title:'Customer call (declined)',start:W(3,14),end:W(3,15),joinUrl:'https://zoom.us/j/1234567890',joinKind:'zoom',status:'declined',categories:['Meetings']}),
 E({id:'e9',accountId:'a1',title:'Conference',start:addYmd(mon,4),end:addYmd(mon,6),allDay:true,categories:['Travel']}),
 E({id:'e10',accountId:'a4',title:'Sam birthday',start:addYmd(mon,5),end:addYmd(mon,6),allDay:true,editable:false,readOnlyReason:'Calendar links are read-only'}),
 E({id:'e11',accountId:'a2',title:'Weekend hike',start:W(5,10),end:W(5,14),categories:['Personal']}),
 E({id:'e12',accountId:'a1',title:'Review notes with Sam',start:T(0,15),end:T(0,16),location:'Cafe',categories:['Project']}),
 E({id:'e13',accountId:'a3',title:'1:1 with Lena',start:soon.toISOString(),end:soonEnd.toISOString(),joinUrl:TEAMS,joinKind:'teams',categories:['Meetings'],organizer:'Lena Park'}),
 E({id:'e14',accountId:'a2',title:'Prepare travel pack',start:T(1,10),end:T(1,11),categories:['Project']}),
 E({id:'e15',accountId:'a4',title:'Parents evening',start:T(1,17),end:T(1,18),editable:false,readOnlyReason:'Calendar links are read-only'}),
 E({id:'e16',accountId:'a3',title:'Sprint demo',start:W(8,11),end:W(8,12),joinUrl:TEAMS,joinKind:'teams',categories:['Meetings']}),
 E({id:'e17',accountId:'a1',title:'Hair appointment',start:W(10,12),end:W(10,13)}),
 E({id:'e18',accountId:'a2',title:'Release day',start:W(-4,10),end:W(-4,11),categories:['Project']}),
 E({id:'e19',accountId:'a1',title:'Book club',start:W(-2,19),end:W(-2,21),recurring:true,recur:'monthly'}),
 E({id:'e20',accountId:'a4',title:'Bank holiday',start:addYmd(mon,17),end:addYmd(mon,18),allDay:true,editable:false,readOnlyReason:'Calendar links are read-only'})]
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
      case 'org_plan_tidy':return {id:'p1',moves:[{from:'C:\\Sample\\Downloads\\invoice.pdf',to:'C:\\Sample\\Downloads\\Documents\\invoice.pdf'},{from:'C:\\Sample\\Downloads\\beach.png',to:'C:\\Sample\\Downloads\\Images\\beach.png'}],skipped:1}
      case 'org_plan_rename':return {id:'p2',moves:[],skipped:0}
      case 'org_apply':return a.id==='p1'?{done:2,failed:[]}:{done:0,failed:['x']}
      case 'org_undo':return {done:2,failed:[]}
      case 'org_has_ffmpeg':return false
      case 'org_convert':return {done:(a.paths??[]).map((p:string)=>({from:p,to:p.replace(/[^\\]+$/,'Converted\\beach.'+a.to),before:2400000,after:310000})),failed:[]}
      case 'org_pc_check':return [{ok:false,title:'Office Printer is offline',fix:'Check it is switched on and on the same Wi-Fi or cable.'},{ok:true,title:'Drive C: has 120 GB free of 476 GB',fix:''}]
      case 'join_open':(window as any).__joined=a.url;return null
      case 'plugin:dialog|open':return a?.options?.directory?'C:\\Sample\\Downloads':a?.options?.multiple?['C:\\Sample\\beach.png']:'C:\\Sample\\bill.pdf'
      case 'attach_read':return {path:a.path,name:'bill.pdf',size:900,kind:'document',text:'BrightPower Energy\nInvoice 5521\nSubtotal €70.00\nTotal due €84.30\nDue date 14/02/2030'}
      case 'google_services':return {chosen:['calendar','tasks'],granted:{a1:['calendar','tasks','gmail']},builtin:true}
      case 'google_configured':return true
      case 'gmail_list':return a.accountId?mails.filter(m=>m.accountId===a.accountId):mails
      case 'gmail_search':return mails.filter(m=>(m.subject+m.from).toLowerCase().includes(a.q.toLowerCase()))
      case 'gmail_refresh':return []
      case 'cal_list':return evs.filter(e=>cals.find(c=>c.accountId===e.accountId&&c.id===e.calendarId)?.visible!==false)
      case 'calendars_list':return cals
      case 'calendar_set':{const c=cals.find(x=>x.accountId===a.accountId&&x.id===a.id);if(c)Object.assign(c,a.patch);return}
      case 'cal_refresh':return
      case 'ms_configured':return true
      case 'cal_save':{const e={...a.event,id:a.event.id??id()};const i=evs.findIndex(x=>x.id===e.id);i>=0?evs[i]=e:evs.push(e);return e}
      case 'cal_delete':{const i=evs.findIndex(x=>x.id===a.id);if(i>=0)evs.splice(i,1);return}
      case 'sync_status':return {state:'synced',email:'sam.sample@example.com',lastSync:ago(1),pending:0}
      case 'pairing_code':return 'eyJ1IjoiaHR0cHM6Ly9leGFtcGxlLnN1cGFiYXNlLmNvIiwiayI6ImV4YW1wbGUifQ'
      case 'site_check':return String(a.url).includes('old')?{status:404,ms:90}:{status:200,ms:140}
      case 'weather':return {temp:14,code:2,isDay:true,high:17,low:9}
      case 'city_search':return [{name:'Springfield',country:'US',lat:39.8,lon:-89.6},{name:'Springfield',country:'GB',lat:51.7,lon:0.5}]
      case 'recent_files':return [{name:'project-outline.docx',path:'C:\\Sample\\project-outline.docx',modified:ago(30)},{name:'budget.xlsx',path:'C:\\Sample\\budget.xlsx',modified:ago(300)}]
      case 'wp_search':return Array.from({length:8},(_,i)=>({provider:a.provider,url:`${import.meta.env.BASE_URL}wallpapers/x${i}.jpg`,thumb:`${import.meta.env.BASE_URL}wallpapers/x${i}.jpg`,title:`Sample ${a.category} ${i+1}`,author:'Sample Author',source:'https://example.com',license:'CC BY'}))
      case 'autostart_get':return false
      case 'clipboard_list':return []
      case 'drive_search':return [{accountId:'a1',name:'Sample document',url:'https://example.com',icon:'',modified:ago(100)}]
      case 'voice_mic_status':return {available:true,name:'Sample Microphone',errorKind:null,message:'Microphone is ready.'}
      case 'voice_models_list':return [
        {id:'tiny_en',name:'Tiny (English, fastest)',filename:'ggml-tiny.en.bin',sizeBytes:77704715,sizeLabel:'78 MB',sha256:'921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f',recommended:true,description:'Fastest on laptop CPUs (~0.7s). Best for quick commands.',downloaded:true,verified:true,active:(settings.voiceModel??'tiny_en')==='tiny_en'},
        {id:'base',name:'Base (multilingual)',filename:'ggml-base.bin',sizeBytes:147951465,sizeLabel:'148 MB',sha256:'60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe',recommended:false,description:'Balanced speed and multilingual accuracy.',downloaded:true,verified:true,active:settings.voiceModel==='base'},
        {id:'small',name:'Small (multilingual, slow on CPU)',filename:'ggml-small.bin',sizeBytes:487601967,sizeLabel:'488 MB',sha256:'1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b',recommended:false,description:'Higher accuracy for accents, slower on laptop CPUs.',downloaded:true,verified:true,active:settings.voiceModel==='small'}
      ]
      case 'voice_check_prompts':return [
        {prompt:'Open my tasks',expectedIntent:'LIST_TASKS'},
        {prompt:'Show overdue tasks',expectedIntent:'SHOW_OVERDUE_TASKS'},
        {prompt:'Show my calendar',expectedIntent:'SHOW_CALENDAR'},
        {prompt:'Open my notes',expectedIntent:'OPEN_NOTES'},
        {prompt:'Create a task to buy milk tomorrow',expectedIntent:'CREATE_TASK'},
        {prompt:'Remind me to call home at 5 pm',expectedIntent:'CREATE_REMINDER'},
        {prompt:'Find the task about the project outline',expectedIntent:'SEARCH_TASK'},
        {prompt:'Mark send invoice as complete',expectedIntent:'COMPLETE_TASK'},
        {prompt:'Create a note about packing list',expectedIntent:'CREATE_NOTE'},
        {prompt:'Cancel that',expectedIntent:'CANCEL_ACTION'}
      ]
      case 'voice_resolve_text':{
        const t=(a.text??'').toLowerCase()
        if(t.includes('weather')||t.includes('news'))return {kind:'ai_turn',intent:'AI_CHAT',intentLabel:'Assistant',transcript:a.text,message:'Dublin is 6 °C and cloudy, with light rain likely after 4 pm and a low of 3 °C tonight. Tomorrow looks drier and brighter, around 8 °C.\n\n— AI (Beta) · Groq web search · openai/gpt-oss-20b',spoken:'',confirm:false,payload:{reply:'',steps:[],openTargets:[],provider:'groq',model:'openai/gpt-oss-20b'},candidates:[{id:'s0',kind:'web',title:'Met Éireann – Dublin forecast',subtitle:'https://www.met.ie',target:'https://www.met.ie',score:1}]}
        if(t.includes('gmail')||t.includes('mail')||t.includes('inbox'))return {kind:'open_mail',intent:'OPEN_MAIL',intentLabel:'Open Mail',transcript:a.text,message:'Opening Gmail.',spoken:'Opening Gmail.',confirm:false,payload:{},candidates:[]}
        if(t.includes('overdue'))return {kind:'show_overdue',intent:'SHOW_OVERDUE_TASKS',intentLabel:'Show overdue tasks',transcript:a.text,message:'You have 1 overdue task.',spoken:'You have 1 overdue task.',confirm:false,payload:{filter:'overdue'},candidates:[]}
        if(t.includes('create')&&t.includes('task'))return {kind:'create_task',intent:'CREATE_TASK',intentLabel:'Create task',transcript:a.text,message:`Create task "${a.text}"?`,spoken:'Confirm to create task.',confirm:true,payload:{title:a.text,priority:'M',done:false},candidates:[]}
        if(t.includes('calendar'))return {kind:'show_calendar',intent:'SHOW_CALENDAR',intentLabel:'Show calendar',transcript:a.text,message:'Opening your calendar.',spoken:'Opening your calendar.',confirm:false,payload:{},candidates:[]}
        if(t.includes('note'))return {kind:'open_notes',intent:'OPEN_NOTES',intentLabel:'Open notes',transcript:a.text,message:'Opening your notes.',spoken:'Opening your notes.',confirm:false,payload:{},candidates:[]}
        return {kind:'list_tasks',intent:'LIST_TASKS',intentLabel:'List tasks',transcript:a.text,message:'Opening your tasks.',spoken:'Opening your tasks.',confirm:false,payload:{},candidates:[]}
      }
      case 'voice_execute_confirmed':{
        if(a.actionKind==='create_task'||a.actionKind==='create_reminder'){const it=add('task',a.payload);return {ok:true,message:`Task "${it.data.title}" created.`,spoken:'Task created.',undo:{kind:'delete_item',id:it.id},item:it}}
        return {ok:true,message:'Done.',spoken:'Done.',undo:null,item:null}
      }
      case 'voice_start':return
      case 'voice_stop_and_resolve':return {cancelled:false,transcript:'Show overdue tasks',action:{kind:'show_overdue',intent:'SHOW_OVERDUE_TASKS',intentLabel:'Show overdue tasks',transcript:'Show overdue tasks',message:'You have 1 overdue task.',spoken:'You have 1 overdue task.',confirm:false,payload:{filter:'overdue'},candidates:[]}}
      case 'voice_stop_for_check':return (a.modelIds??['base']).map((m:string)=>({modelId:m,prompt:'Sample command',expectedIntent:'LIST_TASKS',transcript:'Sample command',detectedIntent:'LIST_TASKS',understood:true}))
      case 'voice_cancel':return
      case 'voice_speak':return
      case 'voice_undo':return 'Undone.'
      case 'voice_shortcut_set':settings={...settings,voiceShortcut:a.shortcut};return
      case 'creator_status':return [{id:'vistora',name:'Vistora',exe:'Vistora.exe',path:'C:\\Users\\Sam\\AppData\\Local\\Programs\\Vistora\\Vistora.exe'},{id:'vault_studio',name:'Vault Studio',exe:'VaultStudio.exe',path:null},{id:'clipforge',name:'ClipForge',exe:'ClipForge.exe',path:'C:\\Tools\\ClipForge\\ClipForge.exe'},{id:'assetvista',name:'AssetVista Pro',exe:'AssetVista.exe',path:null}]
      case 'creator_launch':return {app:'ClipForge',out:null}
      case 'creator_progress':return null
      case 'creator_set_path':return null
      case 'mcp_info':return {exe:'C:\\Users\\Sam\\AppData\\Local\\MyDesktop Ultra\\my-workdesk.exe',snippet:'{ }',claudeFound:true,connected:false,configPath:''}
      case 'mcp_connect_claude':return null
      case 'toolkit_catalog':return toolkitCat
      case 'toolkit_detect':return {wingetAvailable:true,installedIds:['vlc'],msOfficeDetected:false}
      case 'toolkit_ai_configured':return {groq:false,openrouter:false}
      case 'windows_list':return [{hwnd:101,title:'Inbox - Outlook',exe:'OUTLOOK.EXE'},{hwnd:102,title:'Microsoft Teams',exe:'ms-teams.exe'},{hwnd:103,title:'Q4 Budget.xlsx - Excel',exe:'EXCEL.EXE'},{hwnd:104,title:'Spotify',exe:'Spotify.exe'}]
      case 'start_apps_list':return [['Outlook','outlook'],['Microsoft Teams','teams'],['Excel','excel'],['Word','word'],['Spotify','spotify'],['WhatsApp','whatsapp']]
      case 'windows_arrange':return {done:(a.placements??[]).length,too_big:[]}
      case 'app_fill':return null
      case 'legal_open':return null
      case 'screen_look':return {title:'Install failed - Windows Installer',app:'msiexec.exe',png:'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',text:'Error 1603: A fatal error occurred during installation.',blocked:false,controls:[{name:'Retry',kind:'button',x:10,y:10,w:80,h:30},{name:'Cancel',kind:'button',x:100,y:10,w:80,h:30}]}
      case 'ai_status':{const ed=(import.meta as any).env.VITE_EDITION||'tester';return {enabled:!!settings.aiEnabled,consent:!!settings.aiConsent,order:ed==='public'?['ollama']:['groq','openrouter','ollama'],keys:{groq:false,openrouter:false},models:{groq:'',openrouter:'',ollama:''},edition:ed}}
      case 'edition_info':return {edition:(import.meta as any).env.VITE_EDITION||'tester',consentVersion:'2026-12-27'}
      case 'tester_consent_email':if(!String(a?.name??'').trim())throw {msg:'Type your full name first.'};(window as any).__consentMail=a.name;return null
      case 'ask_own_ai':(window as any).__ownAi={target:a.target,text:a.text};return null
      case 'screen_point':return {found:true,say:'Click Retry',name:'Retry'}
      case 'screen_ask':return {text:'**Fix:** Error 1603 means the installer could not finish. 1. Restart the PC. 2. Run the installer again as administrator.',provider:'groq',model:'mock',ms:5,truncated:false}
      case 'quick_ask':case 'quick_hide':case 'quickbar_set':return null
      case 'auto_backups_list':return [['C:\\Users\\Sam\\AppData\\Roaming\\com.workdesk.desktop\\backups\\auto-20261225-081500-before-2.3.2-from-2.3.1.sqlite','auto-20261225-081500-before-2.3.2-from-2.3.1.sqlite']]
      case 'debug_info':return '{"app":"2.3.2"}'
      case 'app_quit':return null
      case 'clip_text_get':return 'Our Q4 numbers are up 12% thanks to the new phone app. We will hire two engineers in January.'
      case 'email_draft':return false
      case 'agent_usage':return {ready:true,today:4,limit:100,remaining:96,model:'openai/gpt-oss-20b'}
      case 'voice_ai_status':return {enabled:!!settings.voiceAiEnabled,running:false,ready:true,assets:[{id:'llama_runtime',name:'llama.cpp CPU runtime (Windows)',sizeLabel:'27.7 MB',sizeBytes:27739870,sha256:'',license:'MIT',installed:true},{id:'phi4_mini',name:'Phi-4-mini Instruct (Q4_K_M)',sizeLabel:'2.49 GB',sizeBytes:2491874688,sha256:'',license:'MIT',installed:true}]}
      case 'voice_wake_status':return {enabled:!!settings.voiceAlwaysListen,listening:!!settings.voiceAlwaysListen,enrolled:true,sapiAvailable:true,engine:'windows_sapi',sampleCount:0,wakePhrase:settings.voiceWakePhrase??'Hey Hub',error:null}
      case 'voice_wake_set_enabled':settings={...settings,voiceAlwaysListen:a.on};return {enabled:a.on,listening:a.on,enrolled:true,sapiAvailable:true,engine:'windows_sapi',sampleCount:0,wakePhrase:settings.voiceWakePhrase??'Hey Hub',error:null}
      case 'sync_status_':return
      default:return null
    }
  },{shouldMockEvents:true});void emit
}
