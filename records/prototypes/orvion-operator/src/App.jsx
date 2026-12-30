import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { SimulatorEntry } from '../../orvion-simulator/ui/session.jsx'
import {
  PlanetIcon,
  SidebarSimpleIcon,
  SquaresFourIcon,
  StackIcon,
  CoinsIcon,
  PulseIcon,
  QuestionIcon,
  FlaskIcon,
  GearSixIcon,
  CaretDownIcon,
  CaretRightIcon,
  ListIcon,
  MoonIcon,
  SunIcon,
  BellIcon,
  PlugsConnectedIcon,
  LinkBreakIcon,
  BuildingOfficeIcon,
  XIcon,
  CheckCircleIcon,
  WarningIcon,
} from '@phosphor-icons/react'
import { initial, transition, roles, roleKeys, finance, alerts } from './model.js'
import { UI, useUI, Button, Tool, Empty, roleIcons } from './ui.jsx'
import { Overview, Nodes, Earnings, Events } from './Dashboard.jsx'
import { NodePage, RolePage } from './NodePage.jsx'
import { Dialogs } from './Dialogs.jsx'

const links = {
  overview: ['Обзор', SquaresFourIcon],
  nodes: ['Мои узлы', StackIcon],
  earnings: ['Начисления', CoinsIcon],
  events: ['События', PulseIcon],
}
const readRoute = () => {
  const [page, id, tab] = location.hash.replace(/^#\/?/, '').split('/')
  return { page: page || 'overview', id, tab: tab || 'work' }
}
function Sidebar({ mobile = false }) {
  const { route, open, state, problems, closeDrawer, collapsed, setCollapsed } = useUI()
  function nav(key, title, Icon, count) {
    return (
      <a
        key={key}
        className="nav-item"
        href={'#/' + key}
        onClick={closeDrawer}
        aria-current={route.page === key ? 'page' : undefined}
        title={title}
      >
        <Icon size={20} weight={route.page === key ? 'duotone' : 'regular'} />
        <span>{title}</span>
        {count > 0 && <b className={key === 'events' ? 'attn' : ''}>{count}</b>}
      </a>
    )
  }
  const modal = (panel) => {
    closeDrawer()
    open(panel)
  }
  return (
    <div className="sidebar-inner">
      <div className="brand-row">
        <a aria-label="Orvion Operator" href="#/overview" className="brand" onClick={closeDrawer}>
          <PlanetIcon weight="fill" size={35} />
          <span>
            Orvion<small>Operator</small>
          </span>
        </a>
        {mobile ? (
          <Tool label="Закрыть меню" icon={XIcon} onClick={closeDrawer} />
        ) : (
          <Tool
            icon={SidebarSimpleIcon}
            label={collapsed ? 'Развернуть меню' : 'Свернуть меню'}
            onClick={() => setCollapsed((v) => !v)}
          />
        )}
      </div>
      <nav aria-label="Разделы">
        <div className="nav-group">
          {Object.entries(links).map(([key, [title, Icon]]) =>
            nav(
              key,
              title,
              Icon,
              !state.connected
                ? 0
                : key === 'nodes'
                  ? state.nodes.length
                  : key === 'events'
                    ? problems.length
                    : 0,
            ),
          )}
        </div>
        <div className="nav-group">
          <h2>Роли узлов</h2>
          {roleKeys.map((r) => nav(r, roles[r].menu, roleIcons[r]))}
        </div>
      </nav>
      <div className="nav-foot">
        <SimulatorEntry app="operator" />
        <button className="nav-item" onClick={() => modal('help')} title="Справка">
          <QuestionIcon size={20} />
          <span>Справка</span>
        </button>
        <button className="nav-item" onClick={() => modal('demo')} title="Демо-режим">
          <FlaskIcon size={20} />
          <span>Демо-режим</span>
          <GearSixIcon size={17} />
        </button>
        <button className="account" onClick={() => modal('account')} title="Кабинет оператора">
          <span className="avatar">АВ</span>
          <span>
            Анна Волкова<small>Nova Studio</small>
          </span>
          <CaretDownIcon size={15} />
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
    problems,
    open,
    drawer,
    closeDrawer,
    setDrawer,
    collapsed,
    setCollapsed,
  } = useUI()
  const menu = useRef()
  useEffect(() => {
    if (!drawer) return
    const el = menu.current
    el.showModal()
    return () => el.close()
  }, [drawer])
  return (
    <div className={'shell' + (collapsed ? ' narrow-nav' : '')}>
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
              <BuildingOfficeIcon size={17} />
              Nova Studio
            </a>
            <CaretRightIcon className="crumb-root" size={12} />
            {route.page === 'nodes' && route.id && state.connected && (
              <>
                <a href="#/nodes">Мои узлы</a>
                <CaretRightIcon size={12} />
              </>
            )}
            <b>{title}</b>
          </div>
          <div className="utilities">
            <button
              className={'link-state' + (state.connected ? '' : ' lost')}
              onClick={() => open('client')}
            >
              <i />
              <span>
                Демо
                <span className="conn-label">
                  {' '}
                  · {state.connected ? 'Клиент в сети' : 'Клиент отключён'}
                </span>
              </span>
            </button>
            <span className="top-sep" />
            <Tool
              icon={dark ? SunIcon : MoonIcon}
              label={dark ? 'Светлая тема' : 'Тёмная тема'}
              onClick={() => setDark((v) => !v)}
            />
            <Tool
              label={'Уведомления' + (state.connected && problems.length ? ' · ' + problems.length : '')}
              icon={BellIcon}
              onClick={() => open('alerts')}
            >
              {state.connected && problems.length > 0 && <i className="dot" />}
            </Tool>
          </div>
        </header>
        <main tabIndex="-1" id="content">
          {children}
        </main>
      </div>
    </div>
  )
}
export function App() {
  const [state, setState] = useState(() => initial())
  const [route, setRoute] = useState(readRoute)
  const [dark, setDark] = useState(false),
    [hours, setHours] = useState(168)
  const [popup, setPopup] = useState(null),
    [drawer, setDrawer] = useState(false),
    [collapsed, setCollapsed] = useState(false)
  const [toast, setToast] = useState(null)
  const timer = useRef()
  const open = (kind, node, meta) => setPopup({ kind, id: node?.id, meta })
  const close = () => setPopup(null)
  const closeDrawer = () => setDrawer(false)
  const cash = useMemo(() => finance(state, hours), [state.credits, state.nodes, hours])
  const problems = useMemo(() => alerts(state.nodes), [state.nodes])
  const node = state.nodes.find((n) => n.id === route.id)
  const role = roleKeys.includes(route.page) ? roles[route.page] : null
  const title = !state.connected
    ? 'Нет связи с клиентом'
    : route.page === 'nodes' && node
      ? node.name
      : role?.menu || links[route.page]?.[0] || 'Страница не найдена'
  const notify = (text, type = 'ok') => {
    clearTimeout(timer.current)
    setToast({ text, type })
    timer.current = setTimeout(() => setToast(null), 4200)
  }
  function act(op, n, value) {
    const command = { op, id: n?.id, value }
    const next = transition(state, command)
    if (next === state) return false
    setState(next)
    close()
    if (op === 'reset') {
      setHours(168)
      location.hash = '/overview'
      notify(value === 'empty' ? 'Открыт пустой кабинет.' : 'Исходные данные восстановлены.')
    } else if (op === 'connect')
      notify(next.connected ? 'Клиент подключён.' : 'Связь с клиентом закрыта.')
    else notify(next.entries[0].text, next.entries[0].level)
    return true
  }
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = dark ? 'dark' : 'light'
  }, [dark])
  useEffect(() => {
    document.title = title + ' · Orvion Operator'
  }, [title])
  useEffect(() => {
    const routeChanged = () => {
      setRoute(readRoute())
      close()
      closeDrawer()
      window.scrollTo(0, 0)
      document.getElementById('content')?.focus({ preventScroll: true })
    }
    window.addEventListener('hashchange', routeChanged)
    const resize = () => {
      if (window.innerWidth > 920) closeDrawer()
    }
    window.addEventListener('resize', resize)
    return () => {
      window.removeEventListener('hashchange', routeChanged)
      window.removeEventListener('resize', resize)
      clearTimeout(timer.current)
    }
  }, [])
  const context = {
    state,
    route,
    dark,
    setDark,
    open,
    close,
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
  }
  let body
  if (!state.connected)
    body = (
      <div className="splash">
        <Empty
          title="Клиент отключён"
          body="Панель скрыла данные оператора. Узлы продолжают работу. Подключите тестовый клиент, чтобы увидеть состояние и начисления."
          icon={LinkBreakIcon}
        >
          <Button kind="primary" icon={PlugsConnectedIcon} onClick={() => act('connect')}>
            Подключить демо-клиент
          </Button>
        </Empty>
      </div>
    )
  else if (role) body = <RolePage key={route.page} role={route.page} />
  else if (route.page === 'overview') body = <Overview />
  else if (route.page === 'nodes' && node) body = <NodePage key={node.id} node={node} />
  else if (route.page === 'nodes' && !route.id) body = <Nodes />
  else if (route.page === 'earnings') body = <Earnings />
  else if (route.page === 'events') body = <Events />
  else
    body = (
      <Empty title="Страница не найдена" body="После сброса демо добавленные узлы исчезают.">
        <Button href="#/overview">К обзору</Button>
      </Empty>
    )
  return (
    <UI value={context}>
      <Shell title={title}>{body}</Shell>
      {popup && <Dialogs key={popup.kind + (popup.id || '')} popup={popup} />}
      {toast && !popup && (
        <div className={'toast ' + toast.type} role="status">
          {toast.type === 'warn' || toast.type === 'error' ? (
            <WarningIcon size={20} />
          ) : (
            <CheckCircleIcon size={20} />
          )}
          <span>{toast.text}</span>
          <Tool icon={XIcon} label="Закрыть сообщение" size={16} onClick={() => setToast(null)} />
        </div>
      )}
    </UI>
  )
}
