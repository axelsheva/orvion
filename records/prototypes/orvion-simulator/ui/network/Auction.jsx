import { displayFrame, frameNumber } from './render/terms.js'
import { useState } from 'react'
import {
  ArrowRightIcon,
  ArrowsClockwiseIcon,
  CaretDownIcon,
  CaretUpIcon,
  CheckCircleIcon,
  FilmStripIcon,
  GavelIcon,
  InfoIcon,
  MedalIcon,
  PlusIcon,
} from '@phosphor-icons/react'
import { useSim } from '../session.jsx'
import { Badge, Card, Header } from '../Workspace.jsx'
import { Empty, Find, Glyph, Listing, Switch, useResource } from './parts.jsx'
import { cash, clock, frames, jobId, nodeName, number } from './model.js'
import {
  auctionLink,
  estimate,
  effective,
  hasFrameHistory,
  ranking,
  reasons,
  routeId,
  rules,
  shortNames,
  strategies,
} from './trading.js'

function Bids({ data: a, net, open, archived }) {
  const [method, set] = useState(a.terms.strategy)
  const [filter, select] = useState('all')
  const [search, find] = useState('')
  const [expanded, expand] = useState(0)
  const permitted = a.bids.filter((b) => !b.reason)
  const sorted = a.bids.slice().sort(ranking(method))
  const best = sorted.find((b) => !b.reason)
  const selected = a.bids.find((b) => b.node === a.winner)
  const visible = sorted.filter(
    (b) =>
      (filter === 'all' || (filter === 'eligible' ? !b.reason : !!b.reason)) &&
      [nodeName(net, b.node), b.reason, reasons[b.reason]]
        .join(' ')
        .toLowerCase()
        .includes(search.trim().toLowerCase()),
  )
  const actual = method === a.terms.strategy
  const terms = a.terms
  const unassigned = !a.waiting && a.attempts === 0
  return (
    <>
      <div className="nl-columns mx-award">
        <Card
          title={selected ? 'Назначение кадра' : unassigned ? 'Кадр без назначения' : 'Ожидание назначения'}
          extra={
            <Badge tone={selected ? 'green' : 'orange'}>
              {selected ? 'Цена зафиксирована' : frames[a.status]}
            </Badge>
          }
        >
          <div className="mx-winner">
            <Glyph
              icon={selected ? MedalIcon : FilmStripIcon}
              tone={selected ? 'blue' : 'orange'}
              size={27}
            />
            <div>
              <strong>{selected ? nodeName(net, selected.node) : 'Кадр ' + displayFrame(net, a)}</strong>
              <small>
                {selected
                  ? 'Заявка №' +
                    (selected.revision + 1) +
                    ' · ' +
                    selected.vram +
                    ' ГБ · ' +
                    selected.seconds +
                    ' с'
                  : unassigned
                    ? 'Заказ закрыт. Средства возвращены.'
                    : permitted.length
                      ? 'Есть подходящие заявки'
                      : 'Сейчас нет подходящих заявок'}
              </small>
            </div>
            <div>
              <strong>{selected ? cash(selected.rate) : '—'}</strong>
              <small>Лимит {cash(a.ceiling)}</small>
            </div>
          </div>
          <div className="nl-pair mx-summary">
            <b>{strategies[terms.strategy]}</b>
            <small>
              {unassigned ? 'При закрытии' : 'Снимок'} · {clock(a.time)}
            </small>
          </div>
          <p>{a.classic ? 'Запуск 0.2 учитывает очередь, цену и видеопамять.' : rules[terms.strategy]}</p>
          {selected && !archived && (
            <div className="sr-actions">
              <button className="nl-jump" onClick={() => open('node', selected.node)}>
                Нода <ArrowRightIcon />
              </button>
              <a className="nl-jump" href={'#/reputation/' + selected.node}>
                Репутация <ArrowRightIcon />
              </a>
              <a className="nl-jump" href={'#/checks/job/' + a.job + '/' + a.frame}>
                Проверки <ArrowRightIcon />
              </a>
            </div>
          )}
        </Card>
        <Card
          title="Выбор стратегии"
          extra={
            <small>
              {permitted.length} из {a.bids.length} допущены
            </small>
          }
        >
          <div className="mx-policy">
            {Object.entries(shortNames).map(([key, label]) => {
              const bid = permitted.slice().sort(ranking(key))[0]
              return (
                <button key={key} aria-pressed={key === method} onClick={() => set(key)}>
                  <span>
                    <b>{label}</b>
                    {key === terms.strategy && <CheckCircleIcon weight="fill" aria-label="Правило заказа" />}
                  </span>
                  <span>{bid ? nodeName(net, bid.node) : '—'}</span>
                  <strong>{bid ? cash(bid.rate, false) : '—'}</strong>
                </button>
              )
            })}
          </div>
          <small>Ставка в ORV. Сравнение не меняет аренду.</small>
        </Card>
      </div>
      <Card
        title={'Заявки · ' + visible.length}
        cls="nl-data mx-book"
        extra={
          <Switch
            label="Допуск"
            value={filter}
            set={select}
            values={{ all: 'Все', eligible: 'Допущены', blocked: 'Отклонены' }}
          />
        }
      >
        <div className="nl-tools">
          <Find value={search} set={find} placeholder="Нода или причина" />
          <span className="nl-spacer" />
          <span className="mx-detail">
            <InfoIcon size={16} />
            {rules[method]}
          </span>
        </div>
        <Listing
          items={visible}
          key={filter + search + method}
          limit={8}
          empty="Нет заявок с такими условиями."
        >
          {(rows) => (
            <>
              <div className="nl-grid-row nl-labels mx-bid">
                <span>Нода</span>
                <span>Ставка · ORV</span>
                <span>Оценка · ORV</span>
                <span>Срок</span>
                <span>Решение</span>
                <span />
              </div>
              {rows.map((b) => {
                const chosen = expanded === b.node
                const won = b.node === a.winner
                const top = b.node === best?.node
                const name = nodeName(net, b.node)
                return (
                  <div key={b.node}>
                    <button
                      className={'nl-grid-row mx-bid' + (top ? ' mx-winning' : '')}
                      aria-expanded={chosen}
                      onClick={() => expand(chosen ? 0 : b.node)}
                    >
                      <span className="nl-entity">
                        <Glyph
                          icon={top ? MedalIcon : GavelIcon}
                          tone={top ? 'green' : b.reason ? 'orange' : 'blue'}
                        />
                        <span>
                          <b>{name}</b>
                          <small>{b.vram} ГБ VRAM</small>
                        </span>
                      </span>
                      <span>
                        <b>{cash(b.rate, false)}</b>
                        <small className="mx-only-sm">Ставка</small>
                      </span>
                      <span>
                        {cash(estimate(b, method), false)}
                        <small className="mx-only-sm">Оценка</small>
                      </span>
                      <span>{b.seconds} с</span>
                      <span>
                        {b.reason ? (
                          <>
                            <b className="mx-code">{b.reason}</b>
                            <small>{reasons[b.reason]}</small>
                          </>
                        ) : (
                          <Badge tone={won ? 'green' : top ? 'blue' : 'grey'}>
                            {won
                              ? 'Победитель'
                              : top && (!actual || !selected)
                                ? 'Лучший вариант'
                                : 'Допущена'}
                          </Badge>
                        )}
                      </span>
                      {chosen ? <CaretUpIcon /> : <CaretDownIcon />}
                    </button>
                    {chosen && (
                      <div className="mx-expanded">
                        <b>
                          Заявка №{b.revision + 1} · {name}
                        </b>
                        <p>
                          {number(b.ok)} оплат · {number(b.failures)} срывов · проверка {b.samplePct}% · при
                          равенстве {b.tie}
                        </p>
                        <p>
                          Оценка = {cash(b.rate, false)} + {cash(terms.check, false)} +{' '}
                          {cash(terms.check + terms.panel + terms.delay, false)} × {b.failures + 1} /{' '}
                          {effective(b, method).den} = {cash(estimate(b, method))}
                        </p>
                        {method === 'entry' && b.starter && !b.reason && (
                          <p>Приоритет новичка на этом кадре.</p>
                        )}
                        <small>
                          Сумма для сравнения учитывает риск повторов и задержку. Исполнитель получает свою
                          ставку за принятый кадр.
                        </small>
                        {!archived && (
                          <button className="nl-jump" onClick={() => open('node', b.node)}>
                            Карточка ноды <ArrowRightIcon />
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                )
              })}
            </>
          )}
        </Listing>
      </Card>
    </>
  )
}

function AuctionTable({ run, net, open, archived }) {
  const { state: s, role } = useSim()
  const jobs = net.orders.filter(hasFrameHistory)
  const initial = routeId(2, jobs[0]?.id)
  const [chosen, choose] = useState(initial)
  const job = chosen || jobs[0]?.id
  const selected = jobs.find((o) => o.id === job)
  const first = frameNumber(selected, 1)
  const last = selected && frameNumber(selected, selected.count)
  const [frame, select] = useState(routeId(3, 1))
  const [attempt, change] = useState(routeId(4))
  const valid = selected && Number.isInteger(frame) && frame >= 1 && frame <= selected.count
  const key = valid ? 'auction/' + [run, job, frame, attempt].join('/') : null
  const [data, reload, message] = useResource(key, archived || s.playing ? 0 : s.revision)
  const go = (j, f, a) => {
    choose(j)
    select(f)
    change(a)
    history.replaceState(null, '', auctionLink(j, f, a) + (archived ? (a ? '' : '/0') + '/' + run : ''))
  }
  return (
    <>
      <Header
        title="Аукционы"
        subtitle={'Запуск №' + run + ' · ' + (archived ? 'Архив' : 'Назначение одного кадра')}
      >
        {archived ? (
          <a className="btn" href="#/auction">
            Текущий запуск
          </a>
        ) : (
          <a className="btn" href="#/market">
            Все ставки
          </a>
        )}
        {selected && !archived && (
          <button className="btn primary" onClick={() => open('order', job, frame)}>
            <FilmStripIcon size={17} />
            Кадр в заказе
          </button>
        )}
      </Header>
      {!jobs.length ? (
        <Card>
          <Empty>Сначала подтвердите резерв заказа в Desktop.</Empty>
          {role !== 'operator' && !archived && (
            <button className="btn primary" onClick={() => open('createOrder')}>
              <PlusIcon />
              Создать заказ
            </button>
          )}
        </Card>
      ) : (
        <>
          <Card cls="mx-pick">
            <div className="nl-form">
              <label className="nl-field">
                <span>Заказ</span>
                <select value={selected ? job : ''} onChange={(e) => go(+e.target.value, 1, 0)}>
                  {!selected && (
                    <option value="" disabled>
                      Выберите заказ
                    </option>
                  )}
                  {jobs.map((o) => (
                    <option key={o.id} value={o.id}>
                      {jobId(o.id)} · {o.title}
                    </option>
                  ))}
                </select>
              </label>
              <label className="nl-field">
                <span>Кадр{selected ? first === 1 ? ' из ' + number(selected.count) : ' · ' + first + '–' + last : ''}</span>
                <input
                  type="number"
                  min={first}
                  max={last}
                  step="1"
                  value={frame === '' ? '' : frameNumber(selected, frame)}
                  onChange={(e) => go(job, e.target.value === '' ? '' : +e.target.value - first + 1, 0)}
                />
              </label>
              <label className="nl-field">
                <span>Попытка</span>
                <select value={attempt} onChange={(e) => go(job, frame, +e.target.value)}>
                  <option value="0">Последняя</option>
                  {Array.from({ length: data?.attempts || (attempt && 1) || 0 }, (_, i) => (
                    <option key={i} value={data ? i + 1 : attempt}>
                      №{data ? i + 1 : attempt}
                    </option>
                  ))}
                </select>
              </label>
              <button
                className="sr-tool"
                disabled={!valid}
                aria-label="Обновить снимок"
                title="Обновить снимок"
                onClick={reload}
              >
                <ArrowsClockwiseIcon size={19} />
              </button>
            </div>
            {!valid && (
              <p className="mx-error" role="alert">
                Укажите доступный заказ и номер кадра.
              </p>
            )}
          </Card>
          {valid &&
            (message ||
              (data ? (
                <Bids
                  key={[job, frame, data.attempt].join('-')}
                  data={data}
                  open={open}
                  net={net}
                  archived={archived}
                />
              ) : (
                <Empty>Восстанавливаем заявки…</Empty>
              )))}
        </>
      )}
    </>
  )
}

export function Auction({ open }) {
  const { state: s } = useSim()
  const run = routeId(5, s.run)
  const archived = run !== s.run
  const [data, , message] = useResource(archived ? 'report/' + run : null)
  if (archived && !data) return message || <Empty>Открываем запуск…</Empty>
  const net = archived ? data.net : s.net
  if (net.admission) {
    const job = net.orders[0]
    return (
      <>
        <Header title="Аукционы" subtitle={'Запуск №' + run + ' · Admission Lab'} />
        <Card title="Выдача по правилу допуска">
          <p className="mx-note">
            Заказ B201 использует очередь допуска.{' '}
            {archived
              ? 'Сравните сохранённые запуски в разделе «Результаты».'
              : 'В очереди можно выбрать раунд, посмотреть заявки и разобрать повторную выдачу кадра.'}
          </p>
          <div className="sr-actions">
            <a className="btn primary" href={archived ? '#/results' : '#/admission'}>
              {archived ? 'К результатам' : 'К очереди допуска'}
            </a>
            {job && !archived && (
              <button className="btn" onClick={() => open('order', 1, Math.min(100, routeId(3, 1)))}>
                Открыть B201
              </button>
            )}
          </div>
        </Card>
      </>
    )
  }
  return <AuctionTable run={run} open={open} net={net} archived={archived} />
}
