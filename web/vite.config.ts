import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { readFileSync } from 'node:fs'
import { defineConfig } from 'vite'

const { version } = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')) as {
  version: string
}

// https://vite.dev/config/
export default defineConfig(({ command, isPreview }) => ({
  // GitHub Pages serves the app under /pyrosec/; the dev server stays at / (preview uses the build base).
  base: command === 'serve' && !isPreview ? '/' : '/pyrosec/',
  plugins: [react(), tailwindcss()],
  define: { __APP_VERSION__: JSON.stringify(version) },
  // The solver worker is a module worker (top-level await / ESM wasm glue).
  worker: { format: 'es' },
}))
