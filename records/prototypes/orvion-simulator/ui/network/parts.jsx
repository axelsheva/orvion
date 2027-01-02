import { useEffect, useState } from 'react'
import {
  ArrowRightIcon,
  ArrowUpRightIcon,
  ChartLineUpIcon,
  CheckCircleIcon,
  ClockIcon,
  ClockCounterClockwiseIcon,
  CoinsIcon,
  DownloadSimpleIcon,
  FilmStripIcon,
  GraphicsCardIcon,
  HardDrivesIcon,
  MagnifyingGlassIcon,
  PulseIcon,
  ShieldCheckIcon,
  CloudIcon,
  WarningCircleIcon,
  CaretLeftIcon,
  CaretRightIcon,
  ArrowsClockwiseIcon,
} from '@phosphor-icons/react'
import { useSim, address, native } from '../session.jsx'
import { Badge, Dialog } from '../Workspace.jsx'
import { cash, clock, download, eventInfo, eventNames, load, number } from './model.js'

export const roleIcons = {
  compute: GraphicsCardIcon,
  storage: HardDrivesIcon,
  hosting: CloudIcon,
  validator: ShieldCheckIcon,
}
export const roleColors = { compute: 'blue', storage: 'teal', hosting: 'purple', validator: 'orange' }
export function Glyph({ icon: Icon, tone = 'blue', size = 19 }) {
  return (
    <span className={'nl-icon nl-' + tone}>
      <Icon weight="duotone" size={size} />
    </span>
  )
}
export function KPI({ items }) {
  return (
    <div className="nl-kpis">
      {items.map(([title, val, info, Icon, tone, ratio]) => (
        <section key={title} className="nl-kpi">
          <div>
            <Glyph icon={Icon} tone={tone} size={17} />
            {title}
          </div>
          <strong>{val}</strong>
          <small>{info}</small>
          {ratio != null && <Bar value={ratio} tone={tone} />}
        </section>
      ))}
    </div>
  )
}
export function Bar({ value, tone = 'blue' }) {
  return (
    <div className={'nl-bar nl-' + tone} aria-hidden>
      <i style={{ width: Math.max(0, Math.min(100, value)) + '%' }} />
    </div>
  )
}

export const Empty = ({ children }) => <div className="nl-empty">{children}</div>
export function Jump({ to, children, primary = false }) {
  const [app, ...segments] = to.split('/')
  const page = segments.join('/')
  if (native && app !== 'desktop')
    return (
      <span className="sr-url">
        {children} · {address(app, page)}
      </span>
    )
  return (
    <a className={primary ? 'btn primary' : 'nl-jump'} href={address(app, page)}>
      {children}
      <ArrowUpRightIcon size={15} />
    </a>
  )
}
export function More({ to, children, onClick }) {
  return (
    <a className="nl-jump" href={'#/' + to} onClick={onClick}>
      {children}
      <ArrowRightIcon size={15} />
    </a>
  )
}
export function Field({ title, value, set, values, min, max, step = 1, unit, type = 'number', ...props }) {
  return (
    <label className="nl-field">
      <span>{title}</span>
      <div>
        {values ? (
          <select
            {...props}
            value={value}
            onChange={(e) => set(typeof value === 'number' ? Number(e.target.value) : e.target.value)}
          >
            {Object.entries(values).map(([k, v]) => (
              <option key={k} value={k}>
                {v}
              </option>
            ))}
          </select>
        ) : (
          <input
            type={type}
            required
            step={step}
            value={value}
            min={min}
            max={max}
            onChange={(e) =>
              set(type === 'number' && e.target.value !== '' ? Number(e.target.value) : e.target.value)
            }
            {...props}
          />
        )}
        {unit && <small>{unit}</small>}
      </div>
    </label>
  )
}
export function Find({ value, set, placeholder }) {
  return (
    <label className="nl-find">
      <MagnifyingGlassIcon size={17} />
      <input
        type="search"
        aria-label={placeholder}
        value={value}
        placeholder={placeholder}
        onChange={(e) => set(e.target.value)}
      />
    </label>
  )
}
export function Switch({ values, value, set, label }) {
  return (
    <div className="nl-switch" role="group" aria-label={label}>
      {Object.entries(values).map(([k, v]) => (
        <button key={k} aria-pressed={String(value) === k} onClick={() => set(k)}>
          {v}
        </button>
      ))}
    </div>
  )
}

export function Pager({ count, page, set, limit = 10 }) {
  if (count <= limit) return null
  const pages = Math.ceil(count / limit)
  return (
    <div className="nl-pager">
      <small>
        {number(page * limit + 1)}–{number(Math.min(count, (page + 1) * limit))} из {number(count)}
      </small>
      <button
        className="sr-tool"
        aria-label="Предыдущая страница"
        disabled={!page}
        onClick={() => set(page - 1)}
      >
        <CaretLeftIcon />
      </button>
      <span>
        {page + 1} / {number(pages)}
      </span>
      <button
        className="sr-tool"
        aria-label="Следующая страница"
        disabled={page >= pages - 1}
        onClick={() => set(page + 1)}
      >
        <CaretRightIcon />
      </button>
    </div>
  )
}
export function Listing({ items, limit = 10, initial = 0, children, empty = 'По этим условиям ничего нет' }) {
  const [p, set] = useState(initial)
  const page = Math.min(p, Math.max(0, Math.ceil(items.length / limit) - 1))
  if (!items.length) return <Empty>{empty}</Empty>
  return (
    <>
      {children(items.slice(page * limit, (page + 1) * limit))}
      <Pager count={items.length} page={page} set={set} limit={limit} />
    </>
  )
}

export function useResource(path, revision) {
  const [counter, refresh] = useState(0)
  const [data, set] = useState(null)
  const [error, fail] = useState('')
  useEffect(() => {
    if (!path) return
    const controller = new AbortController()
    fail('')
    load(path, controller.signal)
      .then((value) => {
        if (!controller.signal.aborted) set({ path, value })
      })
      .catch((e) => {
        if (!controller.signal.aborted) fail(e.message)
      })
    return () => controller.abort()
  }, [path, counter, revision])
  const reload = () => refresh((n) => n + 1)
  const message = error && (
    <button className="nl-retry" onClick={reload}>
      <ArrowsClockwiseIcon />
      {error}
    </button>
  )
  return [data?.path === path ? data.value : null, reload, message]
}

export function Export({ id, format = 'json', text }) {
  const [busy, set] = useState(false)
  const { setError, online } = useSim()
  async function run() {
    set(true)
    try {
      download(await load('report/' + id), format)
    } catch (e) {
      setError(e.message)
    } finally {
      set(false)
    }
  }
  return (
    <button className="btn" disabled={!online || busy} onClick={run}>
      <DownloadSimpleIcon size={17} />
      {busy ? 'Подготовка…' : text || format.toUpperCase()}
    </button>
  )
}
export function Confirm({ close, title, children, action, label, after, danger }) {
  const { ready, send } = useSim()
  return (
    <Dialog
      title={title}
      close={close}
      footer={
        <>
          <button className="btn" onClick={close}>
            Назад
          </button>
          <button
            className={'btn ' + (danger ? 'danger' : 'primary')}
            disabled={!ready}
            onClick={async () => {
              if (await send(action)) {
                close()
                after?.()
              }
            }}
          >
            {label}
          </button>
        </>
      }
    >
      {children}
    </Dialog>
  )
}
const eventStyle = {
  payment: [CoinsIcon, 'green'],
  readinessFee: [GraphicsCardIcon, 'teal'],
  retryFee: [CoinsIcon, 'orange'],
  checkFee: [ShieldCheckIcon, 'purple'],
  panelFee: [CoinsIcon, 'purple'],
  commission: [CoinsIcon, 'teal'],
  objection: [WarningCircleIcon, 'orange'],
  timeout: [ClockIcon, 'orange'],
  restricted: [WarningCircleIcon, 'red'],
  appealed: [PulseIcon, 'blue'],
  reinstated: [CheckCircleIcon, 'green'],
  denied: [WarningCircleIcon, 'red'],
  lease: [FilmStripIcon, 'blue'],
  review: [ShieldCheckIcon, 'purple'],
  reserve: [CoinsIcon, 'blue'],
  refund: [ArrowUpRightIcon, 'teal'],
  finished: [CheckCircleIcon, 'green'],
  dispute: [WarningCircleIcon, 'orange'],
  resolved: [CheckCircleIcon, 'green'],
  invalid: [WarningCircleIcon, 'red'],
  offline: [PulseIcon, 'red'],
  expired: [ClockIcon, 'orange'],
  late: [ClockCounterClockwiseIcon, 'orange'],
  duplicate: [WarningCircleIcon, 'orange'],
  online: [PulseIcon, 'green'],
  started: [ChartLineUpIcon, 'blue'],
}
export function EventLine({ event: e, net, onClick, compact = false }) {
  const [icon, tone] = eventStyle[e.kind] || [PulseIcon, 'blue']
  return (
    <button className={'nl-event' + (compact ? ' compact' : '')} onClick={() => onClick(e)}>
      <Glyph icon={icon} tone={tone} size={18} />
      <span>
        <b>{eventNames[e.kind]}</b>
        <small>{eventInfo(net, e)}</small>
      </span>
      {!compact && e.attempt > 0 && <Badge tone="grey">Попытка {e.attempt}</Badge>}
      {!compact && !!e.amount && <strong>{cash(e.amount)}</strong>}
      <time>{clock(e.time)}</time>
    </button>
  )
}
