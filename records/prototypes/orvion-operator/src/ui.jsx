import { createContext, useContext, useEffect, useId, useRef, useState } from 'react'
import {
  CpuIcon,
  HardDrivesIcon,
  CloudIcon,
  ShieldCheckIcon,
  XIcon,
  CheckCircleIcon,
  WarningIcon,
  WarningCircleIcon,
  InfoIcon,
  CaretDownIcon,
  MagnifyingGlassIcon,
  ArrowRightIcon,
  CaretLeftIcon,
  CaretRightIcon,
} from '@phosphor-icons/react'
import { roles, states, stateOf, clock, periods, stamp, nodeLink } from './model.js'
export const UI = createContext(null)
export const useUI = () => useContext(UI)
export const roleIcons = {
  compute: CpuIcon,
  storage: HardDrivesIcon,
  hosting: CloudIcon,
  validator: ShieldCheckIcon,
}
export function Button({ children, icon: Icon, kind = '', className = '', ...attrs }) {
  const Tag = attrs.href ? 'a' : 'button'
  return (
    <Tag
      className={'btn ' + kind + ' ' + className}
      {...(Tag === 'button' ? { type: 'button' } : {})}
      {...attrs}
    >
      {Icon && <Icon size={18} weight="bold" />}
      {children}
    </Tag>
  )
}
export function Tool({ label, icon: Icon, size = 20, className = '', children, ...attrs }) {
  return (
    <button type="button" className={'tool ' + className} aria-label={label} title={label} {...attrs}>
      <Icon size={size} />
      {children}
    </button>
  )
}
export function Select({ label, value, onChange, children, className = '' }) {
  return (
    <label className={'select ' + className}>
      <select aria-label={label} value={value} onChange={(e) => onChange(e.target.value)}>
        {children}
      </select>
      <CaretDownIcon size={14} weight="bold" />
    </label>
  )
}
export function Search({ value, set, placeholder = 'Поиск узлов' }) {
  return (
    <label className="search">
      <MagnifyingGlassIcon size={17} />
      <input
        type="search"
        aria-label={placeholder}
        placeholder={placeholder}
        value={value}
        onChange={(e) => set(e.target.value)}
      />
    </label>
  )
}
export function Dialog({ title, subtitle, children, footer, onClose, wide = false }) {
  const ref = useRef(null),
    label = useId()
  useEffect(() => {
    const el = ref.current
    el.showModal()
    return () => el.close()
  }, [])
  return (
    <dialog
      ref={ref}
      aria-labelledby={label}
      className={wide ? 'wide' : ''}
      onCancel={(e) => {
        e.preventDefault()
        onClose()
      }}
      onClick={(e) => {
        if (e.target === ref.current) onClose()
      }}
    >
      <div className="dialog-inner">
        <header>
          <div>
            {subtitle && <small>{subtitle}</small>}
            <h2 id={label}>{title}</h2>
          </div>
          <Tool label="Закрыть" icon={XIcon} onClick={onClose} />
        </header>
        <div className="dialog-body">{children}</div>
        {footer && <footer>{footer}</footer>}
      </div>
    </dialog>
  )
}
export function PageTitle({ title, subtitle, children }) {
  return (
    <header className="page-title">
      <div>
        <h1>{title}</h1>
        {subtitle && <p>{subtitle}</p>}
      </div>
      {children && <div className="actions">{children}</div>}
    </header>
  )
}
export function Empty({ title, body, children, icon: Icon = MagnifyingGlassIcon }) {
  return (
    <div className="empty">
      <span>
        <Icon size={30} weight="duotone" />
      </span>
      <h3>{title}</h3>
      {body && <p>{body}</p>}
      {children}
    </div>
  )
}
export function Notice({ level = 'info', title, children, action }) {
  const Icon = { info: InfoIcon, warn: WarningIcon, error: WarningCircleIcon, ok: CheckCircleIcon }[level]
  return (
    <div className={'notice ' + level}>
      <Icon size={21} weight="duotone" />
      <div>
        {title && <b>{title}</b>}
        {children && <p>{children}</p>}
      </div>
      {action}
    </div>
  )
}
export function Badge({ hue = 'grey', children }) {
  return (
    <span className={'badge ' + hue}>
      <i />
      {children}
    </span>
  )
}
export function State({ node }) {
  const st = states[stateOf(node)]
  return <Badge hue={st.color}>{st.text}</Badge>
}
export function Role({ role }) {
  const Icon = roleIcons[role]
  return (
    <span className="role">
      <Icon weight="duotone" size={17} />
      {roles[role].name}
    </span>
  )
}
export function Period() {
  const { hours, setHours } = useUI()
  return (
    <div className="segments" role="group" aria-label="Период начислений">
      {periods.map((p) => (
        <button key={p.hours} aria-pressed={hours === p.hours} onClick={() => setHours(p.hours)}>
          {p.name}
        </button>
      ))}
    </div>
  )
}
export function Stat({ name, value, unit, note }) {
  return (
    <div className="stat">
      <small>{name}</small>
      <div>
        {value}
        {unit && <span> {unit}</span>}
      </div>
      {note && <small>{note}</small>}
    </div>
  )
}
export function Bar({ value, color = 'blue', label }) {
  return (
    <div
      role="progressbar"
      aria-valuenow={value}
      aria-label={label}
      aria-valuemin="0"
      aria-valuemax="100"
      className={'bar ' + color}
    >
      <div style={{ width: value + '%' }} />
    </div>
  )
}
export function Panel({ title, extra, children, className = '' }) {
  return (
    <section className={'panel ' + className}>
      {(title || extra) && (
        <header>
          <h2>{title}</h2>
          {extra}
        </header>
      )}
      {children}
    </section>
  )
}
export function Pairs({ items }) {
  return (
    <dl className="pairs">
      {items.map(([label, value]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  )
}
export function Pagination({ page, max, set }) {
  if (max <= 1) return null
  return (
    <div className="pages">
      <Tool
        label="Предыдущая страница"
        icon={CaretLeftIcon}
        size={16}
        disabled={page <= 1}
        onClick={() => set(page - 1)}
      />
      <span>
        {page} из {max}
      </span>
      <Tool
        label="Следующая страница"
        icon={CaretRightIcon}
        size={16}
        disabled={page >= max}
        onClick={() => set(page + 1)}
      />
    </div>
  )
}
export function More({ href, children }) {
  return (
    <a className="text-link" href={href}>
      {children}
      <ArrowRightIcon size={15} weight="bold" />
    </a>
  )
}
export function EventList({ items, showNode = true }) {
  const { state } = useUI()
  if (!items.length)
    return <Empty title="Нет событий" body="Выберите другой узел или измените фильтры." />
  return (
    <div className="events">
      {items.map((e, i) => {
        const n = state.nodes.find((x) => x.id === e.node)
        const Icon = { ok: CheckCircleIcon, warn: WarningIcon, error: WarningCircleIcon, info: InfoIcon }[
          e.level
        ]
        return (
          <div key={i} className={'event ' + e.level}>
            <Icon size={19} weight="duotone" />
            <div>
              {showNode && <a href={nodeLink(n)}>{n.name}</a>}
              <p>{e.text}</p>
            </div>
            <time title={stamp(e.time) + ' UTC'}>{clock(e.time)}</time>
          </div>
        )
      })}
    </div>
  )
}
export function TabBar({ options, current, onChange }) {
  return (
    <div className="tabs">
      {options.map(([key, label, num]) => (
        <button type="button" key={key} aria-pressed={key === current} onClick={() => onChange(key)}>
          {label}
          {num != null && <span>{num}</span>}
        </button>
      ))}
    </div>
  )
}
export function usePage(size = 12) {
  const [page, setPage] = useState(1)
  const slice = (items) => items.slice((page - 1) * size, page * size)
  const pages = (items) => <Pagination page={page} max={Math.ceil(items.length / size)} set={setPage} />
  return { slice, pages, reset: () => setPage(1) }
}
