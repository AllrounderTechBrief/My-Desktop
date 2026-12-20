export type Kind='task'|'note'|'category'|'date'|'shortcut'|'bookmark'|'wallfav'
export interface Item<T=any>{id:string;kind:Kind;data:T;updated_at:string;deleted_at:string|null}
/** due: ISO UTC. If hasTime=false it is local date 'YYYY-MM-DD'. */
export interface Task{title:string;notes?:string;due?:string|null;hasTime?:boolean;priority:'H'|'M'|'L';category?:string;recur?:'daily'|'weekly'|'monthly'|null;done:boolean;doneAt?:string|null;snoozeUntil?:string|null;gtask?:{account:string;id:string;updated?:string}|null;gevent?:{account:string;id:string}|null}
export interface Note{title:string;body:string;checklist:{text:string;done:boolean;head?:boolean}[];tags:string[];pinned:boolean;color?:'yellow'|'blue'|'green'|'pink'|'purple'}
export interface Category{name:string;color:string}
export interface ImportantDate{title:string;date:string;yearly:boolean}
export interface Shortcut{name:string;target:string;group:string;icon?:string;order?:number}
export interface Bookmark{title:string;url:string}
export interface WallItem{provider:'builtin'|'local'|'wikimedia'|'unsplash'|'bing';url:string;thumb:string;title:string;author?:string;source?:string;license?:string;licenseUrl?:string}
export interface Account{id:string;email:string;label:string;color:string;unread:number;status:'ok'|'reconnect'|'error';error?:string|null;lastSync?:string|null}
export interface Mail{id:string;threadId:string;accountId:string;from:string;subject:string;snippet:string;date:string;unread:boolean;starred:boolean}
export interface CalEvent{id?:string;accountId:string;title:string;start:string;end:string;allDay:boolean;location?:string;notes?:string;link?:string;reminderMins?:number|null}
export interface SyncStatus{state:'off'|'signedout'|'syncing'|'synced'|'offline'|'failed';email?:string|null;error?:string|null;lastSync?:string|null;pending:number}
