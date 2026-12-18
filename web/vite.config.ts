import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { readFileSync } from 'node:fs'
import { defineConfig } from 'vite'

const { version } = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')) as {
  version: string
}

// https://vite.dev/config/
export default defineConfig(({ command, isPreview }) => ({
  // GitHub Pages serves the app under /calcina/; the dev server stays at / (preview uses the build base).
  base: command === 'serve' && !isPreview ? '/' : '/calcina/',
  plugins: [react(), tailwindcss()],
  define: { __APP_VERSION__: JSON.stringify(version) },
  // Keep the renderer cacheable separately, behind the same dynamic import as ECharts.
  build: {
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [{ name: 'zrender', test: /node_modules[\\/]zrender[\\/]/ }],
        },
      },
    },
  },
  // The solver worker is a module worker (top-level await / ESM wasm glue).
  worker: { format: 'es' },
}))
