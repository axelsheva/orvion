import { useState } from 'react'
import {
  ArrowClockwiseIcon,
  ArrowRightIcon,
  CloudIcon,
  DatabaseIcon,
  DesktopIcon,
  DownloadSimpleIcon,
  FloppyDiskIcon,
  GlobeHemisphereWestIcon,
  PlayIcon,
  PlusIcon,
  SkipForwardIcon,
  CubeIcon,
  ClockIcon,
  CheckCircleIcon,
  PlugsIcon,
  StopIcon,
  WalletIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Modal, Notice, Pairs, useSession } from '../ui.jsx'
import { Block, AppLink } from '../render/parts.jsx'
import { route, toMicros } from '../render/domain.js'
import { amount } from './shop.js'

export const host = (n) => (n ? 'H' + String(n).padStart(2, '0') : '—')
export const slotName = (n) => (n ? 'api-' + n : 'db-1')
export const phases = {
  waiting: ['В очереди', 'grey'],
  starting: ['Запуск', 'blue'],
  ready: ['Готова', 'green'],
  lost: ['Нет сигнала', 'red'],
  silent: ['Молчит', 'orange'],
  vacant: ['Замена', 'orange'],
}
export const gateways = ['north.example', 'west.example']
export const serviceState = (c) => {
  if (c.deleted) return ['Том удалён', 'grey']
  if (c.deleteAt) return ['Остановлено', 'orange']
  if (c.slots.every((s) => s.stage === 'waiting')) return ['Принято', 'blue']
  if (!c.db && ['lost', 'silent', 'vacant'].includes(c.slots.find((s) => !s.slot)?.stage))
    return ['База недоступна', 'red']
  if (c.slots.some((s) => ['lost', 'silent', 'vacant'].includes(s.stage)))
    return ['Частичный отказ', 'orange']
  if (c.ready < c.desired) return ['Запуск', 'blue']
  if (!c.check) return ['Проверка выключена', 'grey']
  return c.available ? ['Работает', 'green'] : ['Нет ответа', 'red']
}

export function Health({ c }) {
  return (
    <span className="cw-health">
      <span>Проверка API → БД</span>
      <Badge
        value={
          c.available == null
            ? ['Нет данных', 'grey']
            : c.available
              ? ['Успешно', 'green']
              : ['Нет ответа', 'red']
        }
      />
    </span>
  )
}

// Each route joins the public endpoint to an API instance and that instance
// to the database. Use a single vertical arrow between groups on small screens.
function Routes({ nodes, toDatabase = false }) {
  return (
    <span className="cw-wire" aria-hidden="true">
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" fill="none">
        {nodes.length ? (
          nodes.map(({ slot, stage }, i) => {
            const row = ((i + 0.5) * 100) / nodes.length
            const [from, to] = toDatabase ? [row, 50] : [50, row]
            return (
              <path
                key={slot}
                d={`M0 ${from} C48 ${from} 52 ${to} 100 ${to}`}
                vectorEffect="non-scaling-stroke"
                stroke="currentColor"
                strokeDasharray={stage && stage !== 'ready' ? '3 4' : undefined}
              />
            )
          })
        ) : (
          <path d="M0 50H100" stroke="currentColor" strokeDasharray="3 4" vectorEffect="non-scaling-stroke" />
        )}
      </svg>
      <ArrowRightIcon size={15} weight="bold" />
    </span>
  )
}

// A diagram with the same node order in the example and in the live view.
// The text remains accessible without relying on the color of the route.
export function Diagram({ c }) {
  const nodes = c
    ? c.slots.filter((s) => s.slot).sort((a, b) => a.slot - b.slot)
    : [1, 2, 3].map((slot) => ({ slot }))
  const item = (Icon, title, label, tone, key = title) => (
    <div key={key} className={'cw-node ' + tone}>
      <Icon size={20} weight="duotone" />
      <div>
        <b>{title}</b>
        <small>{label}</small>
      </div>
    </div>
  )
  return (
    <figure className="cw-diagram" aria-label="Схема приложения shop">
      <div className="cw-rack">
        {item(
          GlobeHemisphereWestIcon,
          'shop.orvion',
          c && !c.browser ? 'Резолвер' : 'HTTPS',
          c?.failed[c.gateway] && c.browser ? 'red' : 'blue',
        )}
        <Routes nodes={nodes} />
        <div className="cw-nodes">
          {nodes.length
            ? nodes.map((n) =>
                item(
                  CubeIcon,
                  'api-' + n.slot,
                  c ? (n.host ? host(n.host) : phases[n.stage][0]) : 'NestJS',
                  c ? phases[n.stage][1] : 'blue',
                  n.slot,
                ),
              )
            : item(CloudIcon, 'API', 'Остановлен', 'grey')}
        </div>
        <Routes nodes={nodes} toDatabase />
        <div className="cw-nodes cw-disk">
          {item(
            DatabaseIcon,
            'db-1',
            'PostgreSQL',
            !c ? 'purple' : c.db ? 'green' : c.writes ? 'red' : 'grey',
          )}
          {item(
            FloppyDiskIcon,
            'data',
            c?.deleted ? 'Удалён' : (c?.spec.disk || 20) + ' ГиБ × 3',
            c?.deleted ? 'grey' : 'teal',
          )}
        </div>
      </div>
      <figcaption>
        <PlugsIcon size={14} /> private · база в частной сети
      </figcaption>
    </figure>
  )
}

export function Replay({ number }) {
  const { panel } = useSession()
  const [result, set] = useState(null)
  const repeat = async () => {
    try {
      set(await panel.read({ type: 'cloudReplay', number }))
    } catch (e) {
      set({ error: e.message })
    }
  }
  return (
    <>
      <Btn icon={ArrowClockwiseIcon} aria-label={'Повторить ревизию ' + number} onClick={repeat}>
        Повторить
      </Btn>
      {result && (
        <Modal
          title="Повтор развёртывания"
          close={() => set(null)}
          footer={
            <Btn kind="primary" onClick={() => set(null)}>
              Закрыть
            </Btn>
          }
        >
          {result.error ? (
            <Notice tone="red">{result.error}</Notice>
          ) : (
            <>
              <Notice tone="green" title="Ревизия уже принята">
                Новых аренд и списаний нет.
              </Notice>
              <Pairs
                items={[
                  ['Повторили', 'Ревизия ' + result.original],
                  ['Действует', 'Ревизия ' + result.current],
                  ['Новые аренды', 0],
                  ['Списано', '0 ORV'],
                  ['Исходный запрос', <code>{result.ticket}</code>],
                ]}
              />
            </>
          )}
        </Modal>
      )}
    </>
  )
}

export function Deadline({ c }) {
  const { r } = useSession()
  if (c.deleted) return <Notice>Том удалён в час {c.deleteAt}. Данные и снимки недоступны.</Notice>
  if (c.deleteAt)
    return (
      <Notice
        tone="orange"
        title={'Том удалят в час ' + c.deleteAt}
        action={
          <Btn icon={DownloadSimpleIcon} href={route('data')}>
            К выгрузке
          </Btn>
        }
      >
        Осталось {c.deleteAt - c.hour} ч на выгрузку. Приложение остановлено. На хранение осталось{' '}
        {amount(c.tail)}.
      </Notice>
    )
  if (c.runway <= 72)
    return (
      <Notice
        tone="orange"
        title="Мало средств"
        action={
          c.capBinds ? (
            <Btn href={route('deploy')}>К лимиту в YAML</Btn>
          ) : (
            r.page !== 'cloud' && <Btn href={route('cloud')}>К бюджету</Btn>
          )
        }
      >
        Остановка через {c.runway} ч.{' '}
        {c.capBinds && c.fundsBind
          ? 'Закончатся и резерв, и лимит периода. В YAML увеличьте budget.max_orv и добавьте средства в плане.'
          : c.capBinds
            ? 'Закончится лимит периода. В YAML увеличьте budget.max_orv. Пополнение не изменит лимит.'
            : 'Закончится резерв. Нажмите «Пополнить» в разделе «Приложения».'}{' '}
        Подтвердите изменения в Desktop.
      </Notice>
    )
  if (c.slots.some((s) => !s.slot && ['lost', 'silent', 'vacant'].includes(s.stage)))
    return (
      <Notice tone="red" title="База данных недоступна">
        Даже при всех готовых репликах API запросы к базе не проходят. Завершите замену писателя.
      </Notice>
    )
  if (c.browser && c.failed[c.gateway])
    return (
      <Notice tone="orange" title="Сбой HTTPS-шлюза" action={<Btn href={route('data')}>Выбрать шлюз</Btn>}>
        Имя shop.orvion осталось у Studio 01.
      </Notice>
    )
  return null
}

const actions = {
  stop: ['Остановить shop', 'Остановить'],
  restore: ['Восстановить снимок', 'Восстановить'],
  topUp: ['Пополнить резерв', 'Пополнить'],
  refund: ['Вернуть остаток', 'Вернуть остаток'],
}
export function Intent({ c, kind, snapshot, propose }) {
  const { panel, s } = useSession()
  const [open, show] = useState(false)
  const [value, enter] = useState('30')
  const [ack, agree] = useState(false)
  const [busy, wait] = useState(false)
  const [error, report] = useState('')
  const [title, label] = actions[kind]
  const loss = snapshot ? Math.max(0, c.writes - snapshot.writes) : 0
  const disabled = panel.busy || !!s.pending || busy
  const close = () => {
    show(false)
    agree(false)
    report('')
  }
  const confirm = async () => {
    wait(true)
    try {
      const change = { kind }
      if (kind === 'topUp') {
        change.amount = toMicros(value)
        if (!Number.isSafeInteger(change.amount) || change.amount <= 0)
          throw Error('Введите положительную сумму в ORV.')
      }
      if (snapshot) change.snapshot = snapshot.id
      const q = await panel.read({ type: 'cloudQuote', change })
      if (q.epoch !== c.epoch || q.loss !== loss) throw Error('Данные изменились. Сверьте условия ещё раз.')
      if (await propose(q)) close()
    } catch (e) {
      report(e.message)
    } finally {
      wait(false)
    }
  }
  return (
    <>
      <Btn
        icon={{ topUp: PlusIcon, stop: StopIcon, restore: ArrowClockwiseIcon, refund: WalletIcon }[kind]}
        onClick={() => show(true)}
        disabled={disabled || (kind === 'restore' && !c.db)}
      >
        {label}
      </Btn>
      {open && (
        <Modal
          title={title}
          close={close}
          eyebrow="Cloud · shop"
          footer={
            <>
              <Btn onClick={close}>Отмена</Btn>
              <Btn
                icon={DesktopIcon}
                kind="primary"
                onClick={confirm}
                disabled={disabled || (!!snapshot && !ack)}
              >
                Передать в Desktop
              </Btn>
            </>
          }
        >
          <div className="rw-stack">
            {kind === 'topUp' && (
              <label className="cw-field">
                Сумма в ORV
                <input autoFocus inputMode="decimal" value={value} onChange={(e) => enter(e.target.value)} />
              </label>
            )}
            {kind === 'stop' && (
              <Notice tone="orange">
                Все реплики остановятся. Без повторного запуска том удалят в час{' '}
                {c.deleteAt || Math.ceil((c.hour + 168) / 24) * 24}.
              </Notice>
            )}
            {snapshot && (
              <>
                <Notice tone="orange" title={'Снимок №' + snapshot.id + ' · точка ' + snapshot.writes}>
                  Будут потеряны записи после снимка. Всего записей к удалению — {loss}.
                </Notice>
                <label className="rw-check">
                  <input type="checkbox" checked={ack} onChange={(e) => agree(e.target.checked)} />Я согласен
                  на восстановление с этой точки
                </label>
              </>
            )}
            <Pairs
              items={[
                ['Связано с приложением', amount(c.held)],
                ['Хранение после остановки', amount(c.tail)],
                ['Свободно', amount(c.free)],
                ['Остаток лимита', amount(c.periodLeft)],
                ['Лимит периода', amount(c.spec.cap)],
              ]}
            />
            {kind === 'refund' && <p>В кошелёк вернётся {amount(c.held)}.</p>}
            {kind === 'topUp' && (
              <p>
                Пополнение не меняет лимит периода. Если средств хватит, модель возобновит размещение после
                остановки из-за нехватки денег.
              </p>
            )}
            {(error || panel.error) && <Notice tone="red">{error || panel.error}</Notice>}
          </div>
        </Modal>
      )}
    </>
  )
}

export function Funds({ c, propose }) {
  const used = Math.min(100, (100 * c.periodUsed) / c.spec.cap)
  return (
    <Block
      title="Бюджет"
      extra={
        <a href={route('plan')} className="rw-link">
          План <ArrowRightIcon size={14} />
        </a>
      }
    >
      <div className="rw-stack">
        <div className="cw-bar">
          <div className="rw-between">
            <strong>{amount(c.periodUsed)}</strong>
            <small>из {amount(c.spec.cap)}</small>
          </div>
          <progress aria-label="Расход лимита периода" max={100} value={used} />
          <small>
            Период {Math.floor(c.hour / 720) + 1} · {c.hour % 720} из 720 ч
          </small>
        </div>
        <Pairs
          items={[
            ['В резерве', amount(c.held)],
            ['На хранение', amount(c.tail)],
            ['Остаток лимита', amount(c.periodLeft)],
            ['Свободно', amount(c.free)],
            ['Цена часа', amount(c.deleteAt ? (c.deleted ? 0 : c.price.storage) : c.price.hourly)],
          ]}
        />
        <div className="button-row">
          {!c.deleted && <Intent c={c} propose={propose} kind="topUp" />}
          {!c.deleteAt && <Intent c={c} propose={propose} kind="stop" />}
          {c.deleted && c.held > 0 && <Intent c={c} propose={propose} kind="refund" />}
          {c.deleted && !c.held && (
            <span className="rw-success">
              <CheckCircleIcon size={18} />
              Остаток возвращён
            </span>
          )}
        </div>
      </div>
    </Block>
  )
}

export function Advance({ c }) {
  const { s, panel } = useSession()
  const blocked = !!s.pending || panel.busy
  const go = (hours) => panel.send({ type: 'cloudAdvance', hours, epoch: c.epoch })
  const changes = c.slots.filter((slot) => slot.stage !== 'ready')
  const phase = changes[0]?.stage
  const next = {
    waiting: 'Разместить реплики',
    starting: 'Проверить готовность',
    lost: 'До окна k + 4',
    silent: 'До окна k + 7',
    vacant: 'Назначить замену',
  }
  const left = c.deleteAt ? c.deleteAt - c.hour : c.runway
  const jump = left > 72 ? left - 72 : left > 24 ? left - 24 : left
  return (
    <div className="cw-clock panel">
      <div className="cw-clock-title">
        <span className="cw-glyph">
          <ClockIcon size={22} weight="duotone" />
        </span>
        <span>
          <strong>Часы Cloud · {c.hour} ч</strong>
          <small>
            {phase
              ? 'Ожидают перехода · ' + changes.length
              : c.deleted
                ? 'Опыт завершён'
                : c.deleteAt
                  ? 'До удаления · ' + left + ' ч'
                  : 'До остановки · ' + left + ' ч'}
          </small>
        </span>
      </div>
      <div className="button-row">
        {phase ? (
          <Btn kind="primary" disabled={blocked} icon={PlayIcon} onClick={() => go(0)}>
            {next[phase]}
          </Btn>
        ) : (
          !c.deleted && (
            <>
              <Btn disabled={blocked} onClick={() => go(1)}>
                +1 ч
              </Btn>
              {jump > 1 && (
                <Btn icon={SkipForwardIcon} disabled={blocked} onClick={() => go(Math.min(1000, jump))}>
                  {jump > 1000
                    ? '+1 000 ч'
                    : left > 24
                      ? 'До предупреждения'
                      : c.deleteAt
                        ? 'До удаления'
                        : 'До остановки'}
                </Btn>
              )}
            </>
          )
        )}
        <AppLink app="simulator" page="cloud" icon={PlugsIcon}>
          Simulator
        </AppLink>
      </div>
    </div>
  )
}
