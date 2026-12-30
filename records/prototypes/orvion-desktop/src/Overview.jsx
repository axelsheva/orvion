// Three views of the same Desktop state, selected at ?variant=A/B/C#/overview in development.
import { useState, useEffect } from 'react'
import {
  PlusIcon,
  ClockCounterClockwiseIcon,
  CaretRightIcon,
  CaretLeftIcon,
  PlayIcon,
  ArrowRightIcon,
  ShieldCheckIcon,
  EyeSlashIcon,
} from '@phosphor-icons/react'
import {
  useUI,
  PageTitle,
  Button,
  More,
  Panel,
  State,
  Empty,
  Tool,
} from '../../orvion-operator/src/ui.jsx'
import { Income, Utilization } from '../../orvion-operator/src/Charts.jsx'
import { Machine } from '../../orvion-operator/src/Machine.jsx'
import { NodeList, Issues, AddButton } from '../../orvion-operator/src/Dashboard.jsx'
import { nodeLink, roles } from '../../orvion-operator/src/model.js'
import { WalletHero, Recent, canView, Amount } from './Wallet.jsx'
import { active } from './model.js'

function NodeSummary() {
  const { state } = useUI()
  const online = state.nodes.filter((n) => !n.offline).length
  return (
    <Panel
      className="desk-list node-summary"
      title="Мои узлы"
      extra={<More href="#/nodes">Все узлы</More>}
    >
      <div className="machine-rows">
        {state.nodes.slice(0, 6).map((n) => (
          <a className="machine-row" href={nodeLink(n)} key={n.id}>
            <Machine role={n.role} muted={n.offline} />
            <span className="row-caption">
              <b>{n.name}</b>
              <small>{roles[n.role].name}</small>
            </span>
            <State node={n} />
            <span className="small-usage">
              <Utilization node={n} />
            </span>
            <CaretRightIcon className="row-caret" size={15} />
          </a>
        ))}
      </div>
      {state.nodes.length > 6 && (
        <a className="extra-nodes text-link" href="#/nodes">
          Все устройства · {online} в сети <ArrowRightIcon />
        </a>
      )}
    </Panel>
  )
}
function Start() {
  const { state, open, run } = useUI()
  function begin() {
    const next = run('start')
    if (next) location.hash = nodeLink(next.nodes[0])
  }
  return (
    <Panel className="begin-home">
      <div className="start-hardware">
        <Machine role="compute" large />
      </div>
      <h2>Запустите домашний узел</h2>
      <p>
        Тестовый клиент проверит устройство и начнёт поиск заданий на CPU. Если кошелька ещё нет, он
        создаст его для начислений.
      </p>
      <div className="starter-limits">
        <span>8 ядер CPU</span>
        <span>16 ГиБ памяти</span>
        <span>50 ГиБ диска</span>
        <span>GPU выключен</span>
      </div>
      <div className="actions">
        <Button
          kind="primary"
          icon={PlayIcon}
          onClick={state.net === 'online' ? begin : () => open('net')}
        >
          {state.net === 'online' ? 'Начать зарабатывать' : 'Проверить сеть'}
        </Button>
        <Button onClick={() => open('add')}>Выбрать другую роль</Button>
      </div>
      <small>Для малых заданий залог не нужен. Новые задания зависят от спроса.</small>
    </Panel>
  )
}
function EarningsCard() {
  const { cash, hidden, setHidden } = useUI()
  return hidden ? (
    <div className="panel">
      <Empty title="Суммы скрыты" icon={EyeSlashIcon}>
        <Button onClick={() => setHidden(false)}>Показать суммы</Button>
      </Empty>
    </div>
  ) : (
    <Income data={cash} />
  )
}
function VariantA() {
  return (
    <>
      <div className="desktop-grid home-summary">
        <WalletHero />
        <EarningsCard />
      </div>
      <div className="desktop-grid home-second">
        <NodeSummary />
        <Recent />
      </div>
    </>
  )
}
function VariantB() {
  const { state, open } = useUI()
  return (
    <>
      <div className="quick-balance panel">
        {canView(state.w) ? (
          <>
            <div className="row-caption">
              <small>Доступно в кошельке</small>
              <strong>
                <Amount value={state.w.free} />
              </strong>
            </div>
            <Button href="#/wallet">Кошелёк</Button>
          </>
        ) : (
          <Button href="#/wallet">Открыть кошелёк</Button>
        )}
        <Button href="#/earnings">Начисления</Button>
        <Button kind="primary" onClick={() => open('add')} icon={PlusIcon}>
          Добавить узел
        </Button>
      </div>
      <NodeList />
    </>
  )
}
function VariantC() {
  const { state, problems, open } = useUI()
  const queue = state.approved && state.request === 'pending'
  const pending = canView(state.w) ? state.w.list.filter(active) : []
  return (
    <div className="desktop-grid task-focus">
      <div className="column-stack">
        <Panel title="Требуют внимания" className="attention-panel">
          {queue && (
            <a className="review-link" href="#/requests">
              <ShieldCheckIcon size={26} />
              <span className="row-caption">
                <b>Запрос на подтверждение</b>
                <small>Orvion Web · Резерв заказа B101</small>
              </span>
              <CaretRightIcon />
            </a>
          )}
          {pending.map((x) => (
            <button key={x.id} className="review-link" onClick={() => open('tx', x)}>
              <ClockCounterClockwiseIcon size={25} />
              <span className="row-caption">
                <b>Проверить операцию</b>
                <small>
                  {x.id} · {x.title}
                </small>
              </span>
              <CaretRightIcon />
            </button>
          ))}
          {problems.length ? (
            <Issues compact />
          ) : !queue && !pending.length ? (
            <Empty icon={ShieldCheckIcon} title="Все задачи выполнены" />
          ) : null}
        </Panel>
        <Recent limit={4} />
      </div>
      <div className="column-stack">
        <WalletHero />
        <NodeSummary />
      </div>
    </div>
  )
}
const variants = { A: 'Обзор', B: 'Узлы', C: 'Действия' }
function Switcher({ variant, set }) {
  const change = (step) => {
    const next = 'ABC'[('ABC'.indexOf(variant) + step + 3) % 3]
    const url = new URL(location.href)
    url.searchParams.set('variant', next)
    history.replaceState(null, '', url)
    set(next)
  }
  useEffect(() => {
    const key = (e) => {
      if (
        e.defaultPrevented ||
        e.metaKey ||
        e.ctrlKey ||
        e.altKey ||
        e.target.closest('input,textarea,select,[contenteditable],dialog') ||
        document.querySelector('dialog[open]')
      )
        return
      if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
        e.preventDefault()
        change(e.key === 'ArrowRight' ? 1 : -1)
      }
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  })
  return (
    <div className="variant-bar">
      <Tool icon={CaretLeftIcon} label="Предыдущий вариант" onClick={() => change(-1)} />
      <b>{variant + ' · ' + variants[variant]}</b>
      <Tool icon={CaretRightIcon} label="Следующий вариант" onClick={() => change(1)} />
    </div>
  )
}
export function Overview() {
  const { state } = useUI()
  const key = new URLSearchParams(location.search).get('variant')
  const choosing = import.meta.env.DEV && Object.hasOwn(variants, key)
  const [variant, setVariant] = useState(choosing ? key : 'A')
  return (
    <>
      <PageTitle title="Обзор">{state.nodes.length > 0 && variant !== 'B' && <AddButton />}</PageTitle>
      {!state.nodes.length ? (
        <div className="desktop-grid starter">
          <WalletHero />
          <Start />
        </div>
      ) : variant === 'A' ? (
        <VariantA />
      ) : variant === 'B' ? (
        <VariantB />
      ) : (
        <VariantC />
      )}
      {choosing && <Switcher variant={variant} set={setVariant} />}
    </>
  )
}
