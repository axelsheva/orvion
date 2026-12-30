import { useState, useRef, useEffect } from 'react'
import {
  PlusIcon,
  SunIcon,
  MoonIcon,
  ArrowCounterClockwiseIcon,
  CaretRightIcon,
  LockIcon,
  ArrowSquareOutIcon,
  DesktopIcon,
  ArrowsClockwiseIcon,
  GlobeHemisphereWestIcon,
  LinkBreakIcon,
  PlugsConnectedIcon,
  FlaskIcon,
  WifiHighIcon,
  CubeIcon,
  SealCheckIcon,
  WalletIcon,
} from '@phosphor-icons/react'
import {
  Button,
  Dialog,
  Select,
  Panel,
  PageTitle,
  Notice,
  Empty,
  Pairs,
  State,
  Badge,
  More,
  useUI,
} from '../../orvion-operator/src/ui.jsx'
import { Issues } from '../../orvion-operator/src/Dashboard.jsx'
import { Machine } from '../../orvion-operator/src/Machine.jsx'
import { clock, periods, nodeLink } from '../../orvion-operator/src/model.js'
import { amount, active, spendingReason, exampleOrder, orderFunds } from './model.js'
import { canView, CopyState } from './Wallet.jsx'

function Connection() {
  const { state, open } = useUI()
  return (
    <Panel
      title="Подключённые панели"
      extra={<span className="count">{state.approved ? 1 : 0}</span>}
      className="desk-panel"
    >
      <div className="site-row">
        <span className="square-icon blue">
          <GlobeHemisphereWestIcon size={23} />
        </span>
        <span className="row-caption">
          <b>Orvion Web</b>
          <small>Панель заказчика · Демо</small>
        </span>
        <Badge hue={state.approved ? 'green' : 'grey'}>
          {state.approved ? 'Есть доступ' : 'Отключена'}
        </Badge>
      </div>
      <p className="hint">
        Панель может читать данные заказов и передавать черновики. Каждый расход требует подтверждения
        владельца в кошельке.
      </p>
      <Button
        kind="small"
        icon={state.approved ? LinkBreakIcon : PlugsConnectedIcon}
        onClick={() => open('pair')}
      >
        {state.approved ? 'Отозвать доступ' : 'Подключить панель'}
      </Button>
    </Panel>
  )
}
export function Requests() {
  const { state, open, run } = useUI()
  const w = state.w
  const reason = spendingReason(state)
  const found = state.request === 'pending' && state.approved
  const complete = state.request === 'accepted',
    declined = state.request === 'declined'
  return (
    <>
      <PageTitle title="Запросы" subtitle="Черновики из подключённых панелей" />
      <div className="desk-columns">
        <div className="column-stack">
          {found ? (
            <Panel
              className="desk-panel request-card"
              title="Резерв на рендер"
              extra={<Badge hue="orange">Ожидает решения</Badge>}
            >
              <div className="site-row">
                <span className="square-icon purple">
                  <CubeIcon size={24} weight="duotone" />
                </span>
                <span className="row-caption">
                  <b>{exampleOrder.title}</b>
                  <small>B101 · Orvion Web · Blender GPU</small>
                </span>
              </div>
              <Pairs
                items={[
                  ['Кадры', '100 × 0,20 ORV'],
                  ['Работа', amount(orderFunds.work)],
                  ['Проверки и споры', amount(orderFunds.checks + orderFunds.disputes)],
                  ['Повторы и хранение', amount(orderFunds.retry + orderFunds.storage)],
                  ['Комиссии', amount(orderFunds.fees)],
                ]}
              />
              <div className="total-result">
                <b>Сумма резерва</b>
                <strong>{amount(orderFunds.total)}</strong>
              </div>
              <Notice level="info" title="Публичный заказ">
                После подтверждения резерв будет недоступен для других операций. Видны заказчик, цена и
                параметры заказа.
              </Notice>
              {reason ? (
                <Notice
                  level="warn"
                  action={
                    <Button kind="small" href={state.net === 'online' ? '#/wallet' : '#/network'}>
                      {state.net === 'online' ? 'Кошелёк' : 'Сеть'}
                    </Button>
                  }
                >
                  {reason}
                </Notice>
              ) : (
                w.free < orderFunds.total && <Notice level="warn">Недостаточно доступных средств.</Notice>
              )}
              <div className="actions">
                <Button
                  kind="primary"
                  onClick={() => open('approve')}
                  disabled={!!reason || w.free < orderFunds.total}
                >
                  Проверить запрос
                </Button>
                <Button onClick={() => open('decline')}>Отклонить</Button>
              </div>
            </Panel>
          ) : (
            <Panel>
              <Empty
                title={
                  complete ? 'Заказ подтверждён' : declined ? 'Запрос отклонён' : 'Новых запросов нет'
                }
                icon={SealCheckIcon}
                body={
                  complete
                    ? 'Резерв B101 отражён в кошельке. Реального заказа нет.'
                    : declined
                      ? 'Кошелёк ничего не списал.'
                      : state.approved
                        ? 'Здесь появятся новые черновики из Orvion Web.'
                        : 'Для получения черновиков подключите панель.'
                }
              >
                {complete && <Button href="#/transactions">Открыть операции</Button>}
                {state.approved && !complete && (
                  <Button onClick={() => run('scenario', { request: 'pending', notification: null })}>
                    Создать тестовый запрос
                  </Button>
                )}
              </Empty>
            </Panel>
          )}
        </div>
        <Connection />
      </div>
    </>
  )
}
const networks = [
  ['online', 'В сети'],
  ['offline', 'Нет связи'],
  ['stale', 'Нет новых блоков'],
]
const peerNames = ['North', 'Pine', 'Amber', 'Vega', 'Cedar', 'Orbit']
export function Network() {
  const { state, open, run } = useUI()
  const online = state.net === 'online',
    offline = state.net === 'offline'
  return (
    <>
      <PageTitle
        title="Сеть"
        subtitle={'Orvion Demo · Данные на ' + clock(online ? state.minute : state.syncedAt) + ' UTC'}
      >
        <Button kind="primary" icon={ArrowsClockwiseIcon} onClick={() => run('network', 'online')}>
          {online ? 'Проверить связь' : 'Восстановить связь'}
        </Button>
      </PageTitle>
      {!online && (
        <div className="offline-note">
          <Notice level="warn" title={offline ? 'Нет связи с сетью' : 'Последний блок устарел'}>
            Кошелёк показывает последний известный остаток. Новые переводы приостановлены.
          </Notice>
        </div>
      )}
      <div className="desk-columns">
        <div className="column-stack">
          <Panel
            className="desk-panel"
            title="Состояние реестра"
            extra={<Badge hue={online ? 'green' : 'orange'}>{online ? 'Готов' : 'Ожидание'}</Badge>}
          >
            <div className="net-readings">
              <div>
                <small>Высота</small>
                <strong>9 000</strong>
              </div>
              <div>
                <small>Пиры</small>
                <strong>{offline ? '0' : '6'}</strong>
              </div>
              <div>
                <small>Блок получен</small>
                <strong>{online ? '4 с назад' : offline ? 'Нет связи' : '12 мин назад'}</strong>
              </div>
            </div>
            <Pairs
              items={[
                ['Источники точки', offline ? 'Нет ответа' : '2 из 2 совпали'],
                ['Источники времени', offline ? 'Нет ответа' : '2 из 2 совпали'],
                ['Версия правил', String(state.version)],
              ]}
            />
          </Panel>
          <Panel title="Пиры" className="desk-panel">
            <div className="peer-list">
              {peerNames.map((peer, i) => (
                <div key={peer}>
                  <WifiHighIcon size={18} />
                  <span>{peer}</span>
                  <small>{offline ? 'Нет ответа' : [19, 24, 43, 35, 55, 37][i] + ' мс'}</small>
                </div>
              ))}
            </div>
          </Panel>
        </div>
        <div className="column-stack">
          <Panel title="Обновление" className="desk-panel">
            <div className="site-row">
              <span className="square-icon blue">
                <DesktopIcon size={23} />
              </span>
              <span className="row-caption">
                <b>Orvion Desktop</b>
                <small>Версия {state.version} · Демо</small>
              </span>
            </div>
            <p>
              {online
                ? state.version === 1
                  ? 'Для проверки доступна версия 2.'
                  : 'Установлена последняя демо-версия.'
                : 'Для проверки нужна связь с сетью.'}
            </p>
            {state.version === 1 && (
              <Button kind="small" onClick={() => open('version')} disabled={!online}>
                Проверить обновление
              </Button>
            )}
          </Panel>
          <Panel title="Проверка работы без сети" className="desk-panel">
            <p>Изменение затрагивает только демо. Другие программы сохранят связь.</p>
            <NetworkSelect />
          </Panel>
        </div>
      </div>
    </>
  )
}
function NetworkSelect() {
  const { state, run } = useUI()
  return (
    <Select label="Состояние сети" value={state.net} onChange={(v) => run('network', v)}>
      {networks.map(([id, text]) => (
        <option value={id} key={id}>
          {text}
        </option>
      ))}
    </Select>
  )
}
export function Settings() {
  const {
    state: { w },
    open,
    dark,
    setDark,
    run,
  } = useUI()
  return (
    <>
      <PageTitle title="Настройки" />
      <div className="desk-columns">
        <div className="column-stack">
          <Panel className="desk-panel" title="Кошелёк">
            {canView(w) ? (
              <>
                <CopyState />
                <div className="actions">
                  <Button onClick={() => open('restore')} icon={ArrowCounterClockwiseIcon}>
                    Восстановить
                  </Button>
                  <Button onClick={() => run('lock')} icon={LockIcon}>
                    Заблокировать
                  </Button>
                </div>
              </>
            ) : (
              <Button href="#/wallet">Открыть кошелёк</Button>
            )}
          </Panel>
          <Connection />
        </div>
        <div className="column-stack">
          <Panel className="desk-panel" title="Оформление">
            <div className="theme-select">
              {[false, true].map((t) => (
                <button key={String(t)} aria-pressed={t === dark} onClick={() => setDark(t)}>
                  {t ? <MoonIcon size={24} /> : <SunIcon size={24} />}
                  {t ? 'Тёмная' : 'Светлая'}
                </button>
              ))}
            </div>
          </Panel>
          <Panel className="desk-panel" title="Приложение">
            <p>Orvion Desktop · Демо. Баланс, резервная копия и узлы существуют до перезапуска.</p>
            <Button onClick={() => open('demo')} kind="small" icon={FlaskIcon}>
              Настроить демо
            </Button>
            <More href="#/network">Сеть и обновления</More>
          </Panel>
        </div>
      </div>
    </>
  )
}
function QuickSearch() {
  const { state, close, navigation, open } = useUI()
  const [q, setQ] = useState('')
  const field = useRef(null)
  useEffect(() => {
    field.current?.focus()
  }, [])
  const matches = (item) => item.name.toLowerCase().includes(q.trim().toLowerCase())
  const nodes = state.nodes.filter(matches)
  const links = Object.entries(navigation).filter(([, [name]]) => matches({ name }))
  const txs =
    canView(state.w) && q
      ? state.w.list.filter((x) => matches({ name: [x.title, x.id, x.subtitle].join(' ') })).slice(0, 4)
      : []
  function first(e) {
    if (e.key !== 'Enter' || e.nativeEvent.isComposing) return
    e.preventDefault()
    if (nodes.length && q) location.hash = nodeLink(nodes[0])
    else if (links.length) location.hash = '/' + links[0][0]
    else if (txs.length) return open('tx', txs[0])
    else return
    close()
  }
  return (
    <Dialog title="Поиск" subtitle="Orvion Desktop" onClose={close}>
      <input
        className="quick-find"
        placeholder="Раздел, узел или операция"
        aria-label="Раздел, узел или операция"
        type="search"
        value={q}
        onChange={(e) => setQ(e.target.value)}
        onKeyDown={first}
        ref={field}
      />
      <div className="quick-list">
        {q &&
          nodes.map((n) => (
            <a key={n.id} href={nodeLink(n)} onClick={close}>
              <Machine role={n.role} />
              <span>{n.name}</span>
              <State node={n} />
            </a>
          ))}
        {links.map(([key, [name, Icon]]) => (
          <a key={key} href={'#/' + key} onClick={close}>
            <Icon size={20} />
            <span>{name}</span>
            <CaretRightIcon size={14} />
          </a>
        ))}
        {txs.map((t) => (
          <button key={t.id} onClick={() => open('tx', t)}>
            <WalletIcon size={20} />
            <span>{t.title}</span>
            <small>{t.id}</small>
          </button>
        ))}
        {!links.length && !txs.length && !nodes.length && <p>Ничего не найдено.</p>}
      </div>
    </Dialog>
  )
}
function Demo() {
  const { state, close, run } = useUI()
  const [choice, setChoice] = useState(null)
  const [outcome, select] = useState(state.outcome),
    [privateMode, toggle] = useState(state.privateMode)
  if (choice)
    return (
      <Dialog
        title={choice === 'empty' ? 'Начать с нуля?' : 'Сбросить демо?'}
        onClose={close}
        footer={
          <>
            <Button onClick={() => setChoice(null)}>Отмена</Button>
            <Button kind="primary" onClick={() => run('reset', choice)}>
              Продолжить
            </Button>
          </>
        }
      >
        <p>
          Изменения текущего сеанса исчезнут.{' '}
          {choice === 'empty'
            ? 'Клиент откроется без кошелька и узлов.'
            : 'Вернутся кошелёк Nova Studio и шесть узлов.'}
        </p>
      </Dialog>
    )
  return (
    <Dialog
      title="Демо-режим"
      subtitle="Orvion Desktop"
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Отмена</Button>
          <Button
            kind="primary"
            onClick={() =>
              run('scenario', {
                outcome,
                privateMode,
                notification: { text: 'Настройки демо сохранены.' },
              })
            }
          >
            Сохранить
          </Button>
        </>
      }
    >
      <p>
        Действия меняют только тестовые данные этого окна. После перезапуска вернётся исходный пример.
      </p>
      <label className="field">
        Следующий перевод
        <Select value={outcome} onChange={select} label="Следующий перевод">
          <option value="success">Успешный перевод</option>
          <option value="abort">Отказ после резерва</option>
          <option value="lost">Потеря связи после отправки</option>
        </Select>
      </label>
      <label className="check">
        <input type="checkbox" checked={privateMode} onChange={(e) => toggle(e.target.checked)} />
        Приватный режим доступен
      </label>
      <div className="menu-stack">
        <Button icon={PlusIcon} onClick={() => setChoice('empty')}>
          Начать с нуля
        </Button>
        <Button icon={ArrowCounterClockwiseIcon} onClick={() => setChoice('full')}>
          Сбросить демо
        </Button>
      </div>
      {import.meta.env.DEV && (
        <a className="text-link" href="?variant=A#/overview">
          Сравнить три варианта обзора <ArrowSquareOutIcon />
        </a>
      )}
    </Dialog>
  )
}
export function SystemDialogs({ popup }) {
  const { state, open, run, close, problems, alertCount, cash, hours } = useUI()
  const [ok, setOK] = useState(false),
    [code, setCode] = useState('')
  const ready = canView(state.w)
  const node = state.nodes.find((n) => n.id === popup.id)
  const modal = (title, body, footer, subtitle = 'Orvion Desktop · Демо') => (
    <Dialog title={title} subtitle={subtitle} onClose={close} footer={footer}>
      {body}
    </Dialog>
  )
  const cancel = <Button onClick={close}>Отмена</Button>
  const done = (
    <Button onClick={close} kind="primary">
      Готово
    </Button>
  )
  switch (popup.kind) {
    case 'demo':
      return <Demo />
    case 'search':
      return <QuickSearch />
    case 'profile':
      return modal(
        'Анна Волкова',
        <>
          <Pairs
            items={[
              ['Профиль', 'Nova Studio'],
              ['Устройства', state.nodes.length],
              ['Подключение', 'Демо-сеть'],
              ['Кошелёк', !state.w ? 'Не создан' : state.w.locked ? 'Заблокирован' : 'Демо-кошелёк'],
            ]}
          />
          <p className="hint">Это локальный демонстрационный профиль. Данные профиля вымышлены.</p>
        </>,
        <Button href="#/settings" onClick={close}>
          Настройки
        </Button>,
      )
    case 'alerts':
      return modal(
        'Уведомления',
        <>
          {state.request === 'pending' && state.approved && (
            <a className="review-link" onClick={close} href="#/requests">
              <SealCheckIcon size={23} />
              <span className="row-caption">
                <b>Запрос от Orvion Web</b>
                <small>Резерв на рендер · B101</small>
              </span>
              <CaretRightIcon />
            </a>
          )}
          {state.w && !state.w.backup && (
            <Notice
              level="warn"
              action={
                <Button onClick={() => open('backup')} kind="small">
                  Создать копию
                </Button>
              }
            >
              Резервной копии ещё нет.
            </Notice>
          )}
          {ready &&
            state.w.list.filter(active).map((t) => (
              <button className="review-link" key={t.id} onClick={() => open('tx', t)}>
                <WalletIcon size={23} />
                <span>Проверить операцию {t.id}</span>
                <CaretRightIcon />
              </button>
            ))}
          {problems.length ? <Issues compact /> : !alertCount ? <p>Нет новых уведомлений.</p> : null}
        </>,
        <Button onClick={close} href="#/events">
          Все события
        </Button>,
      )
    case 'net':
      return modal(
        'Связь с сетью',
        <>
          <Pairs
            items={[
              ['Сеть', 'Orvion Demo'],
              ['Свежие данные', state.net === 'online' ? 'Да' : 'Нет'],
              ['Последняя высота', '9 000'],
            ]}
          />
          <p>
            Выберите состояние сети. Вне сети кошелёк приостанавливает переводы. Данные остаются в памяти.
          </p>
          <NetworkSelect />
        </>,
        <Button onClick={close} href="#/network">
          Перейти к сети
        </Button>,
      )
    case 'approve':
      return modal(
        'Подтверждение заказа',
        <>
          <Pairs
            items={[
              ['Источник', 'Orvion Web'],
              ['Заказ', exampleOrder.title + ' · B101'],
              ['Задание', '100 кадров Blender GPU'],
              ['Резерв', amount(orderFunds.total)],
              ['Останется доступно', amount(state.w.free - orderFunds.total)],
            ]}
          />
          <label className="check public-check">
            <input type="checkbox" checked={ok} onChange={(e) => setOK(e.target.checked)} />
            Подтверждаю публикацию заказчика, параметров и цены в демо.
          </label>
          <p className="hint">Клиент покажет результат в кошельке. Операция не покинет демо.</p>
        </>,
        <>
          {cancel}
          <Button kind="primary" disabled={!ok} onClick={() => run('reserve', ok)}>
            Подтвердить в демо
          </Button>
        </>,
        'Orvion Wallet · Демо',
      )
    case 'decline':
      return modal(
        'Отклонить запрос?',
        <p>Клиент не создаст резерв для заказа B101.</p>,
        <>
          {cancel}
          <Button kind="primary" onClick={() => run('decline')}>
            Отклонить запрос
          </Button>
        </>,
      )
    case 'pair':
      return state.approved
        ? modal(
            'Отозвать доступ?',
            <p>
              Панель Orvion Web потеряет чтение и возможность передавать черновики. Открытые заказы
              продолжат работу.
            </p>,
            <>
              {cancel}
              <Button kind="danger" onClick={() => run('link', false)}>
                Отозвать доступ
              </Button>
            </>,
          )
        : modal(
            'Подключить Orvion Web',
            <>
              <Notice title="Код связи для демо">
                Введите учебный код 4913. Не используйте настоящие коды.
              </Notice>
              <label className="field">
                Учебный код
                <input
                  inputMode="numeric"
                  maxLength={4}
                  autoComplete="off"
                  placeholder="4 цифры"
                  value={code}
                  onChange={(e) => setCode(e.target.value)}
                />
              </label>
              {code.length === 4 && code !== '4913' && (
                <p role="alert" className="error-text">
                  Код не совпадает.
                </p>
              )}
              <p>
                Панель получит право читать данные заказов и передавать черновики. Доступа к ключам нет.
              </p>
            </>,
            <>
              {cancel}
              <Button kind="primary" disabled={code !== '4913'} onClick={() => run('link', true)}>
                Подключить
              </Button>
            </>,
          )
    case 'version':
      return modal(
        'Обновление в демо',
        <>
          <Pairs
            items={[
              ['Источники', '2 из 2 совпали'],
              ['Проверка сборки', 'Пройдена'],
              ['Версия программы', '1 → 2'],
            ]}
          />
          <Notice>
            Обновление меняет только номер версии в примере. Клиент не скачивает и не устанавливает файлы.
          </Notice>
        </>,
        <>
          {cancel}
          <Button kind="primary" onClick={() => run('newVersion')}>
            Обновить в демо
          </Button>
        </>,
      )
    case 'stake':
      return modal(
        'Условия залога',
        <>
          <Pairs
            items={[
              ['Узел', node.name],
              ['Залог в демо', amount(node.pledge * 1000000)],
              ['Комитет', node.assigned ? '3 · Эпоха 41' : 'Нет назначения'],
            ]}
          />
          <p>
            В кошельке Nova Studio показан залог Sentinel. Дополнительные тестовые назначения не списывают
            ORV. После обрыва связи нужно сверить журнал голосов.
          </p>
        </>,
        done,
      )
    case 'income':
      return modal(
        'Начисления узла',
        <>
          <Pairs
            items={[
              ['Узел', node.name],
              ['Период', periods.find((p) => p.hours === hours).name],
              [
                'Источник',
                node.role === 'validator' ? 'Выпуск' : node.role === 'hosting' ? 'Аренда' : 'Заказы',
              ],
              ['Начислено', amount(cash.byNode[node.id])],
            ]}
          />
          <p className="hint">Здесь учтены только подтверждённые начисления.</p>
        </>,
        <Button href="#/earnings" onClick={close}>
          Все начисления
        </Button>,
      )
    case 'explain':
      return modal(
        'Как считаются начисления',
        <>
          <p>
            График показывает подтверждённые начисления узлов за выбранный период. Процент сравнивает
            доход с предыдущим периодом той же длины.
          </p>
          <p>
            На странице «Начисления» можно выбрать отдельный узел. В обзоре всегда показана сумма по всем
            узлам.
          </p>
          <p className="hint">График не показывает прогноз или общий остаток кошелька.</p>
        </>,
        <Button href="#/earnings" onClick={close}>
          Все начисления
        </Button>,
      )
    default:
      return null
  }
}
