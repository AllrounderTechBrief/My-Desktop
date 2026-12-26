import {useEffect,useState} from 'react'
import {Copy,CheckCircle2,Plug,Loader2} from 'lucide-react'
import {useApp} from '../lib/store'
import {api,errMsg} from '../lib/api'

export function McpView(){
  const {toast}=useApp()
  const [info,setInfo]=useState<{exe:string;snippet:string;claudeFound:boolean;connected:boolean;configPath:string}|null>(null),[busy,setBusy]=useState(false)
  const load=()=>api.mcpInfo().then(setInfo).catch(e=>toast(errMsg(e),'err'))
  useEffect(()=>{if(!import.meta.env.VITE_DEMO)load()},[])
  if(import.meta.env.VITE_DEMO)return <p className="t2 m-0">Available in the Windows app.</p>
  if(!info)return <Loader2 className="animate-spin" size={18}/>
  const connect=async()=>{if(!window.confirm('Add MyDesktop Ultra to Claude Desktop? Only the "my-desktop-hub" entry in Claude\'s settings file is added; a backup of the file is kept.'))return
    setBusy(true);try{await api.mcpConnectClaude();toast('Connected. Quit Claude Desktop fully (system tray → Quit) and open it again.','ok');load()}catch(e){toast(errMsg(e),'err')}setBusy(false)}
  return <div className="space-y-3 text-[13.5px]">
    <p className="t2 m-0">Lets Claude Desktop (or another MCP app) read your tasks, today's overview and local documents, and add tasks or notes. It cannot delete, move, send or run anything.</p>
    {info.connected?<div className="flex items-center gap-2 text-emerald-500"><CheckCircle2 size={16}/>Connected to Claude Desktop. Restart Claude Desktop if the tools don't show.</div>
    :<button className="btn btn-p" disabled={busy||!info.claudeFound} onClick={connect}>{busy?<Loader2 size={14} className="animate-spin"/>:<Plug size={15}/>}Connect to Claude Desktop</button>}
    {!info.claudeFound&&<div className="t3 text-[12.5px]">Claude Desktop is not installed on this PC. Install it from claude.ai/download, open it once, then come back here.</div>}
    <details><summary className="cursor-pointer t2">Other MCP apps (manual setup)</summary>
      <p className="t3 my-2 text-[12.5px]">Add this to the app's MCP settings:</p>
      <pre className="input overflow-auto whitespace-pre text-[12px]">{info.snippet}</pre>
      <button className="btn !py-1 text-[12.5px]" onClick={()=>navigator.clipboard.writeText(info.snippet).then(()=>toast('Copied','ok'))}><Copy size={13}/>Copy</button>
    </details>
  </div>
}
