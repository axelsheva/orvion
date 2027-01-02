import { useEffect, useState } from 'react'
import {
  PlugsConnectedIcon,
  CloudIcon,
  CpuIcon,
  HardDrivesIcon,
  ListNumbersIcon,
  GaugeIcon,
  TreeStructureIcon,
  ShieldChevronIcon,
  SlidersHorizontalIcon,
  StorefrontIcon,
  FlagCheckeredIcon,
  UsersThreeIcon,
  FingerprintIcon,
  ShieldWarningIcon,
  ScalesIcon,
  GavelIcon,
  MedalIcon,
  ShieldCheckIcon,
  ChartLineUpIcon,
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
import { DesktopPanel, WebAlert } from './render/DesktopPanel.jsx'
import { usePanel } from './render/usePanel.js'
import { useSim } from '../session.jsx'
import { Workspace, usePage } from '../Workspace.jsx'
import { clock } from './model.js'
import { Switch } from './parts.jsx'
import { CloudNetwork } from './CloudNetwork.jsx'
import { InferenceNetwork } from './InferenceNetwork.jsx'
import { StorageNetwork } from './StorageNetwork.jsx'
import { Network } from './Network.jsx'
import { Nodes, NodeOverlay } from './Nodes.jsx'
import { Orders, OrderOverlay } from './Orders.jsx'
import { Economy, Wallet } from './Economy.jsx'
import { Scenarios } from './Scenarios.jsx'
import { Timeline, Results } from './History.jsx'

import { Market } from './Market.jsx'
import { Auction } from './Auction.jsx'
import { Reputation, Checks } from './Trust.jsx'
import { Laboratory } from './Laboratory.jsx'
import { FirstJob, AccessAnalytics } from './Access.jsx'
import { TrustLab, AbuseScenarios, PolicyComparison } from './Research.jsx'
import './market.css'
import './access.css'
import { AdmissionLab } from './admission/Lab.jsx'
import './admission/lab.css'

const marketPages = {
  market: ['Рынок', StorefrontIcon, Market],
  auction: ['Аукционы', GavelIcon, Auction],
  reputation: ['Репутация', MedalIcon, Reputation],
  checks: ['Проверки', ShieldCheckIcon, Checks],
}

const labPages = {
  admission: ['Очередь допуска', ListNumbersIcon, AdmissionLab],
  readiness: ['Готовность GPU', GaugeIcon, AdmissionLab],
  owners: ['Владельцы', TreeStructureIcon, AdmissionLab],
  risk: ['Риск заказчика', ShieldChevronIcon, AdmissionLab],
}
const simulator = {
  network: ['Обзор сети', GlobeHemisphereWestIcon, Network],
  nodes: ['Ноды', GraphicsCardIcon, Nodes],
  cloud: ['Cloud', CloudIcon, CloudNetwork],
  storage: ['Хранение', HardDrivesIcon, StorageNetwork],
  inference: ['Инференс', CpuIcon, InferenceNetwork],
  orders: ['Заказы', FilmStripIcon, Orders],
  economy: ['Экономика', ChartPieSliceIcon, Economy],
  scenarios: ['Сценарии', FlaskIcon, Scenarios],
  timeline: ['История', ClockCounterClockwiseIcon, Timeline],
  results: ['Результаты', ChartBarIcon, Results],
  ...marketPages,
  laboratory: ['Лаборатория', ChartLineUpIcon, Laboratory],
  first: ['Первая работа', FlagCheckeredIcon, FirstJob],
  access: ['Доступ к рынку', UsersThreeIcon, AccessAnalytics],
  trust: ['Доверие', FingerprintIcon, TrustLab],
  abuse: ['Сценарии риска', ShieldWarningIcon, AbuseScenarios],
  policies: ['Сравнение правил', ScalesIcon, PolicyComparison],
  ...labPages,
  runner: ['Серии опытов', SlidersHorizontalIcon, AdmissionLab],
}
const pagesByRole = {
  simulator,
  web: {
    orders: simulator.orders,
    ...marketPages,
    economy: ['Расчёт', ReceiptIcon, Economy],
    first: simulator.first,
    ...labPages,
    timeline: simulator.timeline,
  },
  desktop: {
    wallet: ['Кошелёк', WalletIcon, Wallet],
    approvals: ['Запросы', PaperPlaneTiltIcon, Orders],
    connection: ['Связь с Web', PlugsConnectedIcon, DesktopPanel],
    first: simulator.first,
    ...labPages,
    timeline: ['Операции', ReceiptIcon, Timeline],
  },
  operator: {
    nodes: simulator.nodes,
    cloud: simulator.cloud,
    storage: simulator.storage,
    inference: simulator.inference,
    access: simulator.access,
    ...marketPages,
    orders: simulator.orders,
    economy: ['Начисления', WalletIcon, Economy],
    first: simulator.first,
    ...labPages,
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
  const panel = usePanel(role === 'desktop' ? role : null)
  const pages = pagesByRole[role]
  const page = usePage(pages)
  const [route, navigate] = useState(location.hash)
  const readModal = () => {
    const [, section, number, frame] = location.hash.split('/')
    const id = Number(number)
    if (!Number.isInteger(id) || id < 1 || !Object.hasOwn(pages, section)) return null
    if (section === 'nodes' && s.net.nodes[id - 1]) return { type: 'node', id }
    if (['orders', 'approvals'].includes(section) && s.net.orders[id - 1])
      return { type: 'order', id, frame: Number(frame) || 0 }
    return null
  }
  const [modal, setModal] = useState(readModal)
  const [labClock, showClock] = useState(false)
  useEffect(() => {
    const change = () => {
      navigate(location.hash)
      setModal(readModal())
    }
    window.addEventListener('hashchange', change)
    return () => window.removeEventListener('hashchange', change)
  }, [s.run, s.net.orders.length, s.net.nodes.length])
  const Screen = pages[page][2]
  const pending = s.net.orders.filter((o) => o.state === 'approval').length
  const nav = Object.fromEntries(
    Object.entries(pages).map(([id, [label, icon]]) => [
      id,
      [label, icon, id === 'approvals' ? pending : id === 'connection' && panel.state?.pending ? 1 : null],
    ]),
  )
  const open = (type, id, frame) => setModal({ type, id, frame })
  const close = () => {
    if (
      ['orders', 'approvals', 'nodes'].includes(page) &&
      location.hash.split('/')[1] === page &&
      location.hash.split('/').length > 2
    )
      history.replaceState(null, '', '#/' + page)
    setModal(null)
  }
  return (
    <Workspace
      pages={nav}
      page={page}
      toolbar={
        role === 'simulator' &&
        Screen !== CloudNetwork &&
        Screen !== InferenceNetwork &&
        Screen !== StorageNetwork &&
        (Screen !== AdmissionLab || labClock) ? (
          <Clock />
        ) : null
      }
    >
      {role === 'desktop' && page !== 'connection' && <WebAlert panel={panel} />}
      <Screen
        panel={panel}
        page={page}
        showClock={showClock}
        title={pages[page][0]}
        key={
          Screen === AdmissionLab
            ? 'admission-' + s.workspace + '-' + s.run
            : Object.hasOwn(marketPages, page) ||
                ['first', 'access', 'trust', 'abuse', 'policies', 'storage', 'inference', 'wallet'].includes(
                  page,
                )
              ? route
              : page
        }
        open={open}
        approvals={page === 'approvals'}
      />
      {modal &&
        (['node', 'newNode', 'editNode', 'generate'].includes(modal.type) ? (
          <NodeOverlay {...modal} open={open} close={close} key={modal.type + modal.id} />
        ) : (
          <OrderOverlay {...modal} open={open} close={close} key={modal.type + modal.id} />
        ))}
    </Workspace>
  )
}
