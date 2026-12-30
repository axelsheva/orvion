import { useState } from 'react'
import {
  ChartBarIcon,
  ChartPieSliceIcon,
  ClockCounterClockwiseIcon,
  FilmStripIcon,
  FlaskIcon,
  GlobeHemisphereWestIcon,
  GraphicsCardIcon,
  PauseIcon,
  PlayIcon,
  SkipForwardIcon,
  TimerIcon,
  WalletIcon,
  ReceiptIcon,
  PaperPlaneTiltIcon,
} from '@phosphor-icons/react'
import { useSim } from '../session.jsx'
import { Workspace, usePage } from '../Workspace.jsx'
import { clock } from './model.js'
import { Switch } from './parts.jsx'
import { Network } from './Network.jsx'
import { Nodes, NodeOverlay } from './Nodes.jsx'
import { Orders, OrderOverlay } from './Orders.jsx'
import { Economy, Wallet } from './Economy.jsx'
import { Scenarios } from './Scenarios.jsx'
import { Timeline, Results } from './History.jsx'

const simulator = {
  network: ['Обзор сети', GlobeHemisphereWestIcon, Network],
  nodes: ['Ноды', GraphicsCardIcon, Nodes],
  orders: ['Заказы', FilmStripIcon, Orders],
  economy: ['Экономика', ChartPieSliceIcon, Economy],
  scenarios: ['Сценарии', FlaskIcon, Scenarios],
  timeline: ['История', ClockCounterClockwiseIcon, Timeline],
  results: ['Результаты', ChartBarIcon, Results],
}
const pagesByRole = {
  simulator,
  web: { orders: simulator.orders, economy: ['Расчёт', ReceiptIcon, Economy], timeline: simulator.timeline },
  desktop: {
    wallet: ['Кошелёк', WalletIcon, Wallet],
    approvals: ['Запросы', PaperPlaneTiltIcon, Orders],
    timeline: ['Операции', ReceiptIcon, Timeline],
  },
  operator: {
    nodes: simulator.nodes,
    orders: simulator.orders,
    economy: ['Начисления', WalletIcon, Economy],
    timeline: simulator.timeline,
  },
}

function Clock() {
  const { state: s, ready, send } = useSim()
  const active = s.net.orders.some((o) => o.state === 'active')
  return (
    <div className="nl-clock">
      <div className="nl-time" title="Время эксперимента">
        <TimerIcon size={17} />
        <time>{clock(s.net.time)}</time>
      </div>
      <button
        className="nl-play"
        title={active ? '' : 'Сначала подтвердите резерв в Desktop или выберите сценарий'}
        disabled={!active || !ready}
        onClick={() => send({ type: s.playing ? 'pause' : 'play' })}
      >
        {s.playing ? <PauseIcon weight="fill" size={14} /> : <PlayIcon weight="fill" size={14} />}
        {s.playing ? 'Пауза' : 'Запустить'}
      </button>
      <button
        className="sr-tool"
        title="На шаг вперёд"
        aria-label="На шаг вперёд"
        onClick={() => send({ type: 'step' })}
        disabled={s.playing || !active || !ready}
      >
        <SkipForwardIcon size={16} weight="fill" />
      </button>
      <Switch
        values={{ 1: '×1', 10: '×10', 100: '×100' }}
        value={s.speed}
        label="Скорость"
        set={(k) => send({ type: 'speed', speed: Number(k) })}
      />
    </div>
  )
}

export function NetworkApp() {
  const { role, state: s } = useSim()
  const pages = pagesByRole[role]
  const page = usePage(pages)
  const [modal, setModal] = useState(() => {
    const [, section, number] = location.hash.split('/')
    const id = Number(number)
    if (!Number.isInteger(id) || id < 1 || section !== page) return null
    if (page === 'nodes' && s.net.nodes[id - 1]) return { type: 'node', id }
    if (['orders', 'approvals'].includes(page) && s.net.orders[id - 1]) return { type: 'order', id }
    return null
  })
  const Screen = pages[page][2]
  const pending = s.net.orders.filter((o) => o.state === 'approval').length
  const nav = Object.fromEntries(
    Object.entries(pages).map(([id, [label, icon]]) => [
      id,
      [label, icon, id === 'approvals' ? pending : null],
    ]),
  )
  const open = (type, id) => setModal({ type, id })
  const close = () => {
    if (location.hash.split('/')[1] === page && location.hash.split('/').length > 2)
      history.replaceState(null, '', '#/' + page)
    setModal(null)
  }
  return (
    <Workspace pages={nav} page={page} toolbar={role === 'simulator' ? <Clock /> : null}>
      <Screen key={page} open={open} approvals={page === 'approvals'} />
      {modal &&
        (['node', 'newNode', 'editNode', 'generate'].includes(modal.type) ? (
          <NodeOverlay {...modal} open={open} close={close} key={modal.type + modal.id} />
        ) : (
          <OrderOverlay {...modal} open={open} close={close} key={modal.type + modal.id} />
        ))}
    </Workspace>
  )
}
