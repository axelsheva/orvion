import { createContext, useContext, useEffect, useRef, useState } from 'react'
import { ArrowsClockwiseIcon, PlugsConnectedIcon, WarningCircleIcon } from '@phosphor-icons/react'

const marker = document.documentElement.dataset.orvion
const query = new URLSearchParams(location.search)
export const native = location.protocol === 'tauri:' || location.hostname === 'tauri.localhost'
const local = native || location.hostname === '127.0.0.1'
const endpoint = marker ? location.origin : 'http://127.0.0.1:5187'

export function mode(app) {
  if (!local || query.get('standalone') === '1') return null
  return marker || (query.get('sim') === '1' ? app : null)
}

export const address = (app, page = '') =>
  endpoint + '/' + (app === 'simulator' ? '' : app) + (page ? '#/' + page : '')
export const standalone = (app) => (marker ? address(app) + '?standalone=1' : location.pathname)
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
  const receive = (next, commandSession) => {
    const prior = latest.current
    if (prior && commandSession && prior.sessionId !== commandSession) return
    if (prior?.sessionId === next.sessionId && prior.revision > next.revision) return
    if (prior && prior.sessionId !== next.sessionId) setError('')
    latest.current = next
    setState(next)
  }
  useEffect(() => {
    let active = true
    const feed = new EventSource(endpoint + '/api/events')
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
    if (!online || inflight.current || state.sessionId !== latest.current.sessionId) return false
    inflight.current = true
    setBusy(true)
    setError('')
    const { sessionId, revision } = state
    try {
      const response = await fetch(endpoint + '/api/commands', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          sessionId,
          revision,
          role: action === 'reset' ? 'simulator' : role,
          action,
          requestId: crypto.randomUUID(),
        }),
        signal: AbortSignal.timeout(8000),
      })
      const result = await response.json()
      if (!response.ok) {
        setError(result.message || 'Команда не прошла. Проверьте текущий этап.')
        return false
      }
      receive(result, sessionId)
      return true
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
  const status = (online === false || error) && (
    <div className="sim-connection" role="alert">
      <WarningCircleIcon size={20} />
      <span>
        {!online ? 'Нет связи с Orvion Simulator. Ждём подключения к ' + endpoint + '.' : error}
      </span>
      {online ? (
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
      <div key={state.sessionId} className={'sim-run sim-' + role} data-phase={state.phase}>
        {children}
      </div>
    </Context.Provider>
  )
}
