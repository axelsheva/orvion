import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig(({ mode }) => ({
  // Shared views use this app's React instance, even if Operator has its own local installation.
  resolve: {
    dedupe: ['react', 'react-dom', '@phosphor-icons/react', 'chart.js'],
  },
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
    fs: { allow: ['.', '../orvion-operator/src', '../orvion-web/src/model.js', '../orvion-simulator/ui'] },
    host: '127.0.0.1',
    port: 5186,
    strictPort: true,
    warmup: {
      clientFiles: ['./src/main.jsx'],
    },
  },
  plugins: [react()],
}))
