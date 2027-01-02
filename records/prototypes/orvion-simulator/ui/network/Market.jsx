import { displayFrame } from './render/terms.js'
import { useState, useId } from 'react'
import {
  ChartLineUpIcon,
  GraphicsCardIcon,
  FilmStripIcon,
  PlusIcon,
  GavelIcon,
  TagIcon,
  CaretRightIcon,
  ArrowRightIcon,
  PencilSimpleIcon,
  StorefrontIcon,
} from '@phosphor-icons/react'
import { useSim } from '../session.jsx'
import { Header, Card, Badge } from '../Workspace.jsx'
import { Bar, Glyph, KPI, Find, Listing, Switch, More, Empty } from './parts.jsx'
import { cash, clock, number, jobId, pct } from './model.js'
import { openBid, freeBid, auctionLink } from './trading.js'

// A single scale for every series. A dot is an observed value. Empty intervals are not zeroes.
export function Plot({ samples, series, format, timeLabel, label }) {
  const id = useId()
  const [cursor, hover] = useState(null)
  const seriesData = series.map(([name, color, get]) => ({ name, color, values: samples.map(get) }))
  const values = seriesData.flatMap((s) => s.values).filter(Number.isFinite)
  if (!values.length) return <Empty>Пока нет данных. Запустите часы или измените условия.</Empty>
  const min = Math.min(...values),
    max = Math.max(...values)
  const range = max - min || Math.max(1, max * 0.25)
  const lo = Math.max(0, min - range * 0.16),
    hi = max + range * 0.16
  const n = samples.length
  const index = Math.min(n - 1, cursor ?? n - 1)
  const x = (i) => (n === 1 ? 50 : (i * 100) / (n - 1))
  const y = (value) => 100 - (100 * (value - lo)) / (hi - lo)
  const labels = [...new Set([0, Math.floor((n - 1) / 2), n - 1])]
  return (
    <div className="mx-plot">
      <div className="mx-chart">
        <div className="mx-axis">
          {[0, 1, 2, 3, 4].map((i) => (
            <span key={i}>{format(hi - ((hi - lo) * i) / 4)}</span>
          ))}
        </div>
        <div
          className="mx-area"
          onPointerMove={(e) => {
            const r = e.currentTarget.getBoundingClientRect()
            hover(Math.max(0, Math.round(((e.clientX - r.left) / r.width) * (n - 1))))
          }}
          onPointerLeave={() => hover(null)}
        >
          <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
            <defs>
              <linearGradient id={'fill' + id} x1="0" x2="0" y1="0" y2="1">
                <stop stopColor={'var(--' + series[0][1] + ')'} stopOpacity=".17" />
                <stop offset="1" stopColor={'var(--' + series[0][1] + ')'} stopOpacity=".015" />
              </linearGradient>
            </defs>
            {[0, 25, 50, 75, 100].map((row) => (
              <path d={'M0 ' + row + 'H100'} className="mx-grid" key={row} />
            ))}
            {seriesData.map(({ name, color, values }, ix) => {
              const points = values.flatMap((v, i) => (Number.isFinite(v) ? [[x(i), y(v)]] : []))
              if (!points.length) return null
              const line = 'M' + points.map((p) => p.join(' ')).join(' L')
              return (
                <g key={name}>
                  {!ix && <path d={line + ' V100 H' + points[0][0] + ' Z'} fill={'url(#fill' + id + ')'} />}
                  <path
                    d={line}
                    className="mx-line"
                    fill="none"
                    stroke={'var(--' + color + ')'}
                    strokeDasharray={ix ? '5 4' : undefined}
                  />
                </g>
              )
            })}
          </svg>
          <i className="mx-guide" style={{ left: x(index) + '%' }} />
          {seriesData.map(({ name, color, values }, ix) =>
            values.map(
              (v, i) =>
                Number.isFinite(v) &&
                (i === index || (!ix && n <= 30)) && (
                  <i
                    key={name + i}
                    className={'mx-mark' + (i === index ? ' focus' : '')}
                    style={{ left: x(i) + '%', top: y(v) + '%', background: 'var(--' + color + ')' }}
                  />
                ),
            ),
          )}
          <input
            className="mx-scrub"
            type="range"
            aria-label={label}
            min="0"
            max={n - 1}
            value={index}
            aria-valuetext={
              timeLabel(samples[index]) +
              ' ' +
              seriesData
                .map((s) => s.name + ' ' + (s.values[index] == null ? '—' : format(s.values[index])))
                .join(' ')
            }
            onChange={(e) => hover(+e.target.value)}
            onBlur={() => hover(null)}
          />
          <div className="mx-stamps">
            {labels.map((i) => (
              <span key={i}>{timeLabel(samples[i])}</span>
            ))}
          </div>
        </div>
      </div>
      <div className="mx-key">
        {seriesData.map(({ name, color, values }) => (
          <span key={name} className={'nl-dot nl-' + color}>
            {name} <b>{values[index] == null ? '—' : format(values[index])}</b>
          </span>
        ))}
        <time>{timeLabel(samples[index])}</time>
      </div>
    </div>
  )
}

function PriceHistory({ prices }) {
  const [mode, change] = useState('price')
  const price = mode === 'price'
  return (
    <Card
      cls="mx-history"
      title={price ? 'Цена кадра · ORV' : 'Кадры в очереди'}
      extra={
        <Switch
          label="Показатель графика"
          value={mode}
          set={change}
          values={{ price: 'Цена', load: 'Спрос' }}
        />
      }
    >
      <Plot
        samples={prices}
        label="Время на графике"
        timeLabel={(p) => clock(p.time)}
        series={
          price
            ? [
                ['Средняя аренда', 'blue', (p) => (p.deals ? p.average : null)],
                ['Медиана ставок', 'purple', (p) => (p.min ? p.median : null)],
              ]
            : [
                ['Кадров', 'blue', (p) => p.demand],
                ['Свободно GPU', 'teal', (p) => p.supply],
              ]
        }
        format={
          price
            ? (v) => (v / 1e6).toLocaleString('ru-RU', { maximumFractionDigits: 4 })
            : (v) => number(Math.round(v))
        }
      />
    </Card>
  )
}

function Supply({ nodes, select, chosen }) {
  const groups = [...new Set(nodes.map((n) => n.vram))].sort((a, b) => a - b)
  return (
    <Card title="Видеопамять" extra={<small>Свободно / всего</small>} cls="mx-supply">
      <Listing items={groups} limit={4} empty="Нет вычислительных нод.">
        {(items) =>
          items.map((g) => {
            const rows = nodes.filter((n) => n.vram === g)
            const free = rows.filter(freeBid)
            const low = Math.min(...free.map((n) => n.rate))
            return (
              <button
                key={g}
                className="mx-supply-row"
                aria-pressed={chosen === g}
                onClick={() => select(chosen === g ? 0 : g)}
              >
                <span className="nl-pair">
                  <span className="sr-flex">
                    <GraphicsCardIcon size={18} />
                    <b>{g} ГБ</b>
                  </span>
                  <span>
                    <strong>{free.length}</strong> / {rows.length}
                  </span>
                </span>
                <Bar value={pct(free.length, rows.length)} tone="teal" />
                <small>{free.length ? 'От ' + cash(low) + ' за кадр' : 'Нет свободных предложений'}</small>
              </button>
            )
          })
        }
      </Listing>
    </Card>
  )
}

export function Market({ open }) {
  const { state: s, role } = useSim()
  const { nodes, prices, orders } = s.net
  const current = prices.at(-1)
  const [filter, select] = useState('all')
  const [group, setGroup] = useState(0)
  const [search, setSearch] = useState('')
  const [sort, sortBy] = useState('rate')
  const pool = nodes.filter((n) => n.kind === 'compute')
  const available = pool.filter(freeBid)
  const bids = pool.filter(openBid)
  const visible = pool
    .filter(
      (n) =>
        (!group || n.vram === group) &&
        (filter === 'all' ||
          (filter === 'free' ? freeBid(n) : filter === 'busy' ? openBid(n) && !freeBid(n) : !openBid(n))) &&
        (n.name + ' ' + n.gpu).toLowerCase().includes(search.trim().toLowerCase()),
    )
    .sort((a, b) => a[sort] - b[sort] || a.id - b.id)
  const demand = orders.filter(
    (o) => o.state === 'active' && o.count > o.paid + o.checking + o.leased + o.refunded,
  )
  const [focusedJob, focus] = useState(null)
  const missing = s.offerGaps
  const gap = missing.find((row) => row.job === focusedJob) || missing[0]
  const manage = role !== 'web' && !s.net.admission
  return (
    <>
      <Header title="Рынок вычислений" subtitle={'Blender · Cycles GPU · Тестовые ORV за кадр'}>
        {s.net.admission ? (
          <a className="btn primary" href="#/admission">
            К очереди допуска
          </a>
        ) : (
          <>
            <a className="btn" href="#/auction">
              <GavelIcon size={17} />
              Аукционы
            </a>
            {role === 'operator' ? (
              <button className="btn primary" onClick={() => open('newNode')}>
                <PlusIcon />
                Добавить ноду
              </button>
            ) : (
              <button className="btn primary" onClick={() => open('createOrder')}>
                <PlusIcon size={17} />
                Создать заказ
              </button>
            )}
          </>
        )}
      </Header>
      <KPI
        items={[
          [
            'Свободные GPU',
            <>
              {available.length} <em>/ {pool.length}</em>
            </>,
            bids.length + ' предложений в сети',
            GraphicsCardIcon,
            'teal',
          ],
          [
            'Кадры в очереди',
            number(current.demand),
            'Заказов в очереди · ' + demand.length,
            FilmStripIcon,
            'purple',
          ],
          [
            'Медиана ставок',
            current.median ? (
              <>
                {cash(current.median, false)} <em>ORV</em>
              </>
            ) : (
              '—'
            ),
            current.min ? cash(current.min, false) + ' – ' + cash(current.max) : 'Нет ставок',
            ChartLineUpIcon,
            'blue',
          ],
          [
            'Минимум сейчас',
            available.length ? (
              <>
                {cash(Math.min(...available.map((n) => n.rate)), false)} <em>ORV</em>
              </>
            ) : (
              '—'
            ),
            available.length ? 'Среди свободных нод' : 'Нет свободных предложений',
            TagIcon,
            'orange',
          ],
        ]}
      />
      <div className="nl-columns mx-overview">
        <PriceHistory prices={prices} />
        <Supply
          nodes={pool}
          chosen={group}
          select={(v) => {
            setGroup(v)
            select('all')
            setSearch('')
          }}
        />
      </div>
      {gap && (
        <div className="nl-hint mx-alert">
          <span>Заказы с кадрами без подходящих ставок · {missing.length}</span>
          {missing.length > 1 && (
            <select aria-label="Заказ без ставки" value={gap.job} onChange={(e) => focus(+e.target.value)}>
              {missing.map(({ job }) => (
                <option key={job} value={job}>
                  {jobId(job)}
                </option>
              ))}
            </select>
          )}
          <a
            className="nl-jump"
            href={s.net.admission ? '#/orders/' + gap.job + '/' + gap.frame : auctionLink(gap.job, gap.frame)}
          >
            {jobId(gap.job)} · Кадр {displayFrame(s.net, gap)} <ArrowRightIcon />
          </a>
        </div>
      )}
      <Card
        title={'Предложения · ' + visible.length}
        cls="nl-data mx-book"
        extra={
          <Switch
            label="Доступность"
            value={filter}
            set={select}
            values={{ all: 'Все', free: 'Свободны', busy: 'Заняты', offline: 'Недоступны' }}
          />
        }
      >
        <div className="nl-tools">
          <Find value={search} set={setSearch} placeholder="Нода или GPU" />
          <select aria-label="Класс видеопамяти" value={group} onChange={(e) => setGroup(+e.target.value)}>
            <option value="0">Любая VRAM</option>
            {[...new Set(pool.map((n) => n.vram))]
              .sort((a, b) => a - b)
              .map((v) => (
                <option value={v} key={v}>
                  {v} ГБ
                </option>
              ))}
          </select>
          <select aria-label="Порядок предложений" value={sort} onChange={(e) => sortBy(e.target.value)}>
            <option value="rate">Сначала дешевле</option>
            <option value="seconds">Сначала быстрее</option>
            <option value="id">По номеру ноды</option>
          </select>
          <span className="nl-spacer" />
          {manage && <More to="nodes">Управление нодами</More>}
        </div>
        <Listing
          items={visible}
          key={filter + group + search + sort}
          limit={8}
          empty="Нет подходящих предложений. Измените условия отбора."
        >
          {(items) => (
            <>
              <div className="nl-grid-row nl-labels mx-offer">
                <span>Исполнитель</span>
                <span>GPU</span>
                <span>Время · 1080p</span>
                <span>Ставка · ORV</span>
                <span>Статус</span>
                <span />
              </div>
              {items.map((n) => (
                <div className="nl-grid-row mx-offer" key={n.id}>
                  <button
                    className="nl-entity"
                    onClick={() => open('node', n.id)}
                    aria-label={'Предложение ' + n.name}
                  >
                    <Glyph icon={StorefrontIcon} tone={freeBid(n) ? 'teal' : 'blue'} />
                    <span>
                      <b>{n.name}</b>
                      <small>Заявка №{n.history.revision + 1}</small>
                    </span>
                  </button>
                  <span>
                    {n.gpu}
                    <small>{n.vram} ГБ VRAM</small>
                  </span>
                  <span>
                    {n.seconds * (n.profile === 'slow' ? 3 : 1)} с<small>на кадр</small>
                  </span>
                  <span>
                    <b>{cash(n.rate, false)}</b>
                    <small>за кадр</small>
                  </span>
                  <span>
                    {n.active && openBid(n) ? (
                      <a
                        href={
                          s.net.admission
                            ? '#/orders/' + n.active.job + '/' + n.active.frame
                            : auctionLink(n.active.job, n.active.frame, n.active.attempt)
                        }
                        className="nl-jump"
                      >
                        {jobId(n.active.job)} · {displayFrame(s.net, n.active)}
                        <CaretRightIcon />
                      </a>
                    ) : (
                      <Badge tone={freeBid(n) ? 'green' : n.reviewing ? 'orange' : 'grey'}>
                        {n.history.restricted
                          ? 'Ограничена'
                          : !n.online
                            ? 'Нет связи'
                            : n.reviewing
                              ? 'Проверка'
                              : 'Свободна'}
                      </Badge>
                    )}
                  </span>
                  <button
                    className="sr-tool"
                    aria-label={(manage ? 'Изменить ставку · ' : 'Открыть · ') + n.name}
                    onClick={() => open(manage ? 'editNode' : 'node', n.id)}
                  >
                    {manage ? <PencilSimpleIcon size={16} /> : <CaretRightIcon size={16} />}
                  </button>
                </div>
              ))}
            </>
          )}
        </Listing>
      </Card>
    </>
  )
}
