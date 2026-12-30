import { useState, useEffect } from 'react'
import {
  ArrowUpRightIcon,
  ArrowDownLeftIcon,
  ArrowRightIcon,
  CaretRightIcon,
  LockKeyIcon,
  CoinsIcon,
  CubeIcon,
  CloudIcon,
  ShieldCheckIcon,
  ShieldWarningIcon,
  EyeIcon,
  EyeSlashIcon,
  WalletIcon,
  ClockCounterClockwiseIcon,
  LockIcon,
  ArrowCounterClockwiseIcon,
} from '@phosphor-icons/react'
import {
  Button,
  Tool,
  Dialog,
  Empty,
  PageTitle,
  Panel,
  Pairs,
  Search,
  Select,
  Notice,
  Badge,
  More,
  usePage,
  useUI,
} from '../../orvion-operator/src/ui.jsx'
import { clock, stamp, orv, integer } from '../../orvion-operator/src/model.js'
import { amount, balance, statuses, active, addressOf, afterCopy } from './model.js'
import { Orbit } from './Orbit.jsx'
import { Send, Receive, Details, Copy } from './Transfer.jsx'

const types = {
  earn: ['Начисление', CoinsIcon, 'green'],
  send: ['Перевод', ArrowUpRightIcon, 'blue'],
  receive: ['Получение', ArrowDownLeftIcon, 'teal'],
  order: ['Заказ', CubeIcon, 'purple'],
  cloud: ['Cloud', CloudIcon, 'purple'],
}
export function Amount({ value, unit = true }) {
  const { hidden } = useUI()
  return (
    <>
      {hidden ? '••••••' : orv(value)}
      {unit && (
        <>
          {' '}
          <span className="currency">ORV</span>
        </>
      )}
    </>
  )
}
function Access() {
  const { state, open, run } = useUI()
  const w = state.w
  if (!w)
    return (
      <div className="wallet-access">
        <WalletIcon weight="duotone" size={33} />
        <h2>Ваш первый кошелёк</h2>
        <p>Для начислений за работу узла можно начать с 0 ORV.</p>
        <div className="actions">
          <Button kind="primary" onClick={() => run('create')}>
            Создать кошелёк
          </Button>
          <Button onClick={() => open('restore')}>Восстановить</Button>
        </div>
      </div>
    )
  if (w.locked)
    return (
      <div className="wallet-access">
        <LockKeyIcon size={32} weight="duotone" />
        <h2>Кошелёк заблокирован</h2>
        <p>Баланс и история скрыты. Узлы продолжают работу.</p>
        <Button kind="primary" onClick={() => open('unlock')}>
          Разблокировать
        </Button>
      </div>
    )
  if (w.restoring)
    return (
      <div className="wallet-access">
        <ClockCounterClockwiseIcon size={29} weight="duotone" />
        <h2>Баланс ещё не сверен</h2>
        <p>Переводы недоступны до сверки с демо-сетью.</p>
        <Button kind="primary" onClick={() => open('restore')}>
          Продолжить восстановление
        </Button>
      </div>
    )
  return null
}
export const canView = (w) => w && !w.locked && !w.restoring
export function WalletHero() {
  const { state, open, hidden, setHidden, route } = useUI()
  const w = state.w,
    home = route.page === 'overview'
  if (!canView(w))
    return (
      <section className="panel hero empty-wallet">
        <Access />
      </section>
    )
  const { reserved } = balance(w),
    busy = w.list.find((x) => x.type === 'send' && active(x))
  const action = () => {
    if (!w.backup) open('backup')
    else if (busy) open('tx', busy)
    else if (state.net !== 'online') open('net')
    else open('send')
  }
  return (
    <section className="panel hero">
      <Orbit />
      <div className="hero-copy">
        <div className="hero-caption">
          {home ? (
            <a href="#/wallet">
              Доступно в кошельке <CaretRightIcon size={14} />
            </a>
          ) : (
            <span>Доступно для перевода</span>
          )}
          <Tool
            label={hidden ? 'Показать суммы' : 'Скрыть суммы'}
            size={18}
            icon={hidden ? EyeSlashIcon : EyeIcon}
            onClick={() => setHidden(!hidden)}
          />
        </div>
        <div className={'big-balance' + (orv(w.free).length > 9 ? ' long-amount' : '')}>
          <Amount value={w.free} />
        </div>
        <button className="hero-reserve" onClick={() => open('reserves')}>
          В резерве{' '}
          <b>
            <Amount value={reserved} />
          </b>
          <CaretRightIcon size={13} />
        </button>
        <div className="hero-buttons">
          <Button
            icon={busy ? ClockCounterClockwiseIcon : ArrowUpRightIcon}
            kind="primary"
            onClick={action}
          >
            {busy ? 'Статус перевода' : 'Отправить'}
          </Button>
          <Button icon={ArrowDownLeftIcon} onClick={() => open('receive')}>
            Получить
          </Button>
        </div>
      </div>
    </section>
  )
}
export function TransactionRows({ list, extended = false }) {
  const { open } = useUI()
  if (!list.length)
    return (
      <Empty
        title="Операций нет"
        body="Здесь появятся переводы, резервы и выплаты узлам."
        icon={ClockCounterClockwiseIcon}
      />
    )
  return (
    <div className={'tx-rows' + (extended ? ' full' : '')}>
      {list.map((x) => {
        const [caption, Icon, color] = types[x.type],
          plus = ['earn', 'receive'].includes(x.type)
        const pending = active(x)
        const value = x.state === 'rejected' ? x.base : x.value + (x.fee || 0)
        const [status, hue] = statuses[x.state]
        return (
          <button key={x.id} className="tx-row" onClick={() => open('tx', x)}>
            <span className={'square-icon ' + color}>
              <Icon size={21} weight="duotone" />
            </span>
            <span className="row-caption">
              <b>{x.title}</b>
              <small>
                {extended
                  ? x.subtitle
                  : (pending || x.state === 'rejected' ? status : x.subtitle) +
                    ' · ' +
                    (x.at >= -872 ? clock(x.at) : stamp(x.at).split(' · ')[0])}
              </small>
            </span>
            {extended && (
              <>
                <span className="row-time">{stamp(x.at)}</span>
                <Badge hue={hue}>{status}</Badge>
              </>
            )}
            <strong className={'tx-value ' + (pending ? 'waiting' : plus ? 'positive' : '')}>
              {x.state === 'reserved' || (pending && !plus) ? '' : plus ? '+' : '−'}
              <Amount value={value} />
            </strong>
            <CaretRightIcon className="row-caret" size={15} />
          </button>
        )
      })}
    </div>
  )
}
export function Recent({ limit = 6 }) {
  const {
    state: { w },
  } = useUI()
  return (
    <Panel
      className="recents desk-list"
      title="Последние операции"
      extra={<More href="#/transactions">Все операции</More>}
    >
      {canView(w) ? (
        <TransactionRows list={w.list.slice(0, limit)} />
      ) : (
        <p className="hint blank-wallet">История доступна в открытом кошельке.</p>
      )}
    </Panel>
  )
}
function Balances() {
  const {
    state: { w },
    open,
  } = useUI()
  const b = balance(w)
  return (
    <Panel
      title="Баланс"
      className="all-balances"
      extra={
        <button className="text-link" onClick={() => open('reserves')}>
          Подробнее <ArrowRightIcon size={16} />
        </button>
      }
    >
      <Pairs
        items={[
          ['Доступно', <Amount value={w.free} />],
          ['В резерве', <Amount value={b.reserved} />],
          ['Залог валидатора', <Amount value={w.stake} />],
          ['Ожидается', <Amount value={b.expected} />],
        ]}
      />
      <div className="wallet-total">
        <b>Всего</b>
        <strong>
          <Amount value={b.total} />
        </strong>
      </div>
    </Panel>
  )
}
export function CopyState({ card = false }) {
  const {
    state: { w },
    open,
  } = useUI()
  const missing = !w.backup,
    stale = !missing && afterCopy(w).some(active)
  const Icon = missing || stale ? ShieldWarningIcon : ShieldCheckIcon
  return (
    <div className={'protection' + (card ? ' panel' : '')}>
      <span className={'square-icon ' + (missing || stale ? 'orange' : 'green')}>
        <Icon size={23} weight="duotone" />
      </span>
      <div className="row-caption">
        <b>
          {missing
            ? 'Резервной копии нет'
            : stale
              ? 'Обновите резервную копию'
              : 'Резервная копия проверена'}
        </b>
        <small>
          {missing
            ? 'Принимать ORV можно. Для отправки проверьте копию.'
            : stale
              ? 'У копии нет данных о новом платеже.'
              : 'Копия №' + w.backup.number + ' · ' + stamp(w.backup.at) + ' UTC · Только в памяти'}
        </small>
      </div>
      <Button onClick={() => open('backup')} kind={missing ? 'primary' : 'small'}>
        {missing ? 'Создать копию' : 'Обновить копию'}
      </Button>
    </div>
  )
}
export function Wallet() {
  const {
    state: { w },
    open,
    run,
  } = useUI()
  return (
    <>
      <PageTitle title="Кошелёк">
        {canView(w) && (
          <Button icon={LockIcon} onClick={() => run('lock')}>
            Заблокировать
          </Button>
        )}
      </PageTitle>
      {!canView(w) ? (
        <div className="panel wallet-blank">
          <Access />
        </div>
      ) : (
        <>
          <div className="desktop-grid balance-grid">
            <WalletHero />
            <Balances />
          </div>
          {w.list.filter(active).map((t) => (
            <div className="desk-gap" key={t.id}>
              <Notice
                level="warn"
                title={statuses[t.state][0]}
                action={
                  <Button kind="small" onClick={() => open('tx', t)}>
                    Проверить
                  </Button>
                }
              >
                {t.type === 'receive'
                  ? 'Ожидаемое зачисление пока не входит в баланс.'
                  : 'Не повторяйте перевод. Проверьте результат операции.'}
              </Notice>
            </div>
          ))}
          <div className="desk-gap">
            <CopyState card />
          </div>
          <div className="desktop-grid desk-gap wallet-more">
            <Recent limit={5} />
            <div className="column-stack">
              <Panel title="Адрес для получения" className="address-panel">
                <p>Для нового входящего перевода выдайте новый адрес.</p>
                <Copy value={addressOf(w)} />
                <Button onClick={() => open('receive')} icon={ArrowDownLeftIcon}>
                  Показать QR-код
                </Button>
              </Panel>
              <Panel title="Восстановление">
                <p className="hint row-gap">Сверьте операции с копией без повторной отправки платежей.</p>
                <Button
                  kind="small"
                  className="row-gap"
                  icon={ArrowCounterClockwiseIcon}
                  onClick={() => open('restore')}
                >
                  Восстановить из копии
                </Button>
              </Panel>
            </div>
          </div>
        </>
      )}
    </>
  )
}
export function Transactions() {
  const {
    state: { w },
  } = useUI()
  const [q, query] = useState(''),
    [kind, setKind] = useState('all'),
    [status, setStatus] = useState('all')
  const { slice, pages, reset } = usePage(9)
  useEffect(reset, [q, kind, status])
  const rows =
    w?.list.filter(
      (t) =>
        (kind === 'all' || kind === t.type) &&
        (status === 'all' || (status === 'pending' ? active(t) : status === t.state)) &&
        [t.title, t.id, t.subtitle, t.address].join(' ').toLowerCase().includes(q.toLowerCase().trim()),
    ) || []
  return (
    <>
      <PageTitle title="Операции" subtitle={canView(w) ? 'История кошелька · UTC' : ''}>
        {canView(w) && (
          <Button icon={ArrowDownLeftIcon} onClick={() => open('receive')}>
            Получить
          </Button>
        )}
      </PageTitle>
      {canView(w) ? (
        <>
          <div className="tx-filters">
            <Search placeholder="Поиск по операциям" value={q} set={query} />
            <Select value={kind} label="Тип операции" onChange={setKind}>
              <option value="all">Все типы</option>
              {Object.entries(types).map(([k, [s]]) => (
                <option key={k} value={k}>
                  {s}
                </option>
              ))}
            </Select>
            <Select value={status} label="Статус операции" onChange={setStatus}>
              <option value="all">Все статусы</option>
              <option value="pending">Ожидают решения</option>
              <option value="applied">Завершённые</option>
              <option value="reserved">В резерве</option>
              <option value="rejected">Отклонённые</option>
            </Select>
          </div>
          <div className="frame tx-book">
            {rows.length ? (
              <>
                <TransactionRows list={slice(rows)} extended />
                {pages(rows)}
              </>
            ) : (
              <Empty title="Нет подходящих операций" body="Попробуйте другой поиск или измените фильтры.">
                <Button
                  onClick={() => {
                    query('')
                    setKind('all')
                    setStatus('all')
                  }}
                >
                  Сбросить фильтры
                </Button>
              </Empty>
            )}
          </div>
        </>
      ) : (
        <div className="panel wallet-blank">
          <Access />
        </div>
      )}
    </>
  )
}
function Backup() {
  const {
    state: { w },
    run,
    close,
  } = useUI()
  const [step, next] = useState(1),
    [sample, select] = useState(''),
    [error, setError] = useState('')
  const number = (w.backup?.number || 0) + 1
  const check = () => {
    if (sample !== 'valid') {
      setError('Проверка не прошла. Выберите целую демо-копию. Кошелёк не изменился.')
      return
    }
    run('backup')
  }
  return (
    <Dialog
      title={step === 1 ? 'Резервная копия' : 'Проверка копии'}
      subtitle={'Orvion Wallet · Шаг ' + step + ' из 2'}
      onClose={close}
      footer={
        <>
          <Button onClick={() => (step === 1 ? close() : next(1))}>
            {step === 1 ? 'Отмена' : 'Назад'}
          </Button>
          <Button
            kind="primary"
            onClick={step === 1 ? () => next(2) : check}
            disabled={step === 2 && !sample}
          >
            {step === 1 ? 'Создать демо-копию' : 'Проверить копию'}
          </Button>
        </>
      }
    >
      {step === 1 ? (
        <>
          <Notice title="Только для этого сеанса">
            Клиент покажет создание и проверку копии в памяти. Файлы, ключи и пароли не нужны.
          </Notice>
          <Pairs
            items={[
              ['Новая копия', '№' + number],
              ['Сеть', 'Orvion Demo'],
              ['Позиция журнала', integer(w.position)],
              ['Открытые платежи', w.list.filter(active).length],
            ]}
          />
          <p>
            Проверенная копия позволяет отправлять тестовые ORV. После перезапуска все изменения исчезнут.
          </p>
        </>
      ) : (
        <>
          <p>Выберите копию для пробного восстановления. Клиент сверит её с кошельком.</p>
          <div className="menu-stack">
            {[
              ['valid', 'Копия №' + number, 'Orvion Demo · Позиция ' + integer(w.position)],
              ['broken', 'Повреждённая копия', 'Пример ошибки при восстановлении'],
            ].map(([value, title, sub]) => (
              <label className="radio-tile" key={value}>
                <input
                  name="sample"
                  type="radio"
                  checked={sample === value}
                  onChange={() => {
                    select(value)
                    setError('')
                  }}
                />
                <span>
                  <b>{title}</b>
                  <small>{sub}</small>
                </span>
              </label>
            ))}
          </div>
          {error && <Notice level="error">{error}</Notice>}
        </>
      )}
    </Dialog>
  )
}
function Restore() {
  const { state, run, close, open } = useUI()
  const { w } = state
  const [done, setDone] = useState(false)
  const checked = w?.restoring
  const online = state.net === 'online'
  const usable = !w || !!w.backup
  const extra = w ? afterCopy(w) : []
  return (
    <Dialog
      title={done ? 'Кошелёк восстановлен' : 'Восстановление кошелька'}
      subtitle="Orvion Wallet · Демо"
      onClose={close}
      footer={
        done ? (
          <Button kind="primary" onClick={close} href="#/wallet">
            Открыть кошелёк
          </Button>
        ) : (
          <>
            <Button onClick={close}>{checked ? 'Продолжить позже' : 'Отмена'}</Button>
            {!usable ? (
              <Button kind="primary" onClick={() => open('backup')}>
                Создать копию
              </Button>
            ) : !checked ? (
              <Button
                kind="primary"
                onClick={() => run(w ? 'restore' : 'restoreDemo') && open('restore')}
              >
                Проверить демо-копию
              </Button>
            ) : online ? (
              <Button
                kind="primary"
                onClick={() => {
                  if (run('syncWallet')) {
                    open('restore')
                    setDone(true)
                  }
                }}
              >
                Сверить баланс
              </Button>
            ) : (
              <Button
                kind="primary"
                onClick={() => {
                  run('network', 'online')
                  open('restore')
                }}
              >
                Восстановить связь
              </Button>
            )}
          </>
        )
      }
    >
      {done ? (
        <>
          <Notice level="ok" title="Остатки и платежи сверены">
            Клиент не отправлял платежи повторно.
          </Notice>
          <Pairs
            items={[
              ['Доступно', amount(w.free)],
              ['Открытых операций', w.list.filter(active).length],
              ['Сделано без этой копии', extra.length],
            ]}
          />
          {extra.map((t) => (
            <p key={t.id}>{t.id + ' · ' + t.title + ' · ' + amount(t.value)}</p>
          ))}
        </>
      ) : !usable ? (
        <Notice level="warn">В этом сеансе ещё нет проверенной копии.</Notice>
      ) : !checked ? (
        <>
          <Notice title="Учебное восстановление">
            Используйте только встроенный пример. Здесь нет поля для пароля, ключа или секретных слов.
          </Notice>
          <Pairs
            items={[
              ['Источник', w ? 'Копия №' + w.backup.number : 'Копия Nova Studio'],
              ['Сеть', 'Orvion Demo'],
              ['Позиция', integer(w?.backup?.position || 4210)],
            ]}
          />
          <p>До конца сверки баланс будет скрыт, а отправка приостановлена. Работа узлов продолжится.</p>
        </>
      ) : (
        <>
          <Notice level={online ? 'info' : 'warn'} title="Баланс ещё не сверен">
            {online
              ? 'Клиент готов сверить переводы и суммы.'
              : 'Подключитесь к сети для проверки. Копия остаётся в памяти.'}
          </Notice>
          <Pairs
            items={[
              ['Целостность копии', 'Проверена'],
              ['Источники сети', online ? '2 из 2 совпали' : 'Нет данных'],
              ['История и остатки', 'Нужна сверка'],
            ]}
          />
        </>
      )}
    </Dialog>
  )
}
function Reserves() {
  const {
    state: { w },
    close,
  } = useUI()
  const b = balance(w)
  return (
    <Dialog
      title="Резервы и залог"
      subtitle={'Кошелёк · Позиция ' + integer(w.position)}
      onClose={close}
      footer={
        <Button kind="primary" onClick={close}>
          Готово
        </Button>
      }
    >
      <Pairs
        items={[
          ['Связано переводами', amount(b.payments)],
          ['Резерв заказов', amount(b.orders)],
          ['Резерв Cloud', amount(w.cloud)],
          ['Всего в резерве', amount(b.reserved)],
        ]}
      />
      {w.orders.length > 0 && (
        <details className="order-reserves">
          <summary>Заказы в резерве · {w.orders.length}</summary>
          <Pairs items={w.orders.map((o) => [o.id + ' · ' + o.title, amount(o.value)])} />
        </details>
      )}
      <Pairs
        items={[
          ['Залог валидатора', amount(w.stake)],
          ['Доступно', amount(w.free)],
          ['Всего с залогом', amount(b.total)],
          ['Ожидается отдельно', amount(b.expected)],
        ]}
      />
      <p className="hint">
        Залог и резервы недоступны для перевода. Ожидаемые поступления пока не входят в итог.
      </p>
    </Dialog>
  )
}
export function WalletDialogs({ popup }) {
  const { close, run, state } = useUI()
  if (popup.kind === 'backup') return <Backup />
  if (popup.kind === 'restore') return <Restore />
  if (popup.kind === 'reserves') return <Reserves />
  if (popup.kind === 'unlock')
    return (
      <Dialog
        title="Разблокировать кошелёк"
        subtitle="Orvion Desktop · Демо"
        onClose={close}
        footer={
          <>
            <Button onClick={close}>Отмена</Button>
            <Button kind="primary" onClick={() => run('lock')}>
              Открыть в демо
            </Button>
          </>
        }
      >
        <p>В демо достаточно подтверждения. Здесь нет настоящей проверки личности и пароля.</p>
      </Dialog>
    )
  if (popup.kind === 'send') return <Send />
  if (popup.kind === 'receive') return <Receive />
  if (popup.kind === 'tx') return <Details entry={state.w.list.find((t) => t.id === popup.id)} />
}
