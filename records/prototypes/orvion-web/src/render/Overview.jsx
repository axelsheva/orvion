import { useState } from 'react'
import {
  ArrowRightIcon,
  ArrowSquareOutIcon,
  CaretRightIcon,
  ClockCounterClockwiseIcon,
  CoinsIcon,
  DownloadSimpleIcon,
  FilmStripIcon,
  GraphicsCardIcon,
  CpuIcon,
  CloudIcon,
  HardDrivesIcon,
  ReceiptIcon,
  StackIcon,
  VaultIcon,
  WalletIcon,
} from '@phosphor-icons/react'
import {
  Badge,
  Btn,
  Empty,
  Modal,
  Notice,
  Pairs,
  Search,
  Select,
  Trend,
  Paginator,
  picture,
  useSession,
} from '../ui.jsx'
import { frameCount } from '../model.js'
import { cash, clock, eventNames, jobId, number, pct } from '../../../orvion-simulator/ui/network/model.js'
import { frameNumber } from '../../../orvion-simulator/ui/network/render/terms.js'
import { serviceReserves } from '../../../orvion-simulator/ui/network/inference.js'
import { route, sceneOf, sum, totals, mark } from './domain.js'
import { Block, Head, Money, NewOrder, Stats, State, Switch } from './parts.jsx'
import { useReceipts } from './store.js'

function Progress({ o }) {
  return (
    <div className="rw-progress">
      <div className="rw-between">
        <span>
          {number(o.paid)} / {number(o.count)}
        </span>
        <strong>{pct(o.paid, o.count)}%</strong>
      </div>
      <progress aria-label={'Оплачено кадров ' + jobId(o.id)} max={o.count} value={o.paid} />
    </div>
  )
}

function Public() {
  const { s, pair, show, r } = useSession()
  const [selected, select] = useState(null)
  const o = s.public.orders.find((o) => o.id === selected)
  return (
    <>
      <Head title="Обзор сети" caption="Открытые данные · Сообщил узел">
        <NewOrder />
      </Head>
      {r.page !== 'overview' && (
        <Notice title={pagesHint(r.page)} action={<Btn onClick={pair}>Подключить</Btn>}>
          Для этого раздела нужна связь с Desktop.
        </Notice>
      )}
      <Stats
        items={[
          ['GPU в сети', number(s.public.online), 'доступны для рендера', GraphicsCardIcon, 'blue'],
          ['Активные заказы', number(s.public.active), 'во всей сети', StackIcon, 'violet'],
          ['Оплачено кадров', number(s.public.paid), 'с начала запуска', FilmStripIcon, 'green'],
          [
            'Медианная ставка',
            s.public.median != null ? <Money n={s.public.median} /> : '—',
            'за кадр',
            CoinsIcon,
            'orange',
          ],
        ]}
      />
      <div className="rw-split rw-public">
        <Block
          title="Рендеры в сети"
          cls="rw-flush"
          extra={
            <Badge color={s.playing ? 'green' : 'blue'}>{s.playing ? 'Идёт симуляция' : 'На паузе'}</Badge>
          }
        >
          {s.public.orders.length ? (
            <div>
              <div className="rw-public-row rw-labels">
                <span>Заказ</span>
                <span>Оплачено кадров</span>
                <span>Состояние</span>
              </div>
              {s.public.orders.map((o) => (
                <button className="rw-public-row" key={o.id} onClick={() => select(o.id)}>
                  <span className="rw-job-code">
                    <span className="rw-cube">
                      <FilmStripIcon weight="duotone" size={22} />
                    </span>
                    <span>
                      <strong>{jobId(o.id)}</strong>
                      <small>{o.resolution}p</small>
                    </span>
                  </span>
                  <Progress o={o} />
                  <State o={o} />
                  <CaretRightIcon size={16} />
                </button>
              ))}
            </div>
          ) : (
            <Empty title="Пока нет рендеров">Подключите Desktop, чтобы создать заказ.</Empty>
          )}
          <div className="rw-list-foot">
            <span>
              Запуск №{s.run} · {clock(s.time)}
            </span>
            <a className="rw-link" href="#/market">
              Рынок GPU <ArrowRightIcon size={15} />
            </a>
          </div>
        </Block>
        <div className="rw-stack">
          <section className="panel rw-feature">
            <div className="rw-art">
              <img src={picture('bridge')} alt="Лунный мост над водой" />
              <span>Blender · 100 кадров</span>
            </div>
            <div className="rw-pad rw-stack">
              <div>
                <div className="rw-kicker">Первый рендер</div>
                <h2>Лунный мост</h2>
              </div>
              <p>
                Проверьте сцену, сравните три варианта цены и получите кадры. Подтвердите резерв в Desktop.
              </p>
              <Btn
                icon={FilmStripIcon}
                onClick={() => {
                  location.hash = route('new')
                  pair()
                }}
              >
                Начать с этой сцены
              </Btn>
              <button className="rw-link rw-center" onClick={() => show('help')}>
                Как проходит рендер <ArrowRightIcon size={15} />
              </button>
            </div>
          </section>
        </div>
      </div>
      {o && (
        <Modal
          eyebrow="Открытые данные · Сообщил узел"
          title={'Заказ ' + jobId(o.id)}
          close={() => select(null)}
        >
          <div className="rw-stack">
            <Pairs
              items={[
                ['Состояние', <State o={o} />],
                ['Разрешение', o.resolution + 'p'],
                ['Оплачено', o.paid + ' из ' + o.count],
              ]}
            />
            <p>Подключите Desktop, чтобы открыть свои заказы, баланс и результаты.</p>
            <Btn
              kind="primary"
              onClick={() => {
                select(null)
                pair()
              }}
            >
              Подключить Desktop
            </Btn>
          </div>
        </Modal>
      )}
    </>
  )
}
const pagesHint = (k) =>
  ({
    new: 'Создание заказа',
    orders: 'Список заказов',
    job: 'Мониторинг заказа',
    results: 'Получение файлов',
    billing: 'Сверка расходов',
  })[k]

function Row({ o, detail = false }) {
  return (
    <a href={route('job', o.id)} className={'rw-order-row ' + (detail ? 'detailed' : '')}>
      <div className="rw-order-main">
        <img src={picture(sceneOf(o))} alt="" />
        <div>
          <strong>{o.title}</strong>
          <small>
            {jobId(o.id)} · {o.resolution}p · {frameCount(o.count)}
          </small>
        </div>
      </div>
      <Progress o={o} />
      {detail && (
        <div className="rw-order-cost">
          <strong>{cash(totals(o).expense)}</strong>
          <small>Резерв {cash(o.reserved)}</small>
        </div>
      )}
      <State o={o} />
      <CaretRightIcon size={16} />
    </a>
  )
}
function Ready({ o }) {
  const { s } = useSession()
  const { seen } = useReceipts(mark(s, o))
  const partial = seen?.size > 0 && seen.size < o.paid
  return (
    <a className="rw-ready" href={route('results', o.id, { tab: partial ? 'missing' : '' })}>
      <span className="rw-cube">
        <DownloadSimpleIcon size={20} />
      </span>
      <div>
        <strong>{o.title}</strong>
        <small>
          {jobId(o.id)} ·{' '}
          {seen ? 'Получено ' + seen.size + ' из ' + o.paid : 'Доступно ' + frameCount(o.paid)}
        </small>
      </div>
      <ArrowRightIcon size={17} />
    </a>
  )
}
export function Events({ events, byOrder = false }) {
  const { s } = useSession()
  if (!events.length) return <p className="rw-muted">Событий пока нет.</p>
  return (
    <ol className="rw-events">
      {events.map((e) => {
        const o = s.data.orders.find((o) => o.id === e.job)
        const node = s.data.nodes.find((n) => n.id === e.node)
        const line = (
          <>
            <time>{clock(e.time)}</time>
            <div>
              <strong>{eventNames[e.kind] || e.kind}</strong>
              <small>
                {[
                  !byOrder && jobId(e.job),
                  e.frame > 0 && 'Кадр ' + frameNumber(o, e.frame),
                  e.attempt > 0 && byOrder && 'Попытка ' + e.attempt,
                  byOrder && node?.name,
                ]
                  .filter(Boolean)
                  .join(' · ')}
              </small>
            </div>
            {e.amount > 0 && <span>{cash(e.amount)}</span>}
          </>
        )
        return (
          <li key={e.id}>
            {e.frame || !byOrder ? (
              <a href={route('job', e.job, { frame: e.frame })}>{line}</a>
            ) : (
              <div>{line}</div>
            )}
          </li>
        )
      })}
    </ol>
  )
}

const reserveIcons = { orders: FilmStripIcon, cloud: CloudIcon, storage: HardDrivesIcon, inference: CpuIcon }
function Personal() {
  const { s, period, changePeriod } = useSession()
  const reserves = serviceReserves(s.data)
  const { account, orders, spend, disputes, activity } = s.data
  const open = orders.filter((o) => o.state === 'active')
  const issue = disputes.find((c) => c.resolved == null)
  const failed = s.data.incident
  const target = issue || failed
  const selected = orders.find((o) => o.id === target?.job)
  const done = orders.filter((o) => o.paid)
  const current = orders.find((o) => o.render && o.state === 'active')
  const visible = open.length ? open : orders
  return (
    <>
      <Head
        title="Обзор"
        caption={
          account.name + ' · Запуск №' + s.run + ' · ' + (s.playing ? 'Симуляция идёт' : 'Симуляция на паузе')
        }
      >
        <NewOrder />
      </Head>
      <Stats
        items={[
          ['Доступно', <Money n={account.available} />, 'в кошельке', WalletIcon, 'blue', route('billing')],
          ['В резерве', <Money n={reserves.total} />, 'по всем услугам', VaultIcon, 'violet'],
          [
            'Расходы',
            <Money n={sum(spend)} />,
            'рендер · ' + (period ? 'за ' + period + ' с' : 'за запуск'),
            ReceiptIcon,
            'orange',
            route('billing'),
          ],
          [
            'В работе',
            open.length,
            'рендер · из ' + orders.length + ' заказов',
            StackIcon,
            'green',
            route('orders'),
          ],
        ]}
      />
      <div className="rw-stack">
        <nav aria-label="Резерв по услугам" className="rw-reserves">
          {reserves.rows.map(([name, held, to]) => {
            const Icon = reserveIcons[to]
            return (
              <a key={to} href={to === 'orders' ? route('billing', 0, { tab: 'reserves' }) : route(to)}>
                <Icon size={19} weight="duotone" />
                <span>{name}</span>
                <strong>{cash(held)}</strong>
                <CaretRightIcon size={14} />
              </a>
            )
          })}
        </nav>
        {selected ? (
          <Notice
            tone="orange"
            title={
              (issue ? 'Открыт спор' : eventNames[failed.kind]) +
              ' · Кадр ' +
              frameNumber(selected, target.frame)
            }
            action={
              <Btn
                href={route(
                  issue ? 'billing' : 'job',
                  selected.id,
                  issue ? { tab: 'disputes', dispute: issue.id } : { frame: target.frame },
                )}
              >
                {issue ? 'Проверить спор' : 'К попыткам'}
              </Btn>
            }
          >
            {jobId(selected.id)} · {selected.title}
            {issue ? ' · Решение до ' + clock(issue.due) : ''}
          </Notice>
        ) : (
          current &&
          !s.playing && (
            <Notice title="Рендер на паузе" action={<Btn href={route('job', current.id)}>К рендеру</Btn>}>
              Откройте «{current.title}» и продолжите симуляцию.
            </Notice>
          )
        )}
        <div className="rw-split">
          <div className="rw-stack">
            <Block
              cls="rw-flush"
              title={open.length ? 'Активные рендеры' : 'Последние заказы'}
              extra={
                <a href={route('orders')} className="rw-link">
                  Все заказы <ArrowRightIcon size={15} />
                </a>
              }
            >
              {visible.length ? (
                visible.slice(0, 4).map((o) => <Row key={o.id} o={o} />)
              ) : (
                <Empty title="Нет заказов" action={<NewOrder />} />
              )}
            </Block>
            <Block
              title="Расходы в ORV"
              extra={
                <Switch
                  label="Период"
                  value={String(period)}
                  choose={(v) => changePeriod(+v)}
                  items={{ 0: 'Весь запуск', 10: '10 с', 60: '1 мин' }}
                />
              }
            >
              <div className="rw-chart">
                <Trend
                  type="bar"
                  data={spend.map((v) => v / 1e6)}
                  label="Расходы"
                  large
                  suffix=" ORV"
                  ticks={spend.map((_, i) =>
                    clock(Math.round(s.data.begin + (i * (s.time - s.data.begin)) / 11)),
                  )}
                />
              </div>
              <a className="rw-link" href={route('billing')}>
                К расчёту <ArrowRightIcon size={15} />
              </a>
            </Block>
          </div>
          <div className="rw-stack">
            <Block cls="rw-flush" title="Готовые файлы">
              {done.length ? (
                done.slice(0, 3).map((o) => <Ready key={o.id} o={o} />)
              ) : (
                <Empty title="Результатов пока нет" />
              )}
            </Block>
            <Block title="События" extra={<ClockCounterClockwiseIcon size={20} />}>
              <Events events={activity.slice(0, 6)} />
            </Block>
          </div>
        </div>
      </div>
    </>
  )
}

export function Overview() {
  return useSession().s.linked ? <Personal /> : <Public />
}

export function Orders() {
  const { s } = useSession()
  const [query, search] = useState('')
  const [filter, pick] = useState('')
  const [page, go] = useState(1)
  const items = s.data.orders.filter(
    (o) =>
      (!filter || (filter === 'ready' ? o.paid > 0 : o.state === filter)) &&
      (o.title + ' ' + jobId(o.id)).toLowerCase().includes(query.toLowerCase().trim()),
  )
  const at = Math.min(page, Math.max(1, Math.ceil(items.length / 8)))
  return (
    <>
      <Head title="Заказы" caption={s.data.account.name + ' · Запуск №' + s.run}>
        <NewOrder />
      </Head>
      <div className="rw-stack">
        <div className="rw-between">
          <Search
            placeholder="Название или номер"
            value={query}
            onChange={(v) => {
              search(v)
              go(1)
            }}
          />
          <Select
            label="Фильтр заказов"
            value={filter}
            onChange={(e) => {
              pick(e.target.value)
              go(1)
            }}
          >
            {Object.entries({
              '': 'Все заказы',
              active: 'В работе',
              ready: 'Есть файлы',
              paid: 'Завершён',
              approval: 'Ждёт резерва',
              closed: 'Закрыт',
              declined: 'Отклонён',
              cancelled: 'Отменён',
            }).map(([k, v]) => (
              <option key={k} value={k}>
                {v}
              </option>
            ))}
          </Select>
        </div>
        <section className="panel rw-flush">
          {items.length ? (
            <>
              <div className="rw-order-row detailed rw-labels">
                <span>Проект</span>
                <span>Оплачено кадров</span>
                <span>Расходы</span>
                <span>Состояние</span>
              </div>
              {items.slice((at - 1) * 8, at * 8).map((o) => (
                <Row key={o.id} o={o} detail />
              ))}
              <Paginator total={items.length} page={at} setPage={go} />
            </>
          ) : (
            <Empty
              title="Заказы не найдены"
              action={
                <Btn
                  onClick={() => {
                    pick('')
                    search('')
                  }}
                >
                  Сбросить фильтры
                </Btn>
              }
            />
          )}
        </section>
        <a href="#/orders" className="rw-link">
          Все заказы сети в лаборатории <ArrowSquareOutIcon size={15} />
        </a>
      </div>
    </>
  )
}
