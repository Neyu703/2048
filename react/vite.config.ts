import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import react from '@vitejs/plugin-react'
import type { Plugin } from 'vite'
import { defineConfig } from 'vitest/config'

/** Writes the service worker with the complete list of files of this build. */
const offline = (): Plugin => ({
  name: 'offline',
  apply: 'build',
  enforce: 'post',
  generateBundle(_, bundle) {
    // iOS stores the splash screen itself, and diagnostics need no place offline.
    const still = readdirSync('public').filter((name) => !/^(splash|log)/.test(name))
    const built = Object.keys(bundle).filter((name) => name !== 'index.html')
    const template = readFileSync('sw.template.js', 'utf8')
    const hash = createHash('sha256').update(template)
    for (const name of still) hash.update(readFileSync(`public/${name}`))
    for (const file of Object.values(bundle)) {
      hash.update(file.type === 'chunk' ? file.code : file.source)
    }
    const files = ['./', ...built, ...still].map((name) => `'${name}'`)
    this.emitFile({
      type: 'asset',
      fileName: 'sw.js',
      source: template
        .replace('__BUILD__', hash.digest('hex').slice(0, 16))
        .replace('__FILES__', `[${files.join(', ')}]`),
    })
  },
})

export default defineConfig({
  base: './',
  plugins: [react(), offline()],
  test: {
    environment: 'jsdom',
    coverage: { include: ['src/**'], exclude: ['src/main.tsx'], reporter: ['text'] },
  },
})
