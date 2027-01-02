import { InferenceHistory } from './InferenceWallet.jsx'
import { spent } from './inference.js'
import { StorageHistory } from './StorageWallet.jsx'
import { CloudHistory } from './CloudNetwork.jsx'
import { displayFrame } from './render/terms.js'
import { frameCount } from '../scenario.js'
import { useState } from 'react'
import {
  ArrowCounterClockwiseIcon,
  CaretRightIcon,
  CheckCircleIcon,
  CoinsIcon,
  LockKeyIcon,
  WalletIcon,
} from '@phosphor-icons/react'
import { Header, Card, Badge } from '../Workspace.jsx'
import { Rows } from '../Details.jsx'
import { useSim } from '../session.jsx'
import { Bar, Empty, EventLine, Export, Glyph, Jump, KPI, Listing, More } from './parts.jsx'
import { OrderList } from './Orders.jsx'
import { charges } from './trading.js'
import { cash, pct, number, financial, jobId } from './model.js'

const extra = (orders) => orders.reduce((sum, o) => sum + charges(o), 0)
const total = (items, key) => items.reduce((sum, item) => sum + item[key], 0)

function serviceTotals(s, id) {
  // All additional services debit only Studio 01. The journal already includes
  // every workload in the aggregate, so subtract only the render orders.
  const ai = s.inference?.totals
  if (id !== 1 || (!s.cloud && !s.storage?.orders.length && !ai?.funded))
    return { reserved: 0, spent: 0, returned: 0 }
  return {
    reserved: s.summary.balance.reserved - total(s.net.orders, 'reserved'),
    spent: s.summary.balance.paid - total(s.net.orders, 'spent') + (ai ? spent(ai) - ai.work : 0),
    returned: s.summary.balance.returned - total(s.net.orders, 'returned'),
  }
}
function AccountList({ net }) {
  const { state: s } = useSim()
  return (
    <Card title="Заказчики" extra={<small>Суммы в ORV</small>} cls="nl-data">
      <Listing items={net.customers} limit={6}>
        {(customers) => (
          <>
            <div className="nl-grid-row nl-customer nl-labels">
              <span>Кошелёк</span>
              <span>Доступно</span>
              <span>Резерв</span>
              <span>Расходы</span>
              <span>Возврат</span>
            </div>
            {customers.map((c) => {
              const totals = serviceTotals(s, c.id)
              const own = net.orders.filter((o) => o.customer === c.id)
              return (
                <div key={c.id} className="nl-grid-row nl-customer">
                  <span className="nl-entity">
                    <Glyph icon={WalletIcon} />
                    <b>{c.name}</b>
                  </span>
                  <strong>{cash(c.available, false)}</strong>
                  <span>{cash(total(own, 'reserved') + totals.reserved, false)}</span>
                  <span>{cash(total(own, 'spent') + extra(own) + totals.spent, false)}</span>
                  <span>{cash(total(own, 'returned') + totals.returned, false)}</span>
                </div>
              )
            })}
          </>
        )}
      </Listing>
    </Card>
  )
}
function Earnings({ open, net }) {
  const nodes = net.nodes.filter((n) => n.kind === 'compute').sort((a, b) => b.earned - a.earned)
  const best = nodes[0]?.earned
  return (
    <Card title="Доход нод" cls="nl-income" extra={<small>ORV</small>}>
      <Listing items={nodes} limit={5}>
        {(items) =>
          items.map((n) => (
            <button key={n.id} className="nl-earner" onClick={() => open('node', n.id)}>
              <span>
                <b>{n.name}</b>
                <small>
                  {n.gpu} · {frameCount(n.paid)}
                </small>
              </span>
              <Bar value={pct(n.earned, best)} />
              <strong>{cash(n.earned, false)}</strong>
              <CaretRightIcon size={14} />
            </button>
          ))
        }
      </Listing>
    </Card>
  )
}

export function Wallet({ open, panel }) {
  const { state: s } = useSim()
  const { orders, customers } = s.net
  const [id, select] = useState(1)
  const account = customers[id - 1]
  const own = orders.filter((o) => o.customer === id)
  const pending = orders.filter((o) => o.state === 'approval').reverse()
  const first = s.net.nodes
    .filter(
      (n) =>
        n.access?.initialOk === 0 &&
        n.access.firstPaid &&
        orders[n.access.firstPaid.job - 1]?.customer === id,
    )
    .sort((a, b) => a.access.firstPaid.time - b.access.firstPaid.time || a.id - b.id)
  const balance = account.available
  const totals = serviceTotals(s, id)
  const inference =
    panel.state?.run === s.run &&
    panel.state?.workspace === s.workspace &&
    (panel.state?.data?.inference || panel.state?.desktopInference)
  const storage =
    panel.state?.run === s.run &&
    panel.state?.workspace === s.workspace &&
    (panel.state?.data?.storage || panel.state?.desktopStorage)
  const c = panel.state?.run === s.run && (panel.state?.data?.cloud || panel.state?.desktopCloud)
  return (
    <>
      <Header title="Кошелёк" subtitle="Тестовые ORV · Локальный симулятор">
        <select aria-label="Кошелёк заказчика" value={id} onChange={(e) => select(+e.target.value)}>
          {customers.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
            </option>
          ))}
        </select>
      </Header>
      <div className="nl-columns">
        <Card title={account.name} cls="nl-account" extra={<Badge tone="blue">Демо</Badge>}>
          <small>Доступный баланс</small>
          <strong>
            {cash(balance, false)} <em>ORV</em>
          </strong>
          <div className="nl-account-totals">
            {[
              ['Резерв', 'reserved'],
              ['Расходы', 'spent'],
              ['Возврат', 'returned'],
            ].map(([t, k]) => (
              <span key={k}>
                <small>{t}</small>
                <b>{cash(total(own, k) + totals[k] + (k === 'spent' ? extra(own) : 0))}</b>
              </span>
            ))}
          </div>
        </Card>
        <Card title="Общий баланс" extra={<CheckCircleIcon size={20} color="var(--green)" />}>
          <Rows
            items={[
              ['Кошельки', customers.length],
              ['Начальная сумма', cash(s.summary.balance.initial)],
              ['Доступно', cash(s.summary.balance.available)],
              ['Резерв', cash(s.summary.balance.reserved)],
              [
                s.storage?.orders.length || s.inference?.orders.length
                  ? 'Выплаты за все услуги'
                  : s.cloud
                    ? 'Выплаты за рендер и Cloud'
                    : 'Исполнителям',
                cash(s.summary.balance.paid),
              ],
              [
                s.net.admission ? 'Пробы, срывы, проверки и комиссии' : 'Проверки, споры, комиссии',
                cash(s.summary.balance.charges || 0),
              ],
            ]}
          />
        </Card>
      </div>
      {id === 1 &&
        inference &&
        (inference.orders.length > 0 || location.hash.startsWith('#/wallet/inference/')) && (
          <InferenceHistory key={'inference-' + s.workspace + '-' + s.run} v={inference} panel={panel} />
        )}
      {id === 1 && !!storage?.orders?.length && (
        <StorageHistory key={'storage-' + s.workspace + '-' + s.run} v={storage} />
      )}
      {c && id === 1 && <CloudHistory c={c} />}
      {!!first.length && (
        <Card title="Первые выплаты новым нодам" extra={<small>По этому счёту в запуске</small>}>
          <Listing items={first} limit={5}>
            {(list) =>
              list.map((n) => {
                const payment = n.access.firstPaid
                return (
                  <button
                    key={n.id}
                    className="nl-earner"
                    onClick={() => open('order', payment.job, payment.frame)}
                  >
                    <span>
                      <b>{n.name}</b>
                      <small>
                        {jobId(payment.job)} · кадр {displayFrame(s.net, payment)}
                      </small>
                    </span>
                    <span>Попытка {payment.attempt}</span>
                    <strong>{cash(payment.amount)}</strong>
                    <CaretRightIcon size={14} />
                  </button>
                )
              })
            }
          </Listing>
        </Card>
      )}
      <Card cls="nl-data" title="Запросы всех заказчиков" extra={<More to="approvals">Все запросы</More>}>
        {pending.length ? (
          <OrderList items={pending} open={open} limit={4} />
        ) : (
          <Empty>
            Новых запросов нет.{' '}
            {s.net.admission ? (
              <More to="admission">К условиям допуска</More>
            ) : (
              <Jump to="web/orders">Создать заказ в Web</Jump>
            )}
          </Empty>
        )}
      </Card>
      <Card
        title={'История заказов · ' + account.name}
        extra={<More to="timeline">Операции</More>}
        cls="nl-data"
      >
        <OrderList items={own.filter((o) => o.state !== 'approval').reverse()} open={open} limit={5} />
      </Card>
      {!s.playing && orders.some((o) => o.state === 'active') && (
        <div className="nl-hint">
          Часы на паузе. <Jump to="simulator/network">Продолжить в Simulator</Jump>
        </div>
      )}
    </>
  )
}

export function Economy({ open }) {
  const { state: s, role } = useSim()
  const {
    net,
    summary: { balance: b },
  } = s
  const renderPaid = total(net.nodes, 'earned')
  const paidCosts = b.charges || 0
  const funded = b.paid + b.returned + b.reserved + paidCosts
  const parts = [
    ['В резерве', b.reserved, 'blue'],
    ['Выплаты', b.paid, 'green'],
    ['Возврат', b.returned, 'purple'],
    ...(paidCosts ? [['Расходы сети', paidCosts, 'orange']] : []),
  ]
  const delta = b.initial - b.available - b.reserved - b.paid - paidCosts
  const angle = funded ? (360 * b.reserved) / funded : 0
  const end = funded ? (360 * (b.reserved + b.paid)) / funded : 0
  const ring = funded
    ? 'conic-gradient(var(--blue) 0deg ' +
      angle +
      'deg,var(--green) ' +
      angle +
      'deg ' +
      end +
      'deg,var(--purple) ' +
      end +
      'deg ' +
      (360 - (360 * paidCosts) / funded) +
      'deg,var(--orange) ' +
      (360 - (360 * paidCosts) / funded) +
      'deg 360deg)'
    : 'var(--line)'
  const operator = role === 'operator'
  return (
    <>
      <Header
        title={operator ? 'Начисления' : role === 'web' ? 'Расчёт' : 'Экономика'}
        subtitle="Балансы заказчиков и исполнителей · Тестовые ORV"
      >
        <Export id={s.run} text="Журнал CSV" format="csv" />
      </Header>
      <KPI
        items={[
          ['Доступно', cash(b.available, false), 'Кошельки · ' + net.customers.length, WalletIcon, 'blue'],
          [
            'В резерве',
            cash(b.reserved, false),
            s.storage?.orders.length || s.inference?.orders.length
              ? 'Все услуги'
              : s.cloud
                ? 'Рендер и Cloud'
                : 'Действующие заказы',
            LockKeyIcon,
            'orange',
          ],
          [
            'Выплачено',
            cash(b.paid, false),
            s.storage?.orders.length || s.inference?.orders.length
              ? 'Все услуги'
              : s.cloud
                ? 'Рендер и Cloud'
                : frameCount(net.stats.paid),
            CoinsIcon,
            'green',
          ],
          [
            'Возвращено',
            cash(b.returned, false),
            'Включено в доступные',
            ArrowCounterClockwiseIcon,
            'purple',
          ],
        ]}
      />
      <div className="nl-halves">
        <Card title="Распределение резерва" extra={<small>За весь запуск</small>}>
          <div className="nl-ring-row">
            <div className="nl-ring" style={{ background: ring }}>
              <span>
                <b>{pct(b.paid, funded)}%</b>
                <small>выплачено</small>
              </span>
            </div>
            <div>
              {parts.map(([label, amount, tone]) => (
                <div key={label} className={'nl-pair nl-' + tone}>
                  <span className="nl-dot">{label}</span>
                  <b>{cash(amount)}</b>
                </div>
              ))}
              <div className="nl-pair nl-divider">
                <b>Всего</b>
                <strong>{cash(funded)}</strong>
              </div>
            </div>
          </div>
          <div className="nl-pair nl-soft">
            <span>Средняя цена кадра</span>
            <b>{net.stats.paid ? cash(Math.round(renderPaid / net.stats.paid)) : '—'}</b>
          </div>
        </Card>
        <Card
          title="Сверка средств"
          extra={
            <Badge tone={delta || !s.summary.balanced ? 'red' : 'green'}>
              {delta || !s.summary.balanced ? 'Расхождение' : 'Баланс сходится'}
            </Badge>
          }
        >
          <Rows
            items={[
              ['Начальная сумма', cash(b.initial)],
              ['Доступно + резерв + расходы', cash(b.available + b.reserved + b.paid + paidCosts)],
              [
                'Проверки · ' + number(net.stats.checked),
                cash(net.orders.reduce((sum, o) => sum + o.costs.checks, 0)),
              ],
              [
                'Споры · ' + number(net.stats.disputes),
                cash(net.orders.reduce((sum, o) => sum + o.costs.panels, 0)),
              ],
              ...(net.admission
                ? [
                    ['Пробы GPU', cash(net.orders[0]?.costs.readiness || 0)],
                    ['Срывы аренды', cash(net.orders[0]?.costs.retries || 0)],
                  ]
                : []),
              ['Комиссии', cash(net.orders.reduce((sum, o) => sum + o.costs.fees, 0))],
              ...(s.inference?.orders.length
                ? [
                    [
                      'Проверки, споры и комиссии инференса',
                      cash(spent(s.inference.totals) - s.inference.totals.work),
                    ],
                  ]
                : []),
            ]}
          />
          <div className="nl-pair nl-divider">
            <b>Расхождение</b>
            <strong>{cash(delta)}</strong>
          </div>
        </Card>
      </div>
      <div className="nl-halves">
        <Earnings open={open} net={net} />
        <Card title="Операции" extra={<More to="timeline">История</More>} cls="nl-feed">
          {s.recent
            .filter((e) => financial.includes(e.kind))
            .reverse()
            .slice(0, 5)
            .map((e) => (
              <EventLine event={e} key={e.id} net={net} onClick={() => open('order', e.job)} />
            ))}
          {!s.recent.some((e) => financial.includes(e.kind)) && (
            <Empty>Среди последних событий операций нет.</Empty>
          )}
        </Card>
      </div>
      {!!s.inference?.orders.length && (
        <Card
          title="Инференс"
          extra={
            <a className="btn" href="#/inference">
              К запускам
            </a>
          }
        >
          <Rows
            items={[
              ['В резерве', cash(s.inference.totals.held)],
              ['Работа', cash(s.inference.totals.work)],
              ['Проверки, споры и комиссии', cash(spent(s.inference.totals) - s.inference.totals.work)],
              ['Возврат', cash(s.inference.totals.returned)],
            ]}
          />
        </Card>
      )}
      {!!s.storage?.orders.length && (
        <Card
          title="Заказы хранения"
          extra={
            <a className="btn" href="#/storage">
              Открыть хранение
            </a>
          }
        >
          <Rows
            items={[
              ['В резерве', cash(s.storage.totals.held)],
              ['Хранителям', cash(s.storage.totals.paid)],
              ['Возврат', cash(s.storage.totals.returned)],
            ]}
          />
        </Card>
      )}
      {s.cloud && (
        <Card
          title="Выплаты Cloud"
          extra={
            <a className="btn" href="#/cloud">
              Открыть Cloud
            </a>
          }
        >
          <Rows
            items={[
              ['Хостинг', cash(s.cloud.hostingPaid)],
              ['Хранение', cash(s.cloud.copiesPaid)],
            ]}
          />
        </Card>
      )}
      <AccountList net={net} />
    </>
  )
}
