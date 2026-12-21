import {createRoot} from 'react-dom/client'
import './index.css'
import App from './App'
async function boot(){
  if(import.meta.env.VITE_MOCK){await (await import('./test-mock')).installMock()}
  createRoot(document.getElementById('root')!).render(<App/>)
}
boot()
