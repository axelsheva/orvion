import {
  ArrowSquareOutIcon,
  CheckCircleIcon,
  CoinsIcon,
  CreditCardIcon,
  DesktopIcon,
  DownloadSimpleIcon,
  FilesIcon,
  PlusIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Empty, Notice, Pairs, Select, useSession } from '../ui.jsx'
import { address } from '../../../orvion-simulator/ui/session.jsx'
import { cash, jobId, stages, tone } from '../../../orvion-simulator/ui/network/model.js'
import {
  amounts,
  duration,
  times,
  tiers,
  frameNumber,
} from '../../../orvion-simulator/ui/network/render/terms.js'
import { requestRoute, route } from './domain.js'
import { storageAction, storageId } from '../../../orvion-simulator/ui/network/storage.js'

import { intentName, runId } from '../../../orvion-simulator/ui/network/inference.js'

export function AppLink({
  app = 'desktop',
  page = 'connection',
  children,
  kind = '',
  className = '',
  icon = ArrowSquareOutIcon,
}) {
  return (
    <Btn
      kind={kind}
      icon={icon}
      className={className}
      href={address(app, page)}
      target="_blank"
      rel="noopener"
    >
      {children || 'Открыть Desktop'}
    </Btn>
  )
}
export function NewOrder({ label = 'Новый заказ' }) {
  const { s, pair } = useSession()
  if (!s.linked)
    return (
      <Btn icon={DesktopIcon} kind="primary" onClick={pair}>
        Подключить Desktop
      </Btn>
    )
  return (
    <Btn kind="primary" icon={PlusIcon} href={requestRoute(s.pending)}>
      {s.pending ? 'К запросу' : label}
    </Btn>
  )
}
export function Head({ title, caption, children }) {
  return (
    <div className="page-head">
      <div className="rw-heading">
        <h1>{title}</h1>
        {caption && <p>{caption}</p>}
      </div>
      {children}
    </div>
  )
}
export function Block({ title, extra, children, cls = '' }) {
  return (
    <section className={'panel rw-block ' + cls}>
      {title && (
        <div className="rw-block-head">
          <h2>{title}</h2>
          {extra}
        </div>
      )}
      {children}
    </section>
  )
}
export function Switch({ items, value, choose, label }) {
  return (
    <div className="rw-switch" role="group" aria-label={label}>
      {Object.entries(items).map(([k, name]) => (
        <button key={k} type="button" aria-pressed={value === k} onClick={() => choose(k)}>
          {name}
        </button>
      ))}
    </div>
  )
}
export function Tabs({ items, value, to }) {
  return (
    <nav aria-label="Вкладки" className="rw-tabs">
      {Object.entries(items).map(([k, name]) => (
        <a key={k} href={to(k)} aria-current={value === k ? 'page' : undefined}>
          {name}
        </a>
      ))}
    </nav>
  )
}
export function Stats({ items }) {
  return (
    <section className="metrics rw-stats">
      {items.map(([label, value, info, Icon, color = 'blue', href]) => {
        const Tag = href ? 'a' : 'div'
        return (
          <Tag key={label} className="metric" href={href}>
            <h3>
              {Icon && <Icon size={17} weight="duotone" className={'rw-' + color} />} {label}
            </h3>
            <b>{value}</b>
            {info && <div className="rw-muted">{info}</div>}
          </Tag>
        )
      })}
    </section>
  )
}
export function FileStats({ o, seen }) {
  return (
    <Stats
      items={[
        ['Принято', o.paid, 'из ' + o.count + ' кадров', CheckCircleIcon, 'green'],
        ['Оплачено', o.paid, cash(o.spent) + ' за работу', CoinsIcon, 'purple', route('billing', o.id)],
        ['Доступно', o.paid, 'до конца запуска', FilesIcon, 'blue', route('results', o.id)],
        [
          'Получено',
          seen ? seen.size : '—',
          'в этом браузере',
          DownloadSimpleIcon,
          'teal',
          route('results', o.id),
        ],
      ]}
    />
  )
}
export function Money({ n }) {
  return (
    <>
      {cash(n, false)} <small>ORV</small>
    </>
  )
}
export function State({ o }) {
  return <Badge color={tone(o.state)}>{o.state === 'paid' ? 'Завершён' : stages[o.state]}</Badge>
}
export const imageSrc = (svg) => 'data:image/svg+xml;charset=UTF-8,' + encodeURIComponent(svg)
export function OrderPicker({ page, o, all = false, tab }) {
  const { s } = useSession()
  return (
    <Select
      label="Выберите заказ"
      value={o?.id || 0}
      onChange={(e) => (location.hash = route(page, +e.target.value, { tab }))}
    >
      {all && <option value={0}>Все заказы</option>}
      {s.data.orders.map((j) => (
        <option key={j.id} value={j.id}>
          {jobId(j.id)} · {j.title}
        </option>
      ))}
    </Select>
  )
}
export function Missing({ title = 'Заказ недоступен' }) {
  return (
    <Block>
      <Empty title={title} action={<Btn href={route('orders')}>Все заказы</Btn>}>
        Проверьте выбранный запуск в Simulator.
      </Empty>
    </Block>
  )
}
export function Approval({ a, full = false }) {
  return (
    <>
      <div className="rw-between">
        <h3>
          <CreditCardIcon size={18} /> Резерв
        </h3>
        <strong>{cash(a.draft.budget)}</strong>
      </div>
      <Pairs items={amounts(a).map(([k, v]) => [k, cash(v)])} />
      <div className="rw-muted">
        Фактические расходы могут превысить прогноз максимум на {cash(a.draft.budget - a.estimate)}. Остаток
        вернётся в кошелёк.
      </div>
      {full && (
        <>
          <Pairs
            items={[
              [tiers[a.terms.strategy] + ' · прогноз', cash(a.estimate) + ' · ' + duration(a.seconds)],
              ['Ставка до', cash(a.draft.limit) + ' / кадр'],
              ...times(a),
            ]}
          />
          {a.seconds > a.brief.deadline && (
            <Notice tone="orange">
              Прогноз превышает срок назначений. Часть кадров может остаться без исполнителя.
            </Notice>
          )}
        </>
      )}
    </>
  )
}

function cloudRequest(q) {
  const { kind, spec } = q.change
  if (kind === 'deploy')
    return (
      'shop · Ревизия ' +
      q.revision +
      ' · Внести ' +
      cash(q.amount) +
      ' · Ставка API ' +
      cash(spec.apiRate) +
      ' / ч'
    )
  if (kind === 'restore')
    return 'shop · Восстановить точку ' + q.point + ' · Будет потеряно записей ' + q.loss
  if (kind === 'topUp') return 'shop · Пополнить резерв на ' + cash(q.amount)
  if (kind === 'refund') return 'shop · Вернуть в кошелёк ' + cash(q.refund)
  return 'shop · Остановить приложение · Том доступен до часа ' + q.until
}

export function Pending() {
  const { s, panel } = useSession()
  const p = s.pending
  const run = p?.edit.run
  const q = p?.edit.quote
  const o = p && s.data.orders.find((o) => o.id === p.job)
  if (!p) return null
  return (
    <Notice
      tone="orange"
      title={
        run
          ? 'Инференс ждёт подтверждения'
          : q
            ? 'Хранение ждёт подтверждения'
            : p.edit.approval
              ? 'Cloud ждёт подтверждения'
              : p.job
                ? 'Возражение ждёт подтверждения'
                : 'Заказ ждёт подтверждения'
      }
      action={
        <div className="button-row">
          <Btn disabled={panel.busy} onClick={() => panel.send({ type: 'withdraw', ticket: p.ticket })}>
            Отозвать
          </Btn>
          <AppLink kind="primary" />
        </div>
      }
    >
      {o
        ? jobId(o.id) +
          ' · Кадр ' +
          frameNumber(o, p.frame) +
          ' · До конца срока ' +
          duration(Math.max(0, p.due - s.time)) +
          '. Спор ещё не открыт.'
        : run
          ? intentName[run.terms.kind] +
            ' · ' +
            runId(run.order) +
            (run.amount ? ' · ' + cash(run.amount) + ' · Резерв пока не создан.' : ' · Без нового резерва')
          : q
            ? storageAction[q.terms.kind] +
              ' · ' +
              storageId(q.order) +
              (q.amount ? ' · Резерв ' + cash(q.amount) : ' · Без нового резерва')
            : p.edit.approval
              ? cloudRequest(p.edit.approval)
              : p.edit.offer.brief.title + ' · Резерв пока не создан.'}
    </Notice>
  )
}
