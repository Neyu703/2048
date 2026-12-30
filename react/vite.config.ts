import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import react from '@vitejs/plugin-react'
import type { Plugin } from 'vite'
import { defineConfig } from 'vitest/config'

const shared = (name: string): string => readFileSync(`../shared/${name}`, 'utf8')

/** Fills in what the pages of all versions share, and the colours of this one. */
const fill = (text: string): string => {
  const styles = readFileSync('src/styles/main.scss', 'utf8')
  const colour = (name: string): string => {
    const found = new RegExp(`^\\$${name}: (#\\w+);`, 'm').exec(styles)?.[1]
    if (!found) throw new Error(`$${name} is missing in main.scss`)
    return found
  }
  return text
    .replace('__BACK__', shared('back.html').trim())
    .replaceAll('__START__', '../')
    .replaceAll('__LANGUAGE__', 'React')
    .replaceAll('__STAGE__', colour('stage'))
    .replaceAll('__TEXT__', colour('text'))
    .replaceAll('__TEXT_MUTED__', colour('text-muted'))
}

const page = (): Plugin => ({
  name: 'page',
  transformIndexHtml: { order: 'pre', handler: fill },
})

/** Writes the manifest, and the service worker with the complete list of files of this build. */
const offline = (): Plugin => ({
  name: 'offline',
  apply: 'build',
  enforce: 'post',
  generateBundle(_, bundle) {
    const fileName = 'manifest.webmanifest'
    const manifest = fill(shared(fileName))
    this.emitFile({ type: 'asset', fileName, source: manifest })
    // iOS stores the splash screen itself, and diagnostics need no place offline.
    const still = readdirSync('public').filter((name) => !name.startsWith('splash'))
    const built = Object.values(bundle).filter(({ fileName }) => !fileName.includes('/log-'))
    const template = shared('sw.js')
    const hash = createHash('sha256').update(template).update(manifest)
    for (const name of still) hash.update(readFileSync(`public/${name}`))
    for (const file of built) hash.update(file.type === 'chunk' ? file.code : file.source)
    const names = built.map(({ fileName }) => (fileName === 'index.html' ? './' : fileName))
    const files = [...names, fileName, ...still].map((name) => `'${name}'`)
    this.emitFile({
      type: 'asset',
      fileName: 'sw.js',
      source: template
        .replace('__NAME__', 'react-2048')
        .replace('__BUILD__', hash.digest('hex').slice(0, 16))
        .replace('__FILES__', `[${files.join(', ')}]`),
    })
  },
})

export default defineConfig({
  base: './',
  plugins: [react(), page(), offline()],
  server: { fs: { allow: ['..'] } },
  test: {
    environment: 'jsdom',
    coverage: { include: ['src/**'], exclude: ['src/main.tsx'], reporter: ['text'] },
  },
})
