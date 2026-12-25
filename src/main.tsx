import {createRoot} from 'react-dom/client'
import './index.css'
import App from './App'
import QuickBar from './components/QuickBar'
async function boot(){
  if(import.meta.env.VITE_MOCK){await (await import('./test-mock')).installMock()}
  let quick=location.search.includes('quick')
  try{quick||=(window as any).__TAURI_INTERNALS__?.metadata?.currentWindow?.label==='quick'}catch{}
  createRoot(document.getElementById('root')!).render(quick?<QuickBar/>:<App/>)
}
boot()
