import { useEffect, useLayoutEffect, useState, useRef, useMemo } from 'react'
import { SimulatorEntry } from '../../orvion-simulator/ui/session.jsx'
import {
  PlanetIcon,
  StackIcon,
  CloudIcon,
  ListIcon,
  SidebarSimpleIcon,
  CaretRightIcon,
  CaretDownIcon,
  WalletIcon,
  SunIcon,
  MoonIcon,
  BellIcon,
  XIcon,
  DownloadSimpleIcon,
  ScalesIcon,
  FlaskIcon,
  QuestionIcon,
  ArrowCounterClockwiseIcon,
  CircleIcon,
  CheckCircleIcon,
  WarningCircleIcon,
  PlugChargingIcon,
  BuildingOfficeIcon,
  GearSixIcon,
} from '@phosphor-icons/react'
import {
  initialOrders,
  summary,
  initialCloud,
  horizon,
  durationText,
  orv,
  initialDraft,
  cloudPlan,
  UNIT,
} from './model.js'
import {
  Session,
  useSession,
  Btn,
  IconBtn,
  Modal,
  Notice,
  WalletReview,
  Pairs,
  routeCloud,
  routeOrder,
  routeOrders,
  picture,
  Disclosure,
  Empty,
} from './ui.jsx'
import { Orders } from './Orders.jsx'
import { OrderDetail } from './OrderDetail.jsx'
import { CreateOrder } from './CreateOrder.jsx'
import { Cloud, Plan } from './Cloud.jsx'

function currentRoute() {
  const [path, search = ''] = (location.hash || routeOrders).slice(2).split('?')
  const [area, id] = path.split('/')
  const params = new URLSearchParams(search)
  const page =
    area === 'cloud' ? (id === 'plan' ? 'plan' : 'cloud') : id === 'new' ? 'new' : id ? 'order' : 'orders'
  return { page, id, params }
}

const cloudPage = (page) => ['cloud', 'plan'].includes(page)
const panelTitles = {
  orders: 'Заказы',
  order: 'Заказ',
  new: 'Новый заказ',
  cloud: 'Cloud',
  plan: 'План изменений',
}
const createPath = '#/orders/new'

function NavLink({ href, icon: Icon, children, current, counter, inset = false }) {
  const { setDrawer, setFilters } = useSession()
  const open = () => {
    setDrawer(false)
    if (inset) setFilters((f) => ({ ...f, page: 1, query: '', device: '', pinned: false }))
  }
  return (
    <a
      className={'nav-item' + (inset ? ' quick' : '')}
      href={href}
      onClick={open}
      aria-current={current ? 'page' : undefined}
    >
      <Icon size={20} weight={current ? 'duotone' : 'regular'} />
      <span>{children}</span>
      {counter > 0 && <b>{counter}</b>}
    </a>
  )
}

function Navigation({ mobile = false }) {
  const { route, orders, setDrawer, setPanel, collapsed, setCollapsed } = useSession()
  const show = (panel) => {
    setDrawer(false)
    setPanel(panel)
  }
  const section = route.params.get('filter')
  const ready = orders.reduce((sum, o) => sum + o.s.ready, 0)
  const disputes = orders.reduce((sum, o) => sum + o.s.disputed, 0)
  const pins = orders.filter((o) => o.pinned)
  return (
    <div className="nav-body">
      <div className="brand-row">
        <a href={routeOrders} className="brand" onClick={() => setDrawer(false)}>
          <PlanetIcon size={35} weight="fill" />
          <span>Orvion</span>
        </a>
        {mobile ? (
          <IconBtn label="Закрыть меню" icon={XIcon} onClick={() => setDrawer(false)} />
        ) : (
          <IconBtn
            label={collapsed ? 'Развернуть меню' : 'Свернуть меню'}
            icon={SidebarSimpleIcon}
            onClick={() => setCollapsed(!collapsed)}
          />
        )}
      </div>
      <nav aria-label="Разделы">
        <div className="nav-group first">
          <NavLink
            href={routeOrders}
            icon={StackIcon}
            current={
              !cloudPage(route.page) && !(route.page === 'orders' && ['ready', 'disputed'].includes(section))
            }
          >
            Заказы
          </NavLink>
          <NavLink href={routeCloud} icon={CloudIcon} current={cloudPage(route.page)}>
            Cloud
          </NavLink>
        </div>
        <div className="nav-group">
          <h2>Быстрый доступ</h2>
          <NavLink
            href="#/orders?filter=ready"
            icon={DownloadSimpleIcon}
            inset
            current={route.page === 'orders' && section === 'ready'}
            counter={ready}
          >
            К скачиванию
          </NavLink>
          <NavLink
            href="#/orders?filter=disputed"
            icon={ScalesIcon}
            inset
            current={route.page === 'orders' && section === 'disputed'}
            counter={disputes}
          >
            Споры
          </NavLink>
        </div>
        {pins.length > 0 && (
          <div className="nav-group pins">
            <h2>Закреплено</h2>
            {pins.map((o) => (
              <a
                className="nav-item"
                href={routeOrder(o.id)}
                key={o.id}
                title={o.title}
                onClick={() => setDrawer(false)}
                aria-current={route.id === o.id ? 'location' : undefined}
              >
                <img alt="" src={picture(o.scene)} />
                <span>{o.title}</span>
              </a>
            ))}
          </div>
        )}
      </nav>
      <div className="nav-foot">
        <SimulatorEntry app="web" />
        <button type="button" className="nav-item" onClick={() => show('help')}>
          <QuestionIcon size={20} />
          <span>Справка</span>
        </button>
        <button type="button" className="nav-item" onClick={() => show('demo')}>
          <FlaskIcon size={20} />
          <span>Демо-режим</span>
          <GearSixIcon size={17} />
        </button>
        <button type="button" className="account" onClick={() => show('account')}>
          <span className="avatar">АВ</span>
          <span>
            <b>Анна Волкова</b>
            <small>Nova Studio</small>
          </span>
          <CaretDownIcon size={15} />
        </button>
      </div>
    </div>
  )
}

function TopBar({ order }) {
  const {
    dark,
    setDark,
    route,
    balance,
    setPanel,
    connected,
    recovering,
    setDrawer,
    alerts,
    collapsed,
    setCollapsed,
  } = useSession()
  const { page } = route
  const cloud = cloudPage(page)
  const label =
    page === 'order'
      ? order?.title || 'Заказ'
      : page === 'new'
        ? 'Новый заказ'
        : page === 'plan'
          ? 'План изменений'
          : ''
  return (
    <header className="topbar">
      <IconBtn
        label="Открыть меню"
        className="mobile-menu"
        icon={ListIcon}
        size={23}
        onClick={() => setDrawer(true)}
      />
      {collapsed && (
        <IconBtn
          label="Развернуть меню"
          className="expand"
          icon={SidebarSimpleIcon}
          onClick={() => setCollapsed(false)}
        />
      )}
      <div className="crumbs">
        <span className="space-name">
          <BuildingOfficeIcon size={17} />
          Nova Studio
          <CaretRightIcon size={12} />
        </span>
        <a href={cloud ? routeCloud : routeOrders}>{cloud ? 'Cloud' : 'Заказы'}</a>
        {label && (
          <>
            <CaretRightIcon size={12} />
            <span className="current">{label}</span>
          </>
        )}
      </div>
      <div className="tools">
        <button
          type="button"
          className={'link-state ' + (connected ? '' : 'disconnected')}
          aria-label="Подключение клиента"
          onClick={() => setPanel('demo')}
        >
          <CircleIcon weight="fill" size={8} />
          <span>Демо · {recovering ? 'Сверка…' : connected ? 'Клиент в сети' : 'Нет связи'}</span>
        </button>
        <span className="tool-sep" />
        <button type="button" className="wallet-btn" onClick={() => setPanel('wallet')}>
          <WalletIcon size={20} />
          <b>{orv(balance)}</b>
          <CaretDownIcon size={13} />
        </button>
        <IconBtn
          label={dark ? 'Светлая тема' : 'Тёмная тема'}
          icon={dark ? SunIcon : MoonIcon}
          size={20}
          onClick={() => setDark(!dark)}
        />
        <IconBtn
          label="Уведомления"
          icon={BellIcon}
          size={20}
          className={alerts.length ? 'new-alerts' : ''}
          onClick={() => setPanel('alerts')}
        />
      </div>
    </header>
  )
}

function IdentityPanels({ panel, close, openExample }) {
  const {
    setPanel,
    balance,
    cloud,
    orders,
    connected,
    toggleNetwork,
    reset,
    alerts,
    dark,
    setDark,
    updateCloud,
    notify,
    recovering,
  } = useSession()
  if (!panel) return null
  if (panel === 'wallet') {
    const locked = orders.reduce((acc, o) => acc + o.s.reserve, 0)
    return (
      <Modal close={close} title="Кошелёк" eyebrow="Orvion Wallet · Демо">
        <div className="wallet-value">
          <span>Доступно для новых операций</span>
          <b>{orv(balance)}</b>
        </div>
        <Pairs
          items={[
            ['В резерве заказов', orv(locked)],
            ['В резерве Cloud', orv(cloud.balance)],
            ['Клиент', connected ? 'Подключён' : 'Нет связи'],
          ]}
        />
        <p className="note">
          Показаны тестовые ORV. При создании заказа резерв уменьшит доступный остаток. Клиент вернёт
          неиспользованную часть после расчёта.
        </p>
      </Modal>
    )
  }
  if (panel === 'alerts')
    return (
      <Modal close={close} title="Уведомления" eyebrow="Nova Studio">
        {alerts.length ? (
          <div className="alerts">
            {alerts.map(({ to, title, text, icon: Icon }) => (
              <a key={title} href={to} onClick={close}>
                <Icon size={21} />
                <div>
                  <b>{title}</b>
                  <span>{text}</span>
                </div>
                <CaretRightIcon size={16} />
              </a>
            ))}
          </div>
        ) : (
          <Empty title="Новых уведомлений нет" />
        )}
      </Modal>
    )
  if (panel === 'account')
    return (
      <Modal close={close} title="Анна Волкова" eyebrow="Профиль · Демо">
        <Pairs
          items={[
            ['Рабочая область', 'Nova Studio'],
            ['Роль', 'Владелец'],
            ['Среда', 'Тестовые данные'],
          ]}
        />
        <div className="switch-row">
          <span>Тёмная тема</span>
          <button
            type="button"
            role="switch"
            aria-label="Тёмная тема"
            aria-checked={dark}
            onClick={() => setDark(!dark)}
            className="switch"
          />
        </div>
        <Btn onClick={() => setPanel('demo')} icon={FlaskIcon}>
          Параметры демо
        </Btn>
      </Modal>
    )
  if (panel === 'reset')
    return (
      <Modal
        close={close}
        title="Вернуть исходные данные?"
        footer={
          <>
            <Btn onClick={close}>Отмена</Btn>
            <Btn kind="danger" onClick={reset}>
              Сбросить демо
            </Btn>
          </>
        }
      >
        <p>Созданные заказы, изменения Cloud и состояние кадров исчезнут только в этой вкладке.</p>
      </Modal>
    )
  if (panel === 'demo')
    return (
      <Modal close={close} title="Демо-режим" eyebrow="Orvion · Тестовые данные">
        <p>
          Состояние хранится в этой вкладке до перезагрузки. Внешние сервисы и настоящие кошельки не подключены.
        </p>
        <div className="switch-row">
          <span>
            <b>Связь с клиентом</b>
            <small>{connected ? 'Данные доступны' : 'Операции с резервом приостановлены'}</small>
          </span>
          <button
            type="button"
            role="switch"
            aria-label="Связь с клиентом"
            aria-checked={connected}
            disabled={recovering}
            className="switch"
            onClick={() => {
              toggleNetwork()
              close()
            }}
          />
        </div>
        <div className="switch-row">
          <span>
            <b>База данных shop</b>
            <small>Проверка отказа базы в Cloud</small>
          </span>
          <button
            type="button"
            role="switch"
            className="switch"
            aria-checked={cloud.db}
            aria-label="База данных shop"
            disabled={!connected || cloud.stopped || cloud.deployed}
            onClick={() => {
              updateCloud({ ...cloud, db: !cloud.db })
              close()
              location.hash = routeCloud
              notify(cloud.db ? 'Демо · База данных недоступна' : 'Демо · База данных снова доступна', cloud.db)
            }}
          />
        </div>
        <Btn icon={ArrowCounterClockwiseIcon} onClick={() => setPanel('reset')}>
          Сбросить демо
        </Btn>
      </Modal>
    )
  return (
    <Modal close={close} title="Справка" eyebrow="Orvion · Демо">
      <Disclosure open title="Как пользоваться прототипом">
        <p>
          Откройте заказ или создайте новый. Используйте готовые сцены и макет кошелька. Кнопка «Следующий этап»
          двигает расчёт вперёд.
        </p>
        <div className="example-routes">
          <a href="#/orders/B100?frame=37" onClick={openExample}>
            Кадр 37 · две попытки, одна выплата
          </a>
          <a href="#/orders/B094?filter=missing" onClick={openExample}>
            Comet GT · проверить скачанные файлы
          </a>
          <a href="#/cloud?tab=logs&service=api-3" onClick={openExample}>
            Журнал реплики api-3
          </a>
        </div>
      </Disclosure>
      <Disclosure title="Что значит статус кадра">
        <p>
          Исполнитель сдаёт кадр. Хранитель подтверждает наличие файла. Проверяющий принимает кадр. Оплата и
          скачивание происходят отдельно.
        </p>
        <p>Возразить можно до оплаты, пока действует срок. По каждой попытке разрешён один спор.</p>
      </Disclosure>
      <Disclosure title="Что меняет план Cloud">
        <p>
          План сравнивает два состояния приложения. Просмотр бесплатный. Изменения вступят в силу после
          подтверждения в демо.
        </p>
      </Disclosure>
      <Btn onClick={() => setPanel('demo')} icon={FlaskIcon}>
        Параметры демо
      </Btn>
    </Modal>
  )
}

export function App() {
  const [route, setRoute] = useState(currentRoute)
  const [raw, setOrders] = useState(initialOrders)
  const [draft, setDraft] = useState(initialDraft)
  const [cloud, setCloud] = useState(initialCloud)
  const [plan, setPlan] = useState(() => cloudPlan(cloud))
  const [balance, setBalance] = useState(248_800_000)
  const [panel, setPanel] = useState(null)
  const [drawer, setDrawer] = useState(false)
  const [collapsed, setCollapsed] = useState(false)
  const [dark, setDark] = useState(false)
  const [wallet, setWallet] = useState(null)
  const [toast, setToast] = useState('')
  const [network, setNetwork] = useState('online')
  const [filters, setFilters] = useState({ query: '', device: '', pinned: false, sort: 'new', page: 1 })
  const [epoch, setEpoch] = useState(0)
  const toastTimer = useRef()
  const main = useRef()
  const orders = useMemo(() => raw.map((order) => ({ ...order, s: summary(order) })), [raw])
  const order = orders.find((o) => o.id === route.id)
  const connected = network === 'online',
    recovering = network === 'recovering'
  const notify = (message, warning = false) => {
    clearTimeout(toastTimer.current)
    setToast({ message, warning })
    toastTimer.current = setTimeout(() => setToast(''), 3600)
  }
  const go = (to) => {
    if (location.hash !== to) location.hash = to
    else {
      setDrawer(false)
      setPanel(null)
      window.scrollTo(0, 0)
    }
  }
  useEffect(() => {
    const navigate = () => {
      const next = currentRoute()
      setRoute(next)
      setPanel(null)
      setDrawer(false)
      setWallet(null)
      if (next.page !== route.page || next.id !== route.id) {
        window.scrollTo(0, 0)
        main.current?.focus({ preventScroll: true })
      }
    }
    window.addEventListener('hashchange', navigate)
    return () => window.removeEventListener('hashchange', navigate)
  }, [route.page, route.id])
  useEffect(() => {
    document.title = (order?.title || panelTitles[route.page]) + ' · Orvion'
  }, [route.page, order?.title])
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = dark ? 'dark' : 'light'
  }, [dark])
  useEffect(() => {
    if (!recovering) return
    const timer = setTimeout(() => {
      setNetwork('online')
      notify('Связь восстановлена. Данные сверены.')
    }, 1200)
    return () => clearTimeout(timer)
  }, [recovering])
  useEffect(() => {
    if (!cloud.deployed || !connected) return
    const timer = setTimeout(() => {
      setCloud((c) => ({ ...c, ready: c.replicas, deployed: false }))
      notify('Ревизия ' + cloud.rev + ' · Все реплики API готовы')
    }, 3200)
    return () => clearTimeout(timer)
  }, [cloud.deployed, cloud.rev, connected])
  const toggleNetwork = () => setNetwork(connected ? 'offline' : 'recovering')
  const updateOrder = (id, fn) => setOrders((list) => list.map((item) => (item.id === id ? fn(item) : item)))
  const saveOrder = (id, fn) => {
    const current = raw.find((o) => o.id === id)
    const next = fn(current)
    const refund = summary(next).returned - summary(current).returned
    if (refund) setBalance((b) => b + refund)
    updateOrder(id, () => next)
    return refund
  }
  const pin = (id) => updateOrder(id, (o) => ({ ...o, pinned: !o.pinned }))
  const duplicate = (o) => {
    setDraft({
      ...initialDraft(o.scene),
      title: o.title.slice(0, 45) + ' · копия',
      rate: String((o.ceiling ?? Math.round(o.limit / o.frames.length)) / UNIT).replace('.', ','),
      count: String(o.frames.length),
      device: o.device,
      quality: o.quality,
      duration: o.duration,
    })
    go(createPath)
  }
  const addOrder = (o) => {
    setOrders((list) => [o, ...list])
    setBalance((b) => b - o.limit)
    setDraft(initialDraft())
    setFilters((f) => ({ ...f, query: '', device: '', pinned: false, sort: 'new', page: 1 }))
    go(routeOrder(o.id))
    notify('Заказ ' + o.id + ' открыт. В резерве ' + orv(o.limit))
  }
  const reset = () => {
    const empty = initialCloud()
    setOrders(initialOrders())
    setDraft(initialDraft())
    setCloud(empty)
    setPlan(cloudPlan(empty))
    setNetwork('online')
    setBalance(248_800_000)
    setPanel(null)
    setDrawer(false)
    setFilters({ query: '', device: '', pinned: false, sort: 'new', page: 1 })
    setEpoch((n) => n + 1)
    go(routeOrders)
    notify('Демо вернулось к исходным данным')
  }
  const alerts = []
  const { remaining, byReserve, byBudget } = horizon(cloud)
  const limited = byBudget < byReserve
  const warning = cloud.stopped
    ? 'Приложение shop остановлено. Данные тома доступны ещё 168 интервалов.'
    : remaining < 72
      ? (limited ? 'Лимита расходов' : 'Резерва') + ' shop хватит на ' + durationText(remaining) + '.'
      : ''
  const warningRoute = cloud.stopped ? routeCloud + '?tab=data' : limited ? routeCloud + '/plan' : routeCloud
  if (warning)
    alerts.push({ to: warningRoute, title: 'Резерв и данные', text: warning, icon: WarningCircleIcon })
  for (const item of orders) {
    if (item.s.disputed)
      alerts.push({
        to: routeOrder(item.id) + '?filter=disputed',
        title: 'Открыт спор · ' + item.id,
        text: item.title + ' · спорных кадров ' + item.s.disputed,
        icon: ScalesIcon,
      })
    if (item.s.done && item.s.missing)
      alerts.push({
        to: routeOrder(item.id) + '?filter=missing',
        title: 'Не все файлы скачаны · ' + item.id,
        text: item.title + ' · осталось ' + item.s.missing,
        icon: DownloadSimpleIcon,
      })
  }
  if (!cloud.stopped && (!cloud.db || (cloud.ready < cloud.replicas && !cloud.deployed))) {
    alerts.push({
      to: routeCloud,
      title: cloud.db ? 'У shop нет свободной площадки' : 'База данных shop недоступна',
      text: 'Реплики API · готовы ' + cloud.ready + ' из ' + cloud.replicas,
      icon: CloudIcon,
    })
  }
  const context = {
    route,
    orders,
    updateOrder,
    saveOrder,
    pin,
    duplicate,
    addOrder,
    draft,
    setDraft,
    cloud,
    updateCloud: setCloud,
    plan,
    setPlan,
    balance,
    setBalance,
    panel,
    setPanel,
    setDrawer,
    dark,
    setDark,
    go,
    notify,
    review: setWallet,
    connected,
    toggleNetwork,
    recovering,
    alerts,
    reset,
    collapsed,
    setCollapsed,
    filters,
    setFilters,
  }
  return (
    <Session.Provider value={context}>
      <div className={'shell' + (collapsed ? ' collapsed' : '')}>
        <aside className="sidebar">
          <Navigation />
        </aside>
        {drawer && (
          <Modal title="Меню" className="drawer" close={() => setDrawer(false)}>
            <Navigation mobile />
          </Modal>
        )}
        <div className="workspace">
          <TopBar order={order} />
          <main ref={main} tabIndex={-1}>
            {!connected && (
              <Notice
                title={recovering ? 'Сверяем данные' : 'Нет связи с клиентом'}
                tone="orange"
                action={
                  !recovering && (
                    <Btn onClick={toggleNetwork} icon={PlugChargingIcon}>
                      Восстановить связь
                    </Btn>
                  )
                }
              >
                {recovering
                  ? 'Проверяем заказы и ревизию shop.'
                  : 'Данные на 12:40. До сверки подтверждение недоступно.'}
              </Notice>
            )}
            {warning && (
              <Notice
                tone={remaining < 24 || cloud.stopped ? 'red' : 'orange'}
                action={
                  location.hash !== warningRoute && (
                    <Btn href={warningRoute}>
                      {cloud.stopped ? 'К данным' : limited ? 'К лимиту' : 'К резерву'}
                    </Btn>
                  )
                }
              >
                {warning}
              </Notice>
            )}
            <div className="page" key={route.page + '-' + route.id + '-' + epoch}>
              {route.page === 'orders' && <Orders />}
              {route.page === 'new' && <CreateOrder />}
              {route.page === 'order' &&
                (order ? (
                  <OrderDetail order={order} />
                ) : (
                  <Empty title="Заказ не найден" action={<Btn href={routeOrders}>Все заказы</Btn>}>
                    После обновления страницы остаются только исходные заказы.
                  </Empty>
                ))}
              {route.page === 'cloud' && <Cloud />}
              {route.page === 'plan' && <Plan />}
            </div>
          </main>
        </div>
      </div>
      {toast && (
        <div className="toast" role="status">
          {toast.warning ? (
            <WarningCircleIcon className="warning" size={20} weight="fill" />
          ) : (
            <CheckCircleIcon size={20} weight="fill" />
          )}
          <span>{toast.message}</span>
          <IconBtn icon={XIcon} size={17} label="Скрыть сообщение" onClick={() => setToast('')} />
        </div>
      )}
      <IdentityPanels
        panel={panel}
        key={panel}
        close={() => setPanel(null)}
        openExample={() => {
          setPanel(null)
          setEpoch((n) => n + 1)
        }}
      />
      {wallet && <WalletReview request={wallet} close={() => setWallet(null)} />}
    </Session.Provider>
  )
}
