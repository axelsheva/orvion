import { useState, useEffect } from 'react'
import {
  SquaresFourIcon,
  FilmStripIcon,
  PulseIcon,
  ReceiptIcon,
  WalletIcon,
  CheckCircleIcon,
  ScalesIcon,
  ClockIcon,
  CubeIcon,
} from '@phosphor-icons/react'
import { picture, Btn } from './ui.jsx'
import { Trial } from './CreateOrder.jsx'
import { initialDraft, estimate, orv } from './model.js'
import { useSim } from '../../orvion-simulator/ui/session.jsx'
import { hasResults } from '../../orvion-simulator/ui/scenario.js'
import {
  Workspace,
  Header,
  Card,
  Badge,
  Phase,
  Progress,
  Next,
  Dialog,
  LinkTo,
  Reset,
  usePage,
} from '../../orvion-simulator/ui/Workspace.jsx'
import {
  FrameMap,
  Metrics,
  Nodes,
  Ledger,
  Journal,
  Rows,
  Download,
} from '../../orvion-simulator/ui/Details.jsx'

const hub = {
  overview: ['Обзор', SquaresFourIcon],
  frames: ['Кадры', FilmStripIcon],
  ledger: ['Расчёт', ReceiptIcon],
  events: ['Журнал', PulseIcon],
}
const customer = {
  order: ['Заказ B101', CubeIcon],
  frames: ['Результаты', FilmStripIcon],
  ledger: ['Расчёт', ReceiptIcon],
  events: ['Журнал', PulseIcon],
}

function Cover({ compact = false }) {
  const { state: s } = useSim()
  return (
    <div className={'sr-cover' + (compact ? ' compact' : '')}>
      <img src={picture('bridge')} alt="Лунный мост над озером" />
      <span>{s.order.id} · bridge.blend</span>
      <div>
        <strong>{s.order.title}</strong>
        <p>
          {s.order.engine} · {s.order.resolution}
        </p>
      </div>
    </div>
  )
}

function Dashboard() {
  const { state: s } = useSim()
  const { order: o, balance: b } = s
  const amount = s.payouts[0] + s.payouts[1]
  return (
    <>
      <Header title="Рендер 100 кадров" subtitle="Сценарий Blender · Два исполнителя · Мок-данные">
        <Phase />
      </Header>
      <Progress />
      <div className="sr-split sr-home">
        <Cover />
        <section className="sr-card sr-overview">
          <header>
            <h2>Бюджет заказа</h2>
            <small>ORV</small>
          </header>
          <strong>{orv(o.budget)}</strong>
          <div className="sr-budget-bar" aria-hidden="true">
            <i style={{ width: (100 * amount) / o.budget + '%' }} />
            <i style={{ width: (100 * b.reserved) / o.budget + '%' }} />
            <i style={{ width: (100 * b.returned) / o.budget + '%' }} />
          </div>
          <Rows
            items={[
              ['В резерве', orv(b.reserved)],
              ['Выплачено', orv(amount)],
              ['Возвращено', orv(b.returned)],
            ]}
          />
        </section>
      </div>
      <Next>
        {s.phase === 'idle' ? (
          <LinkTo app="web">Создать заказ в Web</LinkTo>
        ) : s.phase === 'paid' ? (
          <>
            <LinkTo app="operator" page="earnings">
              Выплаты
            </LinkTo>
            <Reset label="Новый запуск" />
          </>
        ) : null}
      </Next>
      <div className="sr-split">
        <div className="sr-stack">
          <Metrics />
          <FrameMap />
        </div>
        <Card title="Исполнители" extra={<small>2 GPU</small>}>
          <Nodes />
        </Card>
      </div>
      <Journal short />
    </>
  )
}

function Draft() {
  const { state: s, ready, send } = useSim()
  const [draft, setDraft] = useState(initialDraft)
  const patch = (fields) => setDraft((d) => ({ ...d, ...fields }))
  const { order: o } = s
  const quote = estimate(draft)
  const trialOk = ['passed', 'skipped'].includes(draft.trial)
  const valid =
    quote.total === o.budget &&
    quote.count === o.count &&
    quote.rate === o.limit &&
    draft.title === o.title
  useEffect(() => {
    if (!['first', 'second'].includes(draft.trial)) return
    const id = setTimeout(
      () => setDraft((d) => ({ ...d, trial: d.trial === 'first' ? 'second' : 'passed' })),
      680,
    )
    return () => clearTimeout(id)
  }, [draft.trial])
  async function create() {
    if (await send('create')) window.scrollTo(0, 0)
  }
  return (
    <>
      <Header title="Новый заказ" subtitle="Готовая сцена Blender · Параметры сценария B101">
        <Badge tone="grey">Черновик</Badge>
      </Header>
      <div className="sr-split sr-form">
        <div className="sr-stack">
          <Cover />
          <Card title="Параметры рендера">
            <Rows
              items={[
                ['Кадры', '1–100 · 100 кадров'],
                ['Устройство', o.engine],
                ['Разрешение', o.resolution],
                ['Срок назначений', draft.duration + ' ч'],
                ['Лимит за кадр', orv(o.limit)],
                ['Режим данных', 'Public'],
              ]}
            />
          </Card>
        </div>
        <Card title="Резерв заказа" cls="sr-draft">
          <Rows
            items={[
              ['100 кадров', orv(quote.work)],
              ['Проверки', orv(quote.checks)],
              ['Споры', orv(quote.disputes)],
              ['Комиссии', orv(quote.fees)],
              ['Заявки новичков', orv(quote.retry)],
              ['Хранение сцены', orv(quote.storage)],
            ]}
          />
          <div className="sr-sum">
            <b>Итого</b>
            <strong>{orv(o.budget)}</strong>
          </div>
          <p className="sr-muted">
            Доступно {orv(s.balance.available)}. До подтверждения в Desktop деньги остаются в кошельке.
          </p>
          <Trial draft={draft} patch={patch} canRun={ready} />
          <label className="check">
            <input
              type="checkbox"
              checked={draft.accepted}
              onChange={(e) => patch({ accepted: e.target.checked })}
            />
            <span>Выбираю Public. Исполнители и проверяющие увидят сцену.</span>
          </label>
          <Btn
            className="full"
            kind="primary"
            icon={WalletIcon}
            disabled={!valid || !trialOk || !draft.accepted || !ready}
            onClick={create}
          >
            Отправить в Desktop
          </Btn>
          {!valid && <p role="alert">Параметры сценария изменились. Обновите Web.</p>}
        </Card>
      </div>
    </>
  )
}
const confirmation = {
  cancel: [
    'Отменить заказ?',
    'Ноды ещё не начали рендер. Весь резерв вернётся в кошелёк.',
    'Вернуть 21,00 ORV',
  ],
  dispute: [
    'Открыть спор по кадру № 37?',
    'Симулятор отправит кадр на повторную проверку. Остальные 99 кадров можно оплатить.',
    'Открыть спор',
  ],
  settle: [
    'Завершить срок спора?',
    'Симулятор переведёт часы вперёд. Контракт оплатит принятые кадры и вернёт свободный остаток.',
    'Завершить срок и оплатить',
  ],
}
function OrderActions() {
  const { state: s, ready, send } = useSim()
  const [action, setAction] = useState(null)
  const close = () => setAction(null)
  const invoke = async (op) => {
    if (await send(op)) {
      close()
      window.scrollTo(0, 0)
    }
  }
  const info = confirmation[action]
  const settle = ['accepted', 'disputed'].includes(s.phase)
  const total = s.order.rate * s.counts.accepted
  return (
    <>
      {s.phase === 'funded' && (
        <Next>
          <Btn onClick={() => setAction('cancel')}>Отменить заказ</Btn>
          <LinkTo app="operator" />
        </Next>
      )}
      {s.phase === 'review' && (
        <Next>
          <Btn kind="primary" disabled={!ready} onClick={() => invoke('verify')} icon={CheckCircleIcon}>
            Проверить 100 кадров
          </Btn>
        </Next>
      )}
      {settle && (
        <Next>
          <Btn kind="primary" icon={ClockIcon} disabled={!ready} onClick={() => setAction('settle')}>
            Завершить срок спора
          </Btn>
        </Next>
      )}
      {s.phase === 'checking' && (
        <Next>
          <Btn kind="primary" disabled={!ready} icon={ScalesIcon} onClick={() => invoke('resolve')}>
            Повторить проверку
          </Btn>
        </Next>
      )}
      {s.phase === 'paid' && (
        <Next>
          <LinkTo app="operator" page="earnings">
            Смотреть выплаты
          </LinkTo>
        </Next>
      )}
      {!['funded', 'review', 'checking', 'paid', 'accepted', 'disputed'].includes(s.phase) && <Next />}
      {hasResults(s) && (
        <div className="sr-file">
          <div>
            <b>Результаты · 100 SVG</b>
            <p>
              {s.collected
                ? 'Web получил архив. Можно скачать ещё раз.'
                : 'ZIP с тестовыми кадрами. Скачивание не влияет на выплату.'}
            </p>
          </div>
          <div className="sr-actions">
            {s.phase === 'accepted' && (
              <Btn disabled={!ready} icon={ScalesIcon} onClick={() => setAction('dispute')}>
                Оспорить кадр № 37
              </Btn>
            )}
            <Download />
          </div>
        </div>
      )}
      {info && (
        <Dialog
          title={info[0]}
          close={close}
          footer={
            <>
              <Btn onClick={close}>Назад</Btn>
              <Btn kind="primary" disabled={!ready} onClick={() => invoke(action)}>
                {info[2]}
              </Btn>
            </>
          }
        >
          <p>{info[1]}</p>
          {action === 'settle' && (
            <Rows
              items={[
                ['К оплате', s.counts.accepted + ' × ' + orv(s.order.rate)],
                ['Исполнителям', orv(total)],
                ['До решения спора', orv((s.order.count - s.counts.accepted) * s.order.rate)],
                ['Возврат', orv(s.order.budget - s.order.count * s.order.rate)],
              ]}
            />
          )}
        </Dialog>
      )}
    </>
  )
}
function Order() {
  const { state: s } = useSim()
  const late = s.events.some((e) => e.action === 'late')
  return (
    <>
      <Header title={s.order.title} subtitle="B101 · Blender Cycles · 100 кадров">
        <Phase />
      </Header>
      <Progress />
      <OrderActions key={s.phase} />
      <Metrics />
      <div className="sr-split">
        <div className="sr-stack">
          <FrameMap />
          {late && (
            <p className="sr-callout">
              Кадр № 37 · Atlas опоздала. Контракт учитывает только попытку 2 от Vega.
            </p>
          )}
          <Journal short />
        </div>
        <div className="sr-stack">
          <Cover compact />
          <Card title="Условия заказа">
            <Rows
              items={[
                ['Цена за кадр', orv(s.order.rate)],
                ['Сумма резерва', orv(s.order.budget)],
                ['Сейчас в резерве', orv(s.balance.reserved)],
                ['Баланс кошелька', orv(s.balance.available)],
              ]}
            />
          </Card>
        </div>
      </div>
    </>
  )
}

export function Shared() {
  const { role, state: s } = useSim()
  const root = role === 'simulator'
  const pages = root ? hub : customer
  const page = usePage(pages)
  const empty = s.phase === 'idle'
  return (
    <Workspace page={page} pages={pages}>
      {page === 'overview' && <Dashboard />}
      {page === 'order' && (empty ? <Draft /> : <Order />)}
      {page === 'frames' && (
        <>
          <Header title={pages.frames[0]} subtitle="Лунный мост · B101">
            <Phase />
          </Header>
          {!root && !empty ? (
            <OrderActions key={s.phase} />
          ) : (
            <Next>
              {!root && (
                <a className="btn primary" href="#/order">
                  Создать заказ
                </a>
              )}
            </Next>
          )}
          <Metrics />
          <FrameMap />
        </>
      )}
      {page === 'ledger' && (
        <>
          <Header title="Расчёт" subtitle="Заказ B101 · Демо">
            <Phase />
          </Header>
          <div className="sr-split">
            <Ledger />
            <Card title="Исполнители">
              <Nodes />
            </Card>
          </div>
          <Next>
            {!root && (
              <a className="btn" href="#/order">
                К заказу
              </a>
            )}
          </Next>
        </>
      )}
      {page === 'events' && (
        <>
          <Header title="Журнал" subtitle="Все события · Один шаг на запись">
            <Phase />
          </Header>
          <Journal />
        </>
      )}
    </Workspace>
  )
}
