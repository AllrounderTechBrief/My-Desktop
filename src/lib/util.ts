import type {Task,Item} from './api'
export const pad=(n:number)=>String(n).padStart(2,'0')
export const ymd=(d:Date)=>`${d.getFullYear()}-${pad(d.getMonth()+1)}-${pad(d.getDate())}`
export const fromYmd=(s:string)=>{const [y,m,d]=s.split('-').map(Number);return new Date(y,m-1,d)}
export const sod=(d:Date)=>new Date(d.getFullYear(),d.getMonth(),d.getDate())
export const addDays=(d:Date,n:number)=>{const x=new Date(d);x.setDate(x.getDate()+n);return x}
export const hhmm=(d:Date)=>`${pad(d.getHours())}:${pad(d.getMinutes())}`
export const dueDate=(t:Task):Date|null=>!t.due?null:t.hasTime?new Date(t.due):fromYmd(t.due.slice(0,10))
export const dueDay=(t:Task)=>{const d=dueDate(t);return d?ymd(d):null}
export const makeDue=(date:string,time:string|null)=>!date?{due:null,hasTime:false}:time?{due:new Date(`${date}T${time}:00`).toISOString(),hasTime:true}:{due:date,hasTime:false}
export const isOverdue=(t:Task,now=new Date())=>{if(t.done)return false;const d=dueDate(t);if(!d)return false;return t.hasTime?d<now:d<sod(now)}
export const isSnoozed=(t:Task,now=new Date())=>!!t.snoozeUntil&&new Date(t.snoozeUntil)>now
export type Bucket='overdue'|'today'|'upcoming'|'none'|'done'
export const bucket=(t:Task,now=new Date()):Bucket=>{if(t.done)return'done';if(!t.due)return'none';if(isOverdue(t,now))return'overdue';return dueDay(t)===ymd(now)?'today':'upcoming'}
const MON=['Jan','Feb','Mar','Apr','May','Jun','Jul','Aug','Sep','Oct','Nov','Dec'],DOW=['Sun','Mon','Tue','Wed','Thu','Fri','Sat']
export const dowName=(d:Date)=>DOW[d.getDay()]
export const monName=(i:number)=>MON[i]
export const fmtDay=(d:Date)=>`${DOW[d.getDay()]}, ${d.getDate()} ${MON[d.getMonth()]}`
export const fmtDayLong=(d:Date)=>`${DOW[d.getDay()]}, ${d.getDate()} ${MON[d.getMonth()]} ${d.getFullYear()}`
export const relDay=(d:Date,now=new Date())=>{const n=Math.round((sod(d).getTime()-sod(now).getTime())/864e5);return n===0?'Today':n===1?'Tomorrow':n===-1?'Yesterday':fmtDay(d)}
export const fmtDue=(t:Task)=>{const d=dueDate(t);if(!d)return'';return relDay(d)+(t.hasTime?' '+hhmm(d):'')}
export const mailTime=(iso:string)=>{const d=new Date(iso);if(isNaN(+d))return'';const n=new Date();return ymd(d)===ymd(n)?hhmm(d):d.getFullYear()===n.getFullYear()?`${d.getDate()} ${MON[d.getMonth()]}`:`${d.getDate()} ${MON[d.getMonth()]} ${d.getFullYear()}`}
export const ago=(iso?:string|null)=>{if(!iso)return'never';const s=(Date.now()-+new Date(iso))/1e3;return s<60?'just now':s<3600?`${Math.floor(s/60)} min ago`:s<86400?`${Math.floor(s/3600)} h ago`:`${Math.floor(s/86400)} d ago`}
export const greeting=(h=new Date().getHours())=>h<5?'Good night':h<12?'Good morning':h<18?'Good afternoon':'Good evening'
export const senderName=(f:string)=>{const m=f.match(/^\s*"?([^"<]+?)"?\s*<.*>\s*$/);return (m?m[1]:f.replace(/<.*>/,'')).trim()||f}
export const COLORS=['#6366f1','#10b981','#f59e0b','#ef4444','#3b82f6','#ec4899','#14b8a6','#8b5cf6','#f97316']
export const colorFor=(s:string)=>{let h=0;for(const c of s)h=(h*31+c.charCodeAt(0))>>>0;return COLORS[h%COLORS.length]}
export const byUpdated=<T>(a:Item<T>,b:Item<T>)=>b.updated_at.localeCompare(a.updated_at)
export const cn=(...a:(string|false|null|undefined)[])=>a.filter(Boolean).join(' ')
const WD=['sun','mon','tue','wed','thu','fri','sat']
export interface Parsed{title:string;due:string|null;hasTime:boolean;priority:'H'|'M'|'L';category?:string;recur?:'daily'|'weekly'|'monthly'|null}
export function parseQuick(input:string,now=new Date()):Parsed{
  let s=' '+input+' ',date:Date|null=null,time:string|null=null,priority:'H'|'M'|'L'='M',category:string|undefined,recur:Parsed['recur']=null
  const take=(re:RegExp,fn:(m:RegExpMatchArray)=>void)=>{const m=s.match(re);if(m){fn(m);s=s.replace(re,' ')}}
  take(/\s!(high|h|med|medium|m|low|l)(?=\s)/i,m=>{priority=m[1][0].toUpperCase() as any})
  take(/\s#([\w-]+)(?=\s)/,m=>{category=m[1]})
  take(/\s(daily|weekly|monthly)(?=\s)/i,m=>{recur=m[1].toLowerCase() as any})
  take(/\s(?:at\s+)?(\d{1,2})(?::(\d{2}))?\s*(am|pm)(?=\s)/i,m=>{let h=+m[1]%12;if(/pm/i.test(m[3]))h+=12;time=`${pad(h)}:${m[2]??'00'}`})
  if(!time)take(/\s(?:at\s+)?([01]?\d|2[0-3]):([0-5]\d)(?=\s)/,m=>{time=`${pad(+m[1])}:${m[2]}`})
  take(/\s(today|tonight|tomorrow|tmr|tmrw)(?=\s)/i,m=>{const w=m[1].toLowerCase();date=addDays(sod(now),w.startsWith('t')&&w!=='today'&&w!=='tonight'?1:0);if(w==='tonight'&&!time)time='20:00'})
  if(!date)take(/\sin\s+(\d+)\s*(day|days|week|weeks)(?=\s)/i,m=>{date=addDays(sod(now),+m[1]*(/w/i.test(m[2])?7:1))})
  if(!date)take(/\s(?:next\s+|on\s+)?(sun(?:day)?|mon(?:day)?|tue(?:s|sday)?|wed(?:nesday)?|thu(?:r|rs|rsday)?|fri(?:day)?|sat(?:urday)?)(?=\s)/i,m=>{const i=WD.indexOf(m[1].slice(0,3).toLowerCase());let n=(i-now.getDay()+7)%7;if(n===0||/next/i.test(m[0]))n=n||7;date=addDays(sod(now),n)})
  if(time&&!date){const [h,mi]=(time as string).split(':').map(Number);date=sod(now);if(new Date(date.getFullYear(),date.getMonth(),date.getDate(),h,mi)<now)date=addDays(date,1)}
  const title=s.replace(/\s+/g,' ').trim()||input.trim()
  const dd=date as Date|null
  if(!dd)return{title,due:null,hasTime:false,priority,category,recur}
  const dstr=ymd(dd),mk=makeDue(dstr,time)
  return{title,due:mk.due,hasTime:mk.hasTime,priority,category,recur}
}
