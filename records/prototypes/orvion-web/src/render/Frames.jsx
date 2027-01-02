import { useLayoutEffect, useRef, useState } from 'react'
import { ArrowRightIcon, RepeatIcon, WarningCircleIcon } from '@phosphor-icons/react'
import { Badge, Btn, Empty, Modal, Notice, Pairs, Paginator, Select, useSession } from '../ui.jsx'
import { cash, clock, frames as labels, jobId, nodeName } from '../../../orvion-simulator/ui/network/model.js'
import { duration, frameNumber, reasons } from '../../../orvion-simulator/ui/network/render/terms.js'
import { route, sum } from './domain.js'
import { Events } from './Overview.jsx'
import { Switch, imageSrc } from './parts.jsx'

const colors = {
  waiting: 'grey',
  leased: 'blue',
  checking: 'purple',
  disputed: 'orange',
  paid: 'green',
  refunded: 'red',
}
const symbols = { waiting: '·', leased: '▶', checking: '?', disputed: '!', paid: '✓', refunded: '↩' }
const limit = 100
export const ruling = { accept: 'Кадр принят', reject: 'Кадр отклонён', timeout: 'Срок истёк' }
export const frameLink = (o, f, tab) => route('job', o.id, { frame: f, tab })

export function FrameMap({ o, frames, tab }) {
  const { r, s } = useSession()
  const [mode, view] = useState('map')
  const [state, filter] = useState('')
  const [q, search] = useState('')
  const [page, setPage] = useState(Math.max(1, Math.ceil(r.frame / limit)))
  const [focus, select] = useState(r.frame || 1)
  const grid = useRef()
  const move = useRef(false)
  const items = state ? frames.filter((f) => (state === 'retry' ? f.attempt > 1 : f.state === state)) : frames
  const at = Math.min(page, Math.max(1, Math.ceil(items.length / limit)))
  const begin = (at - 1) * limit
  const visible = items.slice(begin, begin + limit)
  const selected = visible.some((f) => f.number === focus) ? focus : visible[0]?.number
  const pick = (v) => {
    select(0)
    filter(v)
    setPage(1)
  }
  const open = (n) => {
    select(n)
    location.hash = frameLink(o, n, tab)
  }
  const match = Number(q) - frameNumber(o, 1) + 1
  const valid = Number.isInteger(match) && match > 0 && match <= o.count && frames.length > 0
  useLayoutEffect(() => {
    if (move.current) {
      grid.current?.querySelector('[tabindex="0"]')?.focus()
      move.current = false
    }
  }, [selected, at])
  const arrow = (e, i) => {
    const width = getComputedStyle(grid.current).gridTemplateColumns.split(' ').length
    const actions = {
      ArrowLeft: i - 1,
      ArrowRight: i + 1,
      ArrowUp: i - width,
      ArrowDown: i + width,
      Home: 0,
      End: items.length - 1,
    }
    if (!Object.hasOwn(actions, e.key)) return
    e.preventDefault()
    const n = actions[e.key]
    if (!items[n] || items[n].number === selected) return
    move.current = true
    setPage(1 + Math.floor(n / limit))
    select(items[n].number)
  }
  return (
    <div className="rw-stack">
      <div className="rw-between">
        <div className="button-row">
          <Select label="Состояние кадра" value={state} onChange={(e) => pick(e.target.value)}>
            <option value="">Все кадры</option>
            {Object.entries({ ...labels, retry: 'Были повторы' }).map(([k, v]) => (
              <option key={k} value={k}>
                {v}
              </option>
            ))}
          </Select>
          <form
            className="rw-find"
            onSubmit={(e) => {
              e.preventDefault()
              if (valid) {
                filter('')
                setPage(Math.ceil(match / limit))
                open(match)
              }
            }}
          >
            <input
              className="rw-input"
              aria-label="Номер кадра"
              inputMode="numeric"
              placeholder="№ кадра"
              value={q}
              onChange={(e) => search(e.target.value)}
            />
            <button className="icon-btn" type="submit" disabled={!valid} aria-label="Найти кадр">
              <ArrowRightIcon size={17} />
            </button>
          </form>
        </div>
        <Switch label="Вид кадров" items={{ map: 'Карта', list: 'Список' }} value={mode} choose={view} />
      </div>
      {q && !valid && (
        <p className="rw-muted">
          Укажите номер от {frameNumber(o, 1)} до {frameNumber(o, o.count)}.
        </p>
      )}
      <div className="rw-legend">
        {Object.entries(labels).map(([k, v]) => (
          <span key={k}>
            <b className={'rw-cell ' + colors[k]}>{symbols[k]}</b>
            {v} · {frames.filter((f) => f.state === k).length}
          </span>
        ))}
      </div>
      {!items.length ? (
        <Empty title="Нет кадров с таким состоянием" action={<Btn onClick={() => pick('')}>Все кадры</Btn>} />
      ) : mode === 'map' ? (
        <div
          className={'rw-map' + (frameNumber(o, o.count) > 9999 ? ' rw-wide-map' : '')}
          ref={grid}
          role="group"
          aria-label="Карта кадров. Перемещение стрелками"
        >
          {visible.map((f, i) => (
            <button
              key={f.number}
              className={'rw-cell ' + colors[f.state]}
              tabIndex={selected === f.number ? 0 : -1}
              type="button"
              aria-label={
                'Кадр ' + frameNumber(o, f.number) + ', ' + labels[f.state] + ', попыток ' + f.attempt
              }
              onKeyDown={(e) => arrow(e, begin + i)}
              onFocus={() => select(f.number)}
              onClick={() => open(f.number)}
            >
              <span>{frameNumber(o, f.number)}</span>
              <small>{symbols[f.state]}</small>
              {f.attempt > 1 && <RepeatIcon size={11} weight="bold" />}
            </button>
          ))}
        </div>
      ) : (
        <div className="rw-list">
          {visible.map((f) => (
            <button key={f.number} className="rw-between" onClick={() => open(f.number)}>
              <strong>Кадр {frameNumber(o, f.number)}</strong>
              <span>
                {f.node ? nodeName(s.data, f.node) : 'В очереди'} · Попыток {f.attempt}
              </span>
              <Badge color={colors[f.state]}>{labels[f.state]}</Badge>
            </button>
          ))}
        </div>
      )}
      {items.length > limit && (
        <Paginator total={items.length} page={at} limit={limit} setPage={setPage} unit="кадров" />
      )}
      {mode === 'map' && (
        <p className="rw-muted">
          Стрелки выбирают кадр. Enter открывает детали. Значок <RepeatIcon size={15} /> отмечает повторную
          попытку.
        </p>
      )}
    </div>
  )
}

function Objection({ c, close }) {
  const { panel, s, o } = useSession()
  const [reason, pick] = useState('difference')
  const [open, show] = useState(false)
  const object = async () => {
    if (await panel.send({ type: 'object', id: c.id, reason })) close()
  }
  if (c.disputed)
    return (
      <Notice
        title={ruling[c.ruling] || 'Идёт спор'}
        action={<Btn href={route('billing', o.id, { tab: 'disputes', dispute: c.id })}>К спору</Btn>}
      >
        {reasons[c.reason] || 'Расхождение при проверке'}
      </Notice>
    )
  if (c.resolved != null || s.time >= c.due)
    return <p className="rw-muted">Срок возражения прошёл в {clock(c.due)}.</p>
  if (!o.render) return <p className="rw-muted">Проверкой этого заказа управляет лаборатория Simulator.</p>
  if (s.pending) return <Notice>Сначала завершите запрос в Desktop.</Notice>
  return (
    <div className="rw-stack">
      <Notice title={'Возражение до ' + clock(c.due) + ' · осталось ' + duration(c.due - s.time)}>
        {s.playing
          ? 'Часы идут. Для проверки можно поставить симуляцию на паузу.'
          : 'Часы Simulator на паузе.'}
      </Notice>
      {s.playing && (
        <Btn disabled={panel.busy} onClick={() => panel.send({ type: 'clock', control: 'pause' })}>
          Поставить на паузу
        </Btn>
      )}
      {!open ? (
        <Btn icon={WarningCircleIcon} kind="primary" onClick={() => show(true)}>
          Возразить
        </Btn>
      ) : (
        <>
          <Select label="Причина возражения" value={reason} onChange={(e) => pick(e.target.value)}>
            {Object.entries(reasons).map(([k, v]) => (
              <option value={k} key={k}>
                {v}
              </option>
            ))}
          </Select>
          <p>
            Решение стоит до {cash(o.terms.panel)} из резерва. Спор начнётся после подтверждения в Desktop.
          </p>
          <Btn kind="primary" disabled={panel.busy} onClick={object}>
            Отправить возражение в Desktop
          </Btn>
        </>
      )}
      {panel.error && <Notice tone="red">{panel.error}</Notice>}
      {panel.uncertain && <Btn onClick={panel.verify}>Проверить исход</Btn>}
    </div>
  )
}

export function FrameDialog({ o, detail, tab, seen }) {
  const { s, r } = useSession()
  const f = detail.frames[r.frame - 1]
  const close = () => {
    location.hash = route('job', o.id, { tab })
  }
  const active = detail.focus === r.frame
  const payments = detail.events.filter((e) => e.kind === 'payment')
  const leases = detail.events.filter((e) => e.kind === 'lease')
  const c = detail.current
  return (
    <Modal
      title={'Кадр ' + frameNumber(o, r.frame)}
      eyebrow={jobId(o.id) + ' · ' + o.title}
      close={close}
      className="rw-dialog"
      footer={
        <>
          <Btn onClick={close}>К заказу</Btn>
          {f?.state === 'paid' && (
            <Btn href={route('results', o.id, { frame: r.frame })} kind="primary">
              К файлу
            </Btn>
          )}
        </>
      }
    >
      {!f ? (
        <Empty title="Кадр не найден" />
      ) : !active ? (
        <p>Получаем попытки…</p>
      ) : (
        <div className="rw-stack">
          <div className="rw-between">
            <Badge color={colors[f.state]}>{labels[f.state]}</Badge>
            <span>
              Попыток {f.attempt} · Оплат {payments.length}
            </span>
          </div>
          {detail.preview && (
            <img
              className="rw-preview"
              src={imageSrc(detail.preview)}
              alt={'Образец кадра ' + frameNumber(o, f.number)}
            />
          )}
          {detail.events.some((e) => e.kind === 'late') && (
            <Notice tone="orange" title="Поздний результат отклонён">
              {f.attempt > 1
                ? 'Simulator назначил повторную попытку. Поздний ответ не оплачен.'
                : 'Срок аренды истёк. Поздний ответ не оплачен.'}
            </Notice>
          )}
          {c && <Objection c={c} close={close} key={c.id} />}
          <Pairs
            items={[
              ['Исполнитель', f.node ? nodeName(s.data, f.node) : 'Ожидание'],
              ['Ставка', f.node ? cash(f.rate) : '—'],
              ['Выплата', cash(sum(payments.map((e) => e.amount)))],
              ['Файл', f.state === 'paid' ? (seen?.has(r.frame) ? 'Получен' : 'Доступен') : 'Не готов'],
              ...(c
                ? [
                    ['Проверяющий', '№' + c.reviewer],
                    ['Сравнение', c.mismatch ? 'Есть расхождение' : 'Совпало'],
                    ['Решение', ruling[c.ruling] || 'Ожидается'],
                  ]
                : []),
            ]}
          />
          {leases.length > 0 && (
            <>
              <h3>Попытки</h3>
              {leases.map((l) => (
                <div key={l.id} className="rw-between">
                  <span>
                    №{l.attempt} · {nodeName(s.data, l.node)}
                  </span>
                  <span>{clock(l.time)}</span>
                  <Badge color={payments.some((p) => p.attempt === l.attempt) ? 'green' : 'grey'}>
                    {payments.some((p) => p.attempt === l.attempt) ? 'Оплачено' : 'Без оплаты'}
                  </Badge>
                </div>
              ))}
            </>
          )}
          <h3>Журнал кадра</h3>
          <Events events={detail.events} byOrder />
        </div>
      )}
    </Modal>
  )
}
