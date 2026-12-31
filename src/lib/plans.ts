import cfg from '../../shared/plans.json'
/** Which features belong to which plan. All rules are in shared/plans.json.
 *  phase "early-access": everything is on for everyone, no account, no expiry, no payment.
 *  To add Plus or Professional later: add the plan name and list it on its features, then change the phase. */
export type PlanId='base'|'ultra'
export interface PlanCfg{phase:string;features:Record<string,string[]>}
/** What this copy of the app is. A future purchase would change this value, nothing else. */
export const PLAN:PlanId='base'
export const EARLY=cfg.phase==='early-access'
export function allowed(c:PlanCfg,id:string,plan:string,kept:string[]=[]){return c.phase==='early-access'||!c.features[id]||c.features[id].includes(plan)||kept.includes(id)}
/** Everything people could use during Early Access is written down, so a later version can keep it on for them. */
export interface Kept{since:string;version:string;features:string[]}
export const keepNow=(version:string):Kept=>({since:new Date().toISOString(),version,features:Object.keys(cfg.features).filter(f=>allowed(cfg as PlanCfg,f,PLAN))})
export const can=(id:string,s:Record<string,any>)=>allowed(cfg as PlanCfg,id,PLAN,(s.earlyAccess as Kept|undefined)?.features??[])
