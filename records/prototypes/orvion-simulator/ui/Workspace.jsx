import { Fragment, useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import {
  ArrowClockwiseIcon,
  ArrowRightIcon,
  ArrowSquareOutIcon,
  CheckIcon,
  FlaskIcon,
  GlobeHemisphereWestIcon,
  ListIcon,
  MoonIcon,
  PlanetIcon,
  PlugsConnectedIcon,
  SunIcon,
  XIcon,
  DesktopIcon,
  GraphicsCardIcon,
  CaretRightIcon,
  QuestionIcon,
  ClockIcon,
} from '@phosphor-icons/react'
import { address, native, standalone, useSim, legacy, endpoint } from './session.jsx'
import { apps, finished, step } from './scenario.js'

const icons = {
  simulator: FlaskIcon,
  web: GlobeHemisphereWestIcon,
  desktop: DesktopIcon,
  operator: GraphicsCardIcon,
}
export function usePage(pages) {
  const read = () => location.hash.replace(/^#\//, '').split('/')[0]
  const [page, setPage] = useState(read)
  useEffect(() => {
    const onChange = () => {
      setPage(read())
      window.scrollTo(0, 0)
      document.querySelector('.sr-main')?.focus({ preventScroll: true })
    }
    window.addEventListener('hashchange', onChange)
    return () => window.removeEventListener('hashchange', onChange)
  }, [])
  return Object.hasOwn(pages, page) ? page : Object.keys(pages)[0]
}

export function Dialog({ title, children, close, footer, cls = '' }) {
  const { status } = useSim()
  const ref = useRef()
  const id = useId()
  useEffect(() => {
    const dialog = ref.current
    dialog.showModal()
    return () => dialog.close()
  }, [])
  return (
    <dialog
      className={'sr-dialog ' + cls}
      ref={ref}
      aria-labelledby={id}
      onClick={(e) => {
        if (e.target === ref.current) close()
      }}
      onCancel={(e) => {
        e.preventDefault()
        close()
      }}
    >
      <section>
        <header>
          <h2 id={id}>{title}</h2>
          <button className="sr-tool" aria-label="Закрыть окно" onClick={close}>
            <XIcon size={18} />
          </button>
        </header>
        <div className="sr-dialog-body">
          {status}
          {children}
        </div>
        {footer && <footer>{footer}</footer>}
      </section>
    </dialog>
  )
}

export function LinkTo({ app, page, children, primary = true }) {
  const href = address(app, page)
  if (native && app !== 'desktop') return <span className="sr-url">В браузере · {href}</span>
  return (
    <a href={href} className={'btn ' + (primary ? 'primary' : '')}>
      {children || 'Открыть ' + apps[app]}
      <ArrowRightIcon size={16} weight="bold" />
    </a>
  )
}

export function Reset({ label = 'Сбросить запуск', className = 'btn' }) {
  const { send, ready } = useSim()
  const [show, setShow] = useState(false)
  const close = () => setShow(false)
  return (
    <>
      <button className={className} onClick={() => setShow(true)} disabled={!ready}>
        <ArrowClockwiseIcon size={17} />
        {label}
      </button>
      {show && (
        <Dialog
          title="Сбросить общий запуск?"
          close={close}
          footer={
            <>
              <button className="btn" onClick={close}>
                Отмена
              </button>
              <button className="btn primary" disabled={!ready} onClick={() => send('reset')}>
                Сбросить во всех приложениях
              </button>
            </>
          }
        >
          <p>
            Симулятор удалит заказ B101, кадры и журнал. Все три приложения вернут начальные балансы.
            Скачанные файлы сохранятся.
          </p>
        </Dialog>
      )}
    </>
  )
}

export function Next({ children }) {
  const { role, state: s } = useSim()
  const { target, title, body } = step(s)
  const local = role === target
  let action = children
  if (!action && finished(s) && role === 'simulator') action = <Reset label="Новый запуск" />
  if (!action && !local) action = <LinkTo app={target} page={s.phase === 'paid' ? 'earnings' : undefined} />
  return (
    <div className={'sr-next' + (finished(s) ? ' is-finished' : '')}>
      <span className="sr-symbol">
        {finished(s) ? (
          <CheckIcon size={21} weight="bold" />
        ) : local ? (
          <ClockIcon size={20} />
        ) : (
          <ArrowRightIcon size={20} />
        )}
      </span>
      <div>
        <strong>{title}</strong>
        <p>{body}</p>
      </div>
      {action && <div className="sr-actions">{action}</div>}
    </div>
  )
}
export function Header({ title, subtitle, children }) {
  return (
    <div className="sr-heading">
      <div>
        <h1>{title}</h1>
        {subtitle && <p>{subtitle}</p>}
      </div>
      {children && <div className="sr-actions">{children}</div>}
    </div>
  )
}
export function Card({ title, extra, children, cls = '' }) {
  return (
    <section className={'sr-card ' + cls}>
      {title && (
        <header>
          <h2>{title}</h2>
          {extra}
        </header>
      )}
      {children}
    </section>
  )
}
export function Badge({ children, tone = 'blue' }) {
  return <span className={'sr-badge tone-' + tone}>{children}</span>
}

export function Phase() {
  const { state: s } = useSim()
  return (
    <Badge
      tone={
        s.phase === 'paid'
          ? 'green'
          : ['idle', 'cancelled', 'declined'].includes(s.phase)
            ? 'grey'
            : ['offline', 'disputed', 'checking', 'checkpoint', 'approval'].includes(s.phase)
              ? 'orange'
              : 'blue'
      }
    >
      {step(s).label}
    </Badge>
  )
}

export function Progress() {
  const { state: s } = useSim()
  const { index } = step(s)
  const names = ['Заказ', 'Кошелёк', 'Ноды', 'Рендер', 'Проверка', 'Выплата']
  return (
    <ol aria-label="Этапы заказа" className="sr-steps">
      {names.map((name, i) => {
        const done = i < index || s.phase === 'paid'
        return (
          <li
            key={name}
            className={done ? 'done' : i === index ? 'current' : ''}
            aria-current={i === index ? 'step' : undefined}
          >
            <span>{done ? <CheckIcon size={13} weight="bold" /> : i + 1}</span>
            {name}
          </li>
        )
      })}
    </ol>
  )
}
function preferredTheme() {
  try {
    return localStorage.getItem('orvion-simulator-theme') === 'dark'
  } catch {
    return false
  }
}
export function Workspace({ pages, page, children, toolbar }) {
  const { state: s, role, online, status } = useSim()
  const [dark, setDark] = useState(preferredTheme)
  const [info, setInfo] = useState(false)
  const [menu, setMenu] = useState(false)
  const title = pages[page][0]
  useLayoutEffect(() => {
    const theme = dark ? 'dark' : 'light'
    document.documentElement.dataset.theme = theme
    try {
      localStorage.setItem('orvion-simulator-theme', theme)
    } catch {
      /* private browser */
    }
  }, [dark])
  useEffect(() => {
    const nav = document.querySelector('.sr-side .sr-nav')
    const current = nav?.querySelector('a[aria-current="page"]')
    if (current && nav.clientHeight) {
      const offset = current.getBoundingClientRect().top - nav.getBoundingClientRect().top
      const brandHeight = nav.querySelector('.sr-brand')?.offsetHeight || 0
      if (offset < brandHeight || offset + current.offsetHeight > nav.clientHeight)
        nav.scrollTop += offset - nav.clientHeight / 2
    }
    document.title = title + ' · Orvion ' + apps[role]
  }, [title, role])
  const nav = (
    <div className="sr-nav">
      <a className="sr-brand" href={'#/' + Object.keys(pages)[0]} onClick={() => setMenu(false)}>
        <PlanetIcon size={37} weight="fill" />
        <span>
          Orvion<small>{apps[role]}</small>
        </span>
      </a>
      <nav aria-label="Разделы">
        {role === 'web' && !legacy && <a href={address('web', 'workspace')} onClick={() => setMenu(false)}>
          <GlobeHemisphereWestIcon size={20} />Кабинет Web
        </a>}
        {Object.entries(pages).map(([key, [name, Icon, count]]) => (
          <Fragment key={key}>
            {key === 'market' && role === 'simulator' && <h2 className="mx-nav-head">Рынок и экономика</h2>}
            {key === 'admission' && <h2 className="mx-nav-head">Допуск к заказам</h2>}
            {key === 'first' && role === 'simulator' && <h2 className="mx-nav-head">Доступ и доверие</h2>}
            <a
              href={'#/' + key}
              aria-current={key === page ? 'page' : undefined}
              onClick={() => setMenu(false)}
            >
              <Icon weight={key === page ? 'duotone' : 'regular'} size={20} />
              {name}
              {!!count && <b>{count}</b>}
            </a>
          </Fragment>
        ))}
      </nav>
      {!native && (
        <nav aria-label="Приложения">
          <h2>{legacy ? 'Общий запуск' : 'Приложения'}</h2>
          {Object.keys(apps)
            .filter((a) => a !== role)
            .map((a) => {
              const Icon = icons[a]
              return (
                <a key={a} href={address(a, !legacy && s.net?.admission ? 'admission' : '')}>
                  <Icon size={20} />
                  Orvion {apps[a]}
                  <CaretRightIcon className="sr-end" size={13} />
                </a>
              )
            })}
        </nav>
      )}
      <div className="sr-nav-foot">
        <button
          onClick={() => {
            setMenu(false)
            setInfo(true)
          }}
        >
          <QuestionIcon size={19} />
          Как это работает
        </button>
        <a
          className="lab-mode-link"
          href={
            native
              ? legacy
                ? '?sim=1'
                : '?sim=1&b101=1'
              : endpoint + '/' + (role === 'simulator' ? '' : role) + (legacy ? '' : '?b101=1')
          }
        >
          <FlaskIcon size={19} />
          {legacy ? 'Сеть и сценарии' : 'Демо B101'}
        </a>
        {role === 'simulator' ? (
          legacy && <Reset className="sr-reset" />
        ) : (
          <a href={standalone(role)}>
            <ArrowSquareOutIcon size={19} />
            Автономное демо
          </a>
        )}
        {!legacy ? (
          <div className="sr-user lab-user">
            <b>
              <PlanetIcon weight="fill" size={19} />
            </b>
            <div>
              Запуск №{s.run}
              <small>Simulator 0.5 · Мок-данные</small>
            </div>
          </div>
        ) : (
          <div className="sr-user">
            <b>{role === 'operator' ? 'GP' : 'NS'}</b>
            <div>
              {role === 'operator' ? 'Atlas и Vega' : 'Nova Studio'}
              <small>{role === 'operator' ? 'Два исполнителя' : 'Заказчик'}</small>
            </div>
          </div>
        )}
      </div>
    </div>
  )
  return (
    <div className="sr-shell">
      <aside className="sr-side">{nav}</aside>
      {menu && (
        <Dialog title="Меню" close={() => setMenu(false)}>
          {nav}
        </Dialog>
      )}
      <div className="sr-content">
        <header className="sr-bar">
          <button className="sr-tool sr-menu" aria-label="Открыть меню" onClick={() => setMenu(true)}>
            <ListIcon size={22} />
          </button>
          <div className="sr-crumb">
            <span>Orvion {apps[role]}</span>
            <CaretRightIcon size={12} />
            <b>{title}</b>
          </div>
          {toolbar}
          <div className="sr-controls">
            <button className={'sr-live' + (online ? '' : ' lost')} onClick={() => setInfo(true)}>
              <i />
              {online ? (legacy ? 'Демо · На связи' : 'Запуск №' + s.run + ' · На связи') : 'Связь потеряна'}
            </button>
            <button
              className="sr-tool"
              aria-label={dark ? 'Светлая тема' : 'Тёмная тема'}
              onClick={() => setDark(!dark)}
            >
              {dark ? <SunIcon size={20} /> : <MoonIcon size={20} />}
            </button>
          </div>
        </header>
        <main className="sr-main" tabIndex={-1}>
          {status}
          {children}
        </main>
      </div>
      {info && (
        <Dialog title="Общий запуск" close={() => setInfo(false)}>
          {!legacy ? (
            <>
              <p>
                Simulator 0.5 связывает три приложения на этом устройстве. Во всех окнах открыт запуск №
                {s.run}.
              </p>
              <ol className="sr-how">
                <li>Выберите готовый сценарий или создайте заказ в Web.</li>
                <li>Подтвердите новый заказ в Desktop. Готовые сценарии уже имеют резерв.</li>
                <li>Запустите часы в Simulator. Управляйте нодами в Operator.</li>
                <li>Откройте историю, чтобы изучить кадр или продолжить с выбранной секунды.</li>
                <li>Откройте «Рынок». В аукционе выберите кадр и сравните заявки.</li>
                <li>В «Проверках» решите спор. Откройте репутацию исполнителя.</li>
                <li>В разделе «Первая работа» откройте новый опыт. Сравните ставку и оценку ноды.</li>
                <li>
                  В разделе «Доверие» настройте параметры и сравните пять правил. Сохраните JSON или CSV.
                </li>
                <li>В «Очереди допуска» откройте пример или пройдите все шаги в четырёх окнах.</li>
                <li>В «Сериях опытов» сравните семь правил. Серия не меняет ваш заказ.</li>
              </ol>
              <p>
                {s.persistent
                  ? 'После перезапуска сервер восстановит сеть на паузе.'
                  : 'Этот запуск хранится только в памяти процесса.'}{' '}
                Кадры и ORV тестовые. Демо B101 использует отдельное состояние.
              </p>
            </>
          ) : (
            <>
              <p>
                Orvion Simulator хранит в памяти один тестовый заказ. Можно перейти между приложениями или
                открыть их в отдельных вкладках.
              </p>
              <ol className="sr-how">
                <li>В Web отправьте заказ на 100 кадров.</li>
                <li>В Desktop подтвердите резерв.</li>
                <li>В Operator начните рендер и выберите сценарий сбоя.</li>
                <li>В Web проверьте кадры и завершите срок спора.</li>
                <li>Сверьте выплаты в Operator и возврат в Desktop.</li>
              </ol>
              <p>
                Все суммы и кадры условные. Симулятор не запускает Blender и не использует ключи. После
                остановки сервера данные исчезнут.
              </p>
            </>
          )}
          <div className="sr-flex">
            <PlugsConnectedIcon size={17} />
            Локальный симулятор на Rust
          </div>
          <small>Текущая версия · {s.revision}</small>
        </Dialog>
      )}
    </div>
  )
}
