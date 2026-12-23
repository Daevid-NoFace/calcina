/** Shareable link payload: base64url(deflate-raw(project JSON)), using the browser's native streams. */

import { maxBytes } from './reportBundle'

/** Largest project text accepted (file or decompressed link) [bytes]. */
export const MAX_BYTES = 64 * 1024

/**
 * Largest anchorage fields file accepted [bytes]: nodes × (minutes + 1) × 2 ends numbers at 64 bytes each (indented JSON takes about 32),
 * between MAX_BYTES and the ZIP limit, since an exported package must hold the file.
 */
export function fieldLimit(nodes: number, minutes: number): number {
  const bytes = nodes * (minutes + 1) * 2 * 64
  return Number.isFinite(bytes) ? Math.min(maxBytes, Math.max(MAX_BYTES, bytes)) : MAX_BYTES
}

async function pipe(bytes: Uint8Array<ArrayBuffer>, stream: CompressionStream | DecompressionStream): Promise<Uint8Array> {
  const reader = new Blob([bytes]).stream().pipeThrough(stream).getReader()
  const chunks: Uint8Array[] = []
  let n = 0
  for (;;) {
    const { done, value } = await reader.read()
    if (done) break
    n += value.length
    // Caps a decompression bomb; a valid project is far smaller.
    if (n > MAX_BYTES) {
      await reader.cancel()
      throw new Error('too large')
    }
    chunks.push(value)
  }
  const out = new Uint8Array(n)
  let at = 0
  for (const c of chunks) {
    out.set(c, at)
    at += c.length
  }
  return out
}

/** File-only data must never reach the live hash or the clipboard. */
export function publicProject(json: string): string {
  const project = JSON.parse(json)
  if (project?.report == null) return json
  const { language, minute, directions, annexes, methods, pins } = project.report
  project.report = { language, minute, directions, annexes, methods, pins }
  return JSON.stringify(project)
}

export async function encodeProject(json: string): Promise<string> {
  if (json.trimStart().startsWith('{')) json = publicProject(json)
  const bytes = await pipe(new TextEncoder().encode(json), new CompressionStream('deflate-raw'))
  return btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replace(/={1,2}$/, '')
}

/** Throws on anything that is not a link made by `encodeProject`. */
export async function decodeProject(s: string): Promise<string> {
  // 2·MAX_BYTES of base64 is far more than a valid link; checked before the regex and atob.
  if (s.length > 2 * MAX_BYTES || !/^[A-Za-z0-9_-]+$/.test(s)) throw new Error('bad link')
  const b64 = s.replaceAll('-', '+').replaceAll('_', '/')
  const bin = atob(b64 + '='.repeat((4 - (b64.length % 4)) % 4))
  const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0))
  return new TextDecoder('utf-8', { fatal: true }).decode(await pipe(bytes, new DecompressionStream('deflate-raw')))
}
