import { displayFrame } from './render/terms.js'
import { useId, useState } from 'react'
import {
  ArrowsOutSimpleIcon,
  CheckCircleIcon,
  CpuIcon,
  FilmStripIcon,
  FlaskIcon,
  GraphicsCardIcon,
  MemoryIcon,
  PlanetIcon,
  WalletIcon,
  HardDrivesIcon,
  PlusIcon,
} from '@phosphor-icons/react'
import { Header, Card, Dialog } from '../Workspace.jsx'
import { useSim } from '../session.jsx'
import { Bar, Empty, EventLine, KPI, More, roleColors, roleIcons } from './parts.jsx'
import { cash, jobId, nameOf, number, pct, types } from './model.js'

const point = (angle, rx, ry) => [340 + Math.cos(angle) * rx, 166 + Math.sin(angle) * ry]
const rings = [
  [105, 61],
  [189, 107],
  [272, 145],
]
function layout(nodes) {
  const n = nodes.length
  const groups =
    n < 9
      ? [n]
      : n < 21
        ? [Math.round(n * 0.35), Math.round(n * 0.65)]
        : [Math.round(n * 0.18), Math.round(n * 0.34), 0]
  groups[groups.length - 1] = n - groups.slice(0, -1).reduce((a, b) => a + b, 0)
  let offset = 0
  return groups.map((count, idx) => {
    const group = Array.from({ length: count }, (_, i) => {
      const theta = (2 * Math.PI * (i + 0.5 * (idx % 2))) / count + (idx - 0.5) * 0.12
      const [x, y] = point(theta, ...rings[groups.length === 1 ? 1 : idx])
      return { x, y, node: nodes[offset + i], theta }
    })
    offset += count
    return group
  })
}
function MapView({ net, select, large }) {
  const { nodes } = net
  const uid = useId().replaceAll(':', '')
  const [hover, setHover] = useState(null)
  const groups = layout(nodes)
  const size = nodes.length > 130 ? 4.5 : nodes.length > 68 ? 7 : 11
  const hit = nodes.length > 68 ? size + 1.4 : size + 3.5
  const focus = groups.flat().find((p) => p.node.id === hover)
  const palette = (n) => (n.online ? roleColors[n.kind] : 'red')
  return (
    <div className={'nl-map' + (large ? ' large' : '')} onMouseLeave={() => setHover(null)}>
      <svg viewBox="0 0 680 332" role="group" aria-label="Связи нод">
        <defs>
          <radialGradient id={uid + '-halo'}>
            <stop offset="0%" stopColor="var(--primary)" stopOpacity=".14" />
            <stop offset="100%" stopColor="var(--primary)" stopOpacity="0" />
          </radialGradient>
          <linearGradient id={uid + '-hub'} x1="0%" x2="95%" y1="0%" y2="100%">
            <stop stopColor="#6696ff" />
            <stop offset=".48" stopColor="#376df1" />
            <stop offset="1" stopColor="#1645c1" />
          </linearGradient>
        </defs>
        <ellipse cx="340" cy="166" rx="314" ry="164" fill={'url(#' + uid + '-halo)'} />
        {rings.map(([rx, ry]) => (
          <ellipse key={rx} cx="340" cy="166" rx={rx} ry={ry} fill="none" className="nl-orbit" />
        ))}
        {groups.map((group, ring) =>
          group.map(({ x, y, node, theta }, idx) => {
            const prev = groups[ring - 1] || [{ x: 340, y: 166 }]
            const anchors = prev.slice().sort((a, b) => Math.cos(theta - b.theta) - Math.cos(theta - a.theta))
            const to = anchors.slice(0, ring && idx % 3 === 0 ? 2 : 1)
            return (
              <g key={node.id} className={'nl-link-lines nl-' + palette(node)}>
                {to.map((p, i) => (
                  <line
                    key={i}
                    x1={p.x}
                    y1={p.y}
                    x2={x}
                    y2={y}
                    className={hover === node.id ? 'focus' : node.active ? 'busy' : ''}
                  />
                ))}
              </g>
            )
          }),
        )}
        <g transform="translate(340 166)">
          <circle r="44" fill="var(--blue)" opacity=".055" />
          <circle r="36" stroke="var(--blue)" strokeOpacity=".25" fill="var(--surface)" strokeWidth="1" />
          <circle r="30" fill={'url(#' + uid + '-hub)'} className="nl-center" />
          <PlanetIcon weight="fill" color="white" size={36} x={-18} y={-18} />
        </g>
        {groups.flat().map(({ x, y, node: n }) => {
          const Icon = roleIcons[n.kind]
          return (
            <g
              key={n.id}
              transform={'translate(' + x + ' ' + y + ')'}
              className={
                'nl-point nl-' + palette(n) + (n.active ? ' active' : '') + (n.id === hover ? ' focus' : '')
              }
              tabIndex="0"
              role="button"
              aria-label={'Нода ' + n.id + ' · ' + n.name}
              onFocus={() => setHover(n.id)}
              onBlur={() => setHover(null)}
              onMouseEnter={() => setHover(n.id)}
              onClick={() => select(n.id)}
              onKeyDown={(e) => {
                if (['Enter', ' '].includes(e.key)) {
                  e.preventDefault()
                  select(n.id)
                }
              }}
            >
              <circle className="nl-halo" r={hit + 1} />
              <circle r={size} className="nl-star" />
              {size >= 10 ? <Icon weight="bold" x={-6.8} y={-6.8} size={13.6} /> : null}
            </g>
          )
        })}
      </svg>
      {focus && (
        <span
          className="nl-tooltip"
          style={{
            left: Math.max(20, Math.min(80, (100 * focus.x) / 680)) + '%',
            top: (focus.y / 332) * 100 + '%',
          }}
        >
          {focus.node.name} ·{' '}
          {focus.node.active
            ? jobId(focus.node.active.job) + ' / ' + displayFrame(net, focus.node.active)
            : types[focus.node.kind]}
        </span>
      )}
    </div>
  )
}

function Resources({ nodes }) {
  const up = nodes.filter((n) => n.online)
  const sum = (list, fn) => list.reduce((acc, n) => acc + fn(n), 0)
  const compute = up.filter((n) => n.kind === 'compute')
  const active = compute.filter((n) => n.active)
  const rows = [
    [GraphicsCardIcon, 'GPU', active.length, compute.length, 'слотов', 'blue'],
    [CpuIcon, 'CPU', sum(active, (n) => Math.min(4, n.cores)), sum(up, (n) => n.cores), 'ядер', 'purple'],
    [MemoryIcon, 'Память', sum(active, (n) => Math.min(8, n.ram)), sum(up, (n) => n.ram), 'ГБ', 'teal'],
    [
      HardDrivesIcon,
      'Хранилище',
      sum(active, (n) => Math.min(2, n.disk)),
      sum(up, (n) => n.disk),
      'ГБ',
      'orange',
    ],
  ]
  return (
    <Card
      title="Загрузка ресурсов"
      extra={
        <small title="На один активный рендер приходится до 4 ядер, 8 ГБ памяти и 2 ГБ диска.">Модель</small>
      }
      cls="nl-resources"
    >
      {rows.map(([Icon, label, a, b, unit, tone]) => (
        <div key={label} title={number(a) + ' из ' + number(b) + ' ' + unit}>
          <span>
            <Icon size={18} />
            {label}
            <b>{a > 0 && pct(a, b) === 0 ? '<1' : pct(a, b)}%</b>
          </span>
          <Bar tone={tone} value={a ? Math.max(1, pct(a, b)) : 0} />
        </div>
      ))}
    </Card>
  )
}

export function Network({ open }) {
  const { state: s } = useSim()
  const { nodes, orders, plan, stats } = s.net
  const sum = s.summary
  const online = nodes.filter((n) => n.online).length
  const pending = orders.filter((o) => o.state === 'approval').length
  const active = orders.filter((o) => o.state === 'active')
  const [expand, setExpand] = useState(false)
  const select = (id) => {
    setExpand(false)
    open('node', id)
  }
  const recent = s.recent
    .slice()
    .reverse()
    .filter((e, i, all) => i === 0 || e.kind !== all[i - 1].kind || e.time !== all[i - 1].time)
    .slice(0, 6)
  const legend = (
    <div className="nl-legend">
      {Object.entries(types).map(([key, title]) => (
        <span key={key} className={'nl-' + roleColors[key]}>
          <i />
          {title} <b>{nodes.filter((n) => n.kind === key && n.online).length}</b>
        </span>
      ))}
      {online < nodes.length && (
        <span className="nl-red">
          <i />
          Офлайн <b>{nodes.length - online}</b>
        </span>
      )}
    </div>
  )
  return (
    <>
      <Header
        title="Обзор сети"
        subtitle={
          <>
            {s.net.admission ? 'Admission Lab' : nameOf(plan.scenario)} <span className="nl-sep">·</span> Seed{' '}
            {plan.seed} <span className="nl-sep">·</span>{' '}
            {s.playing
              ? 'Идёт расчёт'
              : !orders.length
                ? 'Нет заказов'
                : sum.complete
                  ? 'Завершён'
                  : 'На паузе'}
          </>
        }
      >
        {s.net.admission ? (
          <a className="btn" href="#/admission">
            К очереди допуска
          </a>
        ) : (
          <button className="btn" onClick={() => open('createOrder')}>
            <PlusIcon size={16} />
            Создать заказ
          </button>
        )}
        <a className="btn primary" href="#/scenarios">
          <FlaskIcon size={18} />
          Новый запуск
        </a>
      </Header>
      <KPI
        items={[
          [
            'Ноды в сети',
            <>
              {online}
              <em> / {nodes.length}</em>
            </>,
            online === nodes.length ? 'Все ноды на связи' : nodes.length - online + ' вне сети',
            GraphicsCardIcon,
            'blue',
          ],
          [
            'Активные заказы',
            number(active.length),
            pending ? 'Ждут резерва · ' + pending : 'Заказчики · ' + s.net.customers.length,
            FilmStripIcon,
            'purple',
          ],
          [
            'Оплачено кадров',
            <>
              {number(stats.paid)}
              <em> / {number(sum.frames)}</em>
            </>,
            pct(stats.paid, sum.frames) + '% от общего объёма',
            CheckCircleIcon,
            'green',
          ],
          [
            'В резерве',
            <>
              {cash(sum.balance.reserved, false)} <em>ORV</em>
            </>,
            'Выплаты · ' + cash(sum.balance.paid),
            WalletIcon,
            'orange',
          ],
        ]}
      />
      <div className="nl-columns">
        <Card
          title="Карта сети"
          cls="nl-topology"
          extra={
            <button className="sr-tool" aria-label="Развернуть карту" onClick={() => setExpand(true)}>
              <ArrowsOutSimpleIcon size={18} />
            </button>
          }
        >
          <MapView net={s.net} select={select} />
          {legend}
        </Card>
        <Card title="События" extra={<More to="timeline">Все</More>} cls="nl-feed">
          {recent.map((e) => (
            <EventLine
              key={e.id}
              event={e}
              net={s.net}
              compact
              onClick={() => {
                location.hash = '#/timeline/' + e.id
              }}
            />
          ))}
        </Card>
        <Card title="Заказы" extra={<More to="orders">Все заказы</More>} cls="nl-brief">
          {!orders.length && <Empty>Создайте первый заказ в Web.</Empty>}
          {[...orders]
            .reverse()
            .sort((a, b) => Number(b.state === 'approval') - Number(a.state === 'approval'))
            .slice(0, 4)
            .map((o) => (
              <button className="nl-short-order" key={o.id} onClick={() => open('order', o.id)}>
                <span>{jobId(o.id)}</span>
                <b>{o.title}</b>
                <Bar value={pct(o.paid, o.count)} />
                <small>
                  {number(o.paid)} / {number(o.count)}
                </small>
              </button>
            ))}
        </Card>
        <Resources nodes={nodes} />
      </div>
      {expand && (
        <Dialog cls="nl-large" title="Карта сети" close={() => setExpand(false)}>
          <MapView large net={s.net} select={select} />
          {legend}
        </Dialog>
      )}
    </>
  )
}
