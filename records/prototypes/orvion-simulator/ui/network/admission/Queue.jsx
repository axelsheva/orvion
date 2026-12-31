import { useState } from 'react'
import {
  ArrowClockwiseIcon,
  CaretRightIcon,
  CheckCircleIcon,
  ClockIcon,
  ListNumbersIcon,
  SeatIcon,
  UsersThreeIcon,
  WarningCircleIcon,
} from '@phosphor-icons/react'
import { Badge, Card } from '../../Workspace.jsx'
import { Rows } from '../../Details.jsx'
import { Find, KPI, Listing, More, Switch } from '../parts.jsx'
import { cash, number } from '../model.js'
import { reason, label, sum, groupName } from './model.js'

const colors = {
  lost: 'Срыв',
  current: 'В работе',
  paid: 'Принят',
  retry: 'Повтор принят',
  waiting: 'Ожидает',
}
function FrameMap({ model, t, finished, choose, forecast }) {
  const { trial, job, open } = model
  const cells = Array.from({ length: 100 }, () => ({ type: 'waiting' }))
  const [frame, focus] = useState(null)
  for (const w of trial.rounds.slice(0, t))
    for (const p of w.picks) {
      cells[p.frame - 1] = {
        ...p,
        when: w.index,
        type: w.index > finished ? 'current' : !p.success ? 'lost' : p.retry ? 'retry' : 'paid',
      }
    }
  const cell = cells[frame - 1]
  const name = cell?.veteran
    ? 'Atlas ' + String(cell.id).padStart(2, '0')
    : cell?.id
      ? label(
          trial.offers.find((o) => o.id === cell.id),
          model.spec,
        )
      : ''
  return (
    <>
      <div
        className="al-grid"
        role="group"
        aria-label={forecast ? 'Прогноз для 100 кадров' : 'Состояние 100 кадров'}
      >
        {cells.map((p, i) => (
          <button
            key={i}
            className={p.type}
            title={'Кадр ' + (i + 1) + (forecast ? ' · Прогноз · ' : ' · ') + colors[p.type]}
            aria-label={'Кадр ' + (i + 1) + (forecast ? ' · Прогноз · ' : ' · ') + colors[p.type]}
            aria-pressed={frame === i + 1}
            onClick={() => {
              focus(i + 1)
              if (p.id && !p.veteran) choose(p.id)
            }}
          >
            {i + 1}
          </button>
        ))}
      </div>
      <div className="al-legend">
        {Object.entries(colors).map(([key, text]) => (
          <span key={key}>
            <i className={key} />
            {text} <b>{cells.filter((c) => c.type === key).length}</b>
          </span>
        ))}
      </div>
      <div className="al-hint">
        {cell ? (
          <>
            <b>
              Кадр {frame} · {forecast && 'Прогноз · '}
              {colors[cell.type]}
            </b>
            {name && (
              <span>
                {name} · раунд {cell.when} · ставка {cash(cell.rate)}
              </span>
            )}
            {job && (
              <button className="nl-jump" onClick={() => open('order', 1, frame)}>
                Открыть в B201
              </button>
            )}
          </>
        ) : (
          <span>Выберите кадр, чтобы увидеть исполнителя. Цвет показывает последнюю попытку.</span>
        )}
      </div>
    </>
  )
}

function Inspector({ model, row, t, finished }) {
  const { spec: s, trial, job, open, live, shared } = model
  const events = trial.rounds.flatMap((w) =>
    w.picks.filter((p) => p.id === row.id && !p.veteran).map((p) => ({ ...p, when: w.index })),
  )
  const [text, why, tone] = reason[row.reason]
  const picked = events.find((e) => e.when === t)
  const last = picked || events.at(-1)
  const retry =
    last &&
    !last.success &&
    trial.rounds
      .flatMap((w) => w.picks.map((p) => ({ ...p, when: w.index })))
      .find((p) => p.retry && p.frame === last.frame)
  const worker = shared && (row.id === 1 ? live.gpu : row.id <= s.honest ? s.workers - 1 + row.id : 0)
  return (
    <Card
      cls="al-inspector"
      title="Разбор заявки"
      extra={
        <Badge tone={tone}>
          {shared && job?.state !== 'paid' && 'Прогноз · '}
          {text}
        </Badge>
      }
    >
      <div className="al-line">
        <strong>{label(row, s)}</strong>
        <small>№{row.rank} в очереди</small>
      </div>
      <p className="mx-note">{why}</p>
      <Rows
        items={[
          ['Запись в список', row.round ? 'Раунд ' + row.round : 'Нет'],
          ['Первое назначение', events.length ? 'Раунд ' + events[0].when : 'Нет'],
          ['Оплачено в опыте ранее', row.prior],
          ['Кадры за этот заказ', row.wins],
          ['Ставка за кадр', cash(row.id === 1 ? s.bid : model.data.rates.bid)],
          ...(row.reading
            ? [
                [
                  'Последняя проба',
                  row.reading.timeout
                    ? 'Тайм-аут'
                    : row.reading.elapsed + ' мс · ' + row.reading.deviation + ' %',
                ],
              ]
            : []),
        ]}
      />
      {last ? (
        <div className="al-inspect-info">
          <b>
            Кадр {last.frame} · раунд {last.when}
          </b>
          <span>
            {last.when > finished ? 'Прогноз · ' : ''}
            {last.success ? 'Выплата ' + cash(last.rate) : 'Срыв · расход ' + cash(s.lostCost)}
          </span>
          {retry && (
            <button className="nl-jump" onClick={() => model.seek(retry.when)}>
              <ArrowClockwiseIcon size={15} />
              Повтор в раунде {retry.when} · Atlas {String(retry.id).padStart(2, '0')}
            </button>
          )}
          {job && (
            <button className="nl-jump" onClick={() => open('order', 1, last.frame)}>
              История кадра <CaretRightIcon size={13} />
            </button>
          )}
        </div>
      ) : (
        <div className="al-inspect-info">До конца заказа эта заявка не получила кадр.</div>
      )}
      <div className="al-line">
        {worker > 0 && (
          <button className="nl-jump" onClick={() => open('node', worker)}>
            Открыть ноду
          </button>
        )}
        <More to="owners" onClick={() => model.pick(row.id)}>
          Кто владелец
        </More>
      </div>
      <small>
        {shared && job?.state !== 'paid'
          ? 'Прогноз до конца заказа при непрерывной работе.'
          : 'Итог заявки за весь заказ.'}
      </small>
    </Card>
  )
}

function Coverage({ model }) {
  const {
    data: { outcomes },
    spec: s,
    current,
    selected,
    pick,
    pending,
    changeOrder,
  } = model
  const missing = outcomes.findIndex((row) => !row.includes('paid'))
  const id = selected && selected <= s.honest ? selected : missing < 0 ? 1 : missing + 1
  const history = outcomes[id - 1]
  const first = history.indexOf('paid')
  const counts = history.reduce((acc, key, idx) => {
    if (!acc.has(key)) acc.set(key, [])
    acc.get(key).push(idx + 1)
    return acc
  }, new Map())
  return (
    <Card
      cls="al-coverage"
      title="Первая выплата новичкам"
      extra={
        <Badge tone={missing < 0 ? 'green' : 'orange'}>
          {model.shared && 'Прогноз · '}Без выплаты · {s.honest - current.stats.reached}
        </Badge>
      }
    >
      <p className="mx-note">
        {model.shared && 'Прогноз по всем заказам опыта. В общем запуске участвует только B201. '}Число под
        именем ноды — номер первого заказа с оплатой. Прочерк означает, что нода не получила выплату за весь
        опыт.
      </p>
      <div className="al-cohort" role="group" aria-label="Первая выплата по нодам">
        {outcomes.map((row, index) => {
          const paid = row.indexOf('paid')
          const name = groupName(index + 1)
          return (
            <button
              key={name}
              data-missed={paid < 0}
              aria-pressed={id === index + 1}
              onClick={() => pick(index + 1)}
              aria-label={name + (paid < 0 ? ' · Без выплаты' : ' · Первая выплата в заказе ' + (paid + 1))}
            >
              <span>{name}</span>
              <b>{paid < 0 ? '—' : paid + 1}</b>
            </button>
          )
        })}
      </div>
      <div className="al-line">
        <strong>
          {groupName(id)} · {first < 0 ? 'Без выплаты' : 'Первая выплата в заказе ' + (first + 1)}
        </strong>
        <small>Заказов в опыте · {s.orders}</small>
      </div>
      <div className="al-reasons">
        {[...counts.entries()]
          .sort((a, b) => b[1].length - a[1].length)
          .map(([key, orders]) => (
            <button
              key={key}
              className="nl-jump"
              disabled={pending}
              onClick={() => {
                changeOrder(orders[0], id)
                document.querySelector('.al-inspector')?.scrollIntoView({ block: 'center' })
              }}
            >
              <Badge tone={reason[key][2]}>
                {reason[key][0]} · {orders.length}
              </Badge>
              <span>К заказу {orders[0]}</span>
              <CaretRightIcon size={13} />
            </button>
          ))}
      </div>
      <small>
        Каждый заказ учитываем один раз. Если нода получила оплату хотя бы за один кадр, засчитываем выплату.
        Иначе показываем итог заявки.
      </small>
    </Card>
  )
}

export function Queue({ model }) {
  const { spec: s, trial, job, live, selected, pick, cursor, seek, current, shared } = model
  const [filter, select] = useState('all')
  const [query, search] = useState('')
  const [which, setWhich] = useState('all')
  const [first, setFirst] = useState(0)
  const rounds = trial.rounds
  const actual = job && job.state === 'active'
  const finished = shared ? Math.floor(model.time / 5) : rounds.length
  const now = actual ? live.round : shared ? Math.max(1, finished) : 1
  const t = Math.min(cursor || now, rounds.length)
  const start = Math.max(0, Math.min(t - 5, rounds.length - 10))
  const w = rounds[t - 1]
  const forecast = shared && t > finished && !(actual && t === now)
  const status = forecast ? 'Прогноз' : actual && t === now ? 'Сейчас' : shared ? 'История' : 'Копия'
  const done = actual && t === now ? t - 1 : t
  const past = rounds.slice(0, done)
  const attempts = rounds.slice(0, t).flatMap((r) => r.picks)
  const retries = attempts.filter((p) => p.retry).length
  const lost = sum(past, 'lost')
  const row =
    trial.offers.find((o) => o.id === selected) ||
    trial.offers.find((o) => o.id === w.picks.find((p) => !p.veteran && !p.success)?.id) ||
    trial.offers[0]
  const items = trial.offers.filter((o) => {
    const matches = which === 'all' || (which === 'group' ? o.id <= s.honest : o.id > s.honest)
    return (
      matches &&
      (filter === 'all' || filter === o.reason) &&
      (label(o, s) + ' ' + o.key + ' ' + o.rank).toLowerCase().includes(query.toLowerCase().trim())
    )
  })
  function choose(id) {
    pick(id)
    const selectedRow = trial.offers.find((o) => o.id === id)
    if (selectedRow?.round && selectedRow.round > t) seek(selectedRow.round)
  }
  function focus(id) {
    const r = trial.offers.find((o) => o.id === id)
    search('')
    setWhich('all')
    select('all')
    setFirst(Math.floor((r.rank - 1) / 7))
    choose(id)
  }
  function show(filter) {
    setFirst(0)
    select(filter)
  }
  const statuses = new Set(trial.offers.map((o) => o.reason))
  return (
    <>
      <KPI
        items={[
          [
            'В списке',
            number(w.admitted) + ' / ' + s.records,
            status + ' · очередь ' + number(trial.offers.length),
            ListNumbersIcon,
            'blue',
          ],
          [
            'Места на старте',
            w.places + ' / ' + s.slots,
            status + ' · раунд ' + t + ' · срок ' + s.ttl + ' L',
            SeatIcon,
            'purple',
          ],
          ['Срывы аренды', lost, status + ' · повторных выдач ' + retries, WarningCircleIcon, 'orange'],
          [
            'Получили работу',
            current.stats.reached + ' / ' + s.honest,
            (shared ? 'Прогноз · заказов ' : 'За весь опыт · заказов ') + s.orders,
            UsersThreeIcon,
            'teal',
          ],
        ]}
      />
      <div className="al-pair">
        <Card
          title="Выдача кадров"
          cls="al-render"
          extra={
            <select
              aria-label="Заказ для разбора"
              disabled={model.pending}
              value={trial.order}
              onChange={(e) => model.changeOrder(Number(e.target.value))}
            >
              {Array.from({ length: s.orders }, (_, i) => (
                <option key={i} value={i + 1}>
                  Заказ {i + 1} из {s.orders}
                </option>
              ))}
            </select>
          }
        >
          <div className="al-line">
            <b>
              Раунд {t} из {rounds.length}
            </b>
            {rounds.length > 10 && (
              <div className="fa-pick">
                <select
                  aria-label="Перейти к раунду"
                  value={t}
                  onChange={(e) => {
                    seek(Number(e.target.value))
                    pick(null)
                  }}
                >
                  {rounds.map(({ index }) => (
                    <option key={index} value={index}>
                      Раунд {index}
                    </option>
                  ))}
                </select>
              </div>
            )}
            <Badge tone={forecast ? 'orange' : actual && t === now ? 'green' : 'blue'}>
              {status} · 1 L = 5 с
            </Badge>
            {actual && cursor && cursor !== now && (
              <button className="nl-jump" onClick={() => seek(null)}>
                К текущему раунду
              </button>
            )}
          </div>
          <div className="al-rail" role="group" aria-label="Раунды заказа">
            {rounds.slice(start, start + 10).map((r) => (
              <button
                key={r.index}
                aria-label={'Раунд ' + r.index}
                aria-pressed={r.index === t}
                onClick={() => {
                  seek(r.index)
                  pick(null)
                }}
              >
                <span>{r.index}</span>
                <i style={{ '--portion': (r.lost / Math.max(1, r.picks.length)) * 100 + '%' }} />
              </button>
            ))}
          </div>
          <div className="al-line al-round-info">
            <span>
              <ClockIcon size={15} />
              Выдано <b>{w.picks.length}</b>
            </span>
            <span>
              <CheckCircleIcon size={15} />
              Принято <b>{done === t ? w.settled - (rounds[t - 2]?.settled || 0) : '—'}</b>
            </span>
            <span>
              Пробы <b>{w.tests}</b>
            </span>
            <span>
              Срывы <b>{done === t ? w.lost : '—'}</b>
            </span>
            <span>
              Отказ по лимиту <b>{w.refused}</b>
            </span>
          </div>
          {forecast && (
            <p className="al-forecast" role="status">
              Прогноз на конец раунда {t}.{' '}
              {job ? (
                <>В общем заказе оплачено {job.paid} из 100 кадров.</>
              ) : (
                'В общем запуске ещё нет заказа.'
              )}
            </p>
          )}
          <FrameMap model={model} t={t} finished={done} choose={choose} forecast={forecast} />
        </Card>
        <Inspector model={model} row={row} t={t} finished={finished} />
      </div>
      <Coverage model={model} />
      <Card
        title={shared && job?.state !== 'paid' ? 'Заявки за весь заказ · прогноз' : 'Заявки за весь заказ'}
        extra={
          <Badge>
            {number(items.length)} из {number(trial.offers.length)}
          </Badge>
        }
      >
        <div className="fa-pick al-filters">
          <Find
            placeholder="Нода, ключ или место"
            value={query}
            set={(v) => {
              search(v)
              setFirst(0)
            }}
          />
          <Switch
            label="Группа заявок"
            values={{ all: 'Все', group: 'Новички', other: 'Остальные' }}
            value={which}
            set={(v) => {
              setWhich(v)
              setFirst(0)
            }}
          />
          <select aria-label="Итог заявки" value={filter} onChange={(e) => show(e.target.value)}>
            <option value="all">Все исходы</option>
            {Object.entries(reason)
              .filter(([key]) => statuses.has(key) || filter === key)
              .map(([key, [name]]) => (
                <option key={key} value={key}>
                  {name}
                </option>
              ))}
          </select>
          <button className="nl-jump" onClick={() => focus(1)}>
            Найти Aurora 01
          </button>
        </div>
        <Listing
          items={items}
          limit={7}
          initial={first}
          key={[query, which, filter, s.seed, s.rule, trial.order, first].join(':')}
        >
          {(entries) => (
            <div className="al-table al-entries">
              <div className="al-columns">
                <span>Место</span>
                <span>Заявка</span>
                <span>Запись</span>
                <span>Кадры</span>
                <span>Итог</span>
              </div>
              {entries.map((o) => (
                <button
                  aria-pressed={o.id === row.id}
                  key={o.id}
                  onClick={() => {
                    choose(o.id)
                    document.querySelector('.al-inspector')?.scrollIntoView({ block: 'nearest' })
                  }}
                >
                  <span data-label="Место">№{number(o.rank)}</span>
                  <strong>{label(o, s)}</strong>
                  <span data-label="Запись">{o.round ? 'Раунд ' + o.round : '—'}</span>
                  <span data-label="Кадры">{o.wins}</span>
                  <span>
                    <Badge tone={reason[o.reason][2]}>{reason[o.reason][0]}</Badge>
                  </span>
                </button>
              ))}
            </div>
          )}
        </Listing>
        <small>
          За раунд можно записать до {s.batch} заявок. Список хранит до {s.records} записей. Срыв занимает
          место до конца заказа.
        </small>
      </Card>
    </>
  )
}
