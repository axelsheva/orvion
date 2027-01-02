// IEEE CRC-32 matches the simulator and the stored ZIP format.
// A checksum detects broken mock downloads. It does not authenticate a sender.
const encoder = new TextEncoder()
const table = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let i = 0; i < 8; i++) n = (n >>> 1) ^ (n & 1 ? 0xedb88320 : 0)
  return n
})
export function crc32(bytes) {
  let crc = 0xffffffff
  for (const byte of bytes) crc = table[(crc ^ byte) & 0xff] ^ (crc >>> 8)
  return (crc ^ 0xffffffff) >>> 0
}
export function checked(file) {
  return !!file && typeof file.svg === 'string' && crc32(encoder.encode(file.svg)) === file.checksum
}
export const filename = (n) => 'frame-' + String(n).padStart(4, '0') + '.svg'

// Store each frame without compression. At most 10,000 tiny ASCII-named SVGs.
export function zip(files, first) {
  if (!files.length || files.length > 10000) throw Error('Проверьте диапазон архива.')
  const parts = [],
    directory = [],
    ids = new Set()
  let offset = 0,
    size = 0
  for (const f of files) {
    if (!checked(f) || ids.has(f.number)) throw Error('Кадр не прошёл сверку. Получите файл ещё раз.')
    ids.add(f.number)
    const name = encoder.encode(filename(first + f.number - 1)),
      body = encoder.encode(f.svg)
    const header = (central) => {
      const a = new Uint8Array((central ? 46 : 30) + name.length),
        view = new DataView(a.buffer)
      const u16 = (n, v) => view.setUint16(n, v, true)
      const u32 = (n, v) => view.setUint32(n, v, true)
      u32(0, central ? 0x02014b50 : 0x04034b50)
      if (central) {
        u16(4, 20)
        u32(42, offset)
      }
      const start = central ? 6 : 4
      u16(start, 20)
      u16(start + 8, 33)
      u32(start + 10, f.checksum)
      u32(start + 14, body.length)
      u32(start + 18, body.length)
      u16(start + 22, name.length)
      a.set(name, a.length - name.length)
      return a
    }
    const local = header(false),
      record = header(true)
    parts.push(local, body)
    directory.push(record)
    size += record.length
    offset += local.length + body.length
  }
  const end = new DataView(new ArrayBuffer(22))
  end.setUint32(0, 0x06054b50, true)
  end.setUint16(8, files.length, true)
  end.setUint16(10, files.length, true)
  end.setUint32(12, size, true)
  end.setUint32(16, offset, true)
  return new Blob([...parts, ...directory, end], { type: 'application/zip' })
}
