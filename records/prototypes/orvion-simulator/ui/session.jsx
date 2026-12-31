import { createContext, useContext, useEffect, useRef, useState } from 'react'
import { ArrowsClockwiseIcon, PlugsConnectedIcon, WarningCircleIcon } from '@phosphor-icons/react'

const marker = document.documentElement.dataset.orvion
const query = new URLSearchParams(location.search)
export const native = location.protocol === 'tauri:' || location.hostname === 'tauri.localhost'
const local = native || location.hostname === '127.0.0.1'
export const legacy = query.get('b101') === '1'
export const endpoint = marker ? location.origin : 'http://127.0.0.1:5190'
const api = endpoint + (legacy ? '/api/' : '/api/network/')

export function mode(app) {
  if (!local || query.get('standalone') === '1') return null
  return marker || (query.get('sim') === '1' ? app : null)
}

export const address = (app, page = '') =>
  endpoint + '/' + (app === 'simulator' ? '' : app) + (legacy ? '?b101=1' : '') + (page ? '#/' + page : '')
export const standalone = (app) => (marker ? endpoint + '/' + app + '?standalone=1' : location.pathname)
export const resultUrl = (state, file) => endpoint + '/api/results/' + state.sessionId + '/' + file

// Standalone demos make no requests. The user must choose this entry point.
export function SimulatorEntry({ app }) {
  if (!local && location.protocol !== 'file:') return null
  const href = native ? '?sim=1' : address(app)
  return (
    <a
      href={href}
      className="nav-item"
      title="Orvion Simulator"
      {...(native ? {} : { target: '_blank', rel: 'noopener' })}
    >
      <PlugsConnectedIcon size={20} />
      <span>Симулятор</span>
    </a>
  )
}

const Context = createContext(null)
export const useSim = () => useContext(Context)

export function Simulator({ role, children }) {
  const [state, setState] = useState(null)
  const [online, setOnline] = useState(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [attempt, reconnect] = useState(0)
  const latest = useRef(null)
  const inflight = useRef(false)
  const key = (s) => (legacy ? s?.sessionId : s?.workspace)
  const receive = (next, commandSession) => {
    const prior = latest.current
    if (prior && commandSession && key(prior) !== commandSession) return
    if (prior && key(prior) === key(next) && prior.revision > next.revision) return
    if (prior && (key(prior) !== key(next) || prior.run !== next.run)) {
      setError('')
      // A node number only identifies a GPU within its own run. A branch
      // retains the original prefix, but a fresh network reuses the numbers.
      if (!legacy && location.hash.startsWith('#/first/')) {
        const node = Number(location.hash.split('/')[2])
        const inherited =
          key(prior) === key(next) &&
          next.summary.parent === prior.run &&
          prior.net.nodes[node - 1] &&
          next.net.nodes[node - 1]
        if (!inherited) history.replaceState(null, '', '#/first')
      }
    }
    latest.current = next
    setState(next)
  }
  useEffect(() => {
    let active = true
    const feed = new EventSource(api + 'events')
    feed.onmessage = (message) => {
      if (!active) return
      receive(JSON.parse(message.data))
      setOnline(true)
    }
    feed.onerror = () => {
      if (active) setOnline(false)
    }
    return () => {
      active = false
      feed.close()
    }
  }, [attempt])
  async function send(action) {
    if (!online || inflight.current || key(state) !== key(latest.current) || state.run !== latest.current.run)
      return false
    inflight.current = true
    setBusy(true)
    setError('')
    const { sessionId, revision } = state
    try {
      const response = await fetch(api + 'commands', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          ...(legacy
            ? { sessionId, revision }
            : { workspace: state.workspace, run: state.run, version: state.version }),
          role: action === 'reset' ? 'simulator' : role,
          action,
          requestId: crypto.randomUUID(),
        }),
        signal: AbortSignal.timeout(['compare', 'research'].includes(action?.type) ? 120000 : 8000),
      })
      const result = await response.json()
      if (!response.ok) {
        if (key(state) === key(latest.current) && state.run === latest.current.run)
          setError(result.message || 'Команда не прошла. Проверьте текущий этап.')
        return false
      }
      receive(result, key(state))
      // SSE can switch runs before this reply arrives. A newer revision in the
      // same run is fine, but a stale action must not navigate in another run.
      return key(result) === key(latest.current) && result.run === latest.current.run
    } catch {
      setOnline(false)
      setError('Нет ответа от симулятора. Сверьте состояние перед повтором.')
      reconnect((n) => n + 1)
      return false
    } finally {
      inflight.current = false
      setBusy(false)
    }
  }
  const retry = () => reconnect((n) => n + 1)
  const status = (online === false || error || state?.error) && (
    <div className="sim-connection" role="alert">
      <WarningCircleIcon size={20} />
      <span>
        {!online
          ? 'Нет связи с Orvion Simulator. Ждём подключения к ' + endpoint + '.'
          : error || state?.error}
      </span>
      {online && error ? (
        <button onClick={() => setError('')}>Закрыть</button>
      ) : (
        <button onClick={retry}>
          <ArrowsClockwiseIcon size={16} />
          Повторить
        </button>
      )}
    </div>
  )
  if (!state)
    return (
      <div className="sim-loading">
        {status || 'Подключаемся к симулятору…'}
        <a href={standalone(role === 'simulator' ? 'web' : role)}>Автономное демо</a>
      </div>
    )
  return (
    <Context.Provider value={{ state, role, ready: online && !busy, online, send, setError, status }}>
      <div
        key={legacy ? state.sessionId : state.workspace + '-' + state.run}
        className={'sim-run sim-' + role + (legacy ? '' : ' lab')}
        data-phase={state.phase}
        data-run={state.run}
      >
        {children}
      </div>
    </Context.Provider>
  )
}
