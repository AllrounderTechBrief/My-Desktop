import {api,errMsg,type CalEvent,type ImportantDate,type Item,type Note,type Settings,type Task,type Account,type Finding} from './api'
import {addDays,dueDate,fmtDay,fromYmd,hhmm,isOverdue,sod,ymd} from './util'
import {joinNow} from './calx'

/** Bills, renewals and birthdays are "Important dates" with a category, so existing dates, sync and backup keep working. */
export type Cat='bill'|'renewal'|'birthday'
export const repeatOf=(d:ImportantDate)=>d.repeat??(d.yearly?'yearly':'none')
export function nextDate(d:ImportantDate,now=new Date()):Date|null{
  const t=sod(now),b=fromYmd(d.date.slice(0,10));if(b>=t)return b
  const on=(y:number,m:number)=>new Date(y,m,Math.min(b.getDate(),new Date(y,m+1,0).getDate())),r=repeatOf(d)
  if(r==='yearly'){const x=on(t.getFullYear(),b.getMonth());return x>=t?x:on(t.getFullYear()+1,b.getMonth())}
  if(r==='monthly'){const x=on(t.getFullYear(),t.getMonth());return x>=t?x:on(t.getFullYear(),t.getMonth()+1)}
  return null}
export const daysTo=(d:Date,now=new Date())=>Math.round((+sod(d)-+sod(now))/864e5)
export const upcoming=(dates:Item<ImportantDate>[],cats:Cat[],within:number,now=new Date())=>dates.filter(i=>cats.includes(i.data.category as Cat)).map(i=>({i,d:nextDate(i.data,now)})).filter((x):x is {i:Item<ImportantDate>;d:Date}=>!!x.d&&daysTo(x.d,now)<=within).sort((a,b)=>+a.d-+b.d)
export const CUR:Record<string,string>={EUR:'€',GBP:'£',USD:'$',INR:'₹'}
export const money=(n?:number|null,c?:string)=>n==null?'':`${CUR[c??'']??''}${n.toLocaleString(undefined,{minimumFractionDigits:2,maximumFractionDigits:2})}`
/** Monthly cost of everything that repeats, per currency. Never mixes currencies. */
export function monthly(dates:Item<ImportantDate>[]){const o:Record<string,number>={};for(const {data:d} of dates){const r=repeatOf(d);if(d.amount==null||r==='none'||!d.category)continue;const c=d.currency??'EUR';o[c]=(o[c]??0)+(r==='monthly'?d.amount:d.amount/12)}return o}

const M=['jan','feb','mar','apr','may','jun','jul','aug','sep','oct','nov','dec']
const DATE=/(\d{4})-(\d{2})-(\d{2})|(\d{1,2})[/.-](\d{1,2})[/.-](\d{4}|\d{2})\b|(\d{1,2})(?:st|nd|rd|th)?\s+(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?,?\s+(\d{4})|(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?\s+(\d{1,2})(?:st|nd|rd|th)?,?\s+(\d{4})/i
function readDate(s:string):string|null{const m=s.match(DATE);if(!m)return null
  const [y,mo,d]=m[1]?[+m[1],+m[2],+m[3]]:m[4]?[+m[6]<100?2000+ +m[6]:+m[6],+m[5],+m[4]]:m[7]?[+m[9],M.indexOf(m[8].toLowerCase())+1,+m[7]]:[+m[12],M.indexOf(m[10].toLowerCase())+1,+m[11]]
  const x=new Date(y,mo-1,d);return x.getFullYear()===y&&x.getMonth()===mo-1&&x.getDate()===d?ymd(x):null}
const AMT=/(€|£|\$|₹|rs\.?|inr|eur|gbp|usd)?\s*(\d{1,3}(?:[,\s]\d{2,3})*(?:\.\d{2})|\d+\.\d{2}|\d+)(?!\s*%)\s*(€|£|eur|gbp|usd|inr)?/i
const CODE:Record<string,string>={'€':'EUR',eur:'EUR','£':'GBP',gbp:'GBP',$:'USD',usd:'USD','₹':'INR',rs:'INR','rs.':'INR',inr:'INR'}
/** Finds the name, total and due date in the text of a bill. Plain rules on this PC, no AI. The user checks it before saving. */
export function billFromText(text:string){
  const lines=text.split(/\r?\n/).map(l=>l.trim()).filter(Boolean)
  let amount:number|null=null,currency:string|null=null,date:string|null=null
  for(const re of [/amount due|total due|balance due|amount payable|net payable|to pay/i,/grand total|total amount|\btotal\b/i]){
    for(let i=0;i<lines.length&&amount==null;i++){if(!re.test(lines[i])||/sub\s*-?total/i.test(lines[i]))continue
      const after=lines[i].slice(lines[i].search(re)).replace(re,'').replace(new RegExp(DATE.source,'gi'),' ')
      for(const s of [after,(lines[i+1]??'').replace(new RegExp(DATE.source,'gi'),' ')]){const m=s.match(AMT);if(m){amount=+m[2].replace(/[,\s]/g,'');currency=CODE[(m[1]||m[3]||'').toLowerCase()]??null;break}}}
    if(amount!=null)break}
  if(!currency){const m=text.match(/€|£|₹|\bINR\b|\bEUR\b|\bGBP\b|\bUSD\b|\$/i);currency=m?CODE[m[0].toLowerCase()]:null}
  for(const re of [/due date|payment due|pay by|due by|due on|\bdue\b/i,/renew|expir/i]){for(let i=0;i<lines.length&&!date;i++)if(re.test(lines[i]))date=readDate(lines[i].slice(lines[i].search(re)))??readDate(lines[i+1]??'')
    if(date)break}
  const title=(lines.find(l=>/[a-z]{3}/i.test(l)&&!/invoice|bill to|receipt|date|page|statement/i.test(l))??'').slice(0,60)
  return {title,amount,currency,date}}

/** Tidies copied text: odd spaces, hard line breaks inside paragraphs, tracking parts of links. */
export const cleanText=(s:string)=>s.replace(/\r/g,'').replace(/[\u00a0\u2007\u202f]/g,' ').replace(/[\u200b-\u200d\ufeff]/g,'').replace(/[?&](?:utm_[a-z]+|fbclid|gclid)=[^&\s]*/gi,'').replace(/[ \t]+/g,' ').replace(/ *\n */g,'\n').replace(/([^\n.!?:])\n(?=[a-z])/g,'$1 ').replace(/\n{3,}/g,'\n\n').trim()
export const isTable=(s:string)=>{const l=s.trim().split(/\r?\n/);return l.length>1&&l.every(x=>x.includes('\t'))}
export const toCsv=(s:string)=>s.trim().split(/\r?\n/).map(r=>r.split('\t').map(c=>/[",\n]/.test(c)?`"${c.replace(/"/g,'""')}"`:c).join(',')).join('\n')
export const followUp=(s:string)=>{const l=s.split(/\r?\n/).map(x=>x.trim()).filter(Boolean),sub=l.find(x=>/^subject:/i.test(x))?.replace(/^subject:\s*/i,'');return `Follow up: ${(sub||l[0]||'copied text').slice(0,80)}`}

export async function events(from:Date,to:Date){return (await api.cal(from.toISOString(),to.toISOString())).sort((a,b)=>+new Date(a.start)-+new Date(b.start))}
const onDay=(e:CalEvent,d:Date)=>{const s=e.allDay?fromYmd(e.start.slice(0,10)):new Date(e.start),en=e.allDay?fromYmd(e.end.slice(0,10)):new Date(e.end);return s<addDays(d,1)&&en>d}
const evLine=(e:CalEvent)=>e.allDay?`${e.title} (all day)`:`${hhmm(new Date(e.start))} ${e.title}`
export interface Ctx{tasks:Item<Task>[];dates:Item<ImportantDate>[];notes:Item<Note>[];accounts:Account[];settings:Settings}
export interface Section{title:string;lines:string[]}
export async function dayReport(c:Ctx,mode:'morning'|'evening'|'tomorrow',now=new Date()):Promise<Section[]>{
  const t0=sod(now),day=mode==='morning'?t0:addDays(t0,1),out:Section[]=[]
  let ev:CalEvent[]=[],evErr='';try{ev=await events(t0,addDays(t0,3))}catch(e){evErr=errMsg(e)}
  const open=c.tasks.filter(t=>!t.data.done),due=(d:Date)=>open.filter(t=>{const x=dueDate(t.data);return !!x&&ymd(x)===ymd(d)}).map(t=>(t.data.hasTime?hhmm(dueDate(t.data)!)+' ':'')+t.data.title)
  if(mode==='evening')out.push({title:'Done today',lines:c.tasks.filter(t=>t.data.done&&t.data.doneAt&&new Date(t.data.doneAt)>=t0).map(t=>t.data.title)})
  if(mode==='morning'&&c.settings.city){try{const w=await api.weather(c.settings.city.lat,c.settings.city.lon);out.push({title:'Weather (MET Norway)',lines:[`${c.settings.city.name}: ${Math.round(w.temp)}°C now, high ${Math.round(w.high)}°C, low ${Math.round(w.low)}°C`]})}catch{}}
  out.push({title:mode==='morning'?"Today's meetings":"Tomorrow's meetings",lines:evErr?[`Calendar could not be read: ${evErr}`]:ev.filter(e=>onDay(e,day)).map(evLine)})
  if(mode!=='tomorrow')out.push({title:'Overdue',lines:open.filter(t=>isOverdue(t.data,now)).map(t=>t.data.title)})
  if(mode==='evening')out.push({title:'Still open today',lines:open.filter(t=>{const x=dueDate(t.data);return !!x&&ymd(x)===ymd(t0)&&!isOverdue(t.data,now)}).map(t=>t.data.title)})
  out.push({title:mode==='morning'?'Due today':"Tomorrow's priorities",lines:due(day)})
  if(mode==='morning'){const n=c.accounts.reduce((a,x)=>a+(x.unread||0),0);if(c.accounts.some(a=>a.provider==='google'))out.push({title:'Mail',lines:[`${n} unread email${n===1?'':'s'}`]})}
  const near=upcoming(c.dates,['bill','renewal','birthday'],mode==='tomorrow'?1:7,now).filter(x=>mode!=='tomorrow'||daysTo(x.d,now)===1)
  out.push({title:mode==='tomorrow'?'Bills and dates tomorrow':'Bills and dates in 7 days',lines:near.map(dateLine)})
  return out}
export const dateLine=({i,d}:{i:Item<ImportantDate>;d:Date})=>`${i.data.title}${i.data.amount!=null?' '+money(i.data.amount,i.data.currency):''} · ${daysTo(d)===0?'today':daysTo(d)===1?'tomorrow':fmtDay(d)}`
export const reportText=(s:Section[])=>s.map(x=>`${x.title}\n${x.lines.length?x.lines.map(l=>`• ${l}`).join('\n'):'• Nothing'}`).join('\n\n')
export const checkText=(f:Finding[])=>{const bad=f.filter(x=>!x.ok);return bad.length?bad.map(x=>`• ${x.title}${x.fix?`\n   ${x.fix}`:''}`).join('\n'):'No problem found in printing, disk space, memory, network or restarts.'}

export async function addToList(notes:Item<Note>[],name:string,items:string[]){
  const f=notes.find(n=>n.data.title.trim().toLowerCase()===name.toLowerCase()),have=(f?.data.checklist??[]).filter(x=>!x.done).map(x=>x.text.toLowerCase())
  const add=items.map(x=>x.trim()).filter(x=>x&&!have.includes(x.toLowerCase())).map(text=>({text:text[0].toUpperCase()+text.slice(1),done:false}))
  if(add.length)await api.save('note',f?{...f.data,checklist:[...(f.data.checklist??[]),...add]}:{title:name,body:'',checklist:add,tags:['list'],pinned:false,color:'green'},f?.id)
  return add.length}
export interface LocalAnswer{text:string;join?:CalEvent;tab?:string;changed?:'note'}
const WORD:Record<string,number>={two:2,three:3,five:5,seven:7,ten:10,fourteen:14,thirty:30}
/** Everyday questions answered on this PC. Returns null when the normal Assistant should handle the text. */
export async function localAnswer(raw:string,c:Ctx,now=new Date()):Promise<LocalAnswer|null>{
  const s=raw.toLowerCase().replace(/[?!.]+$/,'').replace(/^(please|hey|can you|could you)\s+/,'').trim()
  if(/^(join|open|start) (my |the )?(next |current )?(meeting|call|(zoom|teams|google meet|meet)( meeting| call)?)$/.test(s)&&!/^open (zoom|teams|meet|google meet)$/.test(s)){
    const l=(await events(sod(now),addDays(sod(now),2))).filter(e=>!e.allDay&&+new Date(e.end)>+now),k=/zoom/.test(s)?'zoom':/teams/.test(s)?'teams':/meet( meeting| call)?$/.test(s)&&/google|join meet|open meet /.test(s)?'meet':null
    const w=l.filter(e=>e.joinUrl&&(!k||e.joinKind===k)),live=w.filter(e=>joinNow(e,+now))
    if(live.length>1)return {text:`You have ${live.length} meetings now. Choose one in the Calendar:\n${live.map(e=>'• '+evLine(e)).join('\n')}`}
    if(live[0]){await api.joinOpen(live[0].joinUrl!);return {text:`Opening "${live[0].title}".`}}
    if(w[0])return {text:`Your next meeting with a link is "${w[0].title}" at ${hhmm(new Date(w[0].start))} (${fmtDay(new Date(w[0].start))}).`,join:w[0]}
    return {text:l[0]?`Your next meeting is "${l[0].title}" at ${hhmm(new Date(l[0].start))}, but it has no join link.`:'No meetings found today or tomorrow. Connect a calendar in Settings → Accounts if one is missing.'}}
  if(/^(what|whats|what's|show|tell me).*(to do|tasks?|on|plans?|priorit|have).*tomorrow$|^tomorrow'?s (plan|priorities|tasks|agenda)$/.test(s))return {text:reportText(await dayReport(c,'tomorrow',now)),tab:'today'}
  if(/\b(morning|daily|today'?s) briefing\b|^brief me$/.test(s))return {text:reportText(await dayReport(c,'morning',now)),tab:'today'}
  if(/\b(end of day|end-of-day|evening) (summary|review|briefing)\b/.test(s))return {text:reportText(await dayReport(c,'evening',now)),tab:'today'}
  if(/^(which|what|show|list|any|upcoming|are|do i have)\b.*\b(bills?|payments|renewals?|subscriptions?)\b/.test(s)&&!/email|mail|file|search/.test(s)){
    const m=s.match(/(\d+|two|three|five|seven|ten|fourteen|thirty) days?/),n=m?(WORD[m[1]]??+m[1]):/today/.test(s)?0:/month/.test(s)?31:7,l=upcoming(c.dates,['bill','renewal'],n,now)
    return {text:l.length?`Due in the next ${n} days:\n${l.map(x=>'• '+dateLine(x)).join('\n')}`:`Nothing due in the next ${n} days. Add bills in Organiser → Bills & dates.`,tab:'bills'}}
  if(/^(whose|which|what|show|list|any|upcoming).*\bbirthdays?\b/.test(s)){const l=upcoming(c.dates,['birthday'],60,now);return {text:l.length?`Birthdays coming up:\n${l.map(x=>'• '+dateLine(x)).join('\n')}`:'No birthdays in the next 60 days. Add them in Organiser → Bills & dates.',tab:'bills'}}
  const a=raw.trim().match(/^(?:add|put) (.+?) (?:to|on|in) (?:my |the )?(shopping|grocery|groceries|household)(?: list)?[.!]?$/i)
  if(a){const name=/house/i.test(a[2])?'Household list':'Shopping list',n=await addToList(c.notes,name,a[1].split(/,| and /i));return {text:n?`Added ${n} item${n===1?'':'s'} to your ${name}.`:`Already on your ${name}.`,tab:'lists',changed:'note'}}
  const sh=s.match(/^(?:show|open|what'?s on|what is on) (?:me )?(?:my |the )?(shopping|grocery|household) list$/)
  if(sh){const name=sh[1]==='household'?'Household list':'Shopping list',l=c.notes.find(n=>n.data.title.trim().toLowerCase()===name.toLowerCase())?.data.checklist?.filter(x=>!x.done)??[];return {text:l.length?`${name}:\n${l.map(x=>'• '+x.text).join('\n')}`:`Your ${name} is empty.`,tab:'lists'}}
  if(/\bprinter\b.*\b(not|isn'?t|won'?t|problem|offline|stuck|wrong)\b|\b(can'?t|cannot|won'?t) print\b|^(check|scan) my (pc|computer|printer)$|\bmy (pc|computer) is (so |very )?slow\b/.test(s))return {text:'I checked this PC (nothing was changed):\n'+checkText(await api.orgPcCheck()),tab:'check'}
  if(/^(organi[sz]e|tidy|sort)( up)? (my |the )?(downloads?|files|folder|desktop)( folder)?$|^rename (my |these )?(files|photos)$/.test(s))return {text:'Open Organiser → Tidy files. You see every change first, nothing is deleted, and you can undo it.',tab:'files'}
  if(/^(convert|compress|resize|shrink)\b.*\b(images?|photos?|pictures?|pngs?|jpe?gs?|webp|videos?|audio|mp3)\b/.test(s))return {text:'Open Organiser → Convert files. Your original files are never changed.',tab:'convert'}
  return null}
