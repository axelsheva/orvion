import { useCallback, useEffect, useRef, useState } from 'react'
import { endpoint } from '../../session.jsx'

const key = 'orvion-web-client-v2'
let fallback
function clientId() {
  if (!fallback) fallback = 'web-' + crypto.randomUUID()
  try {
    if (!localStorage.getItem(key)) localStorage.setItem(key, fallback)
    return localStorage.getItem(key)
  } catch {
    return fallback
  }
}

class Refused extends Error {}
async function request(role, action, signal) {
  const reply = await fetch(endpoint + '/api/network/panel', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ role, client: role === 'web' ? clientId() : '', action }),
    signal,
  })
  if (reply.status === 409) throw new Refused((await reply.json()).message)
  if (reply.status === 422) throw new Refused('Проверьте поля запроса и диапазоны чисел.')
  if (!reply.ok) throw new Error('Сервер не ответил.')
  return reply.json()
}

const stamp = ({ workspace, run, serial }) => ({ workspace, run, serial })
const scope = (s) => s && [s.workspace, s.run, s.serial].join(':')

// Status is a projection for one role. Never retry a mutation after a lost reply.
// The wallet and the browser both recover the outcome from the same ticket.
export function usePanel(role, { job, frame, period } = {}) {
  const [state, update] = useState(null)
  const [offline, disconnect] = useState(false)
  const [busy, working] = useState(false)
  const [error, report] = useState('')
  const [uncertain, check] = useState(false)
  const shared = useRef({ version: 0 })
  const ctx = shared.current
  const refresh = useCallback(async () => {
    if (!role || ctx.writing || !ctx.mounted) return
    const id = ++ctx.version
    const focus = ctx.focus
    try {
      const s = await request(role, { type: 'status', ...focus }, AbortSignal.timeout(8500))
      if (id !== ctx.version) return
      disconnect(false)
      if (ctx.state?.linked !== s.linked || ctx.state?.run !== s.run) report('')
      ctx.state = s
      update(s)
    } catch {
      if (id !== ctx.version) return
      ctx.state = null
      update(null)
      disconnect(true)
    }
  }, [role, ctx])
  useEffect(() => {
    if (!role) return
    ctx.mounted = true
    if ('BroadcastChannel' in window) {
      ctx.channel = new BroadcastChannel('orvion-panel')
      ctx.channel.onmessage = refresh
    }
    window.addEventListener('focus', refresh)
    document.addEventListener('visibilitychange', refresh)
    const poll = setInterval(() => {
      if (document.hidden || ctx.polling) return
      ctx.polling = true
      refresh().finally(() => {
        ctx.polling = false
      })
    }, 1100)
    return () => {
      ctx.mounted = false
      ctx.version++
      clearInterval(poll)
      ctx.channel?.close()
      window.removeEventListener('focus', refresh)
      document.removeEventListener('visibilitychange', refresh)
    }
  }, [ctx, refresh, role])
  useEffect(() => {
    ctx.focus = { job, frame, period }
    refresh()
  }, [ctx, refresh, job, frame, period])

  const read = useCallback(
    async (action, signal) => {
      const s = ctx.state
      if (!s?.linked) throw new Error('Сначала восстановите связь с Desktop.')
      const result = await request(role, { ...action, ...stamp(s) }, signal || AbortSignal.timeout(12000))
      if (!ctx.mounted || scope(ctx.state) !== scope(s))
        throw new Error('Данные изменились. Повторите проверку.')
      return result
    },
    [ctx, role],
  )

  const send = async (action) => {
    if (!state || uncertain || ctx.writing) return
    ctx.writing = true
    ctx.version++
    working(true)
    report('')
    try {
      const bare = ['pair', 'issue'].includes(action.type)
      const result = await request(
        role,
        bare ? action : { ...action, ...stamp(state) },
        AbortSignal.timeout(15000),
      )
      if (ctx.mounted) {
        // A mutation only returns the summary. Keep the focused view until the next read.
        if (!result.linked || !state.linked || ctx.focus?.job === undefined) {
          ctx.state = result
          update(result)
        }
        ctx.channel?.postMessage('refresh')
      }
      return result
    } catch (e) {
      if (e instanceof Refused) report(e.message)
      else check(true)
    } finally {
      ctx.writing = false
      await refresh()
      working(false)
    }
  }
  return {
    state,
    stamp: scope(state),
    error,
    offline,
    uncertain,
    busy: busy || uncertain,
    send,
    refresh,
    read,
    clear: () => report(''),
    verify: async () => {
      await refresh()
      if (ctx.state) check(false)
    },
  }
}
