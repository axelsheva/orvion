import { Fragment, useState, useRef, useEffect, useLayoutEffect } from 'react'
import {
  ArrowLeftIcon,
  ArrowsOutSimpleIcon,
  CheckCircleIcon,
  CheckIcon,
  DownloadSimpleIcon,
  ScalesIcon,
  CaretLeftIcon,
  CaretRightIcon,
  CaretDownIcon,
  PushPinIcon,
  PushPinSlashIcon,
  CopyIcon,
  SkipForwardIcon,
  WalletIcon,
  EyeIcon,
  CircleIcon,
} from '@phosphor-icons/react'
import { stats, orderStates, frameState, canDispute, matchesFrame, orv, advanceOrder } from './model.js'
import {
  Btn,
  IconBtn,
  Badge,
  Notice,
  Pairs,
  Modal,
  ReceiptDialog,
  Empty,
  Preview,
  Search,
  Select,
  useSession,
  picture,
  routeOrders,
  Paginator,
} from './ui.jsx'

const frameFilters = [
  ['all', 'Все кадры'],
  ...stats,
  ['missing', 'Оплачено, но не скачано'],
  ['ready', 'Можно скачать'],
  ['eligible', 'Можно возразить'],
  ['disputed', 'В споре'],
  ['review', 'На проверке'],
  ['working', 'В работе'],
  ['waiting', 'Без исполнителя'],
]

function FrameStrip({ order, focus, choose }) {
  const [block, setBlock] = useState(0)
  const [hover, setHover] = useState('')
  const rail = useRef(null)
  const keyboardTarget = useRef(null)
  const max = Math.ceil(order.frames.length / 100) - 1
  const start = block * 100
  const visible = order.frames.slice(start, start + 100)
  useLayoutEffect(() => {
    if (focus) setBlock(Math.floor((focus - 1) / 100))
  }, [focus])
  // On a block boundary the next button exists only after the new block mounts.
  useLayoutEffect(() => {
    if (keyboardTarget.current !== focus) return
    const target = rail.current?.querySelector('[data-frame="' + focus + '"]')
    if (!target) return
    keyboardTarget.current = null
    target.focus({ preventScroll: true })
  }, [focus, block])
  const move = (event, n) => {
    const columns = getComputedStyle(rail.current).gridTemplateColumns
    const stride = columns === 'none' ? visible.length : columns.split(' ').length
    const delta = {
      ArrowLeft: -1,
      ArrowRight: 1,
      ArrowUp: -stride,
      ArrowDown: stride,
      Home: 1 - n,
      End: order.s.count - n,
    }[event.key]
    if (delta === undefined) return
    event.preventDefault()
    const next = Math.max(1, Math.min(order.s.count, n + delta))
    if (next === n && next === focus) return
    keyboardTarget.current = next
    setBlock(Math.floor((next - 1) / 100))
    choose(next, false)
  }
  return (
    <section className="panel frame-panel" aria-label="Этапы выполнения заказа">
      <div className="row-between">
        <h2>
          Карта кадров <span className="map-hint">{hover}</span>
        </h2>
        <span className="note pager-line">
          {max > 0 && (
            <IconBtn
              icon={CaretLeftIcon}
              label="Предыдущие 100 кадров"
              disabled={!block}
              onClick={() => setBlock(block - 1)}
            />
          )}
          {start + 1}–{start + visible.length} из {order.s.count}
          {max > 0 && (
            <IconBtn
              icon={CaretRightIcon}
              label="Следующие 100 кадров"
              disabled={block === max}
              onClick={() => setBlock(block + 1)}
            />
          )}
        </span>
      </div>
      <div
        className="rail"
        ref={rail}
        role="group"
        aria-label="Перейти к кадру. Для выбора используйте стрелки"
        onPointerLeave={() => setHover('')}
        onBlur={() => setHover('')}
      >
        {visible.map((f, i) => {
          const state = frameState(f, order.closed)
          const label = 'Кадр ' + f.n + ' · ' + state[0]
          const step = visible.length <= 12 ? 1 : visible.length <= 50 ? 5 : 10
          const last = visible.length - i - 1
          const tick = !i || !last || ((i + 1) % step === 0 && last >= Math.ceil(step / 2))
          return (
            <button
              type="button"
              key={f.n}
              data-frame={f.n}
              aria-label={label}
              className={'rail-item ' + state[1]}
              onClick={() => choose(f.n, true)}
              aria-pressed={focus === f.n}
              tabIndex={
                focus > start && focus <= start + visible.length ? (f.n === focus ? 0 : -1) : i === 0 ? 0 : -1
              }
              onFocus={() => setHover(label)}
              onPointerEnter={() => setHover(label)}
              onKeyDown={(e) => move(e, f.n)}
            >
              <span className={tick ? 'tick' : ''}>{f.n}</span>
            </button>
          )
        })}
      </div>
      <div className="legend">
        {[
          ['green', 'Оплачен'],
          ['teal', 'Принят'],
          ['purple', 'Проверка'],
          ['blue', 'В работе'],
          ['orange', 'Спор'],
          ['grey', order.closed ? 'Отменён' : 'В очереди'],
        ].map(([tone, name]) => (
          <span key={tone}>
            <CircleIcon className={tone} weight="fill" size={9} />
            {name}
          </span>
        ))}
      </div>
    </section>
  )
}

function AttemptDetails({ frame: f, order: o, preview, openDispute }) {
  return (
    <div className="attempt">
      <div>
        <h3>История попыток</h3>
        {f.retry && (
          <p>
            <span className="mono">01 · Узел X</span> Срок аренды истёк. Узел сдал кадр поздно. Выплата 0 ORV.
          </p>
        )}
        {f.submitted || f.working ? (
          <p>
            <span className="mono">{f.retry ? '02 · Узел Y' : '01 · Узел Z'}</span>
            {f.working
              ? 'Рендер идёт.'
              : f.disputed
                ? 'Идёт спор.'
                : f.paid
                  ? 'Кадр принят. Одна выплата ' + orv(o.rate) + '.'
                  : f.accepted
                    ? 'Кадр принят. Идёт срок возражения.'
                    : 'Файл сдан. Идёт проверка.'}
          </p>
        ) : (
          <p>{o.closed ? 'Назначения прекращены.' : 'Ждём подходящего исполнителя. Резерв не списан.'}</p>
        )}
        {f.decided && <p>Проверка подтвердила результат. Спор завершён.</p>}
        {f.disputed && (
          <p>
            {f.reason}. Сумма спора {orv(o.rate)}. До решения около 2 ч.
          </p>
        )}
      </div>
      <div className="attempt-preview">
        {f.available && (
          <button onClick={preview} className="frame-thumb" aria-label={'Образец кадра ' + f.n}>
            <img alt="" src={picture(o.scene)} />
            <EyeIcon size={18} />
          </button>
        )}
        <div>
          <b>{f.downloaded ? 'Файл сверен' : f.available ? 'Файл у хранителя' : 'Файл ещё не сдан'}</b>
          <span>
            {f.downloaded
              ? 'Сохранён в демо'
              : f.paid
                ? 'Срок возражения прошёл'
                : f.disputed
                  ? 'Ожидаем решение'
                  : o.quality}
          </span>
          {canDispute(f) && (
            <button className="link" type="button" onClick={openDispute}>
              Возразить по кадру
            </button>
          )}
        </div>
      </div>
    </div>
  )
}

function Frames({
  order: o,
  filter,
  setFilter,
  expanded,
  setExpanded,
  page,
  setPage,
  query,
  setQuery,
  setDialog,
  sectionRef,
}) {
  const { connected } = useSession()
  const filtered = o.frames.filter((f) => matchesFrame(f, filter) && (!query || f.n === Number(query)))
  const at = Math.min(page, Math.max(1, Math.ceil(filtered.length / 10)))
  const rows = filtered.slice((at - 1) * 10, at * 10)
  const count = (key) => o.frames.filter((f) => matchesFrame(f, key)).length
  return (
    <>
      <div className="counts">
        {stats.map(([key, name]) => (
          <button
            type="button"
            key={key}
            aria-pressed={filter === key}
            onClick={() => setFilter(filter === key ? 'all' : key)}
          >
            <span>{name}</span>
            <b>
              {o.s[key]} <small>/ {o.s.count}</small>
            </b>
          </button>
        ))}
      </div>
      <div className="frame-tools" ref={sectionRef}>
        <div className="frame-chips">
          {[
            ['missing', 'Оплачено, но не скачано'],
            ['eligible', 'Можно возразить'],
          ].map(([key, title]) => (
            <button
              key={key}
              type="button"
              aria-pressed={filter === key}
              className="chip"
              onClick={() => setFilter(filter === key ? 'all' : key)}
            >
              {title}
              <b>{count(key)}</b>
            </button>
          ))}
        </div>
        <div className="frame-search">
          <Search
            type="numeric"
            placeholder="№ кадра"
            value={query}
            onChange={(v) => {
              setQuery(v.trim())
              setPage(1)
              setExpanded(null)
            }}
          />
          <Select label="Фильтр кадров" value={filter} onChange={(e) => setFilter(e.target.value)}>
            {frameFilters.map(([key, text]) => (
              <option key={key} value={key}>
                {key === 'waiting' && o.closed ? 'Отменены' : text} ({count(key)})
              </option>
            ))}
          </Select>
        </div>
      </div>
      {rows.length ? (
        <>
          <div className="table-surface">
            <table className="frames">
              <thead>
                <tr>
                  <th>Кадр</th>
                  <th>Статус</th>
                  <th>Файл</th>
                  <th>Выплата</th>
                  <th>Возражение</th>
                  <th aria-label="Действия" />
                </tr>
              </thead>
              <tbody>
                {rows.map((f) => {
                  const toggle = () => setExpanded((n) => (n === f.n ? null : f.n))
                  const preview = () => setDialog({ kind: 'preview', frame: f.n })
                  const dispute = () => setDialog({ kind: 'dispute', frame: f.n })
                  return (
                    <Fragment key={f.n}>
                      <tr
                        className={expanded === f.n ? 'expanded' : ''}
                        onClick={(e) => {
                          if (!e.target.closest('button,a')) toggle()
                        }}
                      >
                        <td>
                          <button
                            className="expand-frame"
                            aria-expanded={expanded === f.n}
                            onClick={toggle}
                            aria-label={'Попытки · кадр ' + f.n}
                          >
                            {expanded === f.n ? <CaretDownIcon /> : <CaretRightIcon />}
                            <span className="mono">{String(f.n).padStart(3, '0')}</span>
                            {f.retry && <span className="retry">×2</span>}
                          </button>
                        </td>
                        <td>
                          <Badge value={frameState(f, o.closed)} />
                        </td>
                        <td className="file-cell">
                          {f.downloaded ? (
                            <span className="success">
                              <CheckIcon weight="bold" />
                              Скачан
                            </span>
                          ) : f.available ? (
                            'Доступен'
                          ) : (
                            'Нет файла'
                          )}
                        </td>
                        <td className="amount-cell">
                          <span className="mobile-label">Выплата</span>
                          {f.paid ? orv(o.rate) : f.disputed ? 'Удержана' : '—'}
                        </td>
                        <td className="objection-cell">
                          {canDispute(f) ? (
                            <button className="link" disabled={!connected} onClick={dispute}>
                              Возразить · 50 мин
                            </button>
                          ) : f.disputed ? (
                            'Спор открыт'
                          ) : f.decided ? (
                            'Есть решение'
                          ) : f.paid ? (
                            'Срок прошёл'
                          ) : (
                            '—'
                          )}
                        </td>
                        <td className="frame-actions">
                          {f.available && (
                            <IconBtn
                              icon={EyeIcon}
                              label={'Посмотреть кадр ' + f.n}
                              size={18}
                              onClick={preview}
                            />
                          )}
                          {f.accepted && !f.downloaded && (
                            <IconBtn
                              icon={DownloadSimpleIcon}
                              size={18}
                              disabled={!connected}
                              label={'Скачать кадр ' + f.n}
                              onClick={() => setDialog({ kind: 'download', frame: f.n })}
                            />
                          )}
                        </td>
                      </tr>
                      {expanded === f.n && (
                        <tr className="expanded-content">
                          <td colSpan={6}>
                            <AttemptDetails order={o} frame={f} preview={preview} openDispute={dispute} />
                          </td>
                        </tr>
                      )}
                    </Fragment>
                  )
                })}
              </tbody>
            </table>
          </div>
          <Paginator
            page={at}
            setPage={(next) => {
              setPage(next)
              setExpanded(null)
              sectionRef.current.scrollIntoView({ block: 'start' })
            }}
            total={filtered.length}
            limit={10}
            unit="кадров"
          />
        </>
      ) : (
        <Empty
          title={filter === 'missing' && !query ? 'Все оплаченные кадры скачаны' : 'Кадры не найдены'}
          action={<Btn onClick={() => setFilter('all')}>Показать все кадры</Btn>}
        />
      )}
    </>
  )
}

function DisputeDialog({ order: o, frame, close, after }) {
  const { review, saveOrder, notify, connected } = useSession()
  const [reason, setReason] = useState('Дефект изображения')
  const [comment, setComment] = useState('')
  const item = o.frames[frame - 1]
  const submit = () => {
    if (!canDispute(item) || !connected) return
    close()
    review({
      title: 'Возражение по кадру ' + frame,
      items: [
        ['Заказ', o.title + ' · ' + o.id],
        ['Причина', reason],
        ['Сумма до решения', orv(o.rate)],
        ['Плата за спор', '0 ORV · демо'],
        ['Решение', 'Около 2 ч'],
      ],
      warning: 'В споре участвует только этот кадр. Остальные выплаты продолжатся.',
      accept: () => {
        saveOrder(o.id, (current) => ({
          ...current,
          frames: current.frames.map((f) =>
            f.n === frame && canDispute(f)
              ? { ...f, accepted: false, disputed: true, reason, comment: comment.trim() }
              : f,
          ),
        }))
        after()
        notify('Спор по кадру ' + frame + ' открыт')
      },
    })
  }
  return (
    <Modal
      title="Возразить по кадру"
      eyebrow={o.id + ' · Кадр ' + frame}
      close={close}
      footer={
        <>
          <Btn onClick={close}>Отмена</Btn>
          <Btn icon={WalletIcon} kind="primary" onClick={submit} disabled={!connected}>
            Проверить в кошельке
          </Btn>
        </>
      }
    >
      <label>
        Причина
        <Select value={reason} onChange={(e) => setReason(e.target.value)}>
          <option>Дефект изображения</option>
          <option>Файл недоступен</option>
          <option>Результат не совпадает</option>
          <option>Другой кадр</option>
        </Select>
      </label>
      <label>
        Комментарий
        <textarea
          rows={3}
          maxLength={400}
          placeholder="Опишите проблему без личных данных"
          value={comment}
          onChange={(e) => setComment(e.target.value)}
        />
      </label>
      <Pairs
        items={[
          ['До конца срока', 'Около 50 мин'],
          ['Сумма спора', orv(o.rate)],
          ['Плата в демо', '0 ORV'],
        ]}
      />
    </Modal>
  )
}

function OrderLedger({ order: o }) {
  const { connected, saveOrder, notify, review } = useSession()
  const closeJob = () =>
    review({
      title: 'Закрыть заказ',
      items: [
        ['Заказ', o.title],
        ['Кадров до расчёта', o.s.submitted + o.s.working - o.s.paid],
        ['Оплачено', orv(o.s.spent)],
        ['Новых списаний сейчас', '0 ORV'],
      ],
      warning: 'Новые назначения прекратятся. Выданные задания и споры должны завершиться.',
      accept: () => {
        const refund = saveOrder(o.id, (cur) => ({ ...cur, closed: true }))
        notify(refund ? 'Возвращено ' + orv(refund) : 'Заказ закрывается. Ждём расчёта.')
      },
    })
  return (
    <div className="two-cols">
      <section className="panel pad">
        <h2>Резерв заказа</h2>
        <Pairs
          items={[
            ['Исходный резерв', orv(o.limit)],
            ['Оплачено', orv(o.s.spent)],
            ['Возвращено', orv(o.s.returned)],
            ['Остаток резерва', orv(o.s.reserve)],
            ['Занято работой', orv(o.s.locked)],
            ['Свободная часть', orv(o.s.reserve - o.s.locked)],
            ['Из занятых средств в споре', orv(o.s.disputed * o.rate)],
          ]}
        />
        <p className="note">
          После расчёта клиент вернёт свободную часть резерва. В демо действуют нулевые комиссии за расчёт.
        </p>
      </section>
      <section className="panel pad">
        <h2>Условия</h2>
        <Pairs
          items={[
            ['Цена принятого кадра', orv(o.rate)],
            ['Способ проверки', 'Повтор рендера'],
            ['Срок аренды', '30 мин'],
            ['Проверка', '15 мин'],
            ['Возражение', '60 мин'],
            ['Решение спора', '2 ч'],
            ['Срок назначений', o.due],
          ]}
        />
        {!o.s.done && !o.closed && (
          <Btn onClick={closeJob} disabled={!connected}>
            Закрыть заказ
          </Btn>
        )}
      </section>
    </div>
  )
}

function Disputes({ order: o, choose }) {
  const { saveOrder, notify, connected } = useSession()
  const items = o.frames.filter((f) => f.disputed || f.decided)
  if (!items.length)
    return (
      <Empty icon={ScalesIcon} title="Споров ещё нет">
        Возражение можно подать по принятому кадру до конца срока возражения.
      </Empty>
    )
  function decide(frame) {
    saveOrder(o.id, (current) => ({
      ...current,
      frames: current.frames.map((f) =>
        f.n === frame.n ? { ...f, disputed: false, decided: true, accepted: true, paid: true } : f,
      ),
    }))
    notify('Решение получено. Выплата за кадр ' + frame.n + ' составила ' + orv(o.rate))
  }
  return (
    <div className="stack-gap">
      {items.map((f) => (
        <div key={f.n} className="panel pad dispute">
          <div className="row-between">
            <h2>Кадр {f.n}</h2>
            {f.disputed ? (
              <Badge color="orange">Спор открыт</Badge>
            ) : (
              <Badge color="green">Решение принято</Badge>
            )}
          </div>
          <p>{f.reason || 'Повторная проверка результата'}</p>
          {f.comment && <p>{f.comment}</p>}
          <p className="note">
            {f.disputed
              ? 'До решения около 2 ч. Удержано ' + orv(o.rate) + '.'
              : 'Проверяющие подтвердили результат. Исполнитель получил ' + orv(o.rate) + '.'}
          </p>
          <div className="button-row">
            <Btn onClick={() => choose(f.n, true)}>Показать кадр</Btn>
            {f.disputed && (
              <Btn kind="primary" icon={SkipForwardIcon} disabled={!connected} onClick={() => decide(f)}>
                Получить решение в демо
              </Btn>
            )}
          </div>
        </div>
      ))}
    </div>
  )
}

function History({ order: o }) {
  const events = [
    ['Заказ открыт', o.created + ' · Резерв ' + orv(o.limit)],
    o.s.submitted > 0 && ['Результаты получены', 'Файлов у хранителей · ' + o.s.available],
    o.frames.some((f) => f.retry) && [
      'Срок аренды истёк',
      'Кадр 37 · Узел X не получил оплату. Началась попытка 2.',
    ],
    o.s.disputed > 0 && ['Открыт спор', 'Сумма до решения · ' + orv(o.s.disputed * o.rate)],
    o.frames.some((f) => f.decided) && [
      'Есть решение по спору',
      'Результат подтверждён. Повторной выплаты нет.',
    ],
    o.s.paid > 0 && ['Прошли выплаты', o.s.paid + ' из ' + o.s.count + ' · ' + orv(o.s.spent)],
    o.s.downloaded > 0 && ['Файлы сверены', o.s.downloaded + ' из ' + o.s.count],
    o.s.done && ['Окончательный расчёт', 'Возврат ' + orv(o.s.returned)],
  ].filter(Boolean)
  return (
    <div className="panel events">
      {events.reverse().map(([title, msg]) => (
        <div key={title}>
          <CheckCircleIcon size={19} />
          <strong>{title}</strong>
          <span>{msg}</span>
        </div>
      ))}
    </div>
  )
}

export function OrderDetail({ order: o }) {
  const { pin, route, duplicate, saveOrder, connected, notify } = useSession()
  const initialFilter = route.params.get('filter')
  const initialFrame = Number(route.params.get('frame'))
  const [filter, changeFilter] = useState(
    frameFilters.some((x) => x[0] === initialFilter) ? initialFilter : 'all',
  )
  const [tab, setTab] = useState('frames')
  const [query, setQuery] = useState('')
  const [page, setPage] = useState(1)
  const [expanded, setExpanded] = useState(null)
  const [dialog, setDialog] = useState(null)
  const sectionRef = useRef()
  const navRef = useRef()
  const showSection = (key) => {
    setTab(key)
    requestAnimationFrame(() => navRef.current?.scrollIntoView({ block: 'start' }))
  }
  const switchFilter = (key) => {
    changeFilter(key)
    setQuery('')
    setExpanded(null)
    setPage(1)
    setTab('frames')
  }
  const close = () => setDialog(null)
  const choose = (n, scroll) => {
    changeFilter('all')
    setQuery('')
    setExpanded(n)
    setTab('frames')
    setPage(Math.ceil(n / 10))
    if (scroll)
      requestAnimationFrame(() => document.querySelector('tr.expanded')?.scrollIntoView({ block: 'center' }))
  }
  useEffect(() => {
    if (Number.isInteger(initialFrame) && initialFrame >= 1 && initialFrame <= o.s.count) {
      choose(initialFrame, true)
    } else if (frameFilters.some((x) => x[0] === initialFilter)) {
      switchFilter(initialFilter)
      requestAnimationFrame(() => sectionRef.current?.scrollIntoView({ block: 'start' }))
    }
  }, [initialFilter, initialFrame, o.s.count])
  const advance = () => {
    const refund = saveOrder(o.id, advanceOrder)
    notify(refund ? 'Заказ завершён. Возврат ' + orv(refund) : 'Демо · Состояние кадров обновлено')
  }
  const canAdvance = !o.s.done && (o.closed ? o.s.submitted + o.s.working : o.s.count) > o.s.paid + o.s.disputed
  return (
    <>
      <a className="back" href={routeOrders}>
        <ArrowLeftIcon />
        Все заказы
      </a>
      <div className="job-header">
        <button
          type="button"
          className="cover"
          onClick={() => setDialog({ kind: 'preview' })}
          aria-label="Просмотр сцены"
        >
          <img alt="" src={picture(o.scene)} />
          <ArrowsOutSimpleIcon size={17} weight="bold" />
        </button>
        <div className="job-info">
          <div className="title-line">
            <h1>{o.title}</h1>
            <Badge value={orderStates[o.s.status]} />
          </div>
          <p className="muted">
            <span className="mono">{o.id}</span> · Blender {o.device.toUpperCase()} · {o.quality} · {o.mode}
          </p>
        </div>
        <div className="job-buttons button-row">
          <IconBtn
            icon={o.pinned ? PushPinSlashIcon : PushPinIcon}
            label={o.pinned ? 'Открепить заказ' : 'Закрепить заказ'}
            onClick={() => {
              pin(o.id)
              notify(o.pinned ? 'Заказ откреплён' : 'Заказ закреплён')
            }}
            className="outlined"
          />
          <IconBtn icon={CopyIcon} className="outlined" label="Создать копию" onClick={() => duplicate(o)} />
          {o.s.ready > 0 && (
            <Btn
              kind="primary"
              icon={DownloadSimpleIcon}
              disabled={!connected}
              onClick={() => setDialog({ kind: 'download' })}
            >
              Скачать ({o.s.ready})
            </Btn>
          )}
        </div>
      </div>
      <div className="order-balance">
        <span>
          В резерве <b>{orv(o.s.reserve)}</b>
        </span>
        <span>
          Оплачено <b>{orv(o.s.spent)}</b>
        </span>
        {o.s.done ? (
          <span>
            Возвращено <b>{orv(o.s.returned)}</b>
          </span>
        ) : (
          <span>
            Срок <b>{o.due}</b>
          </span>
        )}
        {canAdvance && (
          <button type="button" className="link" disabled={!connected} onClick={advance}>
            <SkipForwardIcon size={16} />
            Следующий этап
          </button>
        )}
      </div>
      {o.s.done && o.s.missing > 0 && (
        <Notice
          tone="orange"
          title="Не все файлы получены"
          action={
            <Btn
              onClick={() => {
                switchFilter('missing')
                showSection('frames')
              }}
            >
              Найти файлы
            </Btn>
          }
        >
          Оплачено {o.s.paid} из {o.s.count}. Скачано и сверено {o.s.downloaded} из {o.s.count}.
        </Notice>
      )}
      {o.s.disputed > 0 && (
        <Notice tone="orange" action={<Btn onClick={() => showSection('disputes')}>К спору</Btn>}>
          Спор открыт. До решения удержано {orv(o.s.disputed * o.rate)}. Остальные выплаты продолжатся.
        </Notice>
      )}
      <FrameStrip order={o} focus={expanded || 0} choose={choose} />
      <nav className="tabs sub-tabs" ref={navRef} aria-label="Разделы заказа">
        {[
          ['frames', 'Кадры'],
          ['finance', 'Финансы'],
          ['disputes', 'Споры'],
          ['history', 'Журнал'],
        ].map(([key, label]) => (
          <button type="button" key={key} aria-pressed={tab === key} onClick={() => setTab(key)}>
            {label}
            {key === 'disputes' && o.s.disputed > 0 && <span>{o.s.disputed}</span>}
          </button>
        ))}
      </nav>
      {tab === 'finance' && <OrderLedger order={o} />}
      {tab === 'disputes' && <Disputes order={o} choose={choose} />}
      {tab === 'history' && <History order={o} />}
      {tab === 'frames' && (
        <Frames
          {...{
            order: o,
            filter,
            setFilter: switchFilter,
            expanded,
            setExpanded,
            query,
            setQuery,
            page,
            setPage,
            setDialog,
            sectionRef,
          }}
        />
      )}
      {dialog?.kind === 'download' && <ReceiptDialog order={o} frame={dialog.frame} close={close} />}
      {dialog?.kind === 'preview' && <Preview order={o} frame={dialog.frame} close={close} />}
      {dialog?.kind === 'dispute' && (
        <DisputeDialog
          order={o}
          frame={dialog.frame}
          close={close}
          after={() => {
            switchFilter('all')
            showSection('disputes')
          }}
        />
      )}
    </>
  )
}
