// Produce a file that works from file:// without a web server.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'

const read = (file) => readFileSync(new URL('../.vite/portable/' + file, import.meta.url), 'utf8')
const template = read('index.html')
const licenses = read('third-party.txt')
const html = template
  .replace('</body>', () => '<!--\n' + licenses.replaceAll('-->', '-- >') + '-->\n</body>')
  .replace(
    /<link [^>]*href="\/(assets\/[^"]+\.css)"[^>]*>/g,
    (_, file) => '<style>' + read(file).replace(/<\/style/gi, '<\\/style') + '</style>',
  )
  .replace(
    /<script [^>]*src="\/(assets\/[^"]+\.js)"[^>]*><\/script>/g,
    (_, file) => '<script type="module">' + read(file).replace(/<\/script/gi, '<\\/script') + '</script>',
  )

assert.match(html, /<script type="module">/)
assert.match(html, /<style>/)
assert.doesNotMatch(html, /\/assets\/|(?:src|href)="(?:https?:|\/)|\bimport\(/)
assert.equal((html.match(/data:image\/webp;base64,/g) || []).length, 9)
assert.match(html, /data:font\/woff2;base64,/)
mkdirSync(new URL('../dist/', import.meta.url), { recursive: true })
writeFileSync(new URL('../dist/orvion-demo.html', import.meta.url), html)
console.log('Created dist/orvion-demo.html · ' + Buffer.byteLength(html) + ' bytes')
