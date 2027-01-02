import { useEffect, useRef, useState } from 'react'
import {
  ArrowRightIcon,
  CheckCircleIcon,
  ClockIcon,
  CoinsIcon,
  DesktopIcon,
  GitDiffIcon,
  ReceiptIcon,
  ScalesIcon,
  VaultIcon,
  WalletIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Modal, Notice, Pairs, useSession } from '../ui.jsx'
import { Block, Money, Stats } from '../render/parts.jsx'
import { route } from '../render/domain.js'
import { costRows, passRows, runId, spent, stage } from '../../../orvion-simulator/ui/network/inference.js'
import { cash } from '../../../orvion-simulator/ui/network/model.js'
import { outcome, unitId, useInferenceRead } from './parts.jsx'

function Steps({ o, a, u }) {
  const steps = [
    ['Назначение', a?.assigned],
    ['Сдача', a?.delivered],
    ['Доступность', a?.available],
    ...(a?.refused ? [['Отказ · профиль B', a.refused]] : []),
    [a?.comparison?.first ? 'Спор' : a?.invalid ? 'Ошибка входа' : 'Приёмка', a?.verified],
    ...(a?.comparison?.first ? [['Решение', a.resolved]] : []),
    ['Выплата', a?.paid],
  ]
  return (
    <div className="rw-stack">
      <ol className="iw-events">
        {steps.map(([label, h]) => (
          <li key={label} className={h != null ? 'done' : ''}>
            <span>{label}</span>
            <span>
              {h != null ? 'Высота ' + h : a?.phase === 'rejected' && label === 'Выплата' ? 'Отказ' : '—'}
            </span>
          </li>
        ))}
      </ol>
      <div className="rw-between">
        <span>Получение</span>
        <Badge
          value={
            a?.invalid
              ? ['Нет ответа', 'orange']
              : a?.phase === 'rejected'
                ? ['Недоступно', 'grey']
                : u.received
                  ? ['В Desktop', 'green']
                  : ['Не получен', 'grey']
          }
        />
      </div>
      <Btn icon={GitDiffIcon} href={route('compare', o.id, { unit: u.id, attempt: a?.id })}>
        {a?.verified ? 'Сверить результат' : 'К сверке'}
      </Btn>
    </div>
  )
}

export function Progress({ o, v }) {
  const { r } = useSession()
  const current = useRef(null)
  const u = o.units[(r.unit || v.count) - 1]
  const a = u.attempts[(r.attempt || u.attempts.length) - 1]
  const [narrow, setNarrow] = useState(() => matchMedia('(max-width:900px)').matches)
  useEffect(() => {
    const query = matchMedia('(max-width:900px)')
    const resize = () => setNarrow(query.matches)
    query.addEventListener('change', resize)
    return () => query.removeEventListener('change', resize)
  }, [])
  const card = (
    <div key="current" className="rw-stack iw-current" ref={current} tabIndex={-1}>
      <Block title={'Запрос ' + unitId(u.id)} extra={<ClockIcon size={19} />}>
        {u.attempts.length > 1 && (
          <div className="iw-attempts">
            {u.attempts.map((item) => (
              <a
                key={item.id}
                href={route('progress', o.id, { unit: u.id, attempt: item.id })}
                aria-current={a === item ? 'true' : undefined}
              >
                Попытка №{item.id}
              </a>
            ))}
          </div>
        )}
        <Steps {...{ o, a, u }} />
      </Block>
      <details className="iw-details panel">
        <summary>Паспорт запроса</summary>
        <Pairs items={passRows(o.passport)} />
      </details>
    </div>
  )
  return (
    <>
      <Stats
        items={[
          ['Оплачено', o.paid + ' / ' + v.count, 'запросов', CheckCircleIcon, 'green'],
          ['Полезные ответы', o.useful, 'из оплаченных', GitDiffIcon, 'blue'],
          ['Получено', o.units.filter((x) => x.received).length, 'в Desktop', DesktopIcon, 'violet'],
          [
            'Расходы',
            <Money n={spent(o.totals)} />,
            'с комиссиями',
            CoinsIcon,
            'orange',
            route('settlement', o.id),
          ],
        ]}
      />
      <div className="rw-split">
        {narrow && card}
        <Block title="Запросы" cls="rw-flush iw-units" extra={<small>Показаны последние попытки</small>}>
          <div className="iw-list">
            {o.units.map((row) => {
              const last = row.attempts.at(-1)
              return (
                <a
                  href={route('progress', o.id, { unit: row.id })}
                  onClick={() => {
                    if (narrow) current.current?.focus()
                  }}
                  key={row.id}
                  className="iw-unit"
                  aria-current={row === u ? 'true' : undefined}
                >
                  <span className="iw-id">{unitId(row.id)}</span>
                  <span>
                    <strong>{last ? last.executor : o.phase === 'refunded' ? 'Закрыто' : 'В очереди'}</strong>
                    <small>{last ? 'Попытка №' + last.id : 'Без попыток'}</small>
                  </span>
                  <span className="iw-outcome">
                    {last ? outcome(last) : '—'}
                    <small>{row.received ? 'В Desktop' : last?.invalid ? 'Нет полезного ответа' : ''}</small>
                  </span>
                  <Badge
                    value={last ? stage(last) : [o.phase === 'refunded' ? 'Закрыто' : 'Ожидает', 'grey']}
                  />
                </a>
              )
            })}
          </div>
        </Block>
        {!narrow && card}
      </div>
    </>
  )
}

function CloseOrder({ v, o, disabled, propose, close }) {
  const { result, error, retry } = useInferenceRead(
    o.canClose ? { type: 'inferenceQuote', terms: { kind: 'close', order: o.id } } : null,
  )
  const disputed = o.phase === 'disputed'
  const possible = o.totals.held - (disputed ? o.price.dispute : 0)
  return (
    <Modal title={'Закрыть ' + runId(o.id) + '?'} eyebrow="Инференс · Desktop" close={close}>
      <div className="rw-stack">
        <p>
          {disputed
            ? 'Решите текущий спор после подтверждения. Новых назначений не будет. При решении с участием арбитров возврат составит ' +
              cash(possible) +
              '. При истечении срока вернутся ' +
              cash(o.totals.held) +
              '.'
            : 'После подтверждения в кошелёк вернётся ' +
              cash(o.totals.held) +
              '. Новых назначений не будет.'}
        </p>
        <Notice tone="orange">Предыдущие выплаты сохранятся. Закрытый заказ нельзя возобновить.</Notice>
        {error && (
          <Notice tone="red" action={<Btn onClick={retry}>Повторить</Btn>}>
            {error}
          </Notice>
        )}
        <div className="button-row">
          <Btn onClick={close}>Назад</Btn>
          <Btn
            kind="primary"
            icon={DesktopIcon}
            disabled={!result || result.epoch !== v.epoch || disabled}
            onClick={() => {
              propose(result)
              close()
            }}
          >
            Передать в Desktop
          </Btn>
        </div>
      </div>
    </Modal>
  )
}

function Dispute({ v, o }) {
  const u = o.units.at(-1)
  const first = u.attempts[0]
  const dispute = first?.comparison?.first
  const fee = first?.costs
  if (!dispute)
    return (
      <Block title="Споры" extra={<ScalesIcon size={20} />}>
        <p className="rw-muted">
          {first?.refused ? 'Профиль B не подошёл. За этот вердикт проверяющий ничего не получил. ' : ''}
          {first?.invalid
            ? 'Повтор подтвердил ошибку входа. Полезных ответов нет. Исполнителю положена оплата.'
            : 'Расхождений не зарегистрировано.'}
        </p>
      </Block>
    )
  const timeout = first.decision === 'timeout'
  const open = o.phase === 'disputed'
  return (
    <Block
      title="Спор · Запрос №10"
      extra={
        <Badge value={open ? ['Открыт', 'red'] : timeout ? ['Срок истёк', 'orange'] : ['Неверно', 'grey']} />
      }
    >
      <div className="rw-stack">
        <p>
          {open
            ? 'Остальные девять выплат уже прошли. Три ноды проверят только ответ №10.'
            : timeout
              ? 'До конца срока ноды не вынесли решение. Исполнитель первой попытки не получит оплату. Услуги арбитров не списаны.'
              : 'Три независимые ноды подтвердили расхождение. Оплата за работу в первой попытке равна нулю.'}
        </p>
        <Pairs
          items={[
            ['Различие', 'Токен №' + dispute],
            ['Арбитры', v.arbiters.join(', ')],
            ['Решение до', 'Высота ' + (first.verified + v.times.dispute)],
            ...(first.resolved ? [['Итог', 'Высота ' + first.resolved]] : []),
            ['Проверка', cash(fee.checks)],
            ['Арбитраж', cash(fee.disputes)],
            ['Заморожено', cash(o.frozen)],
            ...(!open && !o.closing ? [['В долю из свободной части', cash(fee.checks + fee.disputes)]] : []),
          ]}
        />
        {o.closing && open && (
          <Notice tone="orange">
            Заказ закроется после решения. Система вернёт остаток без повторной попытки.
          </Notice>
        )}
        <div className="button-row">
          <Btn href={route('compare', o.id, { unit: u.id, attempt: 1 })} icon={GitDiffIcon}>
            Сверить попытку №1
          </Btn>
          {u.attempts.length > 1 && (
            <Btn href={route('compare', o.id, { unit: u.id, attempt: 2 })}>Попытка №2</Btn>
          )}
        </div>
      </div>
    </Block>
  )
}

function Ledger({ v, o }) {
  const rows = o.units.flatMap((u) => u.attempts.map((a) => [u, a]))
  if (!rows.length) return null
  return (
    <Block title="Расходы по попыткам" cls="rw-flush" extra={<small>Все суммы в ORV</small>}>
      <div className="iw-ledger">
        <div aria-hidden="true">
          <span>Запрос · Попытка</span>
          <span>Работа</span>
          <span>Проверка</span>
          <span>Спор</span>
          <span>Комиссия</span>
          <strong>Всего</strong>
        </div>
        {rows.map(([u, a]) => (
          <a key={u.id + '-' + a.id} href={route('compare', o.id, { unit: u.id, attempt: a.id })}>
            <span>
              {unitId(u.id)} · Попытка №{a.id}
              <small>{a.executor}</small>
            </span>
            {Object.entries({ work: 'Работа', checks: 'Проверка', disputes: 'Спор', fees: 'Комиссия' }).map(
              ([k, label]) => (
                <span key={k}>
                  <small>{label}</small>
                  {cash(a.costs[k], false)}
                </span>
              ),
            )}
            <strong>
              <small>Всего</small>
              {cash(spent(a.costs), false)}
            </strong>
          </a>
        ))}
      </div>
      <div className="rw-list-foot">
        <span>Проверяющий · {v.verifier}</span>
        <strong>Списано {cash(spent(o.totals))}</strong>
      </div>
    </Block>
  )
}

export function Settlement({ o, v, disabled, propose }) {
  const [show, ask] = useState(false)
  const t = o.totals
  return (
    <>
      <Stats
        items={[
          ['Начальный резерв', <Money n={t.funded} />, 'при подтверждении', VaultIcon, 'violet'],
          ['Расходы', <Money n={spent(t)} />, o.paid + ' из ' + v.count + ' оплачено', ReceiptIcon, 'blue'],
          ['Осталось', <Money n={t.held} />, 'в том числе спор', CoinsIcon, 'orange'],
          ['Возврат', <Money n={t.returned} />, 'уже в кошельке', WalletIcon, 'green'],
        ]}
      />
      <div className="cw-two">
        <div className="rw-stack">
          <Dispute v={v} o={o} />
          <Block title="Получатели">
            <Pairs
              items={[
                ['Atlas 11 · Работа', cash(o.mainIncome)],
                ['Vega 03 · Повторная попытка', cash(o.retryIncome)],
                [v.verifier + ' · Проверки', cash(t.checks)],
                ['Арбитры · По одной трети', cash(t.disputes / 3) + ' каждому'],
                ['Комиссии сети', cash(t.fees)],
              ]}
            />
          </Block>
        </div>
        <Block title="Баланс заказа" extra={<Badge value={stage(o)} />}>
          <div className="rw-stack">
            <Pairs items={costRows(t)} />
            {!!t.held && (
              <div className="iw-held">
                <div className="rw-between">
                  <strong>Состав резерва</strong>
                  <span>{cash(t.held)}</span>
                </div>
                <div className="iw-bar" aria-hidden="true">
                  <span style={{ width: ((o.allocated - o.frozen) / t.held) * 100 + '%' }} />
                  <span style={{ width: (o.frozen / t.held) * 100 + '%' }} />
                </div>
                <Pairs
                  items={[
                    ['На запросы', cash(o.allocated - o.frozen)],
                    ['Заморожено', cash(o.frozen)],
                    ['Свободно в заказе', cash(o.free)],
                  ]}
                />
              </div>
            )}
            <small>Начальный резерв равен сумме расходов, остатка и возврата.</small>
            <div className="rw-between">
              <Btn icon={ArrowRightIcon} href={route('progress', o.id)}>
                К запросам
              </Btn>
              {o.canClose && (
                <Btn onClick={() => ask(true)} disabled={disabled}>
                  Закрыть заказ
                </Btn>
              )}
            </div>
          </div>
        </Block>
      </div>
      <Ledger v={v} o={o} />
      {show && o.canClose && <CloseOrder {...{ v, o, disabled, propose }} close={() => ask(false)} />}
    </>
  )
}
