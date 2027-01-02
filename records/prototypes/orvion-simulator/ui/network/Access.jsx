import { displayFrame } from './render/terms.js'
import { useState } from 'react'
import {
  ArrowRightIcon,
  CheckIcon,
  CaretRightIcon,
  CircleDashedIcon,
  CheckCircleIcon,
  CoinsIcon,
  FilmStripIcon,
  FlagCheckeredIcon,
  GitBranchIcon,
  GraphicsCardIcon,
  GavelIcon,
  ListChecksIcon,
  PencilSimpleIcon,
  PlayIcon,
  PlusIcon,
  PowerIcon,
  TimerIcon,
  UsersThreeIcon,
  WalletIcon,
} from '@phosphor-icons/react'
import { Badge, Card, Dialog, Header } from '../Workspace.jsx'
import { useSim } from '../session.jsx'
import {
  Bar,
  Confirm,
  Empty,
  Field,
  Find,
  Glyph,
  Jump,
  KPI,
  Listing,
  More,
  Switch,
  useResource,
} from './parts.jsx'
import { MoneyField } from './MarketInputs.jsx'
import { cash, clock, jobId, nodeName, number, pct } from './model.js'
import { auctionLink, charges, estimate, fraction, reasons, routeId, rules, strategies } from './trading.js'

const finishedOrders = (net) =>
  net.orders.length > 0 && !net.orders.some((o) => ['active', 'approval'].includes(o.state))
const compute = (net) => net.nodes.filter((n) => n.kind === 'compute')
const novice = (n) => n.access.initialOk < 10
const elapsed = (n, k) => (n.access[k] ? clock(n.access[k].time - n.access.joined) : '—')
const count = (nodes, key) => nodes.filter((n) => n.access[key]).length
const balance = (v) => (
  <>
    {cash(v, false)} <em>ORV</em>
  </>
)

function Setup({ close }) {
  const { state: s, send, ready } = useSim()
  const [example, set] = useState(true)
  async function start() {
    if (await send({ type: 'firstJob', example })) {
      location.hash = '#/first'
      close()
    }
  }
  return (
    <Dialog
      title="Первая работа · новый опыт"
      close={close}
      footer={
        <>
          <button className="btn" onClick={close}>
            Отмена
          </button>
          <button className="btn primary" disabled={!ready} onClick={start}>
            {example ? 'Открыть пример' : 'Подготовить сеть'} <ArrowRightIcon />
          </button>
        </>
      }
    >
      <div className="fa-options">
        {[
          [
            true,
            'Разобрать готовый заказ',
            '100 кадров Blender. Узнайте, почему Aurora 01 не получила работу. Затем измените правило в ветке.',
            GavelIcon,
          ],
          [
            false,
            'Пройти по шагам',
            'Начните с 104 опытных GPU. Подключите свою ноду в Desktop, укажите ставку в Operator и создайте заказ в Web.',
            GraphicsCardIcon,
          ],
        ].map(([key, name, text, Icon]) => (
          <button key={name} aria-pressed={key === example} onClick={() => set(key)}>
            <Glyph icon={Icon} />
            <span>
              <b>{name}</b>
              <small>{text}</small>
            </span>
            {key === example ? <CheckCircleIcon weight="fill" /> : <CircleDashedIcon />}
          </button>
        ))}
      </div>
      <p className="mx-note">
        Запуск №{s.run} останется в истории. Новый запуск откроется во всех четырёх приложениях.
      </p>
    </Dialog>
  )
}

function Connect({ close, gpu }) {
  const { state: s, send, ready } = useSim()
  const [m, set] = useState({
    ...gpu,
    name: s.net.nodes.some((n) => n.name === gpu.name) ? 'Aurora ' + (s.net.nodes.length + 1) : gpu.name,
  })
  const change = (key) => (value) => set({ ...m, [key]: value })
  async function connect(e) {
    e.preventDefault()
    if (await send({ type: 'edit', edit: { type: 'connect', machine: m } })) {
      location.hash = '#/first/' + (s.net.nodes.length + 1)
      close()
    }
  }
  return (
    <Dialog
      title="Подключить GPU"
      close={close}
      footer={
        <>
          <button className="btn" onClick={close}>
            Отмена
          </button>
          <button
            form="fa-gpu"
            disabled={!ready || !m.name.trim() || !m.gpu.trim()}
            type="submit"
            className="btn primary"
          >
            Добавить ноду
          </button>
        </>
      }
    >
      <form id="fa-gpu" className="nl-form" onSubmit={connect}>
        <Field title="Название ноды" type="text" value={m.name} set={change('name')} maxLength={64} />
        <Field title="Модель GPU" type="text" value={m.gpu} set={change('gpu')} maxLength={64} />
        <Field title="Видеопамять" value={m.vram} set={change('vram')} min={1} max={512} unit="ГБ" />
        <Field title="Время на кадр" value={m.seconds} set={change('seconds')} min={1} max={3600} unit="с" />
        <MoneyField label="Ставка за кадр" amount={m.rate} change={change('rate')} />
        <div className="nl-summary">
          <small>Начальный доход</small>
          <strong>0,00 ORV</strong>
        </div>
        <small className="nl-full">
          Параметры тестовые. Для малых заказов залог не нужен. Включите приём заказов в Operator.
        </small>
      </form>
    </Dialog>
  )
}

function Journey({ node: n, open }) {
  const { role, state: s } = useSim()
  const a = n.access
  const first = a.firstLease
  const paid = a.firstPaid
  const reviewed = a.firstCheck
  const classicLease = first && !s.net.orders[first.job - 1]?.terms ? first : null
  const admission = a.eligibleAt || classicLease
  const refusal = a.lastRejection
  const steps = [
    ['Подключение ноды', n.gpu + ' · ' + n.vram + ' ГБ VRAM', { time: a.joined }],
    [
      'Допуск к заказу',
      admission
        ? a.eligibleAt
          ? 'Условия заказа выполнены'
          : 'Допуск подтверждён арендой'
        : refusal
          ? reasons[refusal.bid?.reason]
          : finishedOrders(s.net)
            ? 'Допуска к завершённым заказам нет'
            : 'Ждём подходящий заказ',
      admission,
    ],
    [
      'Первая аренда',
      first
        ? jobId(first.job) + ' · кадр ' + displayFrame(s.net, first) + ' · ' + cash(first.amount)
        : finishedOrders(s.net)
          ? 'В этом запуске нода не получила кадр'
          : 'Ждём результат отбора',
      first,
    ],
    [
      'Проверка результата',
      reviewed
        ? jobId(reviewed.job) + ' · кадр ' + displayFrame(s.net, reviewed)
        : paid
          ? 'Кадр принят без повторной проверки'
          : 'У новичка проверяют каждый кадр',
      reviewed || paid,
    ],
    [
      'Первая выплата',
      paid ? cash(paid.amount) + ' · ' + jobId(paid.job) + ' · кадр ' + displayFrame(s.net, paid) : 'После приёмки кадра',
      paid,
    ],
    [
      'Десять выплат',
      a.tenthPaid
        ? cash(a.tenthPaid.amount) + ' · ' + jobId(a.tenthPaid.job) + ' · кадр ' + displayFrame(s.net, a.tenthPaid)
        : n.paid + ' из 10 в этом запуске',
      a.tenthPaid,
    ],
  ]
  const index = steps.findIndex(([, , point]) => !point)
  return (
    <Card
      title="Путь ноды"
      cls="fa-path"
      extra={
        <Badge tone={index < 0 ? 'green' : 'blue'}>
          {index < 0 ? 'Все этапы' : 'Этап ' + (index + 1) + ' из 6'}
        </Badge>
      }
    >
      <ol className="fa-timeline">
        {steps.map(([label, note, point], i) => (
          <li key={label} className={point ? 'done' : index === i ? 'current' : ''}>
            <span>{point ? <CheckIcon size={15} weight="bold" /> : i + 1}</span>
            <div>
              <b>{label}</b>
              <small>{note}</small>
            </div>
            {point?.job && role !== 'desktop' ? (
              <a
                className="nl-jump"
                href={auctionLink(point.job, point.frame, point.attempt)}
                title={'Аукцион · ' + jobId(point.job) + ' · кадр ' + displayFrame(s.net, point)}
              >
                {clock(point.time)}
                <CaretRightIcon />
              </a>
            ) : (
              <time>{point ? clock(point.time) : '—'}</time>
            )}
          </li>
        ))}
      </ol>
      {novice(n) && paid && !a.tenthPaid && finishedOrders(s.net) && (
        <div className="fa-callout">
          <b>До десяти выплат</b>
          <p>
            Попробуйте ещё один заказ в Web. Для примера выберите 2 000 кадров и «Пробный доступ». Число
            назначений зависит от конкуренции.
          </p>
          {role === 'web' ? (
            <button className="nl-jump" onClick={() => open('createOrder')}>
              Создать заказ <ArrowRightIcon />
            </button>
          ) : (
            <Jump to={'web/first/' + n.id}>Перейти в Web</Jump>
          )}
        </div>
      )}
    </Card>
  )
}

function Decision({ n }) {
  const { state: s, role } = useSim()
  const a = n.access
  const [mode, choose] = useState('loss')
  const d = mode === 'loss' ? a.lastLoss || a.lastRejection : a.lastRejection
  // A blocked frame has no winner. Show the quote without counting a loss.
  const closed = s.net.orders.findLast((o) => o.refunded === o.count && o.expires > 0)
  const gap = s.offerGaps[0] || (closed && { job: closed.id, frame: 1 })
  const [quote, , error] = useResource(
    !d && !a.firstLease && gap ? 'auction/' + [s.run, gap.job, gap.frame, 0].join('/') : null,
    s.playing ? 0 : s.revision,
  )
  const rejected = quote && !quote.winner && quote.bids.find((b) => b.node === n.id)?.reason
  if (error) return error
  if (rejected)
    return (
      <Card title="Как прошёл отбор" extra={<Badge tone="orange">{rejected}</Badge>}>
        <div className="fa-stack">
          <div className="nl-pair">
            <b>{reasons[rejected]}</b>
            <small>
              {jobId(quote.job)} · кадр {displayFrame(s.net, quote)}
            </small>
          </div>
          <p className="mx-note">
            {quote.waiting ? 'Кадр ждёт подходящую заявку.' : 'Заказ закрыт без назначения.'} Счётчик
            проигрышей учитывает только кадры с победителем.
          </p>
          {role === 'desktop' ? (
            <Jump to={'simulator/auction/' + quote.job + '/' + quote.frame}>Аукцион</Jump>
          ) : (
            <a className="nl-jump" href={auctionLink(quote.job, quote.frame)}>
              Аукцион <ArrowRightIcon />
            </a>
          )}
        </div>
      </Card>
    )
  const finished = finishedOrders(s.net)
  if (!d)
    return (
      <Card title="Как прошёл отбор">
        <div className="fa-instruction">
          <Glyph
            icon={a.firstLease ? CheckCircleIcon : ListChecksIcon}
            tone={a.firstLease ? 'green' : 'blue'}
          />
          <div>
            <b>
              {a.firstLease
                ? 'Первая аренда получена'
                : finished
                  ? 'Назначений нет'
                  : n.enabled
                    ? 'Ждём отбора'
                    : 'Приём заказов выключен'}
            </b>
            <p className="mx-note">
              {a.firstLease
                ? 'В журнале пока нет проигранных заявок.'
                : finished
                  ? 'Все заказы закрыты. Для нового отбора нужен заказ в Web.'
                  : n.enabled
                    ? 'Здесь появится снимок отбора, когда рынок выдаст кадр.'
                    : 'Укажите ставку и включите приём заказов в Operator.'}
            </p>
          </div>
        </div>
      </Card>
    )
  const { point, strategy, bid, winner } = d
  const rated = ['value', 'adaptive', 'entry'].includes(strategy)
  const reason = bid.reason
  const lostByOrder = strategy === 'entry' && winner.starter && (!bid.starter || winner.ok < bid.ok)
  const explanation = reason
    ? reasons[reason]
    : strategy === 'queue'
      ? 'У победителя меньший номер ноды.'
      : lostByOrder
        ? 'Приоритет получил новичок с меньшей историей оплат.'
        : strategy === 'price'
          ? bid.rate === winner.rate
            ? 'Ставки равны. Сработало правило разрешения ничьей.'
            : 'У победителя ниже ставка.'
          : estimate(bid, strategy) === estimate(winner, strategy)
            ? 'Оценки совпали после округления. Сервер сравнивает точные дроби и разрешает ничью по seed.'
            : bid.rate < winner.rate
              ? 'Ставка ' + nodeName(s.net, bid.node) + ' ниже. Риск повтора повысил оценку заявки.'
              : 'У победителя ниже ожидаемая стоимость готового кадра.'
  return (
    <Card
      title="Разбор заявки"
      cls="fa-decision"
      extra={
        a.lastLoss && a.lastRejection ? (
          <Switch
            label="Снимок отбора"
            values={{ loss: 'Проигрыш', reject: 'Отказ' }}
            value={mode}
            set={choose}
          />
        ) : (
          <Badge tone="orange">{reason ? 'Отказ' : 'Проигрыш'}</Badge>
        )
      }
    >
      <div className="nl-pair">
        <small>
          {jobId(point.job)} · кадр {displayFrame(s.net, point)} · {clock(point.time)}
        </small>
        <small>{strategies[strategy]}</small>
      </div>
      <div className="fa-bids">
        <div>
          <small>Нода</small>
          <small>Ставка</small>
          <small>{rated ? 'Оценка' : 'Оплаты'}</small>
        </div>
        {[bid, winner].map((b, i) => (
          <div key={i}>
            <span className={'nl-dot ' + (i ? 'nl-green' : 'nl-blue')}>{nodeName(s.net, b.node)}</span>
            <b>{cash(b.rate, false)}</b>
            <b>{rated ? cash(estimate(b, strategy), false) : number(b.ok)}</b>
          </div>
        ))}
      </div>
      <div className="fa-callout">
        <b>{reason ? 'Отказ · ' + reason : 'Кадр получила нода ' + nodeName(s.net, winner.node)}</b>
        <p>{explanation}</p>
      </div>
      <div className="nl-pair">
        <small>Ставки на момент отбора, ORV · последний {reason ? 'отказ' : 'проигрыш'}</small>
        {role === 'desktop' ? (
          <Jump to={'simulator/auction/' + point.job + '/' + point.frame + '/' + point.attempt}>Аукцион</Jump>
        ) : (
          <a className="nl-jump" href={auctionLink(point.job, point.frame, point.attempt)}>
            Аукцион <ArrowRightIcon />
          </a>
        )}
      </div>
    </Card>
  )
}

function ChangeRule({ job }) {
  const { state: s, ready } = useSim()
  const [strategy, set] = useState(job.terms.strategy === 'entry' ? 'value' : 'entry')
  const [confirm, show] = useState(false)
  const options = Object.fromEntries(Object.entries(strategies).filter(([key]) => key !== job.terms.strategy))
  return (
    <Card cls="fa-change-rule" title="Изменить правило" extra={<Badge tone="grey">{jobId(job.id)}</Badge>}>
      <div className="fa-stack">
        <Field
          title={'Сейчас · ' + strategies[job.terms.strategy]}
          values={options}
          value={strategy}
          set={set}
        />
        <p className="mx-note">{rules[strategy]}</p>
        <button className="btn primary nl-block" disabled={!ready} onClick={() => show(true)}>
          <GitBranchIcon />
          Создать ветку
        </button>
        {confirm && (
          <Confirm
            close={() => show(false)}
            title="Повторить заказ в ветке?"
            label="Создать ветку"
            action={{ type: 'reoffer', job: job.id, strategy }}
          >
            <p>
              Запуск №{s.run} останется в истории. В новой ветке все приложения вернутся к запросу резерва{' '}
              {jobId(job.id)}. Последующие действия останутся в исходном запуске.
            </p>
            <div className="nl-pair">
              <span>{strategies[strategy]}</span>
              <b>{cash(job.budget)}</b>
            </div>
            <p>Для новых условий Desktop снова запросит подтверждение.</p>
          </Confirm>
        )}
      </div>
    </Card>
  )
}

function ParentResult({ n, parent }) {
  const { state: s } = useSim()
  const [baseline, , error] = useResource('at/' + parent.id + '/' + parent.time)
  if (!baseline) return error
  const before = baseline.net.nodes[n.id - 1]
  if (!before || before.name !== n.name || before.access.joined !== n.access.joined) return null
  return (
    <Card
      title="Сравнение с исходным запуском"
      extra={
        <Badge tone="grey">
          №{parent.id} → №{s.run}
        </Badge>
      }
    >
      <div className="fa-compare">
        <div>
          <small>Запуск</small>
          <small>Аренды ноды</small>
          <small>Выплаты ноде</small>
          <small>Расходы заказчиков</small>
        </div>
        {[
          [parent.id, baseline.net, before],
          [s.run, s.net, n],
        ].map(([id, net, node]) => (
          <div key={id}>
            <b>
              №{id} · {clock(net.time)}
            </b>
            <span>{node.access.leases}</span>
            <span>{cash(node.earned)}</span>
            <span>{cash(net.orders.reduce((v, o) => v + o.spent + charges(o), 0))}</span>
          </div>
        ))}
      </div>
      {baseline.net.orders.length !== s.net.orders.length && (
        <p className="mx-note">В запусках разное число заказов. Таблица показывает суммы за весь запуск.</p>
      )}
    </Card>
  )
}
function NextStep({ n, open, setup, canConnect, canBranch }) {
  const { state: s, role, send, ready } = useSim()
  const pending = s.net.orders.find((o) => o.state === 'approval')
  const active = s.net.orders.find((o) => o.state === 'active')
  let label, info, action
  const node = n && 'first/' + n.id
  if (!n || (!s.net.orders.length && !s.net.nodes.some((n) => n.kind === 'compute' && novice(n)))) {
    label = 'Подключите ноду без истории'
    info = 'Добавьте GPU в Desktop. Кошелёк новой ноды начнёт с нулевого баланса.'
    action =
      role === 'desktop' ? (
        <button className="btn primary" disabled={!canConnect} onClick={() => setup('connect')}>
          Подключить ноду
        </button>
      ) : (
        <Jump to="desktop/first" primary>
          Перейти в Desktop
        </Jump>
      )
  } else if (!n.enabled) {
    label = 'Включите приём заказов'
    info = 'Ставка за кадр · ' + cash(n.rate) + '. Изменить ставку можно в Operator.'
    action =
      role === 'operator' ? (
        <button
          className="btn primary"
          disabled={!ready}
          onClick={() => send({ type: 'edit', edit: { type: 'toggle', node: n.id, enabled: true } })}
        >
          <PowerIcon />
          Принимать заказы
        </button>
      ) : (
        <Jump to={'operator/' + node} primary>
          Перейти в Operator
        </Jump>
      )
  } else if (pending) {
    label = jobId(pending.id) + ' · нужен резерв'
    info =
      'Подтвердите ' + cash(pending.budget) + ' в Desktop. После подтверждения запустите часы в Simulator.'
    action =
      role === 'desktop' ? (
        <button className="btn primary" onClick={() => open('order', pending.id)}>
          Проверить запрос
        </button>
      ) : (
        <Jump to={'desktop/' + node} primary>
          Открыть Desktop
        </Jump>
      )
  } else if (active) {
    label = s.playing ? 'Идёт распределение кадров' : 'Продолжите расчёт'
    info = s.playing
      ? 'Наблюдайте за арендой, проверкой и выплатой.'
      : 'Симулятор на паузе. Запустите часы, чтобы получить результат.'
    action =
      role === 'simulator' ? (
        <button
          className="btn"
          disabled={!ready}
          onClick={() => send({ type: s.playing ? 'pause' : 'play' })}
        >
          {s.playing ? 'Остановить часы' : 'Запустить часы'}
        </button>
      ) : (
        <Jump to={'simulator/' + node} primary>
          Открыть Simulator
        </Jump>
      )
  } else if (!s.net.orders.length) {
    label = 'Создайте заказ на 100 кадров'
    info = 'В Web выберите Blender и правило «Ожидаемая цена». Сначала сравните ставки.'
    action =
      role === 'web' ? (
        <button className="btn primary" onClick={() => open('createOrder')}>
          Создать заказ
        </button>
      ) : (
        <Jump to={'web/' + node} primary>
          Перейти в Web
        </Jump>
      )
  } else if (n.paid) {
    label = n.access.tenthPaid
      ? 'Десятая выплата · ' + cash(n.access.tenthPaid.amount)
      : 'Первая выплата · ' + cash(n.access.firstPaid.amount)
    info = 'Средства поступили на баланс ноды. Сверьте сумму с журналом операций.'
    action =
      role === 'desktop' ? (
        <More to="timeline">Операции</More>
      ) : (
        <Jump to={'desktop/' + node}>Проверить в Desktop</Jump>
      )
  } else {
    label = n.access.firstLease ? 'Выплата пока не поступила' : 'Нода осталась без работы'
    info = n.access.lastLoss
      ? 'Сравните заявки и проверьте другое правило на тех же исходных данных.'
      : 'Проверьте ставку, память GPU и доступность ноды для нового заказа.'
    action =
      role === 'simulator' ? (
        canBranch ? (
          <button
            type="button"
            className="nl-jump"
            onClick={() => {
              const card = document.querySelector('.fa-change-rule')
              card?.querySelector('select')?.focus({ preventScroll: true })
              card?.scrollIntoView({ block: 'center' })
            }}
          >
            Изменить правило <ArrowRightIcon />
          </button>
        ) : (
          <More to="market">К рынку</More>
        )
      ) : (
        <Jump to={'simulator/' + node}>Разобрать в Simulator</Jump>
      )
  }
  return (
    <div className="fa-next">
      <Glyph icon={n?.paid ? WalletIcon : FlagCheckeredIcon} tone={n?.paid ? 'teal' : 'blue'} />
      <div>
        <b>{label}</b>
        <p className="mx-note">{info}</p>
      </div>
      {action}
    </div>
  )
}

export function FirstJob({ open }) {
  const { state: s, role, ready } = useSim()
  const [dialog, show] = useState('')
  const [catalog, , error] = useResource(role === 'desktop' ? 'access' : null)
  const nodes = compute(s.net)
  const fresh = nodes.filter(novice).reverse()
  const n = nodes.find((n) => n.id === routeId(2)) || fresh[0] || (s.net.orders.length ? nodes[0] : null)
  const a = n?.access
  const manual = s.net.orders.filter((o) => o.terms && !o.render && o.id > s.net.plan.orders)
  const branchable = manual.filter((o) => o.state !== 'approval')
  const [selected, select] = useState(0)
  const job = branchable.find((o) => o.id === Number(selected)) || branchable.at(-1)
  const parent = s.history.find((h) => h.id === s.summary.parent)
  const arm = role === 'simulator'
  if (s.net.admission)
    return (
      <>
        <Header title="Первая работа" subtitle={'Запуск №' + s.run + ' · Admission Lab'}>
          {arm && (
            <button className="btn" onClick={() => show('start')}>
              <PlusIcon />
              Новый опыт
            </button>
          )}
        </Header>
        <Card title="Первая выплата новичкам">
          <p className="mx-note">
            В очереди допуска выберите ноду. Посмотрите, когда она получила первый кадр или почему осталась
            без выплаты.
          </p>
          <div className="sr-actions">
            <a className="btn primary" href="#/admission">
              К очереди допуска
            </a>
            <a className="btn" href="#/readiness">
              Готовность GPU
            </a>
          </div>
        </Card>
        {dialog === 'start' && <Setup close={() => show('')} />}
      </>
    )
  return (
    <>
      <Header
        title="Первая работа"
        subtitle={
          'Запуск №' + s.run + ' · ' + number(nodes.length) + ' GPU · Новички · ' + number(fresh.length)
        }
      >
        {arm && (
          <>
            <More to="access">Доступ к рынку</More>
            <button className="btn primary" onClick={() => show('start')}>
              <PlusIcon />
              Новый опыт
            </button>
          </>
        )}
        {role === 'desktop' && (
          <button
            className="btn primary"
            disabled={!ready || !catalog || s.net.nodes.length >= 256}
            onClick={() => show('connect')}
          >
            <PlusIcon />
            Подключить GPU
          </button>
        )}
        {role === 'operator' && n && (
          <button className="btn primary" onClick={() => open('editNode', n.id)}>
            <PencilSimpleIcon />
            Изменить ставку
          </button>
        )}
        {role === 'web' && (
          <button className="btn primary" onClick={() => open('createOrder')}>
            <PlusIcon />
            Новый заказ
          </button>
        )}
      </Header>
      {error}
      {n && (
        <div className="fa-pick">
          <Glyph icon={GraphicsCardIcon} tone="teal" />
          <select
            aria-label="Нода для разбора"
            value={n.id}
            onChange={(e) => (location.hash = '#/first/' + e.target.value)}
          >
            {fresh.length > 0 && (
              <optgroup label="Новички при подключении">
                {fresh.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name} · №{m.id}
                  </option>
                ))}
              </optgroup>
            )}
            {nodes.length > fresh.length && (
              <optgroup label="С историей">
                {nodes
                  .filter((m) => !novice(m))
                  .map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name} · №{m.id}
                    </option>
                  ))}
              </optgroup>
            )}
          </select>
          <Badge tone={n.online ? 'green' : 'grey'}>{n.online ? 'В сети' : 'Не в сети'}</Badge>
          <span className="fa-pick-meta">
            {n.gpu} · {n.vram} ГБ · {cash(n.rate)} за кадр
          </span>
          <span className="nl-spacer" />
          <button className="nl-jump" onClick={() => open('node', n.id)}>
            Параметры <ArrowRightIcon />
          </button>
        </div>
      )}
      <NextStep
        n={n}
        open={open}
        setup={show}
        canBranch={!!job}
        canConnect={ready && !!catalog && s.net.nodes.length < 256}
      />
      {!n && (
        <Card title="Заказ Blender · 100 кадров" extra={<Badge tone="blue">По шагам</Badge>}>
          <ol className="fa-timeline">
            {[
              ['Desktop', 'Подключите GPU с нулевым балансом. Приём заказов пока выключен.'],
              ['Operator', 'Проверьте ставку за кадр и включите приём заказов.'],
              ['Web', 'Создайте заказ и отправьте предварительную оценку в Desktop.'],
              ['Desktop', 'Сверьте лимит и расходы. Подтвердите резерв.'],
              ['Simulator', 'Запустите часы. Сравните результат с другим правилом в ветке.'],
            ].map(([name, text], i) => (
              <li key={i} className={i === 0 ? 'current' : ''}>
                <span>{i + 1}</span>
                <div>
                  <b>{name}</b>
                  <small>{text}</small>
                </div>
              </li>
            ))}
          </ol>
        </Card>
      )}
      {n && (
        <>
          <KPI
            items={[
              [
                'Допущено заявок',
                number(a.eligible),
                'Без победы · ' + number(a.lost),
                ListChecksIcon,
                'blue',
              ],
              [
                'Аренды',
                number(a.leases),
                a.firstLease ? 'До первой · ' + elapsed(n, 'firstLease') : 'Нет назначений',
                FilmStripIcon,
                'purple',
              ],
              [
                'Оплачено кадров',
                number(n.paid),
                'Проверок · ' + number(n.history.checked),
                CheckCircleIcon,
                'teal',
              ],
              [
                'Доход ноды',
                balance(n.earned),
                a.firstPaid ? 'До выплаты · ' + elapsed(n, 'firstPaid') : 'Нет выплат',
                WalletIcon,
                'orange',
              ],
            ]}
          />
          <div className="nl-halves fa-journey">
            <Journey node={n} open={open} />
            <div className="fa-stack">
              <Decision n={n} key={n.id} />
              {arm && job && (
                <>
                  {branchable.length > 1 && (
                    <Field
                      title="Заказ для ветки"
                      value={job.id}
                      values={Object.fromEntries(
                        branchable.map((o) => [o.id, jobId(o.id) + ' · ' + o.title]),
                      )}
                      set={select}
                    />
                  )}
                  <ChangeRule key={job.id} job={job} />
                </>
              )}
              {(!arm || !job) && (
                <Card title="Общий запуск" extra={<Badge tone="grey">№{s.run}</Badge>}>
                  <div className="fa-stack">
                    <div className="nl-pair">
                      <small>
                        Оператор {a.operator} · GPU {n.id}
                      </small>
                      <b>Ставка · {cash(n.rate)}</b>
                    </div>
                    <p className="mx-note">
                      {arm && !manual.length
                        ? 'Для смены правила создайте заказ в разделе «Рынок GPU» в Web. В новом опыте доступен готовый пример на 100 кадров.'
                        : 'Ставка меняется в Operator. Запросы на резерв и выплаты видны в Desktop.'}
                    </p>
                    <div className="sr-actions">
                      {role !== 'operator' && <Jump to={'operator/first/' + n.id}>Operator</Jump>}
                      {role !== 'web' && <Jump to={'web/first/' + n.id}>Web</Jump>}
                      {role !== 'desktop' && <Jump to={'desktop/first/' + n.id}>Desktop</Jump>}
                      {!arm && <Jump to={'simulator/first/' + n.id}>Simulator</Jump>}
                    </div>
                  </div>
                </Card>
              )}
            </div>
          </div>
          {parent && <ParentResult n={n} parent={parent} />}
        </>
      )}
      {dialog === 'start' && <Setup close={() => show('')} />}
      {dialog === 'connect' && catalog && <Connect gpu={catalog.gpu} close={() => show('')} />}
    </>
  )
}
const add = (rows, get) => rows.reduce((a, n) => a + get(n), 0)
function duration(nodes, key) {
  const done = nodes.filter((n) => n.access[key])
  return done.length
    ? clock(Math.round(add(done, (n) => n.access[key].time - n.access.joined) / done.length))
    : '—'
}

export function AccessAnalytics() {
  const { state: s, role } = useSim()
  const [cohort, setCohort] = useState('all')
  const [search, find] = useState('')
  const [filter, choose] = useState('all')
  const [stage, select] = useState('all')
  const fleet = compute(s.net)
  const nodes = fleet.filter((n) => cohort === 'all' || (cohort === 'new') === novice(n))
  const total = nodes.length
  const eligible = nodes.filter((n) => n.access.eligible || n.access.firstLease).length
  const assigned = count(nodes, 'firstLease'),
    paid = count(nodes, 'firstPaid'),
    ten = count(nodes, 'tenthPaid')
  const income = add(nodes, (n) => n.earned)
  const operators = new Map()
  nodes.forEach((n) => operators.set(n.access.operator, (operators.get(n.access.operator) || 0) + n.earned))
  const shares = [...operators.values()].sort((a, b) => b - a)
  const top = add(shares.slice(0, 10), (x) => x)
  const lost = add(nodes, (n) => n.access.lost)
  const blocked = Object.keys(reasons)
    .map((k) => [k, add(nodes, (n) => n.access.reasons[k] || 0)])
    .filter(([, v]) => v > 0)
    .sort((a, b) => b[1] - a[1])
  const rejectionCount = add(blocked, ([, v]) => v)
  const groups = [
    ['Подключились', total, 'blue', 'all'],
    ['Прошли отбор по условиям', eligible, 'blue', 'eligible'],
    ['Получили кадр', assigned, 'purple', 'firstLease'],
    ['Получили выплату', paid, 'teal', 'firstPaid'],
    ['Получили 10 выплат', ten, 'green', 'tenthPaid'],
  ]
  const list = nodes.filter(
    (n) =>
      (filter === 'all' ||
        (filter === 'lost' ? n.access.lost > 0 : filter === 'none' ? !n.paid : !!n.access.reasons[filter])) &&
      (stage === 'all' ||
        (stage === 'eligible' ? n.access.eligible || n.access.firstLease : n.access[stage])) &&
      (n.name + ' ' + n.id + ' ' + n.gpu).toLowerCase().includes(search.trim().toLowerCase()),
  )
  const buckets = [
    ['Новички', 0, 10, 'blue'],
    ['10–99 оплат', 10, 100, 'purple'],
    ['100–999 оплат', 100, 1000, 'teal'],
    ['1 000 и более', 1000, Infinity, 'green'],
  ]
  return (
    <>
      <Header title="Доступ к рынку" subtitle={'Состав при подключении · запуск №' + s.run}>
        <Switch
          label="Группа нод"
          values={{ all: 'Все', new: 'Новички', old: 'С историей' }}
          value={cohort}
          set={(v) => {
            setCohort(v)
            choose('all')
            select('all')
            find('')
          }}
        />
      </Header>
      <KPI
        items={[
          [
            'Первая выплата',
            <>
              {paid}
              <em> / {total}</em>
            </>,
            fraction(paid, total) +
              ' от группы' +
              (paid ? ' · В среднем ' + duration(nodes, 'firstPaid') : ''),
            WalletIcon,
            'teal',
            pct(paid, total),
          ],
          [
            'До первой аренды',
            duration(nodes, 'firstLease'),
            'Нод с арендой · ' + assigned,
            TimerIcon,
            'blue',
          ],
          [
            'До 10-й выплаты',
            duration(nodes, 'tenthPaid'),
            'Нод с 10 выплатами · ' + ten,
            CheckCircleIcon,
            'purple',
          ],
          ['Доля топ-10', fraction(top, income), 'Операторов · ' + operators.size, UsersThreeIcon, 'orange'],
        ]}
      />
      <div className="nl-halves fa-analytics">
        <Card title="От допуска до выплаты" extra={<Badge tone="grey">{total} GPU</Badge>}>
          <div className="fa-funnel">
            {groups.map(([title, v, tone, id]) => (
              <button
                key={id}
                onClick={() => {
                  select(id)
                  choose('all')
                  find('')
                  document.getElementById('fa-members')?.scrollIntoView({ block: 'start' })
                }}
                aria-pressed={stage === id}
              >
                <span className="nl-pair">
                  <span>{title}</span>
                  <b>
                    {number(v)} <small>· {fraction(v, total, 0)}</small>
                  </b>
                </span>
                <Bar value={pct(v, total)} tone={tone} />
              </button>
            ))}
          </div>
          <small>Каждую ноду учитываем один раз на этапе. Выберите этап для разбора.</small>
        </Card>
        <Card
          title="Почему заявка не прошла"
          extra={<Badge tone="orange">Отказы · {number(rejectionCount)}</Badge>}
        >
          <div className="fa-funnel">
            {blocked.slice(0, 4).map(([k, v]) => (
              <button
                key={k}
                aria-pressed={filter === k}
                onClick={() => {
                  choose(k)
                  select('all')
                  find('')
                  document.getElementById('fa-members')?.scrollIntoView({ block: 'start' })
                }}
              >
                <span className="nl-pair">
                  <span>{reasons[k]}</span>
                  <b>
                    {number(v)} <small>· {fraction(v, rejectionCount, 2)}</small>
                  </b>
                </span>
                <Bar value={(100 * v) / rejectionCount} tone="orange" />
              </button>
            ))}
            {!blocked.length && <Empty>Отказов при выдаче кадров пока нет.</Empty>}
          </div>
          <div className="fa-callout">
            <b>Проиграли после допуска · {number(lost)}</b>
            <p>Отказ и проигрыш считаются отдельно. Учитываем решение по каждому выданному на рынке кадру.</p>
          </div>
        </Card>
      </div>
      <Card title="Выплаты по истории нод" extra={<b>{cash(income)}</b>}>
        {income > 0 && (
          <div className="fa-segments" aria-hidden>
            {buckets.map(([label, min, max, tone]) => (
              <span
                className={'nl-' + tone}
                key={label}
                style={{
                  width:
                    (100 *
                      add(
                        nodes.filter((n) => n.access.initialOk >= min && n.access.initialOk < max),
                        (n) => n.earned,
                      )) /
                      income +
                    '%',
                }}
              />
            ))}
          </div>
        )}
        <div className="fa-buckets">
          {buckets.map(([label, min, max, tone]) => {
            const segment = nodes.filter((n) => n.access.initialOk >= min && n.access.initialOk < max)
            const amount = add(segment, (n) => n.earned)
            return (
              <div key={label}>
                <span className={'nl-dot nl-' + tone}>{label}</span>
                <b>{cash(amount)}</b>
                <small>
                  {segment.length} GPU · {fraction(amount, income)}
                </small>
              </div>
            )
          })}
        </div>
      </Card>
      <section id="fa-members">
        <Card
          title={'Участники · ' + list.length}
          cls="nl-data"
          extra={<More to="first">Первая работа</More>}
        >
          <div className="nl-tools">
            <Find value={search} set={find} placeholder="Нода, номер или GPU" />
            <select aria-label="Этап работы" value={stage} onChange={(e) => select(e.target.value)}>
              {groups.map(([label, , , id]) => (
                <option key={id} value={id}>
                  {id === 'all' ? 'Все этапы' : label}
                </option>
              ))}
            </select>
            <select aria-label="Исход отбора" value={filter} onChange={(e) => choose(e.target.value)}>
              <option value="all">Все исходы</option>
              <option value="lost">Проиграли после допуска</option>
              <option value="none">Без выплат</option>
              {blocked.map(([k]) => (
                <option key={k} value={k}>
                  {reasons[k]}
                </option>
              ))}
            </select>
          </div>
          <Listing items={list} limit={8} key={[stage, cohort, search, filter].join(':')}>
            {(page) => (
              <>
                <div className="fa-member fa-table-head">
                  <span>Нода</span>
                  <span>Без победы</span>
                  <span>1-я аренда</span>
                  <span>1-я выплата</span>
                  <span>10-я выплата</span>
                  <span>Доход · ORV</span>
                  <span />
                </div>
                {page.map((n) => (
                  <a key={n.id} href={'#/first/' + n.id} className="fa-member">
                    <span className="nl-entity">
                      <Glyph icon={GraphicsCardIcon} tone={novice(n) ? 'blue' : 'teal'} />
                      <span>
                        <b>{n.name}</b>
                        <small>
                          {novice(n) ? 'Новичок' : 'С историей'} · №{n.id}
                        </small>
                      </span>
                    </span>
                    <span>
                      <small>Без победы</small>
                      {number(n.access.lost)}
                    </span>
                    <span>
                      <small>1-я аренда</small>
                      {elapsed(n, 'firstLease')}
                    </span>
                    <span>
                      <small>1-я выплата</small>
                      {elapsed(n, 'firstPaid')}
                    </span>
                    <span>
                      <small>10-я выплата</small>
                      {elapsed(n, 'tenthPaid')}
                    </span>
                    <span>
                      <small>Доход · ORV</small>
                      <b>{cash(n.earned, false)}</b>
                    </span>
                    <CaretRightIcon />
                  </a>
                ))}
              </>
            )}
          </Listing>
          <small>Время от подключения. Среднее учитывает только ноды, которые достигли этапа.</small>
        </Card>
      </section>
      {role === 'simulator' && (
        <div className="sr-actions">
          <More to="trust">Настроить доверие</More>
          <More to="policies">Сравнить правила</More>
        </div>
      )}
    </>
  )
}
