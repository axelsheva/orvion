// Keep the public mock routes, client screens and experiment catalog in sync with the guide.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
const read = (name) => readFileSync(new URL('../' + name, import.meta.url), 'utf8')
const guide = read('README.md')
const matches = (s, pattern) => [...s.matchAll(pattern)].map((m) => m[1]).sort()

test('network routes in the guide match the server', () => {
  const source = read('src/network_http.rs')
  const implemented = [...source.matchAll(/\.route\(\s*"(\/api\/network\/[^"]+)",\s*(get|post)\(/g)]
    .map(([, path, method]) => method.toUpperCase() + ' ' + path)
    .sort()
  assert.equal(implemented.length, 14)
  assert.deepEqual(matches(guide, /\x60((?:GET|POST) \/api\/network\/[^\x60]+)\x60/g), implemented)
})

test('all seventeen sidebar pages and ten presets have a documented entry', () => {
  const src = read('ui/network/App.jsx').split('const marketPages =')[1].split('const pagesByRole')[0]
  const pages = matches(src, /^  (\w+): \['/gm)
  assert.equal(pages.length, 17)
  assert.deepEqual(matches(guide, /^\| \[[^\]]+\]\(http:\/\/127\.0\.0\.1:5190\/#\/(\w+)\)/gm), pages)
  const catalog = read('ui/network/Laboratory.jsx').split('const presets =')[1].split('\n}')[0]
  const list = matches(catalog, /^  (\w+): \['/gm)
  assert.equal(list.length, 10)
  assert.deepEqual(matches(read('market.md'), /^\| \x60([a-z]+)\x60 \|/gm), list)
})
