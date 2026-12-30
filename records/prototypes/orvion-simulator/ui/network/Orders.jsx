import { frameCount } from '../scenario.js'
import { useState } from 'react'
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
import { useSim } from '../session.jsx'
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
function CustomerForm({ close, open }) {
  const { state: s, send, ready } = useSim()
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
  const [override, setBudget] = useState(null)
  const field = (key, title, props = {}) => (
    <Field title={title} value={draft[key]} set={(x) => set({ ...draft, [key]: x })} {...props} />
  )
  const limit = Math.round(draft.limit * unit),
    minimum = draft.count * limit
  const budget = override == null ? minimum : Math.round(override * unit)
  const customer = s.net.customers[draft.customer - 1]
  const suitable = s.net.nodes.filter(
    (n) => n.kind === 'compute' && n.online && n.rate <= limit && n.vram >= draft.vram,
  )
  const submit = async (e) => {
    e.preventDefault()
    if (
      await send({
        type: 'edit',
        edit: { type: 'create', draft: { ...draft, title: draft.title.trim(), limit, budget } },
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
      <form id="create-blender" className="nl-form" onSubmit={submit}>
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
        <div className="nl-full nl-summary">
          <div className="nl-pair">
            <b>Cycles · GPU · Public</b>
            <strong>{cash(budget)}</strong>
          </div>
          <small>
            Подходящих нод в сети — {suitable.length}. Доступно {cash(customer.available)}.
          </small>
          {override != null && (
            <button type="button" className="nl-jump" onClick={() => setBudget(null)}>
              Рассчитать по лимиту · {cash(minimum)}
            </button>
          )}
          {budget < minimum || budget > customer.available ? (
            <p role="alert">Бюджет должен покрыть все кадры и не превышать баланс.</p>
          ) : !suitable.length ? (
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
        {['simulator', 'web'].includes(role) && (
          <button className="btn primary" onClick={() => open('createOrder')}>
            <PlusIcon size={17} />
            Создать заказ
          </button>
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

function FrameInspector({ o, close }) {
  const { state: s } = useSim()
  const [report, refresh, message] = useResource('report/' + s.run)
  const [frame, select] = useState(1)
  const [start, move] = useState(0)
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
                {i * 50 + 1}–{Math.min(items.length, (i + 1) * 50)}
              </option>
            ))}
          </select>
        </label>
        <small>Выберите кадр для проверки</small>
      </div>
      <div className="nl-frames">
        {items.slice(start, start + 50).map((i) => (
          <button
            key={i.number}
            aria-pressed={frame === i.number}
            className={'nl-frame ' + i.state}
            title={frames[i.state]}
            onClick={() => select(i.number)}
          >
            {i.number}
          </button>
        ))}
      </div>
      {f && (
        <div className="nl-pair">
          <strong>
            №{frame} · {frames[f.state]}
          </strong>
          <small>{f.node ? nodeName(report.net, f.node) + ' · ' + cash(f.rate) : 'Нет исполнителя'}</small>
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

export function OrderOverlay({ type, id, open, close }) {
  const { state: s, role, send, ready } = useSim()
  const [confirm, ask] = useState('')
  const [agree, consent] = useState(false)
  const [inspect, set] = useState(false)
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
          ['Лимит за кадр', cash(o.limit)],
          ['Проверка', o.reviewPct + '% · аренда ' + o.lease + ' с'],
          ['Срок', pending ? o.deadline + ' с после резерва' : o.expires ? clock(o.expires) : '—'],
          ['Бюджет', cash(o.budget)],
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
      {o.expires > 0 && (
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
          {inspect && <FrameInspector o={o} close={close} />}
        </>
      )}
    </Dialog>
  )
}
