import type {Mail,Account} from '../lib/api'
import {Star} from 'lucide-react'
import {Avatar} from './ui'
import {mailTime,senderName,cn} from '../lib/util'
import {useApp} from '../lib/store'
import {api} from '../lib/api'
export function MailList({mails,accounts,limit}:{mails:Mail[];accounts:Account[];limit?:number}){
  const {run}=useApp();const col=(id:string)=>accounts.find(a=>a.id===id)?.color??'#64748b'
  return <ul className="m-0 list-none p-0">{(limit?mails.slice(0,limit):mails).map(m=>{const n=senderName(m.from)
    return <li key={m.id}><button className="row w-full border-0 bg-transparent text-left" style={{borderLeft:`3px solid ${col(m.accountId)}`,borderRadius:'4px 10px 10px 4px'}} onClick={()=>run(api.mailOpen(m.accountId,m.threadId))} aria-label={`${m.unread?'Unread. ':''}${n}: ${m.subject}`}>
      <Avatar name={n} size={34}/><span className="min-w-0 flex-1"><span className={cn('block truncate',m.unread?'font-semibold':'font-normal t2')}>{n}</span><span className="t2 block truncate text-[13px]">{m.subject}{m.snippet?` - ${m.snippet}`:''}</span></span>
      <span className="flex flex-none flex-col items-end gap-0.5"><span className="t2 text-[12px]">{mailTime(m.date)}</span>{m.starred?<Star size={14} className="fill-amber-400 text-amber-400"/>:m.unread?<i className="h-2 w-2 rounded-full bg-blue-500"/>:null}</span></button></li>})}</ul>}
