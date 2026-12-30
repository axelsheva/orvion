import { useState, useRef, useMemo, useEffect, useLayoutEffect } from 'react'
import { SimulatorEntry } from '../../orvion-simulator/ui/session.jsx'
import {
  PlanetIcon,
  SidebarSimpleIcon,
  SquaresFourIcon,
  StackIcon,
  CoinsIcon,
  PulseIcon,
  WalletIcon,
  ClockCounterClockwiseIcon,
  SealCheckIcon,
  GearSixIcon,
  GlobeHemisphereWestIcon,
  FlaskIcon,
  CaretRightIcon,
  CaretDownIcon,
  ListIcon,
  XIcon,
  MoonIcon,
  SunIcon,
  LockIcon,
  LockOpenIcon,
  MagnifyingGlassIcon,
  BellIcon,
  DesktopIcon,
  WarningIcon,
  CheckCircleIcon,
} from '@phosphor-icons/react'
import { UI, useUI, Tool, Button, Empty, Notice } from '../../orvion-operator/src/ui.jsx'
import { Nodes, Earnings, Events } from '../../orvion-operator/src/Dashboard.jsx'
import { NodePage, RolePage } from '../../orvion-operator/src/NodePage.jsx'
import { Dialogs as NodeDialogs } from '../../orvion-operator/src/Dialogs.jsx'
import { alerts, finance, roles, roleKeys, stamp } from '../../orvion-operator/src/model.js'
import { initialDesktop, update, active } from './model.js'
import { Overview } from './Overview.jsx'
import { Wallet, Transactions, WalletDialogs } from './Wallet.jsx'
import { Network, Requests, Settings, SystemDialogs } from './System.jsx'

const navigation = {
  overview: ['Обзор', SquaresFourIcon],
  wallet: ['Кошелёк', WalletIcon],
  transactions: ['Операции', ClockCounterClockwiseIcon],
  requests: ['Запросы', SealCheckIcon],
  nodes: ['Мои узлы', StackIcon],
  earnings: ['Начисления', CoinsIcon],
  events: ['События', PulseIcon],
  network: ['Сеть', GlobeHemisphereWestIcon],
  settings: ['Настройки', GearSixIcon],
}
const readRoute = () => {
  const [page, id, tab] = location.hash.replace(/^#\/?/, '').split('/')
  return { page: page || 'overview', id, tab: tab || 'work' }
}
function Sidebar({ mobile = false }) {
  const { route, state, open, closeDrawer, problems, setCollapsed } = useUI()
  const counts = {
    nodes: state.nodes.length,
    events: problems.length,
    requests: state.request === 'pending' && state.approved ? 1 : 0,
  }
  const modal = (panel) => {
    closeDrawer()
    open(panel)
  }
  function link(key) {
    const [name, Icon] = navigation[key]
    const selected = route.page === key || (key === 'nodes' && roleKeys.includes(route.page))
    return (
      <a
        key={key}
        className="nav-item"
        href={'#/' + key}
        onClick={closeDrawer}
        aria-current={selected ? 'page' : undefined}
        title={name}
      >
        <Icon size={20} weight={selected ? 'duotone' : 'regular'} />
        <span>{name}</span>
        {counts[key] > 0 && (
          <b className={key === 'events' ? 'attn' : key === 'requests' ? 'unread' : ''}>{counts[key]}</b>
        )}
      </a>
    )
  }
  return (
    <div className="sidebar-inner">
      <div className="brand-row">
        <a className="brand" href="#/overview" aria-label="Orvion Desktop" onClick={closeDrawer}>
          <PlanetIcon size={35} weight="fill" />
          <span>
            Orvion<small>Desktop</small>
          </span>
        </a>
        <Tool
          label={mobile ? 'Закрыть меню' : 'Свернуть меню'}
          icon={mobile ? XIcon : SidebarSimpleIcon}
          onClick={() => (mobile ? closeDrawer() : setCollapsed(true))}
        />
      </div>
      <nav aria-label="Разделы">
        <div className="nav-group">{['overview', 'wallet', 'transactions', 'requests'].map(link)}</div>
        <div className="nav-group">
          <h2>Управление</h2>
          {['nodes', 'earnings', 'events', 'network'].map(link)}
        </div>
      </nav>
      <div className="nav-foot">
        <SimulatorEntry app="desktop" />
        {link('settings')}
        <button className="nav-item" onClick={() => modal('demo')}>
          <FlaskIcon size={20} />
          <span>Демо-режим</span>
        </button>
        <button className="account" onClick={() => modal('profile')} aria-label="Профиль Анны Волковой">
          <span className="avatar">АВ</span>
          <span>
            Анна Волкова<small>Nova Studio</small>
          </span>
          <CaretDownIcon size={16} />
        </button>
      </div>
    </div>
  )
}
function Shell({ title, children }) {
  const {
    state,
    route,
    dark,
    setDark,
    open,
    closeDrawer,
    drawer,
    setDrawer,
    collapsed,
    setCollapsed,
    alertCount,
    run,
  } = useUI()
  const menu = useRef()
  useEffect(() => {
    if (!drawer) return
    const el = menu.current
    el.showModal()
    return () => el.close()
  }, [drawer])
  const online = state.net === 'online'
  return (
    <div className={'shell desktop-app' + (collapsed ? ' narrow-nav' : '')}>
      <a
        className="skip"
        href="#content"
        onClick={(e) => {
          e.preventDefault()
          document.getElementById('content').focus()
        }}
      >
        К содержимому
      </a>
      <aside className="sidebar">
        <Sidebar />
      </aside>
      {drawer && (
        <dialog
          className="drawer"
          ref={menu}
          onCancel={closeDrawer}
          onClick={(e) => {
            if (e.target === menu.current) closeDrawer()
          }}
        >
          <Sidebar mobile />
        </dialog>
      )}
      <div className="body">
        <header className="topbar">
          <Tool
            className="hamburger"
            label="Открыть меню"
            icon={ListIcon}
            onClick={() => setDrawer(true)}
          />
          {collapsed && (
            <Tool
              className="uncollapse"
              label="Развернуть меню"
              icon={SidebarSimpleIcon}
              onClick={() => setCollapsed(false)}
            />
          )}
          <div className="crumbs">
            <a className="crumb-root" href="#/overview">
              <DesktopIcon size={18} />
              Nova Studio
            </a>
            <CaretRightIcon className="crumb-root" size={12} />
            {route.page === 'nodes' && route.id && (
              <>
                <a href="#/nodes">Мои узлы</a>
                <CaretRightIcon size={12} />
              </>
            )}
            <b>{title}</b>
          </div>
          <div className="utilities">
            <button
              className="desk-search"
              aria-label="Поиск по приложению"
              onClick={() => open('search')}
            >
              <MagnifyingGlassIcon size={17} />
              <span>Поиск</span>
              <kbd>{navigator.platform?.includes('Mac') ? '⌘' : 'Ctrl'} K</kbd>
            </button>
            <button className={'link-state' + (online ? '' : ' lost')} onClick={() => open('net')}>
              <i />
              <span>
                Демо
                <span className="conn-label">
                  {' · ' + (online ? 'В сети' : state.net === 'offline' ? 'Нет связи' : 'Нет блоков')}
                </span>
              </span>
            </button>
            <span className="top-sep" />
            {state.w && (
              <Tool
                label={state.w.locked ? 'Разблокировать кошелёк' : 'Заблокировать кошелёк'}
                icon={state.w.locked ? LockIcon : LockOpenIcon}
                onClick={() => (state.w.locked ? open('unlock') : run('lock'))}
              />
            )}
            <Tool
              icon={dark ? SunIcon : MoonIcon}
              label={dark ? 'Светлая тема' : 'Тёмная тема'}
              onClick={() => setDark(!dark)}
            />
            <Tool
              label={'Уведомления' + (alertCount ? ' · ' + alertCount : '')}
              icon={BellIcon}
              onClick={() => open('alerts')}
            >
              {alertCount > 0 && <i className="dot" />}
            </Tool>
          </div>
        </header>
        <main tabIndex="-1" id="content">
          {!online && route.page !== 'network' && (
            <div className="offline-note">
              <Notice
                title={state.net === 'offline' ? 'Нет связи с сетью' : 'Нет новых блоков'}
                level="warn"
                action={
                  <Button kind="small" onClick={() => run('network', 'online')}>
                    Восстановить связь
                  </Button>
                }
              >
                Данные на {stamp(state.syncedAt)} UTC. Переводы и сетевые действия приостановлены.
              </Notice>
            </div>
          )}
          {state.w && !state.w.backup && (route.page === 'nodes' || route.page === 'overview') && (
            <div className="offline-note">
              <Notice
                level="warn"
                title="Кошелёк для начислений создан"
                action={
                  <Button href="#/wallet" kind="small">
                    Открыть кошелёк
                  </Button>
                }
              >
                Перед первой отправкой ORV создайте и проверьте резервную копию.
              </Notice>
            </div>
          )}
          {children}
        </main>
      </div>
    </div>
  )
}
const walletPopups = ['send', 'receive', 'tx', 'backup', 'restore', 'unlock', 'reserves']
const operatorPopups = ['command', 'limits', 'add']
export function App() {
  const [state, setState] = useState(() => initialDesktop())
  const [route, setRoute] = useState(readRoute)
  const [dark, setDark] = useState(false),
    [hidden, setHidden] = useState(false),
    [hours, setHours] = useState(168)
  const [popup, setPopup] = useState(null),
    [drawer, setDrawer] = useState(false),
    [collapsed, setCollapsed] = useState(false)
  const [toast, setToast] = useState(null)
  const timer = useRef()
  const close = () => setPopup(null),
    closeDrawer = () => setDrawer(false)
  const notify = (text, type = 'ok') => {
    clearTimeout(timer.current)
    setToast({ text, type })
    timer.current = setTimeout(() => setToast(null), 3700)
  }
  const cash = useMemo(() => finance(state, hours), [hours, state.credits, state.nodes, state.minute])
  const problems = useMemo(() => alerts(state.nodes), [state.nodes])
  const node = state.nodes.find((n) => n.id === route.id)
  const role = roleKeys.includes(route.page) ? roles[route.page] : null
  const title =
    route.page === 'nodes' && node
      ? node.name
      : role?.menu || navigation[route.page]?.[0] || 'Страница не найдена'
  const alertCount =
    problems.length +
    Number(state.request === 'pending' && state.approved) +
    Number(!!state.w && !state.w.backup) +
    Number(!!state.w && !state.w.locked && !state.w.restoring && state.w.list.some(active))
  const run = (op, value) => {
    const next = update(state, op, value)
    if (next === state) return false
    setState(next)
    setToast(null)
    close()
    if (op === 'reset') {
      setHours(168)
      setHidden(false)
      location.hash = '/overview'
      notify(value === 'empty' ? 'Можно начать с нуля.' : 'Исходный пример восстановлен.')
    } else if (next.notification) notify(next.notification.text, next.notification.type)
    return next
  }
  const act = (op, n, value) => run('node', { op, id: n?.id, value })
  function open(kind, n, meta) {
    if (
      ((kind === 'command' && !['stop', 'pause'].includes(meta.op)) || kind === 'add') &&
      state.net !== 'online'
    )
      kind = 'net'
    if (
      kind === 'command' &&
      [
        'pause',
        'resume',
        'restore',
        'storageCheck',
        'sync',
        'journal',
        'verify',
        'submit',
        'pay',
        'health',
        'job',
      ].includes(meta.op)
    ) {
      act(meta.op, n, meta.meta)
      return
    }
    if ((kind === 'send' || kind === 'receive') && (!state.w || state.w.restoring)) {
      location.hash = '/wallet'
      close()
      return
    }
    if (walletPopups.includes(kind) && state.w?.locked) kind = 'unlock'
    setToast(null)
    setPopup({ kind, id: n?.id, meta })
  }
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = dark ? 'dark' : 'light'
  }, [dark])
  useEffect(() => {
    document.title = title + ' · Orvion Desktop'
  }, [title])
  useEffect(() => {
    const nav = () => {
      setRoute(readRoute())
      close()
      closeDrawer()
      window.scrollTo(0, 0)
      document.getElementById('content')?.focus({ preventScroll: true })
    }
    const resize = () => {
      if (window.innerWidth > 920) closeDrawer()
    }
    const keys = (e) => {
      if (
        e.key.toLowerCase() !== 'k' ||
        !(e.metaKey || e.ctrlKey) ||
        document.querySelector('dialog[open]')
      )
        return
      e.preventDefault()
      setPopup({ kind: 'search' })
    }
    window.addEventListener('hashchange', nav)
    window.addEventListener('resize', resize)
    window.addEventListener('keydown', keys)
    return () => {
      clearTimeout(timer.current)
      window.removeEventListener('hashchange', nav)
      window.removeEventListener('resize', resize)
      window.removeEventListener('keydown', keys)
    }
  }, [])
  const context = {
    state,
    route,
    dark,
    setDark,
    hidden,
    setHidden,
    open,
    close,
    run,
    act,
    notify,
    drawer,
    setDrawer,
    closeDrawer,
    collapsed,
    setCollapsed,
    hours,
    setHours,
    cash,
    problems,
    alertCount,
    navigation,
  }
  let body
  if (role) body = <RolePage key={route.page} role={route.page} />
  else if (route.page === 'overview') body = <Overview />
  else if (route.page === 'wallet') body = <Wallet />
  else if (route.page === 'transactions') body = <Transactions />
  else if (route.page === 'requests') body = <Requests />
  else if (route.page === 'nodes' && node) body = <NodePage key={node.id} node={node} />
  else if (route.page === 'nodes' && !route.id) body = <Nodes />
  else if (route.page === 'events') body = <Events />
  else if (route.page === 'earnings') body = <Earnings />
  else if (route.page === 'network') body = <Network />
  else if (route.page === 'settings') body = <Settings />
  else
    body = (
      <Empty title="Страница недоступна" body="После сброса демо добавленные узлы исчезают.">
        <Button href="#/overview">К обзору</Button>
      </Empty>
    )
  const Popup =
    popup &&
    (operatorPopups.includes(popup.kind)
      ? NodeDialogs
      : walletPopups.includes(popup.kind)
        ? WalletDialogs
        : SystemDialogs)
  return (
    <UI value={context}>
      <Shell title={title}>{body}</Shell>
      {popup && <Popup key={popup.kind + (popup.id || '')} popup={popup} />}
      {toast && !popup && (
        <div role="status" className={'toast ' + toast.type}>
          {['warn', 'error'].includes(toast.type) ? (
            <WarningIcon size={20} />
          ) : (
            <CheckCircleIcon size={20} />
          )}
          {toast.text}
          <Tool label="Закрыть сообщение" icon={XIcon} size={16} onClick={() => setToast(null)} />
        </div>
      )}
    </UI>
  )
}
