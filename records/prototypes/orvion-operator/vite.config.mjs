import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig(({ mode }) => ({
  build:
    mode === 'portable'
      ? {
          // The single-file demo contains the UI and fonts.
          outDir: '.vite/portable',
          assetsInlineLimit: Number.MAX_SAFE_INTEGER,
          modulePreload: false,
          chunkSizeWarningLimit: 4096,
        }
      : {
          outDir: 'dist/client',
          rollupOptions: {
            output: {
              manualChunks: { charts: ['chart.js'], react: ['react', 'react-dom/client'] },
            },
          },
        },
  optimizeDeps: {
    include: ['react', 'react-dom/client'],
  },
  server: {
    host: '127.0.0.1',
    port: 5185,
    strictPort: true,
    warmup: {
      clientFiles: ['./src/main.jsx'],
    },
  },
  plugins: [react()],
}))
