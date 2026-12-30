import { useState } from 'react'
import {
  WalletIcon,
  SealCheckIcon,
  ClockCounterClockwiseIcon,
  PulseIcon,
  LockSimpleIcon,
  ArrowUUpLeftIcon,
  CoinsIcon,
} from '@phosphor-icons/react'
import { Button, Pairs } from '../../orvion-operator/src/ui.jsx'
import { Orbit } from './Orbit.jsx'
import { useSim } from '../../orvion-simulator/ui/session.jsx'
import {
  Workspace,
  Header,
  Card,
  Phase,
  Next,
  Dialog,
  Progress,
  usePage,
} from '../../orvion-simulator/ui/Workspace.jsx'
import { Ledger, Journal, Metrics } from '../../orvion-simulator/ui/Details.jsx'
import { money, orv } from '../../orvion-simulator/ui/scenario.js'

function Wallet() {
  const { state: s } = useSim()
  return (
    <section className="panel hero">
      <Orbit />
      <div className="hero-copy">
        <div className="hero-caption">Доступно в кошельке</div>
        <div className="big-balance">
          {money(s.balance.available)} <span className="currency">ORV</span>
        </div>
        <div className="hero-reserve">
          В резерве B101 <b>{orv(s.balance.reserved)}</b>
        </div>
        <div className="hero-buttons">
          <Button href="#/transactions" icon={ClockCounterClockwiseIcon}>
            Операции
          </Button>
        </div>
      </div>
    </section>
  )
}

function Request() {
  const { state: s, ready, send } = useSim()
  const [decision, choose] = useState(null)
  const [accepted, accept] = useState(false)
  const o = s.order
  const pending = s.phase === 'approval'
  const approving = decision === 'approve'
  const close = () => {
    choose(null)
    accept(false)
  }
  const submit = async () => {
    if (await send(decision)) close()
  }
  const items = [
    ['Источник', 'Orvion Web'],
    ['Заказ', o.title + ' · ' + o.id],
    ['Задание', o.count + ' кадров Blender GPU'],
    [pending ? 'Резерв' : 'Запрошено', orv(o.budget)],
  ]
  return (
    <Card title={pending ? 'Запрос на резерв' : 'Заказ B101'} extra={<Phase />} cls="sr-request">
      {s.phase === 'idle' ? (
        <p className="sr-muted">Запросов пока нет. Создайте заказ в Orvion Web.</p>
      ) : (
        <Pairs items={items} />
      )}
      {pending && (
        <div className="sr-actions">
          <Button disabled={!ready} onClick={() => choose('decline')}>
            Отклонить
          </Button>
          <Button kind="primary" disabled={!ready} onClick={() => choose('approve')} icon={SealCheckIcon}>
            Проверить запрос
          </Button>
        </div>
      )}
      {pending && decision && (
        <Dialog
          title={approving ? 'Подтверждение заказа' : 'Отклонить запрос?'}
          close={close}
          footer={
            <>
              <Button onClick={close}>Отмена</Button>
              <Button disabled={!ready || (approving && !accepted)} kind="primary" onClick={submit}>
                {approving ? 'Подтвердить резерв' : 'Отклонить запрос'}
              </Button>
            </>
          }
        >
          {approving ? (
            <>
              <Pairs items={[...items, ['Останется доступно', orv(s.balance.available - o.budget)]]} />
              <label className="check public-check">
                <input type="checkbox" checked={accepted} onChange={(e) => accept(e.target.checked)} />
                <span>Подтверждаю публикацию заказчика, параметров и цены в демо.</span>
              </label>
              <p className="sr-muted">
                Кошелёк ограничит доступную сумму до расчёта. Симулятор использует только тестовые ORV.
              </p>
            </>
          ) : (
            <p>Web получит отказ. Сумма {orv(o.budget)} останется доступна в кошельке.</p>
          )}
        </Dialog>
      )}
    </Card>
  )
}

function Operations() {
  const { state: s } = useSim()
  return (
    <Card title="Операции кошелька" extra={<small>B101 · Демо</small>}>
      {!s.ledger.length && <p className="sr-muted">Пока нет операций с резервом.</p>}
      {s.ledger.map((entry) => {
        const refund = entry.kind === 'refund'
        const actions = {
          reserve: [LockSimpleIcon, 'Резерв заказа', 'Из доступных средств'],
          refund: [
            ArrowUUpLeftIcon,
            s.phase === 'cancelled' ? 'Возврат резерва' : 'Возврат остатка',
            'В доступные средства',
          ],
          payout: [CoinsIcon, 'Выплата за ' + entry.frames + ' кадров', 'Из резерва'],
          resolution: [CoinsIcon, 'Выплата за кадр № 37', 'Из резерва'],
        }
        const [Icon, title, description] = actions[entry.kind]
        return (
          <div className="sr-transaction" key={entry.kind}>
            <span className="sr-symbol">
              <Icon size={19} />
            </span>
            <div>
              <b>{title}</b>
              <small>
                {description} · Шаг {entry.step}
              </small>
            </div>
            <strong className={refund ? 'sr-ok' : ''}>
              {refund ? '+' : ''}
              {orv(entry.amount)}
            </strong>
          </div>
        )
      })}
    </Card>
  )
}

export function Shared() {
  const { state: s } = useSim()
  const pages = {
    wallet: ['Кошелёк', WalletIcon],
    requests: ['Запросы', SealCheckIcon, s.phase === 'approval' ? 1 : 0],
    transactions: ['Операции', ClockCounterClockwiseIcon],
    events: ['Журнал', PulseIcon],
  }
  const page = usePage(pages)
  const waiting = s.phase === 'approval'
  const wallet = page === 'wallet' || page === 'requests'
  return (
    <Workspace page={page} pages={pages}>
      <Header title={pages[page][0]} subtitle="Nova Studio · Счёт заказчика">
        <Phase />
      </Header>
      {wallet && (
        <>
          <Progress />
          <div className="sr-split sr-wallet">
            <Wallet />
            <Request key={s.phase} />
          </div>
          {!waiting && <Next />}
          <Operations />
        </>
      )}
      {page === 'transactions' && (
        <>
          <div className="sr-split">
            <Operations />
            <Ledger />
          </div>
          <Metrics />
          <Next>
            {waiting && (
              <Button href="#/requests" kind="primary">
                К запросу
              </Button>
            )}
          </Next>
        </>
      )}
      {page === 'events' && <Journal />}
    </Workspace>
  )
}
