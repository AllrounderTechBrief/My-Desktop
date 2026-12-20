import {useState} from 'react'
import {RefreshCw,Search,PenSquare,Mail as MailI} from 'lucide-react'
import {useApp} from '../lib/store'
import {api,errMsg,type Mail} from '../lib/api'
import {MailTabs} from '../widgets/Mail'
import {MailList} from '../components/MailList'
import {Empty} from '../components/ui'
export function MailPage(){
  const {gAccounts:accounts,mails,go,gOk,run,toast,reloadMail,reloadAccounts}=useApp();const [sel,setSel]=useState<string|null>(null),[q,setQ]=useState(''),[res,setRes]=useState<Mail[]|null>(null),[busy,setBusy]=useState(false)
  const refresh=async()=>{setBusy(true);try{const r=await api.mailRefresh();r.filter(x=>x.error).forEach(x=>toast(`${accounts.find(a=>a.id===x.accountId)?.email??'Account'}: ${x.error}`,'err'));await reloadMail();await reloadAccounts()}catch(e){toast(errMsg(e),'err')}setBusy(false)}
  const search=async()=>{if(!q.trim()){setRes(null);return}setBusy(true);try{setRes(await api.mailSearch(q.trim(),sel))}catch(e){toast(errMsg(e),'err')}setBusy(false)}
  const list=res??(sel?mails.filter(m=>m.accountId===sel):mails)
  return <div className="flex min-h-0 flex-1 flex-col gap-3 px-6 pb-4 max-[1100px]:px-4">
   {accounts.length===0?<div className="glass flex-1"><Empty icon={<MailI size={34}/>} title="No mail accounts connected" text={gOk?'Connect a Google account to read your inboxes here. Mail is read-only.':'First add your Google client ID and secret in Settings, then connect an account.'} action={<button className="btn btn-p" onClick={()=>go('settings')}>Connect Google</button>}/></div>:<>
   <div className="flex flex-none items-center gap-2"><div className="relative flex-1"><Search size={16} className="t3 absolute top-2.5 left-3"/><input className="input !pl-9" aria-label="Search mail" placeholder="Search mail (Gmail search syntax works)" value={q} onChange={e=>{setQ(e.target.value);if(!e.target.value)setRes(null)}} onKeyDown={e=>e.key==='Enter'&&search()}/></div><button className="btn" onClick={search}>Search</button><button className="btn" onClick={refresh}><RefreshCw size={15} className={busy?'animate-spin':''}/>Refresh</button><button className="btn" onClick={()=>run(api.open('https://mail.google.com/mail/?view=cm'))}><PenSquare size={15}/>Compose</button></div>
   <div className="flex-none"><MailTabs sel={sel} setSel={s=>{setSel(s);setRes(null)}}/></div>
   <div className="glass scroll min-h-0 flex-1 p-2">{list.length===0?<Empty title={res?'No results':'Inbox is empty'} text={res?'Try different words.':'Press Refresh to fetch mail.'}/>:<MailList mails={list} accounts={accounts}/>}</div></>}</div>}
