import {invoke, convertFileSrc} from '@tauri-apps/api/core'
import {listen as tlisten} from '@tauri-apps/api/event'
import {getCurrentWindow} from '@tauri-apps/api/window'
import {open as dlgOpen, save as dlgSave} from '@tauri-apps/plugin-dialog'
import type {Item,Kind,Task,Account,Mail,CalEvent,CalInfo,Provider,SyncStatus,WallItem} from '../../shared/types'
export type * from '../../shared/types'
export type Settings=Record<string,any>
export interface Hit{id:string;kind:Kind;title:string;snippet:string}
export interface OrgPlan{id:string;moves:{from:string;to:string}[];skipped:number}
export interface OrgDone{done:number;failed:string[]}
export interface Finding{ok:boolean;title:string;fix:string}
export interface Weather{temp:number;code:number;isDay:boolean;high:number;low:number}
export interface City{name:string;country:string;lat:number;lon:number}
export interface DriveFile{accountId:string;name:string;url:string;icon:string;modified:string}
export interface RecentFile{name:string;path:string;modified:string}
export interface Clip{id:string;text:string;at:string}
export interface GAcct{accountId:string;error?:string|null}
export interface MicStatus{available:boolean;name?:string|null;errorKind?:string|null;message:string}
export interface VoiceModel{id:string;name:string;filename:string;sizeBytes:number;sizeLabel:string;sha256:string;recommended:boolean;description:string;downloaded:boolean;verified:boolean;active:boolean}
export interface VoiceMatch{id:string;kind:string;title:string;subtitle:string;target?:string|null;score:number}
export interface VoiceAction{kind:string;intent:string;intentLabel:string;transcript:string;message:string;spoken:string;confirm:boolean;payload:any;candidates:VoiceMatch[]}
export interface VoiceCheckPrompt{prompt:string;expectedIntent:string}
export interface VoiceCheckResult{modelId:string;prompt:string;expectedIntent:string;transcript:string;detectedIntent:string;understood:boolean}
export interface AiAssetInfo{id:string;name:string;sizeLabel:string;sizeBytes:number;sha256:string;license:string;installed:boolean}
export interface AiStatus{enabled:boolean;running:boolean;ready:boolean;assets:AiAssetInfo[];provider?:string;ollamaAvailable?:boolean;ollamaModels?:string[];ollamaModel?:string}
export interface WakeStatus{enabled:boolean;listening:boolean;enrolled:boolean;sapiAvailable:boolean;engine:string;sampleCount:number;wakePhrase:string;error?:string|null}
export interface ExecutedStep{op:string;label:string;page?:string|null;itemId?:string|null;target?:string|null;undo?:any}
export interface CreatorApp{id:string;name:string;exe:string;path:string|null}
export interface AgentUsage{ready:boolean;today:number;limit:number|null;remaining:number|null;model:string;resetAt?:number|null}
export interface AiCfg{enabled:boolean;consent:boolean;order:string[];keys:{groq:boolean;openrouter:boolean};models:Record<string,string>;edition?:'public'|'tester'}
export interface Attached{path:string;name:string;size:number;kind:'text'|'image';text:string}
export interface AiReply{text:string;provider:string;model:string;ms:number;truncated:boolean;cached?:boolean}
export interface QuickTask{title:string;date?:string|null;time?:string|null;priority:'H'|'M'|'L';notes:string}
export interface AiBriefing{overdue:string[];today:string[];summary?:AiReply|null;aiError?:string|null;weather?:string|null}
export interface AiTurn{reply:string;steps:ExecutedStep[];navigatePage?:string|null;openTaskId?:string|null;openTargets:string[];startFocusMins?:number|null}
export interface TkApp{id:string;name:string;category:string;kind:'winget'|'companion'|'ai_provider'|'download';wingetId:string|null;msStoreId:string|null;officialUrl:string;license:string;osiApproved:boolean;detectNames:string[];rating:number|null;popularityNote:string|null;description:string;note:string|null}
export interface TkCat{id:string;name:string;mode:'single'|'multi';collapsed:boolean}
export interface TkCatalog{version:number;categories:TkCat[];apps:TkApp[]}
export interface TkDetect{wingetAvailable:boolean;installedIds:string[];msOfficeDetected:boolean}
export interface TkProgress{appId?:string;status?:string;index?:number;total:number;line?:string;exitCode?:number|null;done?:boolean}
const c=<T=void>(cmd:string,args?:Record<string,unknown>)=>invoke<T>(cmd,args)
export const api={
  tkCatalog:()=>c<TkCatalog>('toolkit_catalog'),
  tkDetect:()=>c<TkDetect>('toolkit_detect'),
  tkInstall:(appIds:string[])=>c('toolkit_install',{appIds}),
  tkCancel:()=>c('toolkit_cancel'),
  tkOpenUrl:(appId:string)=>c('toolkit_open_url',{appId}),
  tkOpenStore:(appId:string)=>c('toolkit_open_store',{appId}),
  tkAiConfigured:()=>c<{groq:boolean;openrouter:boolean}>('toolkit_ai_configured'),
  tkAiKeySet:(provider:'groq'|'openrouter',apiKey:string|null)=>c('toolkit_ai_key_set',{provider,apiKey}),
  aiStatus:()=>c<AiCfg>('ai_status'),
  editionInfo:()=>c<{edition:'public'|'tester';consentVersion:string}>('edition_info'),
  testerConsentEmail:(name:string)=>c('tester_consent_email',{name}),
  askOwnAi:(target:string,text:string)=>c('ask_own_ai',{target,text}),
  agentUsage:()=>c<AgentUsage>('agent_usage'),
  quickAsk:(text:string)=>c('quick_ask',{text}),
  screenLook:()=>c<import('../components/ScreenLook').Capture>('screen_look'),
  screenPoint:(appName:string,title:string,controls:any[],question:string)=>c<{found:boolean;say:string;name?:string}>('screen_point',{appName,title,controls,question}),
  screenAsk:(appName:string,title:string,text:string,question:string)=>c<AiReply>('screen_ask',{appName,title,text,question}),
  quickHide:()=>c('quick_hide'),
  quickbarSet:(on:boolean)=>c('quickbar_set',{on}),
  autoBackups:()=>c<[string,string][]>('auto_backups_list'),
  debugInfo:()=>c<string>('debug_info'),
  legalOpen:(doc:string)=>c('legal_open',{doc}),
  appQuit:()=>c('app_quit'),
  clipText:()=>c<string>('clip_text_get'),
  mcpInfo:()=>c<{exe:string;snippet:string;claudeFound:boolean;connected:boolean;configPath:string}>('mcp_info'),
  mcpConnectClaude:()=>c('mcp_connect_claude'),
  creatorStatus:()=>c<CreatorApp[]>('creator_status'),
  creatorSetPath:(id:string,path:string|null)=>c('creator_set_path',{id,path}),
  creatorLaunch:(id:string,req:Record<string,string>)=>c<{app:string;out:string|null}>('creator_launch',{id,req}),
  creatorProgress:(out:string)=>c<string|null>('creator_progress',{out}),
  emailDraft:(text:string)=>c<boolean>('email_draft',{text}),
  aiModels:(provider:string)=>c<string[]>('ai_models',{provider}),
  aiTest:(provider:string)=>c<AiReply>('ai_test',{provider}),
  attachRead:(path:string)=>c<Attached>('attach_read',{path}),
  attachSave:(path:string,text:string)=>c<number>('attach_save',{path,text}),
  aiRun:(task:string,text:string,lang?:string)=>c<AiReply>('ai_run',{task,text,lang:lang??null}),
  aiQuickAdd:(text:string)=>c<QuickTask>('ai_quick_add',{text}),
  aiBriefing:(useAi:boolean)=>c<AiBriefing>('ai_briefing',{useAi}),
  list:<T=any>(kind:Kind)=>c<Item<T>[]>('items_list',{kind}),
  save:<T=any>(kind:Kind,data:T,id?:string)=>c<Item<T>>('item_save',{kind,id:id??null,data}),
  del:(id:string)=>c('item_delete',{id}),
  complete:(id:string,done:boolean)=>c<Item<Task>>('task_complete',{id,done}),
  search:(q:string)=>c<Hit[]>('search',{q}),
  settings:()=>c<Settings>('settings_get'),
  set:(key:string,value:any)=>c('setting_set',{key,value}),
  open:(target:string)=>c('open_target',{target}),
  downloads:()=>c('open_downloads'),
  searchComputer:()=>c('search_computer'),
  recent:()=>c<RecentFile[]>('recent_files'),
  autostartGet:()=>c<boolean>('autostart_get'),
  autostartSet:(on:boolean)=>c('autostart_set',{on}),
  gCredsSet:(clientId:string,clientSecret:string)=>c('google_creds_set',{clientId,clientSecret}),
  gConfigured:()=>c<boolean>('google_configured'),
  accounts:()=>c<Account[]>('accounts_list'),
  msCredsSet:(clientId:string,tenant?:string)=>c('ms_creds_set',{clientId,tenant:tenant||null}),
  googleServices:()=>c<{chosen:string[];granted:Record<string,string[]>;builtin:boolean}>('google_services'),
  msConfigured:()=>c<boolean>('ms_configured'),
  accountAdd:(provider:Provider='google')=>c<Account>('account_add',{provider}),
  icsAdd:(url:string,label:string,color:string)=>c<Account>('ics_add',{url,label,color}),
  accountUpdate:(id:string,label:string,color:string)=>c('account_update',{id,label,color}),
  accountReconnect:(id:string)=>c('account_reconnect',{id}),
  accountRemove:(id:string)=>c('account_remove',{id}),
  mails:(accountId:string|null)=>c<Mail[]>('gmail_list',{accountId}),
  mailRefresh:()=>c<GAcct[]>('gmail_refresh'),
  mailSearch:(q:string,accountId:string|null)=>c<Mail[]>('gmail_search',{q,accountId}),
  mailOpen:(accountId:string,threadId:string)=>c('gmail_open',{accountId,threadId}),
  cal:(from:string,to:string)=>c<CalEvent[]>('cal_list',{from,to}),
  calendars:()=>c<CalInfo[]>('calendars_list'),
  calendarSet:(accountId:string,id:string,patch:{visible?:boolean;color?:string})=>c('calendar_set',{accountId,id,patch}),
  calRefresh:(accountId?:string)=>c('cal_refresh',{accountId:accountId??null}),
  calSave:(event:CalEvent,scope:'one'|'all'='one')=>c<CalEvent>('cal_save',{event,scope}),
  calDelete:(accountId:string,calendarId:string,id:string,scope:'one'|'all'='one')=>c('cal_delete',{accountId,calendarId,id,scope}),
  joinOpen:(url:string)=>c('join_open',{url}),
  gtasksSync:()=>c('gtasks_sync'),
  drive:(q:string)=>c<DriveFile[]>('drive_search',{q}),
  syncConfig:(url:string,anonKey:string)=>c('sync_config',{url,anonKey}),
  signup:(email:string,password:string)=>c('sync_signup',{email,password}),
  login:(email:string,password:string)=>c('sync_login',{email,password}),
  logout:()=>c('sync_logout'),
  syncNow:()=>c('sync_now'),
  syncStatus:()=>c<SyncStatus>('sync_status'),
  pairing:()=>c<string>('pairing_code'),
  wpSearch:(provider:string,category:string,page:number)=>c<WallItem[]>('wp_search',{provider,category,page}),
  wpDownload:(item:WallItem)=>c<string>('wp_download',{item}),
  wpApply:(item:WallItem)=>c('wp_apply',{item}),
  wpUnsplashKey:(key:string)=>c('wp_unsplash_key',{key}),
  winShell:(action:'start'|'snap'|'taskview'|'newdesktop'|'settings')=>c<void>('win_shell',{action}),
  openOffice:(kind:'word'|'excel'|'powerpoint'|'outlook')=>c<string>('open_office',{kind}),
  windowsList:()=>c<{hwnd:number;title:string;exe:string}[]>('windows_list'),
  windowsArrange:(placements:{hwnd:number;x:number;y:number;w:number;h:number}[])=>c<{done:number;too_big:string[]}>('windows_arrange',{placements}),
  windowsUndo:()=>c<number>('windows_undo'),
  appFill:()=>c('app_fill'),
  openHelp:()=>c('open_help'),
  startApps:()=>c<[string,string][]>('start_apps_list'),
  appWindow:(id:string,name:string,launch=true)=>c<{hwnd:number;title:string;exe:string}>('app_window',{id,name,launch}),
  siteCheck:(url:string)=>c<{status:number;ms:number;error?:string;noframe?:boolean}>('site_check',{url}),
  orgTidy:(dir:string,mode:string,word:string)=>c<OrgPlan>('org_plan_tidy',{dir,mode,word}),
  orgRename:(dir:string,find:string,withText:string,base:string)=>c<OrgPlan>('org_plan_rename',{dir,find,with:withText,base}),
  orgApply:(id:string)=>c<OrgDone>('org_apply',{id}),
  orgUndo:()=>c<OrgDone>('org_undo'),
  orgConvert:(paths:string[],to:string,maxWidth:number,quality:number)=>c<{done:{from:string;to:string;before:number;after:number}[];failed:string[]}>('org_convert',{paths,to,maxWidth,quality}),
  orgHasFfmpeg:()=>c<boolean>('org_has_ffmpeg'),
  orgPcCheck:()=>c<Finding[]>('org_pc_check'),
  weather:(lat:number,lon:number)=>c<Weather>('weather',{lat,lon}),
  cities:(q:string)=>c<City[]>('city_search',{q}),
  clips:()=>c<Clip[]>('clipboard_list'),
  clipsClear:()=>c('clipboard_clear'),
  backup:(path:string)=>c('backup_to',{path}),
  restore:(path:string)=>c('restore_from',{path}),
  voiceMicStatus:()=>c<MicStatus>('voice_mic_status'),
  voiceOpenMicSettings:()=>c('voice_open_mic_settings'),
  voiceModels:()=>c<VoiceModel[]>('voice_models_list'),
  voiceModelDownload:(id:string)=>c('voice_model_download',{id}),
  voiceModelDelete:(id:string)=>c('voice_model_delete',{id}),
  voiceStart:()=>c('voice_start'),
  voiceStartVad:()=>c('voice_start_vad'),
  voiceStopAndResolve:(choosing=false,history?:{role:string;content:string}[])=>c<{cancelled:boolean;transcript:string;choice?:number;action?:VoiceAction}>('voice_stop_and_resolve',{choosing,history:history??null}),
  voiceStopForCheck:(promptIndex:number,modelIds:string[])=>c<VoiceCheckResult[]>('voice_stop_for_check',{promptIndex,modelIds}),
  voiceResolveText:(text:string,history?:{role:string;content:string}[])=>c<VoiceAction>('voice_resolve_text',{text,history:history??null}),
  voiceExecuteConfirmed:(actionKind:string,payload:any)=>c<{ok:boolean;message:string;spoken:string;undo:any;item:any}>('voice_execute_confirmed',{actionKind,payload}),
  voiceExecuteAction:(actionKind:string,payload:any)=>c<{ok:boolean;message:string;spoken:string;target?:string}>('voice_execute_action',{actionKind,payload}),
  voiceUndo:(undo:any)=>c<string>('voice_undo',{undo}),
  voiceCancel:()=>c('voice_cancel'),
  voiceSpeak:(text:string)=>c('voice_speak',{text}),
  voiceCheckPrompts:()=>c<VoiceCheckPrompt[]>('voice_check_prompts'),
  voiceShortcutSet:(shortcut:string)=>c('voice_shortcut_set',{shortcut}),
  voiceAiStatus:()=>c<AiStatus>('voice_ai_status'),
  voiceAiDownload:(id:string)=>c('voice_ai_download',{id}),
  voiceAiDelete:(id:string)=>c('voice_ai_delete',{id}),
  voiceAiStop:()=>c('voice_ai_stop'),
  voiceAiWarm:()=>c('voice_ai_warm'),
  voiceWakeStatus:()=>c<WakeStatus>('voice_wake_status'),
  voiceWakeSampleStop:()=>c<number>('voice_wake_sample_stop'),
  voiceWakeFinish:(phrase:string)=>c('voice_wake_finish',{phrase}),
  voiceWakeClear:()=>c('voice_wake_clear'),
  voiceWakeSetEnabled:(on:boolean)=>c<WakeStatus>('voice_wake_set_enabled',{on}),
}
export const listen=(ev:string,fn:(p:any)=>void)=>{let off=()=>{},dead=false;tlisten(ev,e=>fn(e.payload)).then(u=>{dead?u():off=u}).catch(()=>{});return()=>{dead=true;off()}}
export const win={min:()=>getCurrentWindow().minimize(),max:()=>getCurrentWindow().toggleMaximize(),close:()=>getCurrentWindow().close()}
export const pickFile=(opts:{directory?:boolean;title?:string;filters?:{name:string;extensions:string[]}[]})=>dlgOpen({multiple:false,...opts}) as Promise<string|null>
export const pickSave=(name:string)=>dlgSave({defaultPath:name,filters:[{name:'Backup',extensions:['zip','db','bak']}]})
export const fileSrc=(p:string)=>/^(https?:|data:|\.?\/)/.test(p)?p:convertFileSrc(p)
export const wallSrc=(w:{provider:string;url:string;thumb?:string},thumb=false)=>fileSrc(thumb&&w.thumb?w.thumb:w.url)
export const errMsg=(e:unknown)=>typeof e==='string'?e:(e as any)?.message??String(e)
