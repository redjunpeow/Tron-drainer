import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react()],
  server: {
    proxy: {
      '/balance': 'http://localhost:8080',
      '/logs': 'http://localhost:8080',
      '/set_target': 'http://localhost:8080',
      '/drain': 'http://localhost:8080',
      '/my_address': 'http://localhost:8080',
    }
  }
})
