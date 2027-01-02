import { frameCount } from '../scenario.js'
import { useEffect, useRef, useState } from 'react'
import {
  CaretRightIcon,
  CheckCircleIcon,
  ClockIcon,
  CubeIcon,
  FilmStripIcon,
  PlusIcon,
  WalletIcon,
  ArrowRightIcon,
  ArrowsClockwiseIcon,
} from '@phosphor-icons/react'
import { Header, Card, Badge, Dialog } from '../Workspace.jsx'
import { Rows } from '../Details.jsx'
import { useSim, endpoint } from '../session.jsx'
import { frameNumber, tiers } from './render/terms.js'
import { CostFields } from './MarketInputs.jsx'
import { rules as admissionRules, bounded } from './admission/model.js'
import { overhead, strategies, rules, auctionLink, charges, hasFrameHistory } from './trading.js'
import {
  Bar,
  Confirm,
  Empty,
  EventLine,
  Field,
  Find,
  Glyph,
  Jump,
  KPI,
  Listing,
  Switch,
  useResource,
} from './parts.jsx'
import { cash, clock, frames, jobId, nodeName, number, pct, stages, tone, unit } from './model.js'

const moneyOptions = { step: 0.000001, min: 0.000001, unit: 'ORV' }
const sizes = { 720: '1280 × 720', 1080: '1920 × 1080', 2160: '3840 × 2160', 4320: '7680 × 4320' }
const retryNote =
  'Повторные проверки и споры оплачиваются из остатка на тот же кадр. Общая сумма не превысит бюджет заказа.'
function Quote({ payload, form }) {
  const { state: s } = useSim()
  const [quote, set] = useState(null)
  const body = JSON.stringify({ run: s.run, ...payload })
  useEffect(() => {
    const controller = new AbortController()
    const timer = setTimeout(async () => {
      if (!form.current?.matches(':valid')) {
        set({ body, result: { message: 'Заполните поля заказа для оценки.' } })
        return
      }
      try {
        const response = await fetch(endpoint + '/api/network/quote', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body,
          signal: controller.signal,
        })
        const result = await response.json()
        if (!controller.signal.aborted) set({ body, result })
      } catch {
        if (!controller.signal.aborted) set({ body, result: { message: 'Не удалось получить оценку.' } })
      }
    }, 150)
    return () => {
      clearTimeout(timer)
      controller.abort()
    }
  }, [body, form, s.version, Math.floor(s.net.time / 5)])
  const data = quote?.body === body ? quote.result : null
  if (!data) return <small>Уточняем ставки…</small>
  if (data.message) return <small role="alert">{data.message}</small>
  const bid = data.bids.find((b) => b.node === data.winner)
  const eligible = data.bids.filter((b) => !b.reason)
  return (
    <div className="mx-quote" aria-live="polite">
      <div className="nl-pair">
        <b>Оценка · {clock(data.time)}</b>
        <small>Доступно нод · {eligible.length}</small>
      </div>
      {bid ? (
        <div className="nl-pair">
          <span>Первый кадр · {nodeName(s.net, bid.node)}</span>
          <b>{cash(bid.rate)}</b>
        </div>
      ) : (
        <p className="mx-note">
          Свободных нод по этим условиям нет. Заказ будет ждать подходящую ставку до конца срока.
        </p>
      )}
      <small>
        Ставка фиксируется при выдаче кадра. На первую попытку каждого кадра заложено суммарно{' '}
        {cash(payload.draft.count * overhead(payload.terms))} на проверки, споры и комиссии.
      </small>
      <small>
        Одна проверка · {cash(payload.terms.check)}. Решение одного спора · {cash(payload.terms.panel)}.
        Комиссия за принятый кадр · {cash(payload.terms.fee)}. {retryNote}
      </small>
      {payload.draft.limit <= unit && (
        <small>
          Мест новичков одновременно · {Math.max(1, Math.floor(payload.draft.count / 10))}. Предел расходов на
          проверки, споры и комиссии при их срывах ·{' '}
          {cash(Math.max(1, Math.floor(payload.draft.count / 10)) * overhead(payload.terms))}. До
          подтверждения резерв равен нулю.
        </small>
      )}
    </div>
  )
}

function CustomerForm({ close, open }) {
  const { state: s, send, ready } = useSim()
  const form = useRef(null)
  const [draft, set] = useState({
    title: 'Лунный мост',
    customer: 1,
    count: 100,
    resolution: 1080,
    vram: 8,
    limit: 0.2,
    lease: 30,
    deadline: 3600,
    reviewPct: 20,
  })
  const [config] = useResource(s.net.plan.market ? null : 'market')
  const [strategy, choose] = useState(s.net.plan.market?.terms.strategy || 'classic')
  const [edited, adjust] = useState(null)
  const defaults = edited || s.net.plan.market?.terms || config?.demo.terms
  const terms = strategy === 'classic' ? null : { ...defaults, strategy }
  const [override, setBudget] = useState(null)
  const field = (key, title, props = {}) => (
    <Field title={title} value={draft[key]} set={(x) => set({ ...draft, [key]: x })} {...props} />
  )
  const limit = Math.round(draft.limit * unit),
    minimum = draft.count * (limit + overhead(terms))
  const budget = override == null ? minimum : Math.round(override * unit)
  const customer = s.net.customers[draft.customer - 1]
  const suitable = s.net.nodes.filter(
    (n) =>
      n.kind === 'compute' && n.online && !n.history.restricted && n.rate <= limit && n.vram >= draft.vram,
  )
  const payload = {
    draft: { ...draft, title: draft.title.trim(), limit, budget },
    ...(terms ? { terms } : {}),
  }
  const submit = async (e) => {
    e.preventDefault()
    if (
      await send({
        type: 'edit',
        edit: { type: terms ? 'buy' : 'create', ...payload },
      })
    ) {
      open('order', s.net.orders.length + 1)
    }
  }
  return (
    <Dialog
      title="Новый заказ Blender"
      cls="nl-wide"
      close={close}
      footer={
        <>
          <button className="btn" onClick={close}>
            Отмена
          </button>
          <button
            className="btn primary"
            form="create-blender"
            type="submit"
            disabled={!ready || budget > customer.available || budget < minimum || !draft.title.trim()}
          >
            Отправить в Desktop <ArrowRightIcon size={16} />
          </button>
        </>
      }
    >
      <form ref={form} id="create-blender" className="nl-form" onSubmit={submit}>
        {field('title', 'Название проекта', { type: 'text', maxLength: 64 })}
        {field('customer', 'Заказчик', {
          values: Object.fromEntries(s.net.customers.map((c) => [c.id, c.name])),
        })}
        {field('count', 'Количество кадров', { min: 1, max: 10000 })}
        {field('resolution', 'Разрешение', { values: sizes })}
        {field('vram', 'Минимум VRAM', { min: 1, max: 512, unit: 'ГБ' })}
        {field('reviewPct', 'Повторная проверка', { min: 0, max: 100, unit: '%' })}
        {field('lease', 'Аренда кадра', { min: 1, max: 3600, unit: 'с' })}
        {field('deadline', 'Срок заказа', { min: 1, max: 86400, unit: 'с' })}
        {field('limit', 'Лимит за кадр', { ...moneyOptions, max: 10 })}
        <Field
          title="Общий бюджет"
          value={override ?? minimum / unit}
          set={setBudget}
          {...moneyOptions}
          min={minimum / unit}
          max={customer.available / unit}
        />
        {defaults && (
          <>
            <Field
              title="Стратегия отбора"
              values={
                s.net.plan.market ? strategies : { classic: 'Очередь 0.2 · без расходов', ...strategies }
              }
              value={strategy}
              set={choose}
            />
            <small>{terms ? rules[strategy] : 'Старая очередь сохраняет условия версии 0.2.'}</small>
            {terms && (
              <details className="nl-full nl-extra-settings">
                <summary>Проверка, спор и комиссия · {cash(overhead(terms))} на первую попытку</summary>
                <div className="nl-form">
                  <CostFields terms={terms} change={adjust} />
                </div>
              </details>
            )}
          </>
        )}
        <div className="nl-full nl-summary mx-quote">
          <div className="nl-pair">
            <b>Cycles · GPU · Public</b>
            <strong>{cash(budget)}</strong>
          </div>
          <small>
            {!terms && 'Подходящих нод в сети · ' + suitable.length + '. '}Доступно {cash(customer.available)}
            .
          </small>
          {terms &&
          draft.title.trim() &&
          budget >= minimum &&
          budget <= customer.available &&
          limit &&
          draft.count > 0 ? (
            <Quote payload={payload} form={form} />
          ) : null}
          {override != null && (
            <button type="button" className="nl-jump" onClick={() => setBudget(null)}>
              Рассчитать по лимиту · {cash(minimum)}
            </button>
          )}
          {budget < minimum || budget > customer.available ? (
            <p role="alert">Бюджет должен покрыть все кадры и не превышать баланс.</p>
          ) : !terms && !suitable.length ? (
            <p>Подходящих нод пока нет. После подтверждения заказ будет ждать до конца срока.</p>
          ) : (
            <small>Desktop запросит подтверждение. До этого баланс не изменится.</small>
          )}
        </div>
      </form>
    </Dialog>
  )
}

export function OrderList({ items, open, limit = 10 }) {
  const { state: s } = useSim()
  return (
    <Listing items={items} limit={limit} empty="Заказов с этими условиями пока нет.">
      {(list) => (
        <>
          <div className="nl-grid-row nl-order-row nl-labels">
            <span>Проект</span>
            <span>Заказчик</span>
            <span>Статус</span>
            <span>Оплачено кадров</span>
            <span>Резерв, ORV</span>
            <span />
          </div>
          {list.map((o) => (
            <button
              key={o.id}
              aria-label={'Заказ ' + jobId(o.id) + ' · ' + o.title}
              className="nl-grid-row nl-order-row"
              onClick={() => open('order', o.id)}
            >
              <span className="nl-entity">
                <Glyph icon={CubeIcon} tone={o.state === 'approval' ? 'orange' : 'blue'} />
                <span>
                  <b>{o.title}</b>
                  <small>
                    {jobId(o.id)} · {o.resolution}p
                  </small>
                </span>
              </span>
              <span>{s.net.customers[o.customer - 1].name}</span>
              <Badge tone={tone(o.state)}>{stages[o.state]}</Badge>
              <span className="nl-job-count">
                {number(o.paid)} / {number(o.count)}
                <Bar value={pct(o.paid, o.count)} tone={o.paid === o.count ? 'green' : 'blue'} />
              </span>
              <b>{o.state === 'approval' ? 'До ' + cash(o.budget, false) : cash(o.reserved, false)}</b>
              <CaretRightIcon />
            </button>
          ))}
        </>
      )}
    </Listing>
  )
}

export function Orders({ open, approvals }) {
  const { state: s, role } = useSim()
  const [query, search] = useState('')
  const [which, set] = useState(approvals ? 'approval' : 'all')
  const orders = s.net.orders
  const items = orders
    .filter(
      (o) =>
        (which === 'all' ||
          which === o.state ||
          (which === 'finished' && !['approval', 'active'].includes(o.state))) &&
        (o.title + jobId(o.id) + s.net.customers[o.customer - 1].name)
          .toLowerCase()
          .includes(query.trim().toLowerCase()),
    )
    .reverse()
  const pending = orders.filter((o) => o.state === 'approval')
  return (
    <>
      <Header
        title={approvals ? 'Запросы' : role === 'web' ? 'Мои заказы' : 'Заказы'}
        subtitle={
          approvals ? 'Подтвердите резерв или отклоните заявку' : 'Blender Cycles · Общая очередь заданий'
        }
      >
        {s.net.admission ? (
          <a className="btn primary" href="#/admission">
            К условиям допуска
          </a>
        ) : (
          ['simulator', 'web'].includes(role) && (
            <button className="btn primary" onClick={() => open('createOrder')}>
              <PlusIcon size={17} />
              Создать заказ
            </button>
          )
        )}
      </Header>
      <KPI
        items={[
          [
            'Заказы',
            orders.length,
            'В работе · ' + orders.filter((o) => o.state === 'active').length,
            FilmStripIcon,
            'blue',
          ],
          [
            'Ждут резерва',
            pending.length,
            'На сумму ' + cash(pending.reduce((a, o) => a + o.budget, 0)),
            ClockIcon,
            'orange',
          ],
          [
            'Оплачено кадров',
            number(s.net.stats.paid),
            'Всего · ' + number(s.summary.frames),
            CheckCircleIcon,
            'green',
          ],
          ['Зарезервировано', cash(s.summary.balance.reserved, false), 'Тестовые ORV', WalletIcon, 'purple'],
        ]}
      />
      <Card cls="nl-data">
        <div className="nl-tools">
          <Switch
            label="Статус заказа"
            values={{ all: 'Все', approval: 'Ждут резерва', active: 'В работе', finished: 'Завершены' }}
            value={which}
            set={set}
          />
          <Find placeholder="Проект или номер" value={query} set={search} />
        </div>
        <OrderList key={query + which} items={items} open={open} />
      </Card>
      {approvals && !s.playing && orders.some((o) => o.state === 'active') && (
        <div className="nl-hint">
          Часы на паузе. <Jump to="simulator/network">Продолжить в Simulator</Jump>
        </div>
      )}
    </>
  )
}

function FrameInspector({ o, close, initial }) {
  const { state: s, role } = useSim()
  const [report, refresh, message] = useResource('report/' + s.run)
  const at = Number.isInteger(initial) && initial <= o.count && initial > 0 ? initial : 1
  const [frame, select] = useState(at)
  const [start, move] = useState(50 * Math.floor((at - 1) / 50))
  if (message) return message
  if (!report) return <Empty>Загрузка снимка…</Empty>
  const items = report.frames[o.id - 1] || []
  const f = items[frame - 1]
  const events = report.events.filter((e) => e.job === o.id && e.frame === frame)
  return (
    <>
      <div className="nl-pair">
        <b>Кадры · {clock(report.net.time)}</b>
        <button className="nl-jump" onClick={refresh}>
          <ArrowsClockwiseIcon size={16} />
          Обновить
        </button>
      </div>
      <div className="nl-pair">
        <label>
          Блок{' '}
          <select
            aria-label="Блок кадров"
            value={start}
            onChange={(e) => {
              move(+e.target.value)
              select(+e.target.value + 1)
            }}
          >
            {Array.from({ length: Math.ceil(items.length / 50) }, (_, i) => (
              <option value={i * 50} key={i}>
                {frameNumber(o, i * 50 + 1)}–{frameNumber(o, Math.min(items.length, (i + 1) * 50))}
              </option>
            ))}
          </select>
        </label>
        <small>Выберите кадр для проверки</small>
      </div>
      <div className={'nl-frames' + (frameNumber(o, o.count) > 999 ? ' nl-wide-frames' : '')}>
        {items.slice(start, start + 50).map((i) => (
          <button
            key={i.number}
            aria-pressed={frame === i.number}
            className={'nl-frame ' + i.state}
            title={frames[i.state]}
            onClick={() => select(i.number)}
          >
            {frameNumber(o, i.number)}
          </button>
        ))}
      </div>
      {f && (
        <div className="nl-pair">
          <strong>
            №{frameNumber(o, frame)} · {frames[f.state]}
          </strong>
          <small>{f.node ? nodeName(report.net, f.node) + ' · ' + cash(f.rate) : 'Нет исполнителя'}</small>
        </div>
      )}
      {f && report.net.admission && (
        <a className="nl-jump" href="#/admission" onClick={close}>
          К выдаче кадров <ArrowRightIcon />
        </a>
      )}
      {f && !report.net.admission && role !== 'desktop' && (
        <div className="sr-actions">
          <a href={auctionLink(o.id, frame)} className="nl-jump" onClick={close}>
            Аукцион кадра <ArrowRightIcon />
          </a>
          <a href={'#/checks/job/' + o.id + '/' + frame} className="nl-jump" onClick={close}>
            Проверки кадра <ArrowRightIcon />
          </a>
        </div>
      )}
      <div>
        {events.slice(-8).map((e) => (
          <EventLine
            key={e.id}
            event={e}
            net={report.net}
            compact
            onClick={() => {
              location.hash = '#/timeline/' + e.id
              close()
            }}
          />
        ))}
      </div>
    </>
  )
}

export function OrderOverlay({ type, id, open, close, frame }) {
  const { state: s, role, send, ready } = useSim()
  const [confirm, ask] = useState('')
  const [agree, consent] = useState(false)
  const [inspect, set] = useState(!!frame)
  if (type === 'createOrder') return <CustomerForm open={open} close={close} />
  const o = s.net.orders[id - 1]
  if (!o) return null
  const pending = o.state === 'approval',
    desktop = role === 'desktop'
  const customer = s.net.customers[o.customer - 1]
  const available = customer.available
  const cancel =
    ['web', 'simulator'].includes(role) && (pending || (o.state === 'active' && o.expires > s.net.time))
  if (confirm)
    return (
      <Confirm
        close={() => ask('')}
        title={confirm === 'decline' ? 'Отклонить запрос?' : 'Отменить заказ?'}
        action={{ type: 'edit', edit: { type: confirm, job: id } }}
        after={close}
        label={confirm === 'decline' ? 'Отклонить запрос' : 'Подтвердить отмену'}
        danger
      >
        <p>
          {pending
            ? 'Баланс не изменится.'
            : 'Сданные кадры пройдут проверку. Сервер вернёт свободный остаток.'}
        </p>
      </Confirm>
    )
  return (
    <Dialog
      cls="nl-dialog-order nl-wide"
      close={close}
      title={jobId(o.id) + ' · ' + o.title}
      footer={
        <>
          {pending && desktop ? (
            <>
              <button className="btn red-text" disabled={!ready} onClick={() => ask('decline')}>
                Отклонить
              </button>
              <button
                className="btn primary"
                disabled={!ready || !agree || available < o.budget}
                onClick={async () => {
                  if (await send({ type: 'edit', edit: { type: 'approve', job: id } })) close()
                }}
              >
                Подтвердить резерв
              </button>
            </>
          ) : (
            <>
              {cancel && (
                <button className="btn red-text" onClick={() => ask('cancel')}>
                  Отменить заказ
                </button>
              )}
              {pending ? (
                <Jump primary to={'desktop/approvals/' + o.id}>
                  Открыть Desktop
                </Jump>
              ) : (
                <button className="btn" onClick={close}>
                  Закрыть
                </button>
              )}
              {!s.playing && o.state === 'active' && role !== 'simulator' && (
                <Jump to="simulator/network">Запустить часы</Jump>
              )}
            </>
          )}
        </>
      }
    >
      <div className="nl-pair">
        <b>{customer.name}</b>
        <Badge tone={tone(o.state)}>{stages[o.state]}</Badge>
      </div>
      <Rows
        items={[
          ['Сцена', frameCount(o.count) + ' · ' + sizes[o.resolution]],
          ['Рендер', 'Cycles · GPU от ' + o.vram + ' ГБ · Public'],
          ...(o.render
            ? [
                ['Источник', 'Web 0.2 · Blender ' + o.render.offer.brief.blender],
                ['Диапазон', frameNumber(o, 1) + '–' + frameNumber(o, o.count)],
              ]
            : []),
          ['Лимит за кадр', cash(o.limit)],
          ...(s.net.admission ? [['Ставка Aurora 01', cash(s.net.admission.spec.bid)]] : []),
          [o.terms ? 'Минимум проверок' : 'Проверка', o.reviewPct + '% · аренда ' + o.lease + ' с'],
          [
            'Стратегия',
            s.net.admission
              ? admissionRules[s.net.admission.spec.rule]
              : o.terms
                ? (o.render ? tiers[o.terms.strategy] : strategies[o.terms.strategy])
                : 'Очередь 0.2',
          ],
          ['Срок', pending ? o.deadline + ' с после резерва' : o.expires ? clock(o.expires) : '—'],
          ['Бюджет', cash(o.budget)],
          ...(s.net.admission
            ? [
                [
                  'Лимит риска',
                  bounded(s.net.admission.spec.rule) ? cash(s.net.admission.spec.risk) : 'Без ограничения',
                ],
                ['Заявки вне группы новичков', number(s.net.admission.spec.empty)],
                ['Проба GPU', cash(s.net.admission.spec.checkCost)],
                ['Один срыв', cash(s.net.admission.spec.lostCost)],
                ['Пробы и срывы', cash(s.net.admission.riskUsed)],
                ['Проверки и комиссии', cash(o.costs.checks + o.costs.fees)],
                ['Все расходы', cash(o.spent + charges(o))],
              ]
            : []),
          ...(o.terms
            ? pending
              ? [
                  ['Исполнители · до', cash(o.limit * o.count)],
                  ['Одна проверка', cash(o.terms.check)],
                  ['Решение одного спора', cash(o.terms.panel)],
                  ['Комиссия за принятый кадр', cash(o.terms.fee)],
                  ['Расходы на первые попытки', cash(o.count * overhead(o.terms))],
                  ['Дополнительный запас', cash(o.budget - o.count * (o.limit + overhead(o.terms)))],
                ]
              : [
                  ['Проверки', cash(o.costs.checks)],
                  ['Решения споров', cash(o.costs.panels)],
                  ['Комиссии', cash(o.costs.fees)],
                  ['Все расходы', cash(o.spent + charges(o))],
                ]
            : []),
          ...(pending && desktop
            ? [
                ['Доступно', cash(available)],
                ['После подтверждения', cash(available - o.budget)],
              ]
            : [
                ['В резерве', cash(o.reserved)],
                ['Выплаты', cash(o.spent)],
                ['Возврат', cash(o.returned)],
              ]),
        ]}
      />
      {pending && o.terms && <small>{retryNote}</small>}
      {pending && desktop && (
        <label className="nl-consent">
          <input type="checkbox" checked={agree} onChange={(e) => consent(e.target.checked)} />
          Подтверждаю резерв {cash(o.budget)} для {customer.name}
        </label>
      )}
      {pending && (
        <p className="nl-hint">
          {available < o.budget
            ? 'Недостаточно средств. Отклоните запрос или дождитесь возврата.'
            : desktop
              ? 'Это тестовые ORV. После подтверждения Simulator распределит кадры.'
              : 'Запрос отправлен. До подтверждения в Desktop деньги доступны заказчику.'}
        </p>
      )}
      {hasFrameHistory(o) && (
        <>
          <div className="nl-pair">
            <b>
              Оплачено {number(o.paid)} из {number(o.count)}
            </b>
            <button className="nl-jump" onClick={() => set(!inspect)}>
              {inspect ? 'Скрыть кадры' : 'Проверить кадры'}
            </button>
          </div>
          <Bar value={pct(o.paid, o.count)} />
          <small>
            В аренде · {o.leased}　Проверка · {o.checking}　Возврат · {o.refunded}
          </small>
          {inspect && <FrameInspector o={o} close={close} initial={frame} />}
        </>
      )}
    </Dialog>
  )
}
