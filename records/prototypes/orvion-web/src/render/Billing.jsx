import {
  ArrowRightIcon,
  CheckCircleIcon,
  CoinsIcon,
  DownloadSimpleIcon,
  ReceiptIcon,
  VaultIcon,
  WalletIcon,
} from '@phosphor-icons/react'
import { useState } from 'react'
import { useSession, Badge, Btn, Empty, Notice, Pairs, Paginator, Trend } from '../ui.jsx'
import { saveFile } from '../../../orvion-simulator/ui/Details.jsx'
import { cash, clock, jobId, nodeName } from '../../../orvion-simulator/ui/network/model.js'
import { duration, frameNumber, reasons } from '../../../orvion-simulator/ui/network/render/terms.js'
import { spent } from '../../../orvion-simulator/ui/network/inference.js'
import { rowsCSV, route, totals, combine } from './domain.js'
import { AppLink, Block, Head, Money, OrderPicker, Stats, Tabs } from './parts.jsx'
import { frameLink, ruling } from './Frames.jsx'

const tabs = { costs: 'Расходы', reserves: 'Резервы', disputes: 'Споры' }
const lineItems = [
  ['spent', 'Исполнители', 'blue'],
  ['checks', 'Проверки', 'purple'],
  ['panels', 'Решения споров', 'orange'],
  ['fees', 'Комиссии', 'teal'],
  ['other', 'Пробы и повторы', 'red'],
]

function Breakdown({ t }) {
  return (
    <div className="rw-stack">
      <div className="rw-ledger-bar" aria-hidden>
        {lineItems.map(
          ([key, , color]) =>
            t[key] > 0 && <i key={key} style={{ background: 'var(--' + color + ')', flexGrow: t[key] }} />,
        )}
      </div>
      <Pairs
        items={lineItems
          .filter(([key]) => key !== 'other' || t.other)
          .map(([key, label, color]) => [
            label,
            <span className="rw-amount">
              <i style={{ background: 'var(--' + color + ')' }} />
              {cash(t[key])}
            </span>,
          ])}
      />
      <div className="rw-between">
        <strong>Расход</strong>
        <strong>{cash(t.expense)}</strong>
      </div>
    </div>
  )
}
function Reserve({ t }) {
  return (
    <Block
      title="Сверка резерва"
      extra={
        <Badge color={t.difference ? 'red' : 'green'}>
          {t.difference ? 'Есть разница' : 'Суммы совпадают'}
        </Badge>
      }
    >
      <div className="rw-stack">
        <div className="rw-between">
          <strong>Исходный резерв</strong>
          <strong>{cash(t.original)}</strong>
        </div>
        <Pairs
          items={[
            ['Расход', cash(t.expense)],
            ['Остаток резерва', cash(t.reserved)],
            ['Возврат в кошелёк', cash(t.returned)],
          ]}
        />
        <div className="rw-between">
          <strong>Разница</strong>
          <strong>{cash(t.difference)}</strong>
        </div>
        <p className="rw-muted">
          Исходный резерв равен сумме расхода, остатка и возврата. Кошелёк уже учёл возврат.
        </p>
      </div>
    </Block>
  )
}
function Projects({ orders, tab }) {
  const [page, go] = useState(1)
  const at = Math.min(page, Math.max(1, Math.ceil(orders.length / 8)))
  return (
    <Block cls="rw-flush" title="По заказам">
      <div className="rw-project rw-labels">
        <span>Проект</span>
        <span>Расход</span>
        <span>В резерве</span>
        <span>Возврат</span>
      </div>
      {orders.slice(8 * (at - 1), 8 * at).map((o) => (
        <a className="rw-project" href={route('billing', o.id, { tab })} key={o.id}>
          <div>
            <strong>{o.title}</strong>
            <small>
              {jobId(o.id)} · Оплачено {o.paid} из {o.count}
            </small>
          </div>
          <span>
            <small>Расход</small>
            {cash(totals(o).expense)}
          </span>
          <span>
            <small>В резерве</small>
            {cash(o.reserved)}
          </span>
          <span>
            <small>Возврат</small>
            {cash(o.returned)}
          </span>
          <ArrowRightIcon size={16} />
        </a>
      ))}
      {orders.length > 8 && <Paginator page={at} total={orders.length} setPage={go} />}
    </Block>
  )
}
function Disputes({ o }) {
  const { s, r } = useSession()
  const [page, go] = useState(1)
  const cases = s.data.disputes.filter((c) => (!o || c.job === o.id) && (!r.dispute || c.id === r.dispute))
  const all = <Btn href={route('billing', o?.id, { tab: 'disputes' })}>Все споры</Btn>
  if (r.dispute && !cases.length)
    return (
      <Block>
        <Empty title="В этом заказе нет такого спора" action={all} />
      </Block>
    )
  if (!cases.length)
    return (
      <Block>
        <Empty
          title="Споров нет"
          action={
            <Btn href={o ? route('job', o.id, { tab: 'checks' }) : route('orders')}>
              {o ? 'К проверкам' : 'К заказам'}
            </Btn>
          }
        >
          {s.pending?.job
            ? 'Возражение ещё ждёт подтверждения в Desktop.'
            : 'Возразить можно во время проверки кадра. После оплаты срок возражения истекает.'}
        </Empty>
      </Block>
    )
  const at = Math.min(page, Math.max(1, Math.ceil(cases.length / 5)))
  return (
    <div className="rw-stack">
      {!!r.dispute && <div className="button-row">{all}</div>}
      {cases.slice((at - 1) * 5, at * 5).map((c) => {
        const order = s.data.orders.find((j) => j.id === c.job)
        const pending = c.resolved == null
        const decision = pending ? 'Идёт спор' : ruling[c.ruling]
        return (
          <Block
            key={c.id}
            title={jobId(c.job) + ' · Кадр ' + frameNumber(order, c.frame)}
            extra={
              <Badge color={pending ? 'orange' : c.ruling === 'accept' ? 'green' : 'red'}>{decision}</Badge>
            }
          >
            <div className="rw-stack">
              <div className="rw-between">
                <strong>{reasons[c.reason] || 'Проверяющий сообщил о расхождении'}</strong>
                <span className="rw-muted">
                  Спор №{c.id} · Попытка {c.attempt}
                </span>
              </div>
              <div className="rw-fields">
                <Pairs
                  items={[
                    ['Исполнитель', nodeName(s.data, c.node)],
                    ['Проверяющий', '№' + c.reviewer],
                    ['Кадр и образец проверяющего', c.mismatch ? 'Есть расхождение' : 'Совпали'],
                    ['Группа решения', c.panel.join(', ')],
                  ]}
                />
                <Pairs
                  items={[
                    [pending ? 'Решение до' : 'Решение в', clock(pending ? c.due : c.resolved)],
                    [
                      pending ? 'Удержано за работу' : 'Оплата попытки',
                      cash(pending || c.ruling === 'accept' ? c.rate : 0),
                    ],
                    ['Проверка', cash(c.costs.checks)],
                    [
                      pending ? 'Лимит на спор' : 'Стоимость спора',
                      cash(pending ? order.terms?.panel || 0 : c.costs.panels),
                    ],
                  ]}
                />
              </div>
              {pending && (
                <Notice tone="orange">
                  Осталось {duration(Math.max(0, c.due - s.time))}.{' '}
                  {s.playing ? 'Часы Simulator идут.' : 'Откройте заказ, чтобы продолжить симуляцию.'}
                </Notice>
              )}
              <div className="rw-between">
                <a className="rw-link" href={frameLink(order, c.frame, 'checks')}>
                  К кадру и журналу <ArrowRightIcon size={15} />
                </a>
                <Btn href={route('job', c.job)}>К рендеру</Btn>
              </div>
            </div>
          </Block>
        )
      })}
      {cases.length > 5 && <Paginator total={cases.length} limit={5} page={at} setPage={go} />}
    </div>
  )
}
function Expenses({ o, t }) {
  const { s } = useSession()
  const spend = o ? s.data.selectedSpend : s.data.spend
  const estimate = o?.render?.offer.estimate
  return (
    <div className="rw-split">
      <Block title="Расходы в ORV" extra={<span className="rw-muted">Запуск №{s.run}</span>}>
        {t.expense ? (
          <div className="rw-chart">
            <Trend
              large
              label="Расходы"
              suffix=" ORV"
              type="bar"
              data={spend.map((n) => n / 1e6)}
              ticks={spend.map((_, i) =>
                clock(Math.round(s.data.begin + ((s.time - s.data.begin) * i) / 11)),
              )}
            />
          </div>
        ) : (
          <Empty title="Пока нет расходов">Расход появится после проверки или оплаты кадра.</Empty>
        )}
        <Pairs
          items={[
            ...(o ? [['Прогноз', estimate != null ? cash(estimate) : 'Нет оценки']] : []),
            ['Фактический расход', cash(t.expense)],
            ['В среднем на оплаченный кадр', t.paid ? cash(Math.round(t.expense / t.paid)) : '—'],
          ]}
        />
      </Block>
      <Block title="Состав расходов">
        <Breakdown t={t} />
      </Block>
    </div>
  )
}

export function Billing() {
  const { s, r } = useSession()
  const o = s.data.orders.find((j) => j.id === r.job)
  const tab = Object.hasOwn(tabs, r.tab) ? r.tab : 'costs'
  const orders = o ? [o] : s.data.orders
  const t = combine(orders)
  const wallet = combine(s.data.orders)
  const { cloud, storage, inference } = s.data
  const ai = inference?.totals
  const inferenceDebit = ai ? ai.held + spent(ai) : 0
  const storageDebit = storage ? storage.totals.held + storage.totals.paid : 0
  const cloudDebit = cloud ? cloud.held + cloud.spent : 0
  const diff =
    s.data.initial -
    wallet.expense -
    wallet.reserved -
    cloudDebit -
    storageDebit -
    inferenceDebit -
    s.data.account.available
  const csv = () =>
    saveFile(
      new Blob([rowsCSV(orders)], { type: 'text/csv;charset=utf-8' }),
      'Orvion-' + (o ? jobId(o.id) : 'run-' + s.run) + '.csv',
    )
  return (
    <>
      <Head
        title="Расходы и споры"
        caption={o ? jobId(o.id) + ' · ' + o.title : s.data.account.name + ' · Все заказы за запуск'}
      >
        <div className="button-row">
          <OrderPicker page="billing" o={o} all tab={tab} />
          <Btn icon={DownloadSimpleIcon} onClick={csv} disabled={!orders.length}>
            Скачать CSV
          </Btn>
        </div>
      </Head>
      <Stats
        items={[
          ['Расход', <Money n={t.expense} />, t.paid + ' оплаченных кадров', ReceiptIcon, 'blue'],
          ['В резерве', <Money n={t.reserved} />, 'из ' + cash(t.original), VaultIcon, 'orange'],
          ['Возврат', <Money n={t.returned} />, 'уже в кошельке', CoinsIcon, 'green'],
          ['Доступно', <Money n={s.data.account.available} />, s.data.account.name, WalletIcon, 'violet'],
        ]}
      />
      {!!inference?.orders.length && !o && (
        <Notice title="Общий кошелёк · Инференс" action={<Btn href={route('inference')}>К запускам</Btn>}>
          В резерве {cash(ai.held)}. Расходы на инференс {cash(spent(ai))}. Сводка и CSV на этой странице
          содержат только рендер.
        </Notice>
      )}
      {!!storage?.orders.length && !o && (
        <Notice title="Общий кошелёк · Хранение" action={<Btn href={route('storage')}>К файлам</Btn>}>
          На хранение в резерве {cash(storage.totals.held)}. Хранители получили {cash(storage.totals.paid)}.
          Сводка и CSV на этой странице содержат только рендер.
        </Notice>
      )}
      {cloud && !o && (
        <Notice title="Общий кошелёк · Cloud" action={<Btn href={route('cloud')}>К приложению</Btn>}>
          В резерве shop {cash(cloud.held)}. Расходы Cloud {cash(cloud.spent)}. Сводка заказов и CSV содержат
          только рендер.
        </Notice>
      )}
      <Tabs items={tabs} value={tab} to={(k) => route('billing', r.job, { tab: k })} />
      <div className="rw-stack">
        {diff !== 0 && (
          <Notice tone="red" title="Суммы расходятся">
            Разница с кошельком {cash(diff)}.
          </Notice>
        )}
        {tab === 'disputes' ? (
          <Disputes o={o} />
        ) : !orders.length ? (
          <Empty title="Пока нет заказов" />
        ) : (
          <>
            {tab === 'reserves' ? (
              <div className="rw-split">
                <Reserve t={t} />
                <Block title="Статьи расчёта">
                  <Breakdown t={t} />
                </Block>
              </div>
            ) : (
              <Expenses o={o} t={t} />
            )}
            {!o && <Projects orders={orders} tab={tab} />}
            <div className="rw-between">
              {o ? (
                <Btn href={route('job', o.id)}>К заказу</Btn>
              ) : (
                <span className="rw-success">
                  <CheckCircleIcon size={18} />
                  Кошелёк · {s.data.account.name}
                </span>
              )}
              <div className="button-row">
                <AppLink app="operator" page="economy">
                  Начисления
                </AppLink>
                <AppLink page="wallet">Кошелёк Desktop</AppLink>
              </div>
            </div>
          </>
        )}
      </div>
    </>
  )
}
