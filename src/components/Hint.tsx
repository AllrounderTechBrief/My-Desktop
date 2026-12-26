/** Ultra Phase 2: click-through box around one control. It never clicks. */
export default function Hint(){
  const say=new URLSearchParams(location.search).get('hint')||'Click here'
  document.documentElement.style.background='transparent';document.body.style.background='transparent'
  return <div style={{position:'fixed',inset:0,display:'flex',flexDirection:'column',pointerEvents:'none',fontFamily:'Segoe UI,sans-serif'}}>
    <div role="status" style={{alignSelf:'flex-start',background:'#0ea5e9',color:'#fff',font:'600 14px Segoe UI',padding:'5px 10px',borderRadius:8,height:26,whiteSpace:'nowrap',marginBottom:4}}>{say}</div>
    <div style={{flex:1,border:'3px solid #0ea5e9',borderRadius:10,boxShadow:'0 0 0 4px rgba(14,165,233,.35)',animation:'pulse 1.2s ease-in-out infinite'}}/>
    <style>{'@keyframes pulse{50%{box-shadow:0 0 0 9px rgba(14,165,233,.15)}}'}</style>
  </div>
}
