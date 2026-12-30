import { useState } from 'react'
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  CaretRightIcon,
  CheckCircleIcon,
  DatabaseIcon,
  DownloadSimpleIcon,
  HardDrivesIcon,
  ArrowCounterClockwiseIcon,
  PackageIcon,
  PauseIcon,
  PlayIcon,
  PlusIcon,
  PulseIcon,
  TerminalWindowIcon,
  WalletIcon,
  StackIcon,
  GlobeIcon,
  GitBranchIcon,
  SlidersHorizontalIcon,
} from '@phosphor-icons/react'
import {
  useSession,
  Badge,
  Btn,
  Notice,
  Modal,
  Pairs,
  Trend,
  Search,
  Select,
  Empty,
  Disclosure,
  Stepper,
  PublicFields,
  routeCloud,
} from './ui.jsx'
import {
  UNIT,
  cloudState,
  intervals,
  pricing,
  cloudPlan,
  orv,
  parseMoney,
  money,
  durationText,
} from './model.js'

const imageVersion = (v) => 'api:1.' + v + '.0'
const enabled = (value) => (value ? 'Включена' : 'Выключена')
const alive = (c) => c.db && c.ready > 0 && !c.stopped
const planPath = '#/cloud/plan'

function TopUp({ close }) {
  const { cloud, balance, setBalance, updateCloud, review, connected, notify } = useSession()
  const [value, setValue] = useState('10')
  const amount = parseMoney(value)
  const valid = amount > 0 && amount <= balance
  const projected = { ...cloud, balance: cloud.balance + (amount || 0) }
  const submit = () => {
    if (!connected || !valid) return
    close()
    review({
      title: 'Пополнить резерв',
      items: [
        ['Получатель', 'shop.orvion · резерв'],
        ['Сумма', orv(amount)],
        ['Комиссия в демо', '0 ORV'],
        ['В резерве после операции', orv(projected.balance)],
        ['В кошельке останется', orv(balance - amount)],
      ],
      accept: () => {
        setBalance((b) => b - amount)
        updateCloud((c) => ({ ...c, balance: c.balance + amount }))
        notify('Резерв shop пополнен на ' + orv(amount))
      },
    })
  }
  return (
    <Modal
      close={close}
      title="Пополнить резерв"
      eyebrow="Cloud · shop"
      footer={
        <>
          <Btn onClick={close}>Отмена</Btn>
          <Btn kind="primary" icon={WalletIcon} disabled={!valid || !connected} onClick={submit}>
            Проверить в кошельке
          </Btn>
        </>
      }
    >
      <label>
        Сумма, ORV
        <input
          value={value}
          inputMode="decimal"
          maxLength={12}
          onChange={(e) => setValue(e.target.value)}
          aria-invalid={!valid || undefined}
        />
        {!valid && <span className="error-text">Укажите сумму больше нуля в пределах доступного остатка.</span>}
      </label>
      <Pairs
        items={[
          ['Доступно в кошельке', orv(balance)],
          ['Сейчас в резерве', orv(cloud.balance)],
          ['После пополнения', valid ? orv(projected.balance) : '—'],
          ['Хватит на', valid ? durationText(intervals(projected)) : '—'],
        ]}
      />
      <p className="note">Пополнение не меняет предел расходов за период.</p>
    </Modal>
  )
}

function Budget({ topUp }) {
  const { cloud: c, connected } = useSession()
  const price = pricing(c)
  return (
    <section className="panel pad budget">
      <div className="row-between">
        <h2>Резерв</h2>
        <Btn icon={PlusIcon} disabled={!connected} onClick={topUp} className="small">
          Пополнить
        </Btn>
      </div>
      <div className="reserve-value">
        <b>{money(c.balance)}</b> ORV
      </div>
      <p>{c.stopped ? 'Идёт срок выдачи данных' : 'Хватит на ' + durationText(intervals(c))}</p>
      <Pairs
        items={[
          ['Свободно', orv(c.balance - price.hold)],
          ['Запас на хранение', orv(price.hold)],
          ['За интервал до', c.stopped ? '—' : orv(price.rate)],
        ]}
      />
      <div className="meter">
        <div className="row-between">
          <b>Расходы за период</b>
          <span>{Math.round((100 * c.used) / c.budget)}%</span>
        </div>
        <progress value={c.used} max={c.budget} aria-label="Расходы за период" />
        <span className="note">
          {money(c.used)} из {orv(c.budget)}
        </span>
      </div>
    </section>
  )
}

function Services({ c, logs, data }) {
  const [expanded, setExpanded] = useState('')
  const parts = [
    {
      key: 'api',
      name: 'API',
      Icon: PackageIcon,
      description: imageVersion(c.version),
      ready: c.ready,
      total: c.replicas,
      label: '500 мCPU · 512 МиБ',
      cost: c.replicas * 30_000,
    },
    {
      key: 'db',
      name: 'База данных',
      Icon: DatabaseIcon,
      description: 'PostgreSQL 16',
      ready: c.db ? 1 : 0,
      total: 1,
      label: '1000 мCPU · 2 ГиБ',
      cost: 40_000,
    },
  ]
  return (
    <div className="stack-gap">
      <section className="panel service-panel">
        <div className="row-between">
          <h2>Сервисы</h2>
          <span className="note">Реплики и готовность</span>
        </div>
        {parts.map(({ key, Icon, name, description, ready, total, label, cost }) => {
          const actual = c.stopped ? 0 : ready
          const open = expanded === key
          const title = c.stopped
            ? 'Остановлен'
            : c.deployed && key === 'api'
              ? 'Запуск'
              : actual === total
                ? 'Готов'
                : 'Нет связи'
          return (
            <div key={key} className="service">
              <div className="service-line">
                <button type="button" aria-expanded={open} onClick={() => setExpanded(open ? '' : key)}>
                  <span className={'service-symbol ' + key}>
                    <Icon size={23} weight="duotone" />
                  </span>
                  <span>
                    <b>{name}</b>
                    <small className="mono">{description}</small>
                  </span>
                </button>
                <div className="replicas">
                  <div className="replica-strips" aria-hidden="true">
                    {Array.from({ length: total }, (_, i) => (
                      <span
                        key={i}
                        className={i < actual ? 'up' : c.stopped ? 'off' : key === 'db' ? 'err' : 'down'}
                      />
                    ))}
                  </div>
                  <small>
                    {c.stopped
                      ? 'Остановлен'
                      : actual + ' из ' + total + (actual === 1 ? ' готова' : ' готовы')}
                  </small>
                </div>
                <Btn
                  kind="ghost"
                  icon={TerminalWindowIcon}
                  onClick={() => logs(key)}
                  aria-label={'Журнал · ' + name}
                >
                  Журнал
                </Btn>
              </div>
              <button className="link reveal" onClick={() => setExpanded(open ? '' : key)} aria-expanded={open}>
                {open ? 'Скрыть реплики' : 'Показать реплики'}
                <CaretRightIcon size={13} />
              </button>
              {open && (
                <div className="replica-details">
                  <div>
                    {label} · до {orv(cost)} за интервал
                  </div>
                  {!c.stopped &&
                    Array.from({ length: total }, (_, i) => (
                      <button type="button" key={i} onClick={() => logs(key, key + '-' + (i + 1))}>
                        <span className="mono">
                          {key}-{i + 1}
                        </span>
                        <span>
                          {i < actual
                            ? 'Площадка ' + (i + 1)
                            : key === 'db'
                              ? 'Недоступна'
                              : c.deployed
                                ? 'Запуск'
                                : 'Нет площадки'}
                        </span>
                        <Badge color={i < actual ? 'green' : 'orange'}>
                          {i < actual ? 'Готова' : key === 'db' ? title : 'Ожидает'}
                        </Badge>
                        <CaretRightIcon />
                      </button>
                    ))}
                </div>
              )}
            </div>
          )
        })}
      </section>
      <section className="panel pad volume-row">
        <div className="service-symbol disk">
          <HardDrivesIcon size={23} weight="duotone" />
        </div>
        <div>
          <b>Том data</b>
          <small>
            {c.volume} ГиБ · 3 копии · {c.stopped ? 'только чтение' : c.db ? 'запись доступна' : 'нет записи'}
          </small>
        </div>
        <Btn onClick={data}>Данные</Btn>
      </section>
    </div>
  )
}

function Charts({ c }) {
  const [span, setSpan] = useState('24')
  const ticks =
    span === '24'
      ? [
          '13:00',
          '15:00',
          '17:00',
          '19:00',
          '21:00',
          '23:00',
          '01:00',
          '03:00',
          '05:00',
          '07:00',
          '09:00',
          '11:00',
          '12:40',
        ]
      : [
          '11:40',
          '11:45',
          '11:50',
          '11:55',
          '12:00',
          '12:05',
          '12:10',
          '12:15',
          '12:20',
          '12:25',
          '12:30',
          '12:35',
          '12:40',
        ]
  const data = [
    [
      'Загрузка CPU',
      'blue',
      '%',
      [18, 12, 14, 21, 19, 25, 22, 26, 42, 28, 36, 32, 41],
      [42, 36, 50, 46, 49, 46, 32, 33, 46, 39, 44, 43, 41],
    ],
    [
      'Память',
      'purple',
      '%',
      [32, 38, 40, 42, 39, 48, 52, 50, 60, 57, 54, 63, 61],
      [48, 49, 50, 51, 56, 61, 59, 53, 58, 60, 62, 62, 61],
    ],
    [
      'Место на диске',
      'green',
      ' ГиБ',
      [5, 5, 6, 6, 6, 6, 6, 7, 7, 7, 8, 8, 8],
      [7, 7, 7, 7, 7, 7, 7, 8, 8, 8, 8, 8, 8],
    ],
    [
      'Перезапуски',
      'orange',
      '',
      [0, 0, 0, 1, 0, 0, 0, 0, 1, 2, 0, 0, 0],
      [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ],
  ]
  return (
    <div className="stack-gap">
      <div className="row-between">
        <h2>Метрики shop</h2>
        <Select label="Период" value={span} onChange={(e) => setSpan(e.target.value)}>
          <option value="24">За сутки</option>
          <option value="1">За час</option>
        </Select>
      </div>
      <div className="two-cols charts">
        {data.map(([name, tone, suffix, day, hour]) => {
          const series = [...(span === '24' ? day : hour)]
          if (c.stopped && name !== 'Место на диске') series[12] = 0
          if (!c.db && !c.stopped) {
            if (name === 'Загрузка CPU') series[12] = 92
            if (name === 'Перезапуски') series[12] = 3
          }
          return (
            <section key={name} className="panel pad">
              <div className="row-between">
                <h3>{name}</h3>
                <b>
                  {series.at(-1)}
                  {suffix}
                </b>
              </div>
              <Trend
                type={name === 'Перезапуски' ? 'bar' : 'line'}
                tone={tone}
                large
                ticks={ticks}
                label={name}
                data={series}
                suffix={suffix}
              />
            </section>
          )
        })}
      </div>
    </div>
  )
}

function Logs({ c, service, setService }) {
  const [query, setQuery] = useState('')
  const [level, setLevel] = useState('')
  const [period, setPeriod] = useState('24')
  const rows = [
    ['12:40', 'INFO', 'cloud', 'Журнал подтвердил ревизию ' + c.rev],
    c.stopped && ['12:40', 'WARN', 'db-1', 'Приложение остановлено. Открыт доступ к данным.'],
    !c.stopped && [
      '12:39',
      c.db ? 'INFO' : 'ERROR',
      'db-1',
      c.db ? 'Запись подтверждена · 18 432' : 'Нет ответа от PostgreSQL',
    ],
    !c.stopped &&
      c.check && [
        '12:39',
        alive(c) ? 'INFO' : 'ERROR',
        'api-1',
        alive(c) ? 'GET /health → 200 OK' : 'GET /health → 503 · нет связи с базой',
      ],
    ...Array.from({ length: c.replicas }, (_, i) => [
      '12:38',
      c.stopped || i < c.ready ? 'INFO' : 'WARN',
      'api-' + (i + 1),
      c.stopped
        ? 'Сервис остановлен'
        : i < c.ready
          ? 'Проверка готовности прошла'
          : c.deployed
            ? 'Запуск контейнера'
            : 'Нет подходящей площадки. Ждём назначения.',
    ]),
    ['12:26', 'INFO', 'db-1', 'Готова копия тома data'],
    ['11:42', 'INFO', 'api-2', 'Установлено соединение с базой'],
    ['09:27', 'WARN', 'api-1', 'Повтор запроса · превышен срок ответа'],
    ['09:26', 'ERROR', 'db-1', 'Краткий сбой подключения. Повтор через 3 с.'],
    ['08:12', 'INFO', 'cloud', 'Обновлён список провайдеров'],
  ]
    .filter(Boolean)
    .filter(
      ([time, type, component, msg]) =>
        (period === '24' || time >= '11:40') &&
        (!service || component === service || component.startsWith(service + '-')) &&
        (!level || type === level) &&
        (component + ' ' + msg).toLowerCase().includes(query.trim().toLowerCase()),
    )
  return (
    <div className="stack-gap">
      <div className="log-filter">
        <Search className="flex-1" value={query} onChange={setQuery} placeholder="Поиск по журналу" />
        <Select label="Сервис или реплика" value={service} onChange={(e) => setService(e.target.value)}>
          <option value="">Все сервисы</option>
          <option value="api">API</option>
          <option value="db">База данных</option>
          {[...Array.from({ length: c.replicas }, (_, i) => 'api-' + (i + 1)), 'db-1', 'cloud'].map((x) => (
            <option key={x}>{x}</option>
          ))}
        </Select>
        <Select label="Уровень" value={level} onChange={(e) => setLevel(e.target.value)}>
          <option value="">Все уровни</option>
          <option>INFO</option>
          <option>WARN</option>
          <option>ERROR</option>
        </Select>
        <Select label="Период" value={period} onChange={(e) => setPeriod(e.target.value)}>
          <option value="24">За сутки</option>
          <option value="1">За час</option>
        </Select>
      </div>
      {rows.length ? (
        <div className="logs" aria-label="Журнал приложения">
          {rows.map(([t, l, s, m], i) => (
            <div key={i}>
              <time>{t}</time>
              <b className={l}>{l}</b>
              <span>{s}</span>
              <span>{m}</span>
            </div>
          ))}
        </div>
      ) : (
        <Empty
          icon={TerminalWindowIcon}
          title="Подходящих записей нет"
          action={
            <Btn
              onClick={() => {
                setQuery('')
                setLevel('')
                setService('')
                setPeriod('24')
              }}
            >
              Сбросить фильтры
            </Btn>
          }
        />
      )}
    </div>
  )
}

function Volume({ download, stop }) {
  const { cloud: c, connected } = useSession()
  return (
    <div className="two-cols">
      <section className="panel pad">
        <h2>Том data</h2>
        <Pairs
          items={[
            ['Размер', c.volume + ' ГиБ'],
            ['Хранение', '3 копии'],
            ['Последняя запись', '18 432'],
            ['Поколение', '7'],
            ['Состояние', c.stopped ? 'Только чтение' : c.db ? 'Запись доступна' : 'Ожидает базу'],
          ]}
        />
        <Btn icon={DownloadSimpleIcon} onClick={download} disabled={!connected}>
          Скачать данные
        </Btn>
        {c.backedUp && (
          <p className="success">
            <CheckCircleIcon />
            Демо-копия до записи 18 432 сверена
          </p>
        )}
      </section>
      <section className="panel pad">
        <h2>{c.stopped ? 'Срок выдачи' : 'Остановка приложения'}</h2>
        {c.stopped ? (
          <p>
            До удаления осталось 168 интервалов. В демо часы остановлены, чтобы можно было проверить выдачу.
          </p>
        ) : (
          <p>
            При остановке приложение перестанет отвечать. Вы сможете получить данные тома ещё 168 интервалов.
          </p>
        )}
        <p className="note">
          На хранение зарезервировано {orv(pricing(c).hold)}. Пополнение не продлит срок выдачи после остановки.
        </p>
        {c.stopped ? (
          <Btn icon={PlayIcon} href={planPath}>
            План запуска
          </Btn>
        ) : (
          <Btn className="red-text" icon={PauseIcon} onClick={stop} disabled={!connected || c.deployed}>
            Остановить приложение
          </Btn>
        )}
      </section>
    </div>
  )
}

export function Cloud() {
  const { cloud: c, updateCloud, review, connected, notify, route } = useSession()
  const key = route.params.get('tab')
  const tab = ['metrics', 'logs', 'data'].includes(key) ? key : 'services'
  const setTab = (id, filter = '') => {
    const service = filter ? '&service=' + encodeURIComponent(filter) : ''
    location.hash = id === 'services' ? routeCloud : routeCloud + '?tab=' + id + service
  }
  const requested = route.params.get('service')
  const allowed = [
    'api',
    'db',
    'db-1',
    'cloud',
    ...Array.from({ length: c.replicas }, (_, i) => 'api-' + (i + 1)),
  ]
  const service = allowed.includes(requested) ? requested : ''
  const setService = (value) => setTab('logs', value)
  const [modal, setModal] = useState('')
  const logs = (service, replica) => setService(replica || service || '')
  const stop = () =>
    review({
      title: 'Остановить shop',
      items: [
        ['Приложение', 'shop.orvion'],
        ['Том', 'data · ' + c.volume + ' ГиБ'],
        ['Удаление', 'Через 168 интервалов'],
        ['Последняя запись', '18 432'],
        ['Запас на хранение', orv(pricing(c).hold)],
        ['Списание сейчас', '0 ORV'],
      ],
      warning: 'Сервисы остановятся. По истечении срока выдачи хранилища удалят том.',
      accept: () => {
        updateCloud({ ...c, stopped: true, ready: 0, rev: c.rev + 1 })
        notify('Приложение остановлено. Начался срок выдачи данных.')
      },
    })
  const status = c.stopped ? 'Остановлено' : !c.check ? 'Неизвестна' : !alive(c) ? 'Недоступно' : '99,2 %'
  const trouble = !c.stopped && (!c.db || c.ready < c.replicas || !c.check)
  return (
    <>
      <div className="page-head cloud-head">
        <div className="heading">
          <div className="title-line">
            <h1>shop</h1>
            <Badge value={cloudState(c)} />
          </div>
          <p>
            <GlobeIcon size={16} />
            shop.orvion <span>·</span> <GitBranchIcon size={16} /> Ревизия {c.rev}
          </p>
        </div>
        <Btn kind="primary" icon={SlidersHorizontalIcon} href={planPath}>
          План изменений
        </Btn>
      </div>
      {trouble && (
        <Notice
          tone={!c.db ? 'red' : c.deployed ? 'blue' : 'orange'}
          title={
            !c.db
              ? 'База данных не отвечает'
              : c.deployed
                ? 'Ревизия принята. Запускаем реплики'
                : c.ready < c.replicas
                  ? 'Для API не хватает площадок'
                  : 'Внешняя проверка отключена'
          }
          action={<Btn onClick={() => logs(!c.db ? 'db' : 'api')}>Открыть журнал</Btn>}
        >
          {!c.db
            ? 'Запросы к shop завершаются ошибкой. Работающие реплики API зависят от одной базы.'
            : c.deployed
              ? 'Приём ревизии ещё не подтверждает готовность всех сервисов.'
              : c.ready < c.replicas
                ? 'Готовы ' + c.ready + ' из ' + c.replicas + ' реплик. Планировщик ищет свободную площадку.'
                : 'Без внешнего запроса доступность приложения неизвестна.'}
        </Notice>
      )}
      <div className="cloud-summary panel">
        <div>
          <span>
            <StackIcon />
            Реплики API
          </span>
          <b>
            {c.ready} из {c.replicas}
          </b>
          <small>
            {c.stopped
              ? 'Остановлены'
              : c.ready < c.replicas
                ? 'В ожидании · ' + (c.replicas - c.ready)
                : 'Все готовы'}
          </small>
        </div>
        <div>
          <span>
            <PulseIcon />
            Доступность
          </span>
          <b>{status}</b>
          <small>
            {c.stopped ? 'Нет запросов' : c.check ? 'За сутки · 2 внешние точки' : 'Нет внешних проверок'}
          </small>
        </div>
        <div>
          <span>
            <DatabaseIcon />
            Класс приложения
          </span>
          <b>Economy</b>
          <small>Одна база данных</small>
        </div>
      </div>
      <nav className="tabs sub-tabs" aria-label="Разделы Cloud">
        {[
          ['services', 'Сервисы'],
          ['metrics', 'Графики'],
          ['logs', 'Журнал'],
          ['data', 'Данные'],
        ].map(([id, label]) => (
          <button key={id} type="button" aria-pressed={tab === id} onClick={() => setTab(id)}>
            {label}
          </button>
        ))}
      </nav>
      {tab === 'services' && (
        <div className="editor-columns">
          <Services c={c} logs={logs} data={() => setTab('data')} />
          <Budget topUp={() => setModal('fund')} />
        </div>
      )}
      {tab === 'metrics' && <Charts c={c} />}
      {tab === 'logs' && <Logs c={c} service={service} setService={setService} />}
      {tab === 'data' && <Volume stop={stop} download={() => setModal('backup')} />}
      {modal === 'fund' && <TopUp close={() => setModal('')} />}
      {modal === 'backup' && (
        <Modal
          title="Скачать данные тома"
          eyebrow="Orvion Client · Демо"
          close={() => setModal('')}
          footer={
            <>
              <Btn onClick={() => setModal('')}>Отмена</Btn>
              <Btn
                kind="primary"
                disabled={!connected}
                onClick={() => {
                  updateCloud((current) => ({ ...current, backedUp: true }))
                  setModal('')
                  notify('Копия до записи 18 432 сверена в демо')
                }}
              >
                Скачать в демо
              </Btn>
            </>
          }
        >
          <p>Клиент имитирует скачивание тома data до записи 18 432. Файлы на диске не изменятся.</p>
        </Modal>
      )}
    </>
  )
}

function Diff({ name, oldValue, newValue, children }) {
  return (
    <div className="diff-row">
      <span>{name}</span>
      <div>{oldValue}</div>
      <div className={oldValue !== newValue ? 'changed' : ''}>{children || newValue}</div>
    </div>
  )
}

export function Plan() {
  const { cloud: c, plan: d, setPlan, updateCloud, connected, review, go, notify } = useSession()
  const next = pricing(d),
    before = pricing(c)
  const budget = parseMoney(d.budget)
  const newVersion = c.version + (d.update ? 1 : 0)
  const differences = [
    c.stopped,
    d.update,
    d.volume !== c.volume,
    d.replicas !== c.replicas,
    d.check !== c.check,
    budget !== c.budget,
  ].filter(Boolean).length
  const patch = (values) => {
    setPlan((p) => ({ ...p, ...values }))
    setConsent(false)
  }
  const [topUp, setTopUp] = useState(false)
  const [consent, setConsent] = useState(false)
  const lowBalance = next.minimum > c.balance
  const lowLimit = budget === null || budget < c.used + next.minimum
  const projected = budget > 0 ? intervals({ ...c, ...d, budget }) : 0
  const disabled = !connected || lowBalance || lowLimit || !differences || c.deployed || !consent
  const submit = () => {
    if (disabled) return
    const fresh = {
      ...c,
      volume: d.volume,
      replicas: d.replicas,
      check: d.check,
      version: newVersion,
      budget,
      rev: c.rev + 1,
      ready: c.stopped ? 0 : Math.min(c.ready, d.replicas),
      stopped: false,
      deployed: true,
    }
    review({
      title: c.stopped ? 'Запустить shop' : 'Применить план shop',
      items: [
        ['Приложение', 'shop.orvion'],
        ['Ревизия', c.rev + ' → ' + fresh.rev],
        ['Образ', imageVersion(newVersion)],
        ['Реплики API', d.replicas],
        ['Том data', d.volume + ' ГиБ'],
        ['Внешняя проверка', enabled(d.check)],
        ['За интервал до', orv(next.rate)],
        ['Предел периода', orv(budget)],
        ['Прогноз с хранением', orv(next.forecast)],
        ['Списание при просмотре', '0 ORV'],
      ],
      warning:
        'Расходы пойдут из резерва приложения. База остаётся одна.' +
        (d.volume > c.volume ? ' Уменьшить том после увеличения нельзя.' : ''),
      accept: () => {
        updateCloud(fresh)
        setPlan({ ...cloudPlan(fresh), update: false })
        go(routeCloud)
        notify('Ревизия ' + fresh.rev + ' принята. Проверяем готовность сервисов.')
      },
    })
  }
  const chooseLimit = () =>
    patch({ budget: String(Math.ceil(Math.max(next.forecast, c.used + next.minimum) / UNIT)) })
  return (
    <>
      <a className="back" href={routeCloud}>
        <ArrowLeftIcon />К приложению shop
      </a>
      <div className="page-head compact">
        <div className="heading">
          <h1>План изменений</h1>
          <p>
            shop · Ревизия {c.rev}
            <ArrowRightIcon size={15} />
            {c.rev + 1} · Изменений {differences}
          </p>
        </div>
        <Btn
          icon={ArrowCounterClockwiseIcon}
          onClick={() => {
            setPlan({ ...cloudPlan(c), update: false })
            setConsent(false)
          }}
        >
          Сбросить изменения
        </Btn>
      </div>
      <div className="editor-columns">
        <div className="stack-gap">
          <section className="panel diff-table">
            <div className="diff-heading">
              <h2>Конфигурация</h2>
              <Badge icon={CheckCircleIcon} color="green">
                Просмотр · 0 ORV
              </Badge>
            </div>
            <div className="diff-row diff-titles">
              <span>Параметр</span>
              <div>Было</div>
              <div>Станет</div>
            </div>
            {c.stopped && <Diff name="Приложение" oldValue="Остановлено" newValue="Запуск" />}
            <Diff name="Образ API" oldValue={imageVersion(c.version)} newValue={imageVersion(newVersion)}>
              <Select
                label="Образ API"
                value={d.update ? 'next' : 'same'}
                onChange={(e) => patch({ update: e.target.value === 'next' })}
              >
                <option value="same">{imageVersion(c.version)}</option>
                <option value="next">{imageVersion(c.version + 1)}</option>
              </Select>
            </Diff>
            <Diff name="Реплики API" oldValue={c.replicas} newValue={d.replicas}>
              <Stepper
                label="Реплики API"
                min={3}
                max={8}
                value={d.replicas}
                onChange={(replicas) => patch({ replicas })}
              />
            </Diff>
            <Diff name="Том data" oldValue={c.volume + ' ГиБ'} newValue={d.volume + ' ГиБ'}>
              <Stepper
                label="Размер тома"
                suffix="ГиБ"
                min={c.volume}
                max={100}
                step={5}
                value={d.volume}
                onChange={(volume) => patch({ volume })}
              />
            </Diff>
            <Diff name="Внешняя проверка" oldValue={enabled(c.check)} newValue={enabled(d.check)}>
              <Select
                label="Внешняя проверка"
                value={d.check ? 'on' : 'off'}
                onChange={(e) => patch({ check: e.target.value === 'on' })}
              >
                <option value="on">Включена</option>
                <option value="off">Выключена</option>
              </Select>
            </Diff>
            <Diff
              name="Лимит за период, ORV"
              oldValue={money(c.budget)}
              newValue={budget ? money(budget) : '—'}
            >
              <input
                aria-label="Лимит за период, ORV"
                aria-invalid={lowLimit || undefined}
                inputMode="decimal"
                maxLength={12}
                value={d.budget}
                onChange={(e) => patch({ budget: e.target.value })}
              />
            </Diff>
            <Diff name="Цена за интервал" oldValue={orv(before.rate)} newValue={orv(next.rate)} />
            <Diff name="Класс приложения" oldValue="Economy" newValue="Economy" />
          </section>
          <Notice tone="orange" title="Одна база данных">
            Если база откажет, все реплики API перестанут обслуживать запросы. Проверьте копию тома до
            обновления.
            {d.volume > c.volume ? ' После увеличения размер тома нельзя уменьшить.' : ''}
            {!d.check ? ' После отключения проверки доступность будет неизвестна.' : ''}
          </Notice>
          <section className="panel pad disclosures">
            <PublicFields cloud />
            <Disclosure title="Что произойдёт с данными">
              <p>
                Существующий том data останется у PostgreSQL. Последняя подтверждённая запись — 18 432. Этот
                план не заменяет базу и не меняет формат данных.
              </p>
              <p>Откат образа API сам по себе не восстановит старые данные.</p>
            </Disclosure>
          </section>
        </div>
        <aside className="panel pad quote plan-quote">
          <h2>Прогноз на 720 интервалов</h2>
          <Pairs
            items={[
              ['API · ' + d.replicas + ' × 0,03', orv(next.api * 720)],
              ['База данных', orv(next.db * 720)],
              ['Том · 3 копии', orv(next.copies * 720)],
              ['Запас на выдачу', orv(next.hold)],
            ]}
          />
          <div className="total-quote">
            <b>Итого</b>
            <strong aria-live="polite">{orv(next.forecast)}</strong>
          </div>
          <p className="note">
            Прогноз на полный период без комиссий. За просмотр плана средства не списываются.
          </p>
          <Pairs
            items={[
              ['Минимальный резерв', orv(next.minimum)],
              ['В резерве', orv(c.balance)],
              ['Хватит на', durationText(projected)],
            ]}
          />
          {lowBalance && (
            <Notice tone="red" title={'В резерве не хватает ' + orv(next.minimum - c.balance)}>
              <button className="link" type="button" onClick={() => setTopUp(true)}>
                Пополнить резерв
              </button>
            </Notice>
          )}
          {(lowLimit || next.forecast > budget) && (
            <Notice
              tone={lowLimit ? 'red' : 'orange'}
              title={lowLimit ? 'Недостаточный лимит' : 'Прогноз превышает лимит'}
            >
              {lowLimit
                ? 'Укажите минимум ' + orv(c.used + next.minimum) + '. '
                : 'Работа может остановиться до конца периода. '}
              <button type="button" className="link" onClick={chooseLimit}>
                Подставить лимит
              </button>
            </Notice>
          )}
          {differences === 0 && <Notice>Изменений нет. Выберите образ или измените параметры.</Notice>}
          <label className="check">
            <input type="checkbox" checked={consent} onChange={(e) => setConsent(e.target.checked)} />
            <span>Я проверил план и условия хранения данных.</span>
          </label>
          <Btn kind="primary" className="full" disabled={disabled} icon={WalletIcon} onClick={submit}>
            Проверить в кошельке
          </Btn>
          <Btn kind="ghost" href={routeCloud}>
            К приложению
          </Btn>
        </aside>
      </div>
      {topUp && <TopUp close={() => setTopUp(false)} />}
    </>
  )
}
