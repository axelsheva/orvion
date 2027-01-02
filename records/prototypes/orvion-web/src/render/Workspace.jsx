import { useEffect, useLayoutEffect, useState, useRef } from 'react'
import {
  SquaresFourIcon,
  StackIcon,
  FilmStripIcon,
  ReceiptIcon,
  CloudIcon,
  PlanetIcon,
  SidebarSimpleIcon,
  ListIcon,
  XIcon,
  SunIcon,
  MoonIcon,
  ArrowSquareOutIcon,
  ClockIcon,
  DesktopIcon,
  FlaskIcon,
  GlobeHemisphereWestIcon,
  HouseIcon,
  PlugsConnectedIcon,
  CircleIcon,
  BuildingOfficeIcon,
  CaretRightIcon,
  SlidersHorizontalIcon,
  ArrowRightIcon,
  QuestionIcon,
} from '@phosphor-icons/react'
import { Session, useSession, Btn, IconBtn, Modal, Empty, Notice, picture } from '../ui.jsx'
import { address, standalone } from '../../../orvion-simulator/ui/session.jsx'
import { usePanel } from '../../../orvion-simulator/ui/network/render/usePanel.js'
import { outcomes } from '../../../orvion-simulator/ui/network/render/terms.js'
import { cash, clock, jobId } from '../../../orvion-simulator/ui/network/model.js'
import { AppLink, Missing, Pending } from './parts.jsx'
import { readRoute, route, pages, sceneOf } from './domain.js'
import { Overview, Orders } from './Overview.jsx'
import { Studio } from './Studio.jsx'
import { Monitor } from './Monitor.jsx'
import { Results } from './Results.jsx'
import { Billing } from './Billing.jsx'
import './workspace.css'
import { CloudWorkspace, CloudLinks } from '../cloud/CloudWorkspace.jsx'
import { StorageWorkspace, StorageLinks, StorageHelp } from '../storage/StorageWorkspace.jsx'
import { orderById, storageId } from '../../../orvion-simulator/ui/network/storage.js'

import { InferenceWorkspace, InferenceLinks, InferenceHelp } from '../inference/InferenceWorkspace.jsx'
import { runById, runId } from '../../../orvion-simulator/ui/network/inference.js'

const screens = {
  overview: Overview,
  orders: Orders,
  new: Studio,
  job: Monitor,
  results: Results,
  billing: Billing,
}
const darkKey = 'orvion-simulator-theme'
const readTheme = () => {
  try {
    return localStorage.getItem(darkKey) === 'dark'
  } catch {
    return false
  }
}
const readHash = () => readRoute(location.hash)

function Nav({ mobile = false }) {
  const { r, s, collapsed, collapse, show, close } = useSession()
  const orders = s?.data?.orders || []
  const current = orders.find((o) => o.id === r.job)
  const links = [
    ['orders', StackIcon, 'Заказы'],
    ['new', SlidersHorizontalIcon, 'Студия заказа'],
    ['results', FilmStripIcon, 'Результаты'],
    ['billing', ReceiptIcon, 'Расходы и споры'],
  ]
  return (
    <div className="nav-body">
      <div className="brand-row">
        <a href={route()} className="brand" onClick={close}>
          <PlanetIcon size={35} weight="fill" />
          <span>Orvion</span>
        </a>
        {mobile ? (
          <IconBtn label="Закрыть меню" icon={XIcon} onClick={close} />
        ) : (
          <IconBtn
            label={collapsed ? 'Развернуть меню' : 'Свернуть меню'}
            icon={SidebarSimpleIcon}
            onClick={() => collapse(!collapsed)}
          />
        )}
      </div>
      <nav aria-label="Разделы">
        <div className="nav-group first">
          <a
            className="nav-item"
            href={route()}
            onClick={close}
            aria-current={r.page === 'overview' ? 'page' : undefined}
          >
            <HouseIcon size={20} weight={r.page === 'overview' ? 'duotone' : 'regular'} />
            <span>Обзор</span>
          </a>
        </div>
        <div className="nav-group">
          <h2>Рендер</h2>
          {links.map(([k, Icon, name]) => {
            const active = k === r.page || (k === 'orders' && r.page === 'job')
            const id = ['results', 'billing'].includes(k) ? current?.id : undefined
            return (
              <a
                key={k}
                className="nav-item"
                href={route(k, id)}
                onClick={close}
                aria-current={active ? 'page' : undefined}
              >
                <Icon size={20} weight={active ? 'duotone' : 'regular'} />
                <span>{name}</span>
                {k === 'orders' && orders.length > 0 && <b>{orders.length}</b>}
              </a>
            )
          })}
        </div>
        <CloudLinks />
        <StorageLinks />
        <InferenceLinks />
        {!r.cloud && !r.storage && !r.inference && orders.length > 0 && (
          <div className="nav-group pins">
            <h2>Последние заказы</h2>
            {orders.slice(0, 3).map((o) => (
              <a className="nav-item" key={o.id} href={route('job', o.id)} title={o.title} onClick={close}>
                <img src={picture(sceneOf(o))} alt="" />
                <span>{o.title}</span>
              </a>
            ))}
          </div>
        )}
        <div className="nav-group">
          <h2>Инструменты</h2>
          <a className="nav-item" href={address('web', 'market')}>
            <GlobeHemisphereWestIcon size={20} />
            <span>Рынок GPU</span>
          </a>
          <a className="nav-item" href={address('simulator')} target="_blank" rel="noopener">
            <FlaskIcon size={20} />
            <span>Simulator 0.5</span>
            <ArrowSquareOutIcon size={15} />
          </a>
          <a className="nav-item" href={standalone('web') + '#/cloud'} target="_blank" rel="noopener">
            <CloudIcon size={20} />
            <span>Cloud · демо</span>
            <ArrowSquareOutIcon size={15} />
          </a>
        </div>
      </nav>
      <div className="nav-foot">
        <button type="button" className="nav-item" onClick={() => show('help')}>
          <QuestionIcon size={20} />
          <span>Как начать</span>
        </button>
        <a className="nav-item" href={standalone('web') + '#/orders'} target="_blank" rel="noopener">
          <SquaresFourIcon size={20} />
          <span>Автономное демо</span>
        </a>
        <button type="button" className="account" onClick={() => show('pair')}>
          <span className="avatar">{s?.linked ? 'S1' : <DesktopIcon size={18} />}</span>
          <span>
            <b>{s?.data?.account.name || 'Orvion Web'}</b>
            <small>{s?.linked ? 'На связи' : 'Версия 0.5 · демо'}</small>
          </span>
          <CaretRightIcon size={15} />
        </button>
      </div>
    </div>
  )
}

function Topbar() {
  const { s, r, show, pair, collapsed, collapse, dark, theme } = useSession()
  const launch =
    r.inference && r.page !== 'inferenceNew' && runById(s?.data?.inference?.orders || [], r.launch)
  const file = r.storage && r.page !== 'storageNew' && orderById(s?.data?.storage?.orders || [], r.file)
  return (
    <header className="topbar">
      <IconBtn
        label="Открыть меню"
        icon={ListIcon}
        className="mobile-menu"
        size={23}
        onClick={() => show('menu')}
      />
      {collapsed && (
        <IconBtn
          label="Развернуть меню"
          icon={SidebarSimpleIcon}
          className="expand"
          onClick={() => collapse(false)}
        />
      )}
      <div className="crumbs">
        <span className="space-name">
          <BuildingOfficeIcon size={17} />
          {s?.data?.account.name || 'Orvion Web'} <CaretRightIcon size={12} />
        </span>
        <a href={r.page === 'job' ? route('orders') : route(r.page, r.launch || r.file || r.job)}>
          {r.page === 'job' ? 'Заказы' : pages[r.page]}
        </a>
        {launch && r.page !== 'inference' && (
          <>
            <CaretRightIcon size={12} />
            <span className="current">{runId(launch.id)}</span>
          </>
        )}
        {r.file > 0 && file && (
          <>
            <CaretRightIcon size={12} />
            <span className="current">{storageId(file.id)}</span>
          </>
        )}
        {r.job > 0 && s?.linked && (
          <>
            <CaretRightIcon size={12} />
            <span className="current">{jobId(r.job)}</span>
          </>
        )}
      </div>
      <div className="tools">
        <span className="rw-time" title="Время Simulator">
          <ClockIcon size={16} />
          {r.inference ? (
            launch && r.page !== 'inference' ? (
              'Высота ' + launch.height
            ) : (
              'Инференс · Демо'
            )
          ) : r.storage ? (
            <>{file ? 'Интервал ' + file.interval + ' из ' + file.intervals : 'Хранение · Демо'}</>
          ) : r.cloud ? (
            <>Cloud · {s?.data?.cloud?.hour ?? 0} ч</>
          ) : (
            <>Демо {s && <time>{clock(s.time)}</time>}</>
          )}
        </span>
        <button
          className={'link-state ' + (s?.linked ? '' : 'disconnected')}
          onClick={pair}
          aria-label="Связь с Desktop"
        >
          <CircleIcon weight="fill" size={8} />
          <span>{s?.linked ? 'Desktop на связи' : s ? 'Без Desktop' : 'Нет связи'}</span>
        </button>
        <span className="tool-sep" />
        <IconBtn
          label={dark ? 'Светлая тема' : 'Тёмная тема'}
          icon={dark ? SunIcon : MoonIcon}
          onClick={() => theme(!dark)}
        />
      </div>
    </header>
  )
}

function Connection() {
  const { s, panel, close, r } = useSession()
  const [code, enter] = useState('')
  const [confirmFor, ask] = useState(null)
  const revoke = confirmFor === panel.stamp
  const submit = async (e) => {
    e.preventDefault()
    if (!/^\d{6}$/.test(code)) return
    const next = await panel.send({ type: 'pair', code })
    if (next?.linked) close()
  }
  return (
    <Modal
      title={s.linked ? 'Desktop подключён' : 'Подключить Desktop'}
      eyebrow="Orvion Web 0.5 · Демо"
      close={close}
    >
      <div className="rw-stack">
        {s.linked ? (
          <>
            <p>
              Web видит баланс, заказы и приложения {s.data.account.name}. В Desktop вы подтверждаете резерв,
              развёртывание, выдачу файла и отмену хранения. В Web вы принимаете интервалы и решаете споры.
              Эти действия распределяют резерв и могут закрыть выдачу. В Desktop вы выбираете вход для
              инференса, подтверждаете получение ответа и закрытие заказа. В Web видны номера токенов.
            </p>
            <p className="rw-muted">
              Доступ до {new Date(s.until * 1000).toLocaleString('ru-RU')} или до перезапуска Simulator.
            </p>
            {revoke ? (
              <Notice tone="orange">
                Черновик исчезнет. Заказы и файлы в браузере сохранятся. Для восстановления доступа нужен
                новый код.
              </Notice>
            ) : (
              <AppLink />
            )}
            <div className="button-row">
              <Btn onClick={close}>Назад</Btn>
              <Btn
                kind={revoke ? 'danger' : ''}
                disabled={panel.busy}
                onClick={async () => {
                  if (!revoke) return ask(panel.stamp)
                  if (await panel.send({ type: 'revoke' })) {
                    close()
                    location.hash = route(
                      r.inference ? 'inference' : r.storage ? 'storage' : r.cloud ? 'cloud' : 'overview',
                    )
                  }
                }}
              >
                {revoke ? 'Отозвать доступ' : 'Отключить Desktop'}
              </Btn>
            </div>
          </>
        ) : (
          <>
            <p>В Desktop нажмите «Получить код». Вернитесь сюда и введите шесть цифр в течение двух минут.</p>
            <div>
              <AppLink>Открыть Desktop</AppLink>
            </div>
            <form className="rw-stack" onSubmit={submit}>
              <label className="rw-label">
                Одноразовый код
                <input
                  className="rw-input rw-code"
                  inputMode="numeric"
                  placeholder="000000"
                  autoComplete="one-time-code"
                  value={code}
                  onChange={(e) => {
                    panel.clear()
                    enter(e.target.value.replace(/\D/g, '').slice(0, 6))
                  }}
                />
              </label>
              <p className="rw-muted">
                Web увидит заказы, приложения и баланс студии на срок до 30 суток. В Desktop вы подтверждаете
                резерв, выдачу файла и отмену хранения. В Web вы принимаете интервалы и решаете споры. Эти
                действия распределяют резерв и могут закрыть выдачу. В Desktop вы выбираете вход для
                инференса, подтверждаете получение ответа и закрытие заказа. В Web видны номера токенов.
              </p>
              <Btn
                type="submit"
                kind="primary"
                icon={PlugsConnectedIcon}
                disabled={panel.busy || code.length !== 6}
              >
                {panel.busy ? 'Сверяем код…' : 'Подключить'}
              </Btn>
            </form>
          </>
        )}
        {panel.error && <Notice tone="red">{panel.error}</Notice>}
        {panel.uncertain && <Btn onClick={panel.verify}>Проверить исход</Btn>}
      </div>
    </Modal>
  )
}

function Help() {
  const { close, s, pair, r } = useSession()
  if (r.inference) return <InferenceHelp />
  if (r.storage) return <StorageHelp />
  if (r.cloud)
    return (
      <Modal title="Первое приложение" eyebrow="Web 0.5 · Simulator 0.5" close={close}>
        <div className="rw-stack">
          <ol className="rw-guide">
            <li>Подключите Desktop по коду. Оставьте обе вкладки открытыми.</li>
            <li>Откройте «Развёртывание». Используйте пример shop или загрузите YAML.</li>
            <li>
              Чтобы проверить остановку через 627 часов, выберите ставку API 0,04 ORV до первой ревизии.
            </li>
            <li>Сверьте план с запросом в Desktop. Подтвердите резерв.</li>
            <li>Нажмите «Разместить реплики», затем «Проверить готовность».</li>
            <li>В Simulator отключите ноду базы данных. В Web пройдите этапы замены.</li>
            <li>Выберите другой шлюз в «Данных и доступе». Создайте снимок и выгрузите тестовые записи.</li>
          </ol>
          <Notice>
            Один запуск содержит один магазин. Часы Cloud продвигаются по кнопке. Учебные данные и платежи
            остаются на этом устройстве.
          </Notice>
          {s?.linked ? (
            <Btn kind="primary" href={route(s.data.cloud ? 'services' : 'deploy')} onClick={close}>
              {s.data.cloud ? 'К сервисам' : 'Развернуть из YAML'}
            </Btn>
          ) : (
            <Btn kind="primary" onClick={pair}>
              Подключить Desktop
            </Btn>
          )}
        </div>
      </Modal>
    )
  return (
    <Modal title="Первый рендер" eyebrow="Web 0.5 · Simulator 0.5" close={close}>
      <div className="rw-stack">
        <ol className="rw-guide">
          <li>Подключите Desktop по коду. Оставьте обе вкладки открытыми.</li>
          <li>Создайте заказ «Лунный мост». Запустите две пробы и выберите стратегию.</li>
          <li>Сверьте условия в Desktop. Подтвердите резерв.</li>
          <li>Нажмите «До проверки». Выберите кадр для возражения и подтвердите запрос в Desktop.</li>
          <li>Перейдите к повтору кадра 37. Завершите рендер по часам Simulator.</li>
          <li>Получите файлы и сверьте расходы с кошельком.</li>
        </ol>
        <Notice>
          Все четыре приложения используют один тестовый запуск. Отдельные демо Web и Cloud хранят свои
          данные.
        </Notice>
        <div>
          {s?.linked ? (
            <Btn kind="primary" href={route('new')} onClick={close}>
              Новый заказ
            </Btn>
          ) : (
            <Btn kind="primary" onClick={pair}>
              Подключить Desktop
            </Btn>
          )}
        </div>
      </div>
    </Modal>
  )
}

function Signals() {
  const { s, panel, r } = useSession()
  const [hidden, dismiss] = useState('')
  const receipt = s?.receipt
  const inferenceReceipt = s?.data?.inference?.receipts.find((rec) => rec.ticket === receipt?.ticket)
  const storageReceipt = s?.data?.storage?.receipts.find((v) => v.ticket === receipt?.ticket)
  return (
    <div className="rw-signals">
      {panel.uncertain && (
        <Notice
          tone="orange"
          title="Ответ потерян"
          action={<Btn onClick={panel.verify}>Проверить исход</Btn>}
        >
          Сверьте текущее состояние. Web не отправит команду повторно.
        </Notice>
      )}
      {panel.error && (
        <Notice tone="red" action={<IconBtn icon={XIcon} label="Скрыть ошибку" onClick={panel.clear} />}>
          {panel.error}
        </Notice>
      )}
      {r.page !== 'new' && s?.pending && <Pending />}
      {receipt &&
        hidden !== receipt.ticket &&
        r.page !== 'new' &&
        (receipt.status !== 'accepted' ||
          (receipt.frame && r.page === 'job') ||
          r.page === 'overview' ||
          (inferenceReceipt && r.page === 'inferenceNew' && !r.ticket)) && (
          <Notice
            tone={receipt.status === 'accepted' ? 'green' : 'orange'}
            title={
              receipt.status === 'expired' && receipt.ticket.includes('-inference-')
                ? 'Условия инференса изменились'
                : receipt.status === 'expired' && receipt.ticket.includes('-storage-')
                  ? 'Условия хранения изменились'
                  : receipt.status === 'expired' && receipt.ticket.endsWith('-cloud')
                    ? 'Условия Cloud изменились'
                    : outcomes[receipt.status]
            }
            action={<IconBtn icon={XIcon} label="Скрыть сообщение" onClick={() => dismiss(receipt.ticket)} />}
          >
            {receipt.job ? (
              <a
                className="rw-link"
                href={route(receipt.frame ? 'billing' : 'job', receipt.job, {
                  tab: receipt.frame ? 'disputes' : '',
                  dispute:
                    receipt.frame &&
                    s.data.disputes.find((c) => c.job === receipt.job && c.frame === receipt.frame)?.id,
                })}
              >
                {receipt.status === 'accepted' && receipt.frame
                  ? 'Посмотреть спор'
                  : 'Открыть ' + jobId(receipt.job)}{' '}
                <ArrowRightIcon size={14} />
              </a>
            ) : inferenceReceipt ? (
              <a className="rw-link" href={route('progress', inferenceReceipt.order)}>
                Открыть {runId(inferenceReceipt.order)}
                {inferenceReceipt.amount > 0 && ' · Начальный резерв ' + cash(inferenceReceipt.amount)}
              </a>
            ) : storageReceipt ? (
              <a className="rw-link" href={route('replicas', storageReceipt.order)}>
                Открыть {storageId(storageReceipt.order)}
              </a>
            ) : receipt.ticket.endsWith('-cloud') ? (
              <a className="rw-link" href={route('cloud')}>
                Открыть Cloud
              </a>
            ) : (
              'Новый резерв не создан.'
            )}
          </Notice>
        )}
    </div>
  )
}

export function RenderWorkspace() {
  const [r, setRoute] = useState(readHash)
  const replaceRoute = (hash) => {
    history.replaceState(null, '', hash)
    setRoute(readHash())
  }
  const [dark, theme] = useState(readTheme)
  const [collapsed, collapse] = useState(false)
  const [dialog, show] = useState(r.connect ? 'pair' : '')
  const [period, changePeriod] = useState(0)
  const main = useRef()
  const panel = usePanel('web', {
    job: ['results', 'job'].includes(r.page) ? r.job : r.page === 'billing' && r.job ? r.job : undefined,
    frame: r.page === 'job' ? r.frame : 0,
    period: r.page === 'overview' ? period : 0,
  })
  const s = panel.state
  const close = () => {
    show('')
    panel.clear()
    if (r.connect) replaceRoute(route())
  }
  const pair = () => {
    panel.clear()
    show('pair')
  }
  const Screen = r.inference
    ? InferenceWorkspace
    : r.storage
      ? StorageWorkspace
      : r.cloud
        ? CloudWorkspace
        : s?.linked
          ? screens[r.page]
          : Overview
  useEffect(() => {
    const onHash = () => {
      const next = readHash()
      setRoute(next)
      show(
        next.connect ||
          (!next.inference && !next.cloud && !next.storage && !s?.linked && next.page !== 'overview')
          ? 'pair'
          : '',
      )
      panel.clear()
    }
    window.addEventListener('hashchange', onHash)
    return () => window.removeEventListener('hashchange', onHash)
  }, [s?.linked])
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = dark ? 'dark' : 'light'
    try {
      localStorage.setItem(darkKey, dark ? 'dark' : 'light')
    } catch {}
  }, [dark])
  useLayoutEffect(() => {
    document.title =
      (s?.linked || r.inference || r.cloud || r.storage ? pages[r.page] : 'Обзор') + ' · Orvion Web 0.5'
    window.scrollTo(0, 0)
    main.current?.focus({ preventScroll: true })
  }, [r.page, r.job, r.page === 'inference' ? 0 : r.launch, s?.linked])
  useEffect(() => {
    // A different tab can complete the connection while a protected route is opening.
    if (s?.linked && dialog === 'pair') close()
  }, [s?.linked])
  const o = s?.data?.orders.find((o) => o.id === (r.job || s.data.detail?.job))
  const absent = r.job > 0 && s?.linked && !o
  return (
    <Session.Provider
      value={{
        s,
        panel,
        r,
        replaceRoute,
        o,
        dark,
        theme,
        dialog,
        show,
        close,
        pair,
        collapsed,
        collapse,
        period,
        changePeriod,
      }}
    >
      <div data-run={s?.run} className={'shell rw-shell' + (collapsed ? ' collapsed' : '')}>
        <aside className="sidebar">
          <Nav />
        </aside>
        {dialog === 'menu' && (
          <Modal title="Меню" className="drawer" close={close}>
            <Nav mobile />
          </Modal>
        )}
        <div className="workspace">
          <Topbar />
          <main ref={main} tabIndex={-1}>
            <Signals />
            <div
              className="page"
              key={[
                s?.workspace,
                s?.run,
                r.inference
                  ? [r.page, r.page === 'inference' ? 0 : r.launch, s?.linked].join(':')
                  : r.storage
                    ? [r.page, r.page === 'storage' ? 0 : r.file, s?.linked].join(':')
                    : r.cloud
                      ? 'cloud-' + s?.linked
                      : r.page,
                r.job,
              ].join('-')}
            >
              {panel.offline ? (
                <Empty
                  icon={PlugsConnectedIcon}
                  title="Нет связи с Simulator"
                  action={<Btn onClick={panel.refresh}>Повторить</Btn>}
                >
                  Данные скрыты до восстановления связи. Сверьте последнюю операцию перед повтором.
                </Empty>
              ) : !s ? (
                <p role="status">Получаем данные Simulator…</p>
              ) : absent ? (
                <Missing />
              ) : (
                <Screen />
              )}
            </div>
          </main>
        </div>
        {s && dialog === 'pair' && <Connection />}
        {dialog === 'help' && <Help />}
      </div>
    </Session.Provider>
  )
}
