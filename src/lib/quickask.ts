let pending:string|null=null
/** Text sent from the floating quick bar, waiting for the Assistant page. */
export const setQuickAsk=(t?:string)=>{if(!t)return;pending=t;window.dispatchEvent(new Event('quick-ask'))}
export const takeQuickAsk=()=>{const t=pending;pending=null;return t}
