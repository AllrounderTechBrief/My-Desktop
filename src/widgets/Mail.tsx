import {useState} from 'react'
import {RefreshCw,PenSquare,Search,Plus,Mail as MailI} from 'lucide-react'
import {Card,Empty} from '../components/ui'
import {MailList} from '../components/MailList'
import {useApp} from '../lib/store'
import {api} from '../lib/api'
import {cn} from '../lib/util'
export function MailTabs({sel,setSel}:{sel:string|null;setSel:(s:string|null)=>void}){
  const {gAccounts:accounts,go}=useApp();const total=accounts.reduce((a,x)=>a+x.unread,0)
  return <div className="scroll flex gap-2 pb-1.5" role="tablist" aria-label="Mail accounts">
    <button role="tab" aria-selected={sel===null} className={cn('chip',sel===null&&'on')} onClick={()=>setSel(null)}>All inboxes <span className="badge bg-blue-500">{total}</span></button>
    {accounts.map(a=><button key={a.id} role="tab" aria-selected={sel===a.id} className={cn('chip',sel===a.id&&'on')} onClick={()=>setSel(a.id)}><i className="h-2.5 w-2.5 rounded-full" style={{background:a.color}}/>{a.label||a.email}{a.status!=='ok'?<span className="badge bg-amber-600" title={a.status==='reconnect'?'Reconnect needed':a.error??'Error'}>!</span>:<span className="badge" style={{background:a.color}}>{a.unread}</span>}</button>)}
    <button className="chip" aria-label="Add account" onClick={()=>go('settings')}><Plus size={14}/></button></div>}
export function MailWidget(){
  const {gAccounts:accounts,mails,gOk,go,run,toast,reloadMail,reloadAccounts}=useApp();const [sel,setSel]=useState<string|null>(null);const [busy,setBusy]=useState(false)
  const refresh=async()=>{setBusy(true);try{const r=await api.mailRefresh();r.filter(x=>x.error).forEach(x=>toast(`${accounts.find(a=>a.id===x.accountId)?.email??'Account'}: ${x.error}`,'err'));await reloadMail();await reloadAccounts()}catch(e){toast(String((e as any)?.message??e),'err')}setBusy(false)}
  const list=sel?mails.filter(m=>m.accountId===sel):mails
  return <Card title="Mail - all accounts" icon={<MailI size={22} className="text-red-400"/>} className="h-full" actions={<>{accounts.length>0&&<button className="ib" aria-label="Refresh mail" onClick={refresh}><RefreshCw size={17} className={busy?'animate-spin':''}/></button>}<button className="ib" aria-label="Compose in Gmail" onClick={()=>run(api.open('https://mail.google.com/mail/?view=cm'))}><PenSquare size={17}/></button><button className="ib" aria-label="Open mail page" onClick={()=>go('mail')}><Search size={17}/></button></>}>
    {accounts.length===0?<Empty icon={<MailI size={30}/>} title="No mail accounts connected" text={gOk?'Connect a Google account to see your inboxes here.':'Add your Google client ID and secret first, then connect an account.'} action={<button className="btn btn-p" onClick={()=>go('settings')}>Connect Google</button>}/>:
    <div className="flex h-full min-h-0 flex-col"><MailTabs sel={sel} setSel={setSel}/><div className="scroll min-h-0 flex-1">{list.length===0?<Empty title="Inbox is empty" text="Nothing cached yet. Press refresh to fetch."/>:<MailList mails={list} accounts={accounts}/>}</div></div>}</Card>}
