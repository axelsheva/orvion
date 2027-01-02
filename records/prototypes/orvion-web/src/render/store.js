import { useCallback, useEffect, useRef, useState } from 'react'
import { checked } from './archive.js'

let db
function openDB() {
  if (!db)
    db = new Promise((resolve, reject) => {
      const req = indexedDB.open('orvion-render', 1)
      req.onupgradeneeded = () => req.result.createObjectStore('frames', { keyPath: ['scope', 'number'] })
      req.onsuccess = () => resolve(req.result)
      req.onerror = () => reject(req.error)
      req.onblocked = () => reject(Error('Хранилище занято. Закройте другие вкладки Web.'))
    }).catch((e) => {
      db = null
      throw e
    })
  return db
}
async function transact(mode, action) {
  const database = await openDB()
  return new Promise((resolve, reject) => {
    const tx = database.transaction('frames', mode)
    const request = action(tx.objectStore('frames'))
    tx.oncomplete = () => resolve(request?.result)
    tx.onabort = () => reject(tx.error || Error('Запись файла прервалась.'))
  })
}
export async function saveBatch(scope, files, signal) {
  if (!files.length) return
  if (!files.every(checked)) throw Error('Контрольная сумма файла не совпала.')
  await transact('readwrite', (store) => {
    signal.throwIfAborted()
    for (const f of files) store.put({ ...f, scope })
  })
  if ('BroadcastChannel' in window) {
    const notify = new BroadcastChannel('orvion-files')
    notify.postMessage(scope)
    notify.close()
  }
}
export async function stored(scope, from = 1, to = 10000) {
  const range = IDBKeyRange.bound([scope, from], [scope, to])
  return transact('readonly', (store) => store.getAll(range))
}

// Recheck actual bytes on entry, tab focus and changes in a second tab.
export function useReceipts(scope) {
  const [registry, set] = useState(null)
  const latest = useRef(0)
  const refresh = useCallback(async () => {
    const id = ++latest.current
    if (!scope) return
    try {
      const files = await stored(scope)
      const seen = new Set(files.filter(checked).map((f) => f.number))
      if (latest.current === id)
        set({ scope, seen, corrupt: files.filter((f) => !seen.has(f.number)).map((f) => f.number) })
    } catch {
      if (latest.current === id)
        set({ scope, error: 'Браузер не открыл хранилище. Разрешите хранение данных и повторите.' })
    }
  }, [scope])
  useEffect(() => {
    if (!scope) return
    refresh()
    window.addEventListener('focus', refresh)
    const ch = 'BroadcastChannel' in window ? new BroadcastChannel('orvion-files') : null
    if (ch)
      ch.onmessage = (e) => {
        if (e.data === scope) refresh()
      }
    return () => {
      latest.current++
      window.removeEventListener('focus', refresh)
      ch?.close()
    }
  }, [scope, refresh])
  const commit = (files) => {
    latest.current++
    set((old) => {
      const seen = new Set(old?.scope === scope ? old.seen : [])
      for (const file of files) seen.add(file.number)
      return { scope, seen, corrupt: old?.corrupt?.filter((n) => !seen.has(n)) }
    })
  }
  return { ...(registry?.scope === scope ? registry : {}), commit, refresh }
}
