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
  assert.equal(implemented.length, 19)
  assert.ok(implemented.includes('POST /api/network/panel'))
  assert.deepEqual(matches(guide, /\x60((?:GET|POST) \/api\/network\/[^\x60]+)\x60/g), implemented)
})

test('all twenty-five sidebar pages and ten presets have a documented entry', () => {
  const src = read('ui/network/App.jsx').split('const marketPages =')[1].split('const pagesByRole')[0]
  const pages = matches(src, /^  (\w+):\s*\['/gm)
  assert.equal(pages.length, 25)
  assert.ok(pages.includes('cloud') && pages.includes('storage') && pages.includes('inference'))
  assert.deepEqual(matches(guide, /^\| \[[^\]]+\]\(http:\/\/127\.0\.0\.1:5191\/#\/(\w+)\)/gm), pages)
  const catalog = read('ui/network/Laboratory.jsx').split('const presets =')[1].split('\n}')[0]
  const list = matches(catalog, /^  (\w+): \['/gm)
  assert.equal(list.length, 10)
  assert.deepEqual(matches(read('market.md'), /^\| \x60([a-z]+)\x60 \|/gm), list)
})

test('v1 admission rules, owners and sweep axes match the guide and clients', () => {
  const spec = read('src/network/admission/mod.rs')
  const runner = read('src/network/admission/series.rs')
  const model = read('ui/network/admission/model.js')
  const guide = read('admission.md')
  const variants = (source, type) =>
    matches(source.split('pub enum ' + type + ' {')[1].split('\n}')[0], /^\s+(\w+),/gm).map(
      (name) => name[0].toLowerCase() + name.substring(1),
    )
  for (const [type, section, count] of [
    ['Rule', 'rules', 7],
    ['Topology', 'topologies', 6],
    ['Device', 'devices', 5],
  ]) {
    const ids = variants(spec, type)
    assert.equal(ids.length, count)
    assert.deepEqual(
      matches(model.split('export const ' + section + ' = {')[1].split('\n}')[0], /^  (\w+):/gm),
      ids,
    )
    if (type === 'Rule') assert.deepEqual(matches(guide, /^\| \x60([a-z0-9]+)\x60 \|/gm), ids)
    if (type === 'Topology') for (const id of ids) assert.ok(guide.includes('\x60' + id + '\x60'), id)
  }
  assert.deepEqual(
    matches(guide.split('Доступные параметры диапазонов')[1].split('\n')[0], /\x60(\w+)\x60/g),
    variants(runner, 'Parameter'),
  )
  for (const anchor of ['walk', 'restore']) {
    assert.ok(guide.includes('id="' + anchor + '"'))
  }
})
