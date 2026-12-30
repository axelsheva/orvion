import {
  SquaresFourIcon,
  StackIcon,
  CoinsIcon,
  PulseIcon,
  PlayIcon,
  PlugsIcon,
  ClockIcon,
  ClockCounterClockwiseIcon,
  CheckCircleIcon,
  DownloadSimpleIcon,
} from '@phosphor-icons/react'
import { Button, Pairs } from './ui.jsx'
import {
  Workspace,
  Header,
  Card,
  Phase,
  Next,
  Progress,
  LinkTo,
  usePage,
} from '../../orvion-simulator/ui/Workspace.jsx'
import { Nodes, FrameMap, Journal, Metrics, saveFile } from '../../orvion-simulator/ui/Details.jsx'
import { useSim } from '../../orvion-simulator/ui/session.jsx'
import { orv, nodeName, nodeStats } from '../../orvion-simulator/ui/scenario.js'

const pages = {
  overview: ['Обзор', SquaresFourIcon],
  nodes: ['Мои узлы', StackIcon, 2],
  earnings: ['Начисления', CoinsIcon],
  events: ['События', PulseIcon],
}
function Controls() {
  const { state: s, send, ready } = useSim()
  const op = (action, text, icon, kind = 'primary') => (
    <Button kind={kind} icon={icon} disabled={!ready} onClick={() => send(action)}>
      {text}
    </Button>
  )
  const controls = {
    funded: op('start', 'Принять и начать рендер', PlayIcon),
    checkpoint: (
      <>
        {op('continue', 'Без сбоя', PlayIcon, '')}
        {op('disconnect', 'Отключить Atlas', PlugsIcon)}
      </>
    ),
    offline: op('reassign', 'Завершить аренду и передать Vega', ClockIcon),
    reassigned: op('late', 'Отправить поздний кадр № 37', ClockCounterClockwiseIcon),
    paid: (
      <LinkTo app="desktop" page="transactions">
        Возврат в кошельке
      </LinkTo>
    ),
  }
  return (
    <>
      <Next>{controls[s.phase]}</Next>
      {s.events.some((e) => e.action === 'late') && (
        <div className="sr-callout">
          <CheckCircleIcon size={20} />
          Попытка 1 · Кадр № 37 от Atlas отклонён. Vega получила повторное назначение.
        </div>
      )}
    </>
  )
}

function receipts(s) {
  const rows = s.frames
    .filter((f) => f.status === 'paid')
    .map((f) => [s.order.id, f.number, f.attempt, nodeName[f.node], s.order.rate])
  const csv = [['order', 'frame', 'attempt', 'node', 'amount_micros_orv'], ...rows]
    .map((row) => row.join(','))
    .join('\r\n')
  saveFile(new Blob([csv], { type: 'text/csv;charset=utf-8' }), 'Orvion-B101-payments.csv')
}
function Earnings() {
  const { state: s } = useSim()
  const { order: o, counts: c } = s
  const total = s.payouts[0] + s.payouts[1]
  return (
    <>
      <Header title="Начисления" subtitle="Два исполнителя · Только заказ B101">
        <Button disabled={!c.paid} onClick={() => receipts(s)} icon={DownloadSimpleIcon}>
          Выплаты · CSV
        </Button>
      </Header>
      <div className="sr-stats">
        <Card title="Выплачено">
          <strong>{orv(total)}</strong>
          <small>
            Оплачено {c.paid} из {o.count} кадров
          </small>
        </Card>
        <Card title="Ожидает выплаты">
          <strong>{orv((c.accepted - c.paid) * o.rate)}</strong>
          <small>За принятые кадры</small>
        </Card>
        <Card title="На проверке спора">
          <strong>{orv(s.frames.some((f) => f.status === 'disputed') ? o.rate : 0)}</strong>
          <small>Удержана только спорная сумма</small>
        </Card>
      </div>
      <Nodes full />
      <Card title="Выплаты по узлам" extra={<Phase />}>
        {['atlas', 'vega'].map((id) => {
          const n = nodeStats(s, id)
          return (
            <div className="sr-payment" key={id}>
              <b>{n.name}</b>
              <span>
                {n.paid} × {orv(o.rate)}
              </span>
              <strong>{orv(n.credit)}</strong>
            </div>
          )
        })}
        <div className="sr-sum">
          <b>Итого</b>
          <strong>{orv(total)}</strong>
        </div>
      </Card>
      <Controls />
    </>
  )
}
export function Shared() {
  const { state: s } = useSim()
  const page = usePage(pages)
  return (
    <Workspace pages={pages} page={page}>
      {page === 'overview' && (
        <>
          <Header title="Рендер Blender" subtitle="Лунный мост · B101 · 100 кадров">
            <Phase />
          </Header>
          <Progress />
          <Controls />
          <Nodes full />
          <div className="sr-split">
            <FrameMap />
            <Card title="Условия задания">
              <Pairs
                items={[
                  ['Заказчик', s.order.customer],
                  ['Режим', 'Public'],
                  ['Движок', s.order.engine],
                  ['Ставка', orv(s.order.rate)],
                  ['Максимальная выплата', orv(s.order.rate * s.order.count)],
                ]}
              />
            </Card>
          </div>
          <Journal short />
        </>
      )}
      {page === 'nodes' && (
        <>
          <Header title="Мои узлы" subtitle="Два домашних компьютера · GPU">
            <Phase />
          </Header>
          <Controls />
          <Nodes full />
          <Metrics />
          <FrameMap />
        </>
      )}
      {page === 'earnings' && <Earnings />}
      {page === 'events' && (
        <>
          <Header title="События" subtitle="Журнал заказа B101">
            <Phase />
          </Header>
          <Journal />
        </>
      )}
    </Workspace>
  )
}
