import { useState, useRef, useEffect } from 'react'
import {
  PlusIcon,
  CaretRightIcon,
  CaretLeftIcon,
  ArrowDownIcon,
  ArrowUpIcon,
  ArrowsDownUpIcon,
  SlidersHorizontalIcon,
  DotsThreeIcon,
  CopyIcon,
  PushPinIcon,
  PushPinSlashIcon,
  EyeIcon,
  StackIcon,
  ImagesIcon,
  VaultIcon,
  RowsIcon,
  SquaresFourIcon,
  ColumnsIcon,
  ArrowRightIcon,
  DownloadSimpleIcon,
} from '@phosphor-icons/react'
import { orderStates, money, orv, qty, UNIT } from './model.js'
import {
  Btn,
  IconBtn,
  Badge,
  Search,
  Select,
  Empty,
  Modal,
  Trend,
  Pairs,
  useSession,
  routeOrder,
  routeOrders,
  picture,
  Paginator,
} from './ui.jsx'

function Metric({ name, children, tone, icon: Icon, history, type }) {
  return (
    <div className="metric">
      <div>
        <h3>
          <Icon size={17} weight="regular" />
          {name}
        </h3>
        <b>{children}</b>
      </div>
      <Trend label={name + ' за сутки'} type={type} data={history} tone={tone} />
    </div>
  )
}

function Summary({ orders }) {
  const active = orders.filter((o) => !o.s.done).length
  const accepted = orders.reduce((sum, o) => sum + o.s.accepted, 0)
  const reserve = orders.reduce((sum, o) => sum + o.s.reserve, 0)
  return (
    <section className="metrics" aria-label="Сводка по всем заказам с графиками за сутки">
      <Metric
        name="Активные заказы"
        icon={StackIcon}
        tone="blue"
        history={[2, 2, 3, 3, 2, 2, 3, 4, 4, 3, 4, 4, 5, 5, 4, 4, 5, 5, 4, 4, 5, 5, active]}
      >
        {active}
      </Metric>
      <Metric
        name="Принято кадров"
        icon={ImagesIcon}
        tone="green"
        type="bar"
        history={[8, 4, 12, 14, 9, 18, 11, 14, 22, 15, 25, 12, 19, 24, 17, 33, 28, 24, 37, 30, 39, 35]}
      >
        {qty(accepted)}
      </Metric>
      <Metric
        name="В резерве"
        icon={VaultIcon}
        tone="purple"
        history={[
          36,
          38,
          33,
          34,
          54,
          52,
          50,
          62,
          57,
          54,
          66,
          65,
          75,
          68,
          63,
          69,
          62,
          58,
          78,
          74,
          83,
          75,
          reserve / UNIT,
        ]}
      >
        {money(reserve)} <small>ORV</small>
      </Metric>
    </section>
  )
}

function OrderProgress({ order }) {
  const { accepted, count, done } = order.s
  return (
    <div className="order-progress">
      <span>
        <b>{accepted}</b> / {qty(count)}
      </span>
      <progress
        aria-label={'Принято кадров · ' + order.title}
        value={accepted}
        max={count}
        className={done ? 'complete' : ''}
      />
    </div>
  )
}

function RowActions({ order: o }) {
  const { duplicate, pin, notify } = useSession()
  const [open, setOpen] = useState(false)
  const [above, setAbove] = useState(false)
  const ref = useRef()
  const button = useRef()
  useEffect(() => {
    if (!open) return
    const cancel = (e) => {
      if (!ref.current.contains(e.target)) setOpen(false)
    }
    const escape = (e) => {
      if (e.key === 'Escape') {
        setOpen(false)
        button.current?.focus()
      }
    }
    window.addEventListener('pointerdown', cancel)
    window.addEventListener('keydown', escape)
    window.addEventListener('focusin', cancel)
    return () => {
      window.removeEventListener('pointerdown', cancel)
      window.removeEventListener('keydown', escape)
      window.removeEventListener('focusin', cancel)
    }
  }, [open])
  return (
    <div className="menu-wrap" ref={ref} onClick={(e) => e.stopPropagation()}>
      <button
        ref={button}
        type="button"
        className="icon-btn more-btn"
        aria-label={'Действия · ' + o.title}
        aria-expanded={open}
        onClick={() => {
          setAbove(button.current.getBoundingClientRect().bottom > innerHeight - 202)
          setOpen(!open)
        }}
      >
        <DotsThreeIcon size={23} weight="bold" />
      </button>
      {open && (
        <div className={'popup' + (above ? ' above' : '')} onClick={() => setOpen(false)}>
          <a href={routeOrder(o.id)}>
            <EyeIcon />
            Открыть заказ
          </a>
          {o.s.ready > 0 && (
            <a href={routeOrder(o.id) + '?filter=ready'}>
              <DownloadSimpleIcon />К скачиванию ({o.s.ready})
            </a>
          )}
          <button onClick={() => duplicate(o)}>
            <CopyIcon />
            Создать копию
          </button>
          <button
            onClick={() => {
              pin(o.id)
              notify(o.pinned ? 'Заказ откреплён' : 'Заказ закреплён')
            }}
          >
            {o.pinned ? <PushPinSlashIcon /> : <PushPinIcon />}
            {o.pinned ? 'Открепить' : 'Закрепить'}
          </button>
        </div>
      )}
    </div>
  )
}

function jumpTo(o, tab) {
  return routeOrder(o.id) + (['ready', 'disputed', 'missing'].includes(tab) ? '?filter=' + tab : '')
}

function TableView({ list, tab, sort, update }) {
  const { go } = useSession()
  const head = (title, field) => {
    const selected = sort === field || sort === '-' + field
    const Icon = selected ? (sort.startsWith('-') ? ArrowDownIcon : ArrowUpIcon) : ArrowsDownUpIcon
    return (
      <th scope="col" aria-sort={selected ? (sort === field ? 'ascending' : 'descending') : undefined}>
        <button className="sort" onClick={() => update({ sort: sort === field ? '-' + field : field })}>
          {title}
          <Icon size={13} />
        </button>
      </th>
    )
  }
  return (
    <div className="table-surface">
      <table className="jobs">
        <thead>
          <tr>
            {head('Заказ', 'title')}
            <th scope="col">Статус</th>
            {head('Принято кадров', 'progress')}
            {head('Оплачено', 'spent')}
            <th scope="col">Срок</th>
            <th aria-label="Действия" />
          </tr>
        </thead>
        <tbody>
          {list.map((o) => {
            const to = jumpTo(o, tab)
            return (
              <tr
                key={o.id}
                onClick={(event) => {
                  if (!event.target.closest('a,button')) go(to)
                }}
              >
                <td>
                  <a className="job-title" href={to}>
                    <img src={picture(o.scene)} alt="" />
                    <span>
                      <b>{o.title}</b>
                      <small>
                        <span className="mono">{o.id}</span>
                        <span className="separator">·</span>Blender {o.device.toUpperCase()}
                      </small>
                    </span>
                  </a>
                </td>
                <td className="status-cell">
                  <Badge value={orderStates[o.s.status]} />
                </td>
                <td className="progress-cell">
                  <OrderProgress order={o} />
                </td>
                <td className="cost-cell">
                  <span>{money(o.s.spent)}</span> <small>ORV</small>
                </td>
                <td className="due-cell">{o.due}</td>
                <td className="action-cell">
                  <RowActions order={o} />
                </td>
              </tr>
            )
          })}
        </tbody>
      </table>
    </div>
  )
}

function Gallery({ list, tab }) {
  return (
    <div className="order-grid">
      {list.map((o) => (
        <article className="job-card" key={o.id}>
          <a href={jumpTo(o, tab)}>
            <img src={picture(o.scene)} alt="" />
            <div>
              <b>{o.title}</b>
              <span>
                {o.id} · Blender {o.device.toUpperCase()}
              </span>
            </div>
          </a>
          <div className="job-card-body">
            <div className="row-between">
              <Badge value={orderStates[o.s.status]} />
              <RowActions order={o} />
            </div>
            <OrderProgress order={o} />
            <div className="row-between note">
              <span>{orv(o.s.spent)}</span>
              <span>{o.due}</span>
            </div>
          </div>
        </article>
      ))}
    </div>
  )
}

function Inspector({ list, tab }) {
  const [selected, setSelected] = useState('')
  const o = list.find((x) => x.id === selected) || list[0]
  return (
    <div className="inspector panel">
      <div className="inspection-list">
        {list.map((row) => (
          <button
            type="button"
            className="job-title"
            key={row.id}
            aria-pressed={row === o}
            onClick={() => setSelected(row.id)}
          >
            <img alt="" src={picture(row.scene)} />
            <span>
              <b>{row.title}</b>
              <small>
                {row.id} · {orderStates[row.s.status][0]}
              </small>
            </span>
          </button>
        ))}
      </div>
      <div className="inspection-content" aria-live="polite">
        <img src={picture(o.scene)} alt="" />
        <div className="row-between">
          <h2>{o.title}</h2>
          <RowActions order={o} />
        </div>
        <Pairs
          items={[
            ['Принято', o.s.accepted + ' из ' + o.s.count],
            ['Оплачено', orv(o.s.spent)],
            ['В резерве', orv(o.s.reserve)],
            ['Срок', o.due],
          ]}
        />
        <Btn href={jumpTo(o, tab)} kind="primary">
          Открыть заказ
          <ArrowRightIcon />
        </Btn>
      </div>
    </div>
  )
}

const variants = [
  ['A', 'Таблица', RowsIcon],
  ['B', 'Галерея', SquaresFourIcon],
  ['C', 'Просмотр', ColumnsIcon],
]
const reviewMode = import.meta.env.DEV && new URLSearchParams(location.search).has('variant')
function ViewChoice({ mode, change }) {
  return (
    <div className="segmented layout-options" aria-label="Вид заказов" role="group">
      {variants.map(([key, title, Icon]) => (
        <IconBtn
          key={key}
          label={title}
          icon={Icon}
          size={18}
          aria-pressed={mode === key}
          onClick={() => change(key)}
        />
      ))}
    </div>
  )
}

// Optional developer review of the same list in three layouts, via ?variant=A|B|C.
function PrototypeSwitcher({ mode, change }) {
  const current = variants.findIndex((v) => v[0] === mode)
  const move = (by) => change(variants[(current + 3 + by) % 3][0])
  useEffect(() => {
    const keys = (event) => {
      if (
        event.target.closest('input,textarea,select,button,dialog,[contenteditable]') ||
        event.metaKey ||
        event.ctrlKey ||
        event.altKey ||
        event.shiftKey
      )
        return
      if (event.key === 'ArrowLeft') move(-1)
      if (event.key === 'ArrowRight') move(1)
    }
    window.addEventListener('keydown', keys)
    return () => window.removeEventListener('keydown', keys)
  })
  return (
    <div className="switcher">
      <IconBtn icon={CaretLeftIcon} label="Предыдущий вид" onClick={() => move(-1)} />
      {mode} · {variants[current][1]}
      <IconBtn icon={CaretRightIcon} label="Следующий вид" onClick={() => move(1)} />
    </div>
  )
}

const sorters = {
  title: (a, b) => a.title.localeCompare(b.title, 'ru'),
  progress: (a, b) => a.s.accepted / a.s.count - b.s.accepted / b.s.count,
  spent: (a, b) => a.s.spent - b.s.spent,
}
const predicates = {
  all: () => true,
  active: (o) => !o.s.done,
  done: (o) => o.s.done,
  ready: (o) => o.s.ready > 0,
  disputed: (o) => o.s.disputed > 0,
  missing: (o) => o.s.missing > 0,
}
const names = {
  all: 'Все',
  active: 'Активные',
  done: 'Завершённые',
  ready: 'К скачиванию',
  disputed: 'Споры',
  missing: 'Оплачено, но не скачано',
}
const tabHref = (key) => (key === 'all' ? routeOrders : routeOrders + '?filter=' + key)

export function Orders() {
  const { orders, route, filters, setFilters, go } = useSession()
  const [filterOpen, setFilterOpen] = useState(false)
  const [temporary, setTemporary] = useState({})
  const param = new URLSearchParams(location.search).get('variant')
  const mode = filters.mode || (variants.some((v) => v[0] === param) ? param : 'A')
  const change = (key) => {
    setFilters((f) => ({ ...f, mode: key }))
    if (!reviewMode) return
    const url = new URL(location.href)
    url.searchParams.set('variant', key)
    try {
      history.replaceState(null, '', url)
    } catch {
      /* file previews can disallow replaceState */
    }
  }
  const selected = route.params.get('filter')
  const tab = Object.hasOwn(predicates, selected) ? selected : 'all'
  const tabs = ['all', 'active', 'done']
  const update = (patch) => setFilters((f) => ({ ...f, page: 1, ...patch }))
  const reset = () => {
    update({ query: '', pinned: false, device: '', sort: 'new' })
    go(routeOrders)
  }
  const { device, query, pinned, sort } = filters
  const q = query.trim().toLowerCase()
  const matches = orders.filter(
    (o) =>
      (!device || device === o.device) &&
      (!pinned || o.pinned) &&
      [o.title, o.id, 'Blender ' + o.device].some((value) => value.toLowerCase().includes(q)),
  )
  const list = matches.filter(predicates[tab])
  const rule = sorters[sort.replace('-', '')]
  if (rule) list.sort((a, b) => rule(a, b) * (sort[0] === '-' ? -1 : 1))
  const page = Math.max(1, Math.min(filters.page, Math.ceil(list.length / 8)))
  const rows = list.slice((page - 1) * 8, page * 8)
  const View = mode === 'A' ? TableView : mode === 'B' ? Gallery : Inspector
  const filterOn = !!device || pinned || !tabs.includes(tab)
  return (
    <>
      <div className="page-head">
        <h1>Заказы</h1>
        <Btn kind="primary" href="#/orders/new" icon={PlusIcon}>
          Создать заказ
        </Btn>
      </div>
      <Summary orders={orders} />
      <div className="list-tools">
        <nav className="tabs" aria-label="Статус заказа">
          {tabs.map((key) => (
            <a
              aria-current={tab === key ? 'page' : undefined}
              href={tabHref(key)}
              key={key}
              onClick={() => update({})}
            >
              {names[key]}
              <span>{matches.filter(predicates[key]).length}</span>
            </a>
          ))}
        </nav>
        <div className="search-row">
          <Search value={query} onChange={(value) => update({ query: value })} placeholder="Поиск заказов" />
          <Btn
            className={'filter-btn' + (filterOn ? ' highlighted' : '')}
            icon={SlidersHorizontalIcon}
            onClick={() => {
              setTemporary({ device, pinned, sort, tab })
              setFilterOpen(true)
            }}
            aria-label="Фильтры"
          >
            <span>Фильтры</span>
          </Btn>
          <ViewChoice mode={mode} change={change} />
        </div>
      </div>
      {filterOn && (
        <div className="active-filter">
          <span>
            {[!tabs.includes(tab) && names[tab], device && device.toUpperCase(), pinned && 'Закреплённые']
              .filter(Boolean)
              .join(' · ')}
          </span>
          <button type="button" className="link" onClick={reset}>
            Сбросить фильтры
          </button>
        </div>
      )}
      {rows.length ? (
        <>
          <View list={rows} tab={tab} sort={sort} update={update} />
          <Paginator unit="" page={page} total={list.length} setPage={(page) => update({ page })} />
        </>
      ) : (
        <Empty
          title={tab === 'disputed' && !query ? 'Открытых споров нет' : 'Заказы не найдены'}
          action={<Btn onClick={reset}>Показать все заказы</Btn>}
        >
          Измените условия поиска или фильтры.
        </Empty>
      )}
      {filterOpen && (
        <Modal
          title="Фильтры заказов"
          close={() => setFilterOpen(false)}
          footer={
            <>
              <Btn
                onClick={() => {
                  reset()
                  setFilterOpen(false)
                }}
              >
                Сбросить
              </Btn>
              <Btn
                kind="primary"
                onClick={() => {
                  const { tab: nextTab, ...next } = temporary
                  update(next)
                  go(tabHref(nextTab))
                  setFilterOpen(false)
                }}
              >
                Применить
              </Btn>
            </>
          }
        >
          <label>
            Состояние
            <Select value={temporary.tab} onChange={(e) => setTemporary({ ...temporary, tab: e.target.value })}>
              {Object.entries(names).map(([key, title]) => (
                <option key={key} value={key}>
                  {title}
                </option>
              ))}
            </Select>
          </label>
          <label>
            Устройство
            <Select
              value={temporary.device}
              onChange={(e) => setTemporary({ ...temporary, device: e.target.value })}
            >
              <option value="">Все устройства</option>
              <option value="gpu">GPU</option>
              <option value="cpu">CPU</option>
            </Select>
          </label>
          <label>
            Сортировка
            <Select
              value={temporary.sort}
              onChange={(e) => setTemporary({ ...temporary, sort: e.target.value })}
            >
              <option value="new">Сначала новые</option>
              <option value="title">По названию</option>
              <option value="-title">По названию в обратном порядке</option>
              <option value="spent">Сначала дешевле</option>
              <option value="-spent">Сначала дороже</option>
              <option value="progress">Меньше готовых кадров</option>
              <option value="-progress">Больше готовых кадров</option>
            </Select>
          </label>
          <label className="check">
            <input
              type="checkbox"
              checked={temporary.pinned}
              onChange={(e) => setTemporary({ ...temporary, pinned: e.target.checked })}
            />
            Только закреплённые
          </label>
        </Modal>
      )}
      {reviewMode && <PrototypeSwitcher mode={mode} change={change} />}
    </>
  )
}
