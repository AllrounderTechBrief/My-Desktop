import {defineConfig} from 'vite'
import react from '@vitejs/plugin-react'
import tailwind from '@tailwindcss/vite'
export default defineConfig({
  plugins:[react(),tailwind()],
  clearScreen:false,
  resolve:{dedupe:['react','react-dom']},
  server:{port:1420,strictPort:true,host:'127.0.0.1'},
  build:{target:'es2022',chunkSizeWarningLimit:1500},
})
