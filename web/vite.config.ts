import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { readFileSync } from 'node:fs'
import { defineConfig, type Plugin } from 'vite'

const { version } = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')) as {
  version: string
}

// Content Security Policy of the production build. GitHub Pages cannot set headers, so it goes in a
// <meta> tag, which cannot set frame-ancestors. `pnpm preview` shows the policy, `pnpm dev` does not.
const csp = [
  "default-src 'none'",
  // 'wasm-unsafe-eval': compiles the solver.
  "script-src 'self' 'wasm-unsafe-eval'",
  "style-src 'self'",
  // For the style attributes KaTeX writes.
  "style-src-attr 'unsafe-inline'",
  // blob: for the PNG export of the charts.
  "img-src 'self' blob:",
  // data: for the small KaTeX font Vite inlines.
  "font-src 'self' data:",
  "connect-src 'self'",
  "worker-src 'self'",
  "base-uri 'none'",
  "form-action 'none'",
].join('; ')

// Build only: the dev server injects inline scripts and styles and uses a websocket.
const contentSecurityPolicy: Plugin = {
  name: 'content-security-policy',
  apply: 'build',
  transformIndexHtml: {
    order: 'post', // sees the final HTML
    handler(html) {
      // The policy would block these, leaving a blank page in production only.
      if (/<script(?![^>]*\ssrc=)[\s>]|<style[\s>]/i.test(html)) {
        throw new Error('CSP: index.html has an inline <script> or a <style> element; move it to a file.')
      }
      return [
        { tag: 'meta', attrs: { 'http-equiv': 'Content-Security-Policy', content: csp }, injectTo: 'head-prepend' },
      ]
    },
  },
}

// https://vite.dev/config/
export default defineConfig(({ command, isPreview }) => ({
  // GitHub Pages serves the app under /calcina/; the dev server stays at / (preview uses the build base).
  base: command === 'serve' && !isPreview ? '/' : '/calcina/',
  plugins: [react(), tailwindcss(), contentSecurityPolicy],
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
