import { displayFrame } from './render/terms.js'
import { rules as admissionRules } from './admission/model.js'
import { frameCount } from '../scenario.js'
import { useEffect, useState } from 'react'
import {
  ArrowsClockwiseIcon,
  ArrowRightIcon,
  CheckCircleIcon,
  ClockCounterClockwiseIcon,
  GitBranchIcon,
  PauseIcon,
  XCircleIcon,
} from '@phosphor-icons/react'
import { Badge, Header, Card } from '../Workspace.jsx'
import { Rows } from '../Details.jsx'
import { useSim } from '../session.jsx'
import {
  Bar,
  Confirm,
  Empty,
  EventLine,
  Export,
  Field,
  Find,
  Listing,
  More,
  Switch,
  useResource,
} from './parts.jsx'
import { cash, checks, clock, eventNames, financial, jobId, nameOf, nodeName, number, pct } from './model.js'

function RunAction({ action, close }) {
  const fork = action.type === 'branch'
  return (
    <Confirm
      action={action}
      title={fork ? 'Продолжить с этой секунды?' : 'Повторить эксперимент?'}
      label={fork ? 'Создать ветку' : 'Повторить запуск'}
      close={close}
      after={() => {
        location.hash = '#/network'
      }}
    >
      <p>
        {fork
          ? 'Сервер повторит все команды запуска №' +
            action.source +
            ' до ' +
            clock(action.time) +
            ' включительно. В новой ветке можно изменить условия.'
          : 'Сервер повторит все команды запуска №' +
            action.source +
            ' до его последней сохранённой секунды.'}
      </p>
      <p>
        Все приложения откроют новый запуск на паузе. Сервер сохранит исходный запуск. Если в истории уже 15
        запусков, сервер удалит самый старый из остальных.
      </p>
    </Confirm>
  )
}
const trouble = [
  'timeout',
  'objection',
  'restricted',
  'appealed',
  'reinstated',
  'denied',
  'dispute',
  'invalid',
  'offline',
  'expired',
  'late',
  'duplicate',
]
function JournalView({ report, refresh, open }) {
  const { state: s, role, send, ready } = useSim()
  const target = Number(location.hash.split('/')[2])
  const [choice, pick] = useState(() => report.events.find((e) => e.id === target))
  const [seconds, seek] = useState(choice?.time ?? report.net.time)
  const [q, find] = useState('')
  const [group, filter] = useState(role === 'desktop' ? 'payments' : 'all')
  const [job, select] = useState(0)
  const [action, ask] = useState(null)
  const { net, events } = report
  const simulator = role === 'simulator'
  const live = s.net.time !== net.time || s.summary.events !== events.length
  const [historical, , message] = useResource(seconds === net.time ? null : 'at/' + s.run + '/' + seconds)
  const snapshot = seconds === net.time ? report : historical
  const key = q.trim().toLowerCase()
  const frameNumber = /^\d+$/.test(key) ? Number(key) : null
  const subset = events
    .filter((e) => {
      if (job && e.job !== Number(job)) return false
      if (group === 'payments' && !financial.includes(e.kind)) return false
      if (group === 'errors' && !trouble.includes(e.kind)) return false
      if (group === 'nodes' && !['offline', 'online', 'updated', 'added'].includes(e.kind)) return false
      if (frameNumber !== null) return e.frame > 0 && displayFrame(net, e) === frameNumber
      return (
        !key ||
        eventNames[e.kind].toLowerCase().includes(key) ||
        (e.job && jobId(e.job).toLowerCase().includes(key)) ||
        (e.node && nodeName(net, e.node).toLowerCase().includes(key))
      )
    })
    .reverse()
  const focus = (e) => {
    pick(e)
    seek(e.time)
    if (window.innerWidth < 810) document.querySelector('.nl-timecard')?.scrollIntoView()
  }
  return (
    <>
      <Card cls="nl-timecard">
        <div className="nl-pair">
          <div>
            <small>Состояние на конец секунды</small>
            <h2>{clock(seconds)}</h2>
          </div>
          <div className="sr-actions">
            <button className="btn" onClick={refresh}>
              <ArrowsClockwiseIcon size={16} />
              Обновить снимок
            </button>
            {simulator && s.playing && (
              <button className="btn" disabled={!ready} onClick={() => send({ type: 'pause' })}>
                <PauseIcon />
                Пауза
              </button>
            )}
            {simulator && (
              <button
                className="btn primary"
                disabled={!ready || !snapshot || s.playing || live}
                onClick={() => ask({ type: 'branch', source: s.run, time: seconds })}
              >
                <GitBranchIcon size={18} />
                Создать ветку
              </button>
            )}
          </div>
        </div>
        <input
          type="range"
          min={0}
          max={net.time}
          value={seconds}
          aria-label="Момент эксперимента"
          onChange={(e) => {
            seek(+e.target.value)
            pick(null)
          }}
        />
        <div className="nl-pair nl-soft">
          <span>00:00:00</span>
          <span>
            {live ? 'Снимок · ' : ''}
            {clock(net.time)}
          </span>
        </div>
        {simulator && (s.playing || live) && (
          <small>
            Для новой ветки остановите часы и обновите снимок. История остаётся доступной во время расчёта.
          </small>
        )}
        {message ||
          (snapshot ? (
            <div className="nl-time-totals">
              <span>
                <small>Ноды в сети</small>
                <b>{snapshot.net.nodes.filter((n) => n.online).length}</b>
              </span>
              <span>
                <small>Оплачено кадров</small>
                <b>{number(snapshot.net.stats.paid)}</b>
              </span>
              <span>
                <small>В резерве</small>
                <b>{cash(snapshot.balance.reserved)}</b>
              </span>
              <span>
                <small>Выплаты</small>
                <b>{cash(snapshot.balance.paid)}</b>
              </span>
            </div>
          ) : (
            <Empty>Воспроизводим состояние…</Empty>
          ))}
      </Card>
      <div className="nl-columns nl-history">
        <Card
          title={'События · ' + number(subset.length)}
          cls="nl-feed"
          extra={<Find value={q} set={find} placeholder="Кадр, нода, событие" />}
        >
          <div className="nl-tools">
            <Switch
              label="События"
              values={{ all: 'Все', payments: 'Расчёты', errors: 'Сбои и споры', nodes: 'Ноды' }}
              value={group}
              set={filter}
            />
            <select value={job} onChange={(e) => select(+e.target.value)} aria-label="Заказ для истории">
              <option value={0}>Все заказы</option>
              {net.orders.map((o) => (
                <option value={o.id} key={o.id}>
                  {jobId(o.id)}
                </option>
              ))}
            </select>
          </div>
          <Listing key={q + group + job} items={subset} limit={10}>
            {(list) =>
              list.map((e) => (
                <div className={choice?.id === e.id ? 'nl-chosen' : ''} key={e.id}>
                  <EventLine event={e} net={net} onClick={focus} />
                </div>
              ))
            }
          </Listing>
        </Card>
        <Card title={choice ? eventNames[choice.kind] : 'Детали события'} cls="nl-inspect">
          {choice ? (
            <>
              <Rows
                items={[
                  ['Запись', number(choice.id)],
                  ['Время', clock(choice.time)],
                  ...(choice.job
                    ? [
                        [
                          'Заказ',
                          <button className="nl-jump" onClick={() => open('order', choice.job)}>
                            {jobId(choice.job)}
                            <ArrowRightIcon />
                          </button>,
                        ],
                      ]
                    : []),
                  ...(choice.frame
                    ? [
                        ['Кадр', number(displayFrame(net, choice))],
                        ['Попытка', choice.attempt],
                      ]
                    : []),
                  ...(choice.node
                    ? [
                        [
                          'Нода',
                          role === 'simulator' || role === 'operator' ? (
                            <button className="nl-jump" onClick={() => open('node', choice.node)}>
                              {nodeName(net, choice.node)}
                              <ArrowRightIcon />
                            </button>
                          ) : (
                            nodeName(net, choice.node)
                          ),
                        ],
                      ]
                    : []),
                  ...(choice.amount
                    ? [[financial.includes(choice.kind) ? 'Сумма' : 'Ставка', cash(choice.amount)]]
                    : []),
                ]}
              />
              {choice.frame > 0 && net.admission && <More to="admission">Разбор выдачи</More>}
              {choice.frame > 0 && !net.admission && role !== 'desktop' && (
                <a
                  className="nl-jump"
                  href={'#/auction/' + choice.job + '/' + choice.frame + '/' + choice.attempt}
                >
                  Аукцион этой попытки <ArrowRightIcon />
                </a>
              )}
              {choice.frame > 0 && (
                <button
                  className="nl-jump"
                  onClick={() => {
                    select(choice.job)
                    find(String(displayFrame(net, choice)))
                    filter('all')
                  }}
                >
                  Показать все попытки <ArrowRightIcon />
                </button>
              )}
              {choice.kind === 'late' && (
                <p className="nl-hint">LEASE_EXPIRED · Сервер отклонил попытку без оплаты.</p>
              )}
            </>
          ) : (
            <p className="nl-soft">
              Выберите запись в списке, чтобы увидеть номер попытки, исполнителя и сумму.
            </p>
          )}
        </Card>
      </div>
      {action && <RunAction action={action} close={() => ask(null)} />}
    </>
  )
}
export function Timeline({ open }) {
  const { state: s, role } = useSim()
  const [report, reload, message] = useResource('report/' + s.run)
  const [refresh, set] = useState(0)
  useEffect(() => {
    if (!s.playing && report && (s.net.time !== report.net.time || s.summary.events !== report.events.length))
      reload()
  }, [s.playing, s.version, report])
  return (
    <>
      <Header
        title={role === 'desktop' ? 'Операции' : 'История'}
        subtitle={
          'Запуск №' + s.run + ' · События ' + number(s.summary.events) + ' · Seed ' + s.net.plan.seed
        }
      >
        <Export id={s.run} />
        <Export id={s.run} format="csv" />
      </Header>
      {message ||
        (report ? (
          <JournalView
            report={report}
            refresh={() => {
              reload()
              set(refresh + 1)
            }}
            open={open}
            key={report.events.length + '-' + refresh}
          />
        ) : (
          <Empty>Сервер читает журнал…</Empty>
        ))}
    </>
  )
}

const rows = [
  ['Сценарий', (s) => (s.admission ? 'Admission Lab' : nameOf(s.plan.scenario))],
  ['Seed', (s) => s.plan.seed],
  ['Длительность', (s) => clock(s.time)],
  ['Ноды', (s) => number(s.nodes)],
  ['Заказы', (s) => number(s.orders)],
  ['Кадры', (s) => number(s.frames)],
  ['Отменено или отклонено', (s) => number(s.excludedFrames || 0)],
  ['Оплачено кадров', (s) => number(s.stats.paid)],
  ['Максимум нод вне сети', (s) => number(s.stats.peak_offline)],
  ['Истекло аренд', (s) => number(s.stats.expired)],
  ['Поздние результаты', (s) => number(s.stats.late)],
  ['Повторы отклонены', (s) => number(s.stats.duplicates)],
  ['Проверки', (s) => number(s.stats.checked)],
  ['Споры', (s) => number(s.stats.disputes)],
  ['Выплаты', (s) => cash(s.balance.paid)],
  ['Дополнительные расходы', (s) => cash(s.balance.charges || 0)],
  ['Возврат', (s) => cash(s.balance.returned)],
  ['Резерв', (s) => cash(s.balance.reserved)],
  [
    'Расхождение',
    (s) =>
      cash(
        s.balance.initial -
          s.balance.available -
          s.balance.reserved -
          s.balance.paid -
          (s.balance.charges || 0),
      ),
  ],
]

export function Results() {
  const { state: s } = useSim()
  const runs = [s.summary, ...s.history]
  const [current, select] = useState(s.run)
  const [other, compare] = useState(s.history[0]?.id || 0)
  const [action, ask] = useState(null)
  const item = runs.find((r) => r.id === current)
  const second = runs.find((r) => r.id === other && r.id !== current)
  const title = (r) =>
    r.admission ? 'Допуск · ' + admissionRules[r.admission.spec.rule] : nameOf(r.plan.scenario)
  const labels = runs.map((r) => [r.id, '№' + r.id + ' · ' + title(r)])
  const metrics =
    item.admission || second?.admission
      ? [
          ['Правило допуска', (r) => (r.admission ? admissionRules[r.admission.spec.rule] : '—')],
          ['Пробы и срывы', (r) => (r.admission ? cash(r.admission.riskUsed) : '—')],
          ['Отказы по лимиту', (r) => (r.admission ? number(r.admission.denied) : '—')],
          ...rows,
        ]
      : rows
  const outcome = checks(item)
  const failed = outcome.some(([, x]) => x === false)
  return (
    <>
      <Header
        title="Результаты"
        subtitle={
          s.persistent
            ? 'Текущий запуск и 15 последних записей на диске'
            : 'Запуски хранятся в памяти до остановки сервера'
        }
      >
        <Export id={item.id} text="Скачать JSON" />
        <Export id={item.id} format="csv" />
      </Header>
      <div className="nl-columns nl-results">
        <Card title="Сравнение запусков" cls="nl-report">
          <div className="nl-form">
            <Field
              title="Основной запуск"
              value={current}
              values={Object.fromEntries(labels)}
              set={(v) => {
                select(v)
                if (v === other) compare(current)
              }}
            />
            <Field
              title="Сравнить с"
              value={other}
              values={Object.fromEntries([[0, 'Без сравнения'], ...labels.filter(([id]) => id !== current)])}
              set={compare}
            />
          </div>
          {!s.history.length && (
            <div className="nl-hint">
              Для сравнения повторите этот запуск или <More to="scenarios">выберите сценарий</More>
            </div>
          )}
          <div className="nl-compare nl-labels">
            <span>Метрика</span>
            <span>№{item.id}</span>
            {second && <span>№{second.id}</span>}
          </div>
          {metrics.map(([label, read]) => (
            <div className="nl-compare" key={label}>
              <span>{label}</span>
              <b>{read(item)}</b>
              {second && <b className={read(item) !== read(second) ? 'nl-diff' : ''}>{read(second)}</b>}
            </div>
          ))}
        </Card>
        <div className="sr-stack">
          <Card
            title={'Запуск №' + item.id}
            extra={
              <Badge tone={failed ? 'red' : item.complete ? 'green' : 'blue'}>
                {failed ? 'Проверить' : item.complete ? 'Завершён' : 'Снимок'}
              </Badge>
            }
          >
            <div className="nl-pair">
              <b>{title(item)}</b>
              <small>{clock(item.time)}</small>
            </div>
            <Bar value={pct(item.stats.paid, item.frames)} />
            <p className="nl-soft">
              Оплачено кадров · {number(item.stats.paid)} из {number(item.frames)}
              {item.parent ? ' · Из №' + item.parent : ''}
            </p>
            <div className="nl-checks">
              {outcome.map(([title, ok]) => {
                const Icon = ok === null ? ClockCounterClockwiseIcon : ok ? CheckCircleIcon : XCircleIcon
                return (
                  <span key={title} className={ok === null ? 'nl-soft' : ok ? 'nl-green' : 'nl-red'}>
                    <Icon weight="fill" size={19} />
                    {title}
                  </span>
                )
              })}
            </div>
            <button className="btn primary nl-block" onClick={() => ask({ type: 'repeat', source: item.id })}>
              <ArrowsClockwiseIcon size={17} />
              Повторить запуск
            </button>
            {item.admission && item.id === s.run && (
              <div className="sr-actions">
                <More to="admission">Разбор выдачи</More>
              </div>
            )}
            {item.frames > 0 && !item.admission && (
              <a className="nl-jump" href={'#/auction/0/1/0/' + item.id}>
                Аукционы запуска №{item.id} <ArrowRightIcon />
              </a>
            )}
            <small>Повтор использует журнал команд. Все суммы относятся к мок-данным.</small>
          </Card>
          <Card title="Сохранённые запуски">
            <Listing items={runs} limit={6}>
              {(items) =>
                items.map((r) => (
                  <button
                    key={r.id}
                    className="nl-earner"
                    aria-pressed={r.id === item.id}
                    onClick={() => {
                      select(r.id)
                      if (other === r.id) compare(current)
                    }}
                  >
                    <span>
                      <b>
                        №{r.id} · {title(r)}
                      </b>
                      <small>
                        {frameCount(r.stats.paid)} · {clock(r.time)}
                      </small>
                    </span>
                    <ArrowRightIcon size={16} />
                  </button>
                ))
              }
            </Listing>
          </Card>
        </div>
      </div>
      {action && <RunAction action={action} close={() => ask(null)} />}
    </>
  )
}
