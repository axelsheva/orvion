import { useState } from 'react'
import {
  CheckCircleIcon,
  ClockCounterClockwiseIcon,
  DownloadSimpleIcon,
  FileZipIcon,
  GraphicsCardIcon,
  WarningCircleIcon,
  ClockIcon,
  ArrowSquareOutIcon,
} from '@phosphor-icons/react'
import { Badge, Card, Dialog } from './Workspace.jsx'
import { nodeName, statusLabel, nodeStats, eventName, orv, hasResults, frameCount } from './scenario.js'
import { useSim, resultUrl } from './session.jsx'

export function Rows({ items }) {
  return (
    <dl className="sr-rows">
      {items.map(([label, value]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  )
}

export function saveFile(blob, name) {
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = name
  document.body.append(link)
  link.click()
  link.remove()
  setTimeout(() => URL.revokeObjectURL(url), 30000)
}

export function Download() {
  const { state: s, send, setError, ready } = useSim()
  const [pending, setPending] = useState(false)
  async function download() {
    setPending(true)
    try {
      const file = await fetch(resultUrl(s, 'frames.zip'), { signal: AbortSignal.timeout(12000) })
      if (!file.ok || file.headers.get('content-type') !== 'application/zip') throw Error()
      const blob = await file.blob()
      saveFile(blob, 'Orvion-B101.zip')
      if (!s.collected) await send('collect')
    } catch {
      setError('Не удалось получить архив. Повторите скачивание.')
    } finally {
      setPending(false)
    }
  }
  return (
    <button className="btn" disabled={!ready || pending || !hasResults(s)} onClick={download}>
      <FileZipIcon size={18} />
      {pending ? 'Получаем архив…' : s.collected ? 'Скачать ZIP ещё раз' : 'Скачать 100 кадров'}
    </button>
  )
}

export function Metrics() {
  const { state: s } = useSim()
  const counts = s.counts
  return (
    <dl className="sr-metrics">
      {[
        ['Сдано', counts.submitted],
        ['Принято', counts.accepted],
        ['Оплачено', counts.paid],
        ['Получено в Web', counts.downloaded],
      ].map(([label, n]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>
            {n}
            <small> / {s.order.count}</small>
          </dd>
        </div>
      ))}
    </dl>
  )
}

function Frame({ frame: f, close }) {
  const { state: s, role, online } = useSim()
  const result = ['submitted', 'accepted', 'disputed', 'paid'].includes(f.status)
  const late = f.number === 37 && s.events.some((e) => e.action === 'late')
  return (
    <Dialog
      title={'Кадр № ' + f.number}
      close={close}
      footer={
        <>
          {result && online && role === 'web' && (
            <a className="btn" href={resultUrl(s, f.number)} target="_blank" rel="noreferrer">
              <ArrowSquareOutIcon size={17} />
              Открыть SVG
            </a>
          )}
          <button className="btn" onClick={close}>
            Закрыть
          </button>
        </>
      }
    >
      {result && online && role !== 'desktop' && (
        <img className="sr-image" src={resultUrl(s, f.number)} alt={'Демо-кадр ' + f.number} />
      )}
      <Rows
        items={[
          ['Заказ', s.order.id],
          ['Статус', statusLabel[f.status]],
          ['Нода', nodeName[f.node] || 'Нет назначения'],
          ['Попытка', f.attempt || '—'],
          ['Выплата', orv(f.status === 'paid' ? s.order.rate : 0)],
        ]}
      />
      {f.attempt === 2 && <p>Попытка 1 · Atlas GPU. Время аренды истекло. Попытка 2 · Vega GPU.</p>}
      {late && (
        <p className="sr-warn">Поздний результат Atlas отклонён. Контракт не оплатит старую попытку.</p>
      )}
      {f.number === 37 && s.events.some((e) => e.action === 'resolve') && (
        <p>Спор закрыт. Повторная проверка подтвердила результат.</p>
      )}
    </Dialog>
  )
}
export function FrameMap() {
  const { state: s } = useSim()
  const [selected, select] = useState(null)
  const frames = s.frames.length
    ? s.frames
    : Array.from({ length: s.order.count }, (_, i) => ({ number: i + 1, status: 'empty' }))
  const keys = Object.keys(statusLabel).filter((key) => frames.some((f) => f.status === key))
  return (
    <Card
      title="Карта кадров"
      extra={
        <small>
          {s.counts.submitted} из {s.order.count}
        </small>
      }
      cls="sr-map"
    >
      <div className="sr-grid" aria-label="Кадры заказа">
        {frames.map((f) => (
          <button
            key={f.number}
            className={'sr-cell st-' + f.status + (f.attempt === 2 ? ' repeated' : '')}
            title={
              'Кадр ' +
              f.number +
              ' · ' +
              statusLabel[f.status] +
              (f.node ? ' · ' + nodeName[f.node] : '')
            }
            aria-label={'Кадр ' + f.number + ' · ' + statusLabel[f.status]}
            onClick={() => select(f.number)}
          >
            {f.number}
          </button>
        ))}
      </div>
      <div className="sr-legend">
        {keys.map((key) => (
          <span key={key}>
            <i className={'st-' + key} />
            {statusLabel[key]}
          </span>
        ))}
        {frames.some((f) => f.attempt === 2) && (
          <span>
            <i className="repeated" />
            Попытка 2
          </span>
        )}
        <small>Выберите кадр для деталей</small>
      </div>
      {selected && <Frame frame={frames[selected - 1]} close={() => select(null)} />}
    </Card>
  )
}

export function Nodes({ full = false }) {
  const { state: s } = useSim()
  return (
    <div className={'sr-nodes' + (full ? ' full' : '')}>
      {['atlas', 'vega'].map((id) => {
        const n = nodeStats(s, id)
        const complete = n.total > 0 && n.done === n.total
        const label = n.offline ? 'Нет связи' : complete ? 'Всё сдано' : n.total ? 'Рендер' : 'Готова'
        return (
          <div className="sr-node" key={id}>
            <div className="sr-node-title">
              <span className={'sr-symbol ' + id}>
                <GraphicsCardIcon size={20} weight="duotone" />
              </span>
              <div>
                <b>{n.name}</b>
                <small>{id === 'atlas' ? 'RTX 4070 · 12 ГБ' : 'RTX 4080 · 16 ГБ'}</small>
              </div>
              <Badge tone={n.offline ? 'orange' : complete || !n.total ? 'green' : 'blue'}>{label}</Badge>
            </div>
            <div className="sr-track">
              <i className={id} style={{ width: (n.total ? (100 * n.done) / n.total : 0) + '%' }} />
            </div>
            <div className="sr-between">
              <span>{n.total ? 'Сдано ' + n.done + ' из ' + n.total : 'Нет назначений'}</span>
              <b>{orv(n.credit)}</b>
            </div>
            {full && (
              <Rows
                items={[
                  ['Назначено повторно', frameCount(n.retry)],
                  ['Ставка за кадр', orv(s.order.rate)],
                  ['Оплачено', frameCount(n.paid)],
                  [
                    'К выплате за принятые',
                    orv(
                      s.frames.filter((f) => f.node === id && f.status === 'accepted').length *
                        s.order.rate,
                    ),
                  ],
                ]}
              />
            )}
          </div>
        )
      })}
    </div>
  )
}
export function Ledger() {
  const { state: s } = useSim()
  const {
    balance: b,
    payouts: [atlas, vega],
    order: o,
  } = s
  return (
    <Card title="Расчёт по заказу" extra={<small>ORV · Демо</small>}>
      <Rows
        items={[
          ['Начальный баланс', orv(o.initial)],
          ['Резерв при открытии', orv(s.frames.length ? o.budget : 0)],
          ['Выплата Atlas GPU', orv(atlas)],
          ['Выплата Vega GPU', orv(vega)],
          ['Возврат в кошелёк', orv(b.returned)],
          ['Осталось в резерве', orv(b.reserved)],
        ]}
      />
      <div className="sr-sum">
        <b>Доступно в кошельке</b>
        <strong>{orv(b.available)}</strong>
      </div>
    </Card>
  )
}

export function Journal({ short = false }) {
  const { state: s } = useSim()
  const events = s.events.map((e, i) => ({ ...e, num: i + 1 })).reverse()
  const visible = short ? events.filter((e, i) => e.action !== 'tick' || i === 0).slice(0, 4) : events
  return (
    <Card
      title={short ? 'Последние события' : 'Журнал запуска'}
      extra={
        short ? (
          <a className="sr-link" href="#/events">
            Все события
          </a>
        ) : (
          <button
            className="btn"
            onClick={() =>
              saveFile(
                new Blob([JSON.stringify(s, null, 2)], { type: 'application/json' }),
                'Orvion-B101.json',
              )
            }
          >
            <DownloadSimpleIcon size={16} />
            Скачать JSON
          </button>
        )
      }
    >
      {!visible.length ? (
        <p className="sr-empty">
          <ClockCounterClockwiseIcon size={22} />
          После создания заказа здесь появятся события из всех приложений.
        </p>
      ) : (
        <ol className="sr-events">
          {visible.map((e) => {
            const warning = ['disconnect', 'late', 'dispute', 'decline'].includes(e.action)
            const Icon = warning ? WarningCircleIcon : e.action === 'tick' ? ClockIcon : CheckCircleIcon
            const entry = s.ledger.find((row) => row.step === e.num)
            const amount = entry && orv(entry.amount)
            return (
              <li key={e.num}>
                <span className="sr-tick">{String(e.num).padStart(2, '0')}</span>
                <Icon className={warning ? 'sr-warn' : 'sr-ok'} size={18} />
                <span>{eventName(e)}</span>
                {amount && <b>{amount}</b>}
              </li>
            )
          })}
        </ol>
      )}
    </Card>
  )
}
