// Three views of the same operator overview. Compare telemetry, roles and open incidents at ?variant=A/B/C.
import { useEffect, useMemo, useState } from 'react'
import {
  ArrowRightIcon,
  PlusIcon,
  CaretRightIcon,
  CaretLeftIcon,
  ArrowsDownUpIcon,
  ArrowDownIcon,
  ArrowUpIcon,
  WarningCircleIcon,
  WarningIcon,
  DownloadSimpleIcon,
  ClockIcon,
  StackIcon,
  CoinsIcon,
  XIcon,
} from '@phosphor-icons/react'
import {
  roles,
  roleKeys,
  states,
  stateOf,
  orv,
  finance,
  work,
  periods,
  nodeLink,
  dateAt,
  clock,
  usage,
  due,
  sum,
  nodeWord,
} from './model.js'
import {
  Button,
  Tool,
  Select,
  Search,
  PageTitle,
  Panel,
  Role,
  State,
  Notice,
  Empty,
  Stat,
  Period,
  useUI,
  EventList,
  More,
  usePage,
} from './ui.jsx'
import { Machine } from './Machine.jsx'
import { Ring, Income, Utilization } from './Charts.jsx'

export function AddButton({ role }) {
  const { open } = useUI()
  return (
    <Button icon={PlusIcon} kind="primary" onClick={() => open('add', null, role)}>
      Добавить узел
    </Button>
  )
}
function NoNodes() {
  return (
    <div className="splash">
      <Empty
        icon={StackIcon}
        title="Добавьте первый узел"
        body="Выберите роль и проверьте оборудование в макете клиента. Для первого малого задания не нужны ORV или залог."
      >
        <AddButton />
      </Empty>
    </div>
  )
}

export function NodeList({
  overview = false,
  filter = '',
  setFilter = () => {},
  items,
  hideTools = false,
}) {
  const { state, cash, hours } = useUI()
  const [query, setQuery] = useState('')
  const [role, setRole] = useState('')
  const [sort, setSort] = useState({ key: '', direction: 1 })
  const [current, setCurrent] = useState('')
  const status = overview ? filter : current
  const adjust = overview ? setFilter : setCurrent
  const { slice, pages, reset } = usePage(10)
  const nodes = items || state.nodes
  const list = nodes.filter(
    (n) =>
      (!status || stateOf(n) === status) &&
      (!role || role === n.role) &&
      [n.name, n.device, roles[n.role].name, work(n)]
        .join(' ')
        .toLowerCase()
        .includes(query.trim().toLowerCase()),
  )
  const getKey = (node) =>
    ({
      name: node.name,
      role: roles[node.role].name,
      status: states[stateOf(node)].text,
      load: usage(node) ?? -1,
      money: cash.byNode[node.id],
    })[sort.key]
  if (sort.key)
    list.sort(
      (a, b) =>
        sort.direction *
        (typeof getKey(a) === 'string'
          ? getKey(a).localeCompare(getKey(b), 'ru')
          : getKey(a) - getKey(b)),
    )
  function column(key, title, extra = '') {
    const active = key === sort.key
    const Icon = active ? (sort.direction > 0 ? ArrowUpIcon : ArrowDownIcon) : ArrowsDownUpIcon
    return (
      <th
        className={extra}
        aria-sort={active ? (sort.direction > 0 ? 'ascending' : 'descending') : 'none'}
      >
        <button
          onClick={() => {
            setSort({
              key,
              direction: active ? -sort.direction : key === 'money' || key === 'load' ? -1 : 1,
            })
            reset()
          }}
        >
          {title}
          <Icon size={13} />
        </button>
      </th>
    )
  }
  const clear = () => {
    adjust('')
    setQuery('')
    setRole('')
    reset()
  }
  return (
    <section className="node-list">
      {!hideTools && (
        <div className="toolbar">
          <div className="list-name">
            {overview ? (
              <h2>
                Мои узлы <span>{list.length}</span>
              </h2>
            ) : (
              <Period />
            )}
            {overview && status && (
              <button className="chip" onClick={() => adjust('')}>
                {states[status].text}
                <XIcon size={13} />
              </button>
            )}
          </div>
          <div className="filters">
            <Search
              value={query}
              set={(v) => {
                setQuery(v)
                reset()
              }}
            />
            <Select
              value={role}
              label="Роль узла"
              onChange={(v) => {
                setRole(v)
                reset()
              }}
            >
              <option value="">Все роли</option>
              {roleKeys.map((key) => (
                <option value={key} key={key}>
                  {roles[key].menu}
                </option>
              ))}
            </Select>
            {!overview && (
              <Select
                value={status}
                label="Состояние узла"
                onChange={(v) => {
                  adjust(v)
                  reset()
                }}
              >
                <option value="">Все состояния</option>
                {Object.entries(states).map(([key, s]) => (
                  <option value={key} key={key}>
                    {s.text}
                  </option>
                ))}
              </Select>
            )}
          </div>
        </div>
      )}
      {!list.length ? (
        <Empty title="Узлы не найдены" body="Выберите другую роль или измените запрос.">
          <Button onClick={clear}>Сбросить фильтры</Button>
        </Empty>
      ) : (
        <div className="frame">
          <table className="node-table" aria-label="Узлы оператора">
            <thead>
              <tr>
                {column('name', 'Узел')}
                {column('role', 'Роль', 'role-col')}
                {column('status', 'Состояние', 'state-col')}
                {column('load', 'Нагрузка', 'load-col')}
                <th className="work-col">Сейчас</th>
                {column('money', 'За ' + periods.find((x) => x.hours === hours).name, 'pay-col')}
                <th aria-label="Открыть" />
              </tr>
            </thead>
            <tbody>
              {slice(list).map((n) => (
                <tr
                  key={n.id}
                  onClick={(e) => {
                    if (!e.target.closest('a')) location.hash = nodeLink(n)
                  }}
                >
                  <td className="node-cell">
                    <a className="machine-link" href={nodeLink(n)}>
                      <Machine role={n.role} muted={n.offline} />
                      <span>
                        <b>{n.name}</b>
                        <small>{n.device}</small>
                        <small className="mobile-role">{roles[n.role].name}</small>
                      </span>
                    </a>
                  </td>
                  <td className="role-col">
                    <Role role={n.role} />
                  </td>
                  <td className="state-col">
                    <State node={n} />
                  </td>
                  <td className="load-col">
                    <Utilization node={n} />
                  </td>
                  <td className="work-col">
                    <span>{work(n)}</span>
                  </td>
                  <td className="pay-col" title="Начислено за выбранный период">
                    {orv(cash.byNode[n.id])} <small>ORV</small>
                  </td>
                  <td className="go">
                    <CaretRightIcon size={16} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {pages(list)}
        </div>
      )}
    </section>
  )
}
export function Nodes() {
  const { state } = useUI()
  return (
    <>
      <PageTitle
        title="Мои узлы"
        subtitle={
          state.nodes.length
            ? state.nodes.length +
              ' ' +
              nodeWord(state.nodes.length) +
              ' · Показания на ' +
              clock(state.minute) +
              ' UTC'
            : ''
        }
      >
        {state.nodes.length > 0 && <AddButton />}
      </PageTitle>
      {state.nodes.length ? <NodeList /> : <NoNodes />}
    </>
  )
}
function VariantA() {
  const { state, cash } = useUI()
  const [filter, setFilter] = useState('')
  const current = state.nodes.some((n) => stateOf(n) === filter) ? filter : ''
  return (
    <>
      <div className="summary-grid">
        <Income data={cash} />
        <Ring nodes={state.nodes} selected={current} choose={(s) => setFilter(s === current ? '' : s)} />
      </div>
      <NodeList overview filter={current} setFilter={setFilter} />
    </>
  )
}
function VariantB() {
  const { state, cash } = useUI()
  return (
    <>
      <div className="toolbar">
        <h2>По ролям</h2>
        <Period />
      </div>
      <div className="role-grid">
        {roleKeys.map((role) => {
          const nodes = state.nodes.filter((x) => x.role === role)
          return (
            <section className="panel role-card" key={role}>
              <header>
                <div>
                  <h2>{roles[role].menu}</h2>
                  <p>{roles[role].subtitle}</p>
                </div>
                <Machine role={role} large />
              </header>
              <div className="stats">
                <Stat
                  name="Узлы в сети"
                  value={nodes.filter((n) => !n.offline).length + ' / ' + nodes.length}
                />
                <Stat name="Начислено" value={orv(sum(nodes, (n) => cash.byNode[n.id]))} unit="ORV" />
              </div>
              {nodes.map((n) => (
                <a key={n.id} className="card-link" href={nodeLink(n)}>
                  <b>{n.name}</b>
                  <State node={n} />
                  <CaretRightIcon />
                </a>
              ))}
              <More href={'#/' + role}>К разделу</More>
            </section>
          )
        })}
      </div>
    </>
  )
}
export function Issues({ compact = false, filter = 'all' }) {
  const { problems: all } = useUI()
  const problems = all.filter((p) => filter === 'all' || p.node.id === filter)
  if (!problems.length)
    return (
      <Notice title="Нет активных предупреждений" level="ok">
        Если узел потребует внимания, здесь появится причина.
      </Notice>
    )
  return (
    <div className="issues">
      {problems.map((p) => {
        const Icon = p.level === 'warn' ? WarningIcon : WarningCircleIcon
        return (
          <a key={p.node.id} className={'issue ' + p.level} href={nodeLink(p.node, p.tab)}>
            <Icon size={22} weight="duotone" />
            <div>
              <small>{p.node.name}</small>
              <b>{p.title}</b>
              {!compact && <p>{p.detail}</p>}
              <span>
                {p.action} <ArrowRightIcon size={15} />
              </span>
            </div>
          </a>
        )
      })}
    </div>
  )
}
function VariantC() {
  const { state, problems } = useUI()
  return (
    <div className="triage">
      <div>
        <Panel title="Требуют внимания" extra={<span className="count">{problems.length}</span>}>
          <Issues />
        </Panel>
        <Panel title="Доступность" className="triage-list">
          {state.nodes.map((n) => (
            <a key={n.id} href={nodeLink(n)}>
              <Machine role={n.role} muted={n.offline} />
              <b>{n.name}</b>
              <State node={n} />
            </a>
          ))}
        </Panel>
      </div>
      <Panel title="Последние события" extra={<More href="#/events">Весь журнал</More>}>
        <EventList items={state.entries.slice(0, 8)} />
      </Panel>
    </div>
  )
}
const variants = { A: 'Показатели', B: 'По ролям', C: 'Инциденты' }
function VariantBar({ variant, set }) {
  const change = (delta) => {
    const next = Object.keys(variants)[(Object.keys(variants).indexOf(variant) + delta + 3) % 3]
    const url = new URL(location.href)
    url.searchParams.set('variant', next)
    history.replaceState(null, '', url)
    set(next)
  }
  useEffect(() => {
    const key = (e) => {
      if (
        e.defaultPrevented ||
        e.altKey ||
        e.metaKey ||
        e.ctrlKey ||
        e.target.closest('input,textarea,select,[contenteditable],dialog') ||
        document.querySelector('dialog[open]')
      )
        return
      if (['ArrowRight', 'ArrowLeft'].includes(e.key)) {
        e.preventDefault()
        change(e.key === 'ArrowRight' ? 1 : -1)
      }
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  })
  return (
    <div className="variant-bar">
      <Tool icon={CaretLeftIcon} label="Предыдущий вариант" onClick={() => change(-1)} />
      <b>
        {variant} · {variants[variant]}
      </b>
      <Tool icon={CaretRightIcon} label="Следующий вариант" onClick={() => change(1)} />
    </div>
  )
}
export function Overview() {
  const { state } = useUI()
  const key = new URLSearchParams(location.search).get('variant')
  const variations = import.meta.env.DEV && Object.hasOwn(variants, key)
  const [variant, setVariant] = useState(variations ? key : 'A')
  return (
    <>
      <PageTitle title="Обзор узлов">{state.nodes.length > 0 && <AddButton />}</PageTitle>
      {!state.nodes.length ? (
        <NoNodes />
      ) : variant === 'B' ? (
        <VariantB />
      ) : variant === 'C' ? (
        <VariantC />
      ) : (
        <VariantA />
      )}
      {variations && <VariantBar variant={variant} set={setVariant} />}
    </>
  )
}
function NodeSelect({ value, set }) {
  const { state } = useUI()
  return (
    <Select value={value} label="Узел" onChange={set}>
      <option value="all">Все узлы</option>
      {state.nodes.map((n) => (
        <option key={n.id} value={n.id}>
          {n.name}
        </option>
      ))}
    </Select>
  )
}
function exportCSV(rows, hours) {
  const hourly = hours === 24
  const fields = [
    [hourly ? 'Дата и время, UTC' : 'Дата, UTC', 'Узел', 'Роль', 'Источник', 'ORV'],
    ...rows.map((r) => [
      dateAt(r.time)
        .toISOString()
        .slice(0, hourly ? 16 : 10)
        .replace('T', ' '),
      r.name,
      roles[r.role].name,
      r.source,
      orv(r.amount).replace(/\s/g, ''),
    ]),
  ]
  const text = fields
    .map((row) =>
      row
        .map(
          (v) =>
            '"' +
            String(v)
              .replace(/^[=+@-]/, "'$&")
              .replaceAll('"', '""') +
            '"',
        )
        .join(';'),
    )
    .join('\r\n')
  const url = URL.createObjectURL(new Blob(['\uFEFF', text], { type: 'text/csv;charset=utf-8;' }))
  const a = document.createElement('a')
  a.download = 'orvion-operator.csv'
  a.href = url
  a.click()
  setTimeout(() => URL.revokeObjectURL(url), 2000)
}
export function Earnings() {
  const { state, hours, cash } = useUI()
  const [id, setId] = useState('all')
  const [source, setSource] = useState('all')
  const current = state.nodes.some((n) => n.id === id) ? id : 'all'
  const data = useMemo(
    () => (current === 'all' ? cash : finance(state, hours, current)),
    [cash, state, hours, current],
  )
  const { pages, slice, reset } = usePage()
  useEffect(reset, [current, hours, source])
  const pending = sum(
    state.nodes.filter((n) => current === 'all' || n.id === current),
    due,
  )
  const rows = data.records
    .filter((r) => source === 'all' || r.source === source)
    .map((r) => {
      const n = state.nodes.find((n) => n.id === r.node)
      return { ...r, name: n.name, role: n.role }
    })
  return (
    <>
      <PageTitle title="Начисления">
        <NodeSelect value={current} set={setId} />
        <Button icon={DownloadSimpleIcon} disabled={!rows.length} onClick={() => exportCSV(rows, hours)}>
          Скачать CSV
        </Button>
      </PageTitle>
      <div className="summary-grid">
        <Income data={data} />
        <Panel title="Источники" className="source-panel" extra={<small>ORV</small>}>
          {Object.entries(data.sources).map(([name, value], i) => (
            <button
              key={name}
              className="source"
              aria-pressed={source === name}
              onClick={() => setSource((v) => (v === name ? 'all' : name))}
            >
              <i style={{ background: 'var(--' + ['blue', 'purple', 'teal'][i] + ')' }} />
              {name}
              <b>{orv(value)}</b>
            </button>
          ))}
          <div className="pending">
            <ClockIcon size={18} />
            Ожидает оплаты<b>{orv(pending)}</b>
          </div>
        </Panel>
      </div>
      <div className="toolbar">
        <h2>История начислений</h2>
        <Select label="Источник начислений" value={source} onChange={setSource}>
          <option value="all">Все источники</option>
          {Object.keys(data.sources).map((s) => (
            <option key={s}>{s}</option>
          ))}
        </Select>
      </div>
      <div className="frame">
        {rows.length ? (
          <>
            <table className="history">
              <thead>
                <tr>
                  <th>{hours === 24 ? 'Время' : 'Дата'} · UTC</th>
                  <th>Узел</th>
                  <th>Роль</th>
                  <th>Источник</th>
                  <th>Начислено</th>
                </tr>
              </thead>
              <tbody>
                {slice(rows).map((r, i) => (
                  <tr key={i}>
                    <td>{r.stamp}</td>
                    <td>
                      <a className="text-link" href={'#/nodes/' + r.node}>
                        {r.name}
                      </a>
                      <small>{r.source}</small>
                    </td>
                    <td>
                      <Role role={r.role} />
                    </td>
                    <td>{r.source}</td>
                    <td>{orv(r.amount)} ORV</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {pages(rows)}
          </>
        ) : (
          <Empty
            title="Начислений нет"
            body="За выбранный период нет записей с такими фильтрами."
            icon={CoinsIcon}
          />
        )}
      </div>
      <p className="footnote">
        За 24 часа показаны суммы по часам. За 7 и 30 дней — по датам. Суммы в ожидании не входят в итог.
      </p>
    </>
  )
}
export function Events() {
  const { state, problems } = useUI()
  const [id, setId] = useState('all'),
    [q, setQ] = useState(''),
    [level, setLevel] = useState('all')
  const { pages, slice, reset } = usePage()
  const items = state.entries.filter(
    (e) =>
      (id === 'all' || e.node === id) &&
      (level === 'all' ||
        (level === 'problems' ? ['error', 'warn'].includes(e.level) : e.level === level)) &&
      e.text.toLowerCase().includes(q.toLowerCase().trim()),
  )
  return (
    <>
      <PageTitle title="События" subtitle={'30 декабря · ' + clock(state.minute) + ' UTC'}>
        <NodeSelect
          value={id}
          set={(v) => {
            setId(v)
            reset()
          }}
        />
      </PageTitle>
      {problems.some((p) => id === 'all' || id === p.node.id) && (
        <div className="event-issues">
          <Issues filter={id} />
        </div>
      )}
      <div className="toolbar">
        <h2>Журнал</h2>
        <div className="filters">
          <Search
            value={q}
            set={(v) => {
              setQ(v)
              reset()
            }}
            placeholder="Поиск событий"
          />
          <Select
            label="Уровень события"
            value={level}
            onChange={(v) => {
              setLevel(v)
              reset()
            }}
          >
            <option value="all">Все события</option>
            <option value="problems">Проблемы</option>
            <option value="ok">Успешные</option>
            <option value="info">Уведомления</option>
          </Select>
        </div>
      </div>
      <Panel className="event-panel">
        <EventList items={slice(items)} />
        {pages(items)}
      </Panel>
    </>
  )
}
