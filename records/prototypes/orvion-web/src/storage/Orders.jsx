import { useEffect, useState } from 'react'
import {
  ArrowRightIcon,
  CoinsIcon,
  HandCoinsIcon,
  LockKeyIcon,
  WalletIcon,
  XCircleIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Notice, Pairs, Paginator, Stepper, useSession } from '../ui.jsx'
import { AppLink, Block, Head, Money, Stats } from '../render/parts.jsx'
import { route } from '../render/domain.js'
import { cash } from '../../../orvion-simulator/ui/network/model.js'
import {
  deadline,
  earned,
  ended,
  finalInterval,
  reading,
  repayment,
  stage,
} from '../../../orvion-simulator/ui/network/storage.js'
import { CopyDiagram, FileHead, FileIcon, StageBar, To } from './parts.jsx'

export function NewOrder({ vault, propose, disabled, ownRequest }) {
  const { s, panel } = useSession()
  const requested = ownRequest ? s.pending?.edit.quote?.terms : null
  const [value, set] = useState(4)
  const intervals = requested?.intervals || value
  const [quote, show] = useState(null)
  const [error, report] = useState('')
  const [refresh, bump] = useState(0)
  const [locked, lock] = useState(false)
  const wallet = s.data.account.available
  const epoch = vault.epoch
  const current = quote?.epoch === epoch && quote?.terms.intervals === intervals
  const stale = !current && !!quote && quote.epoch !== epoch
  useEffect(() => {
    if (s.pending || stale) return
    let live = true
    report('')
    panel
      .read({ type: 'storageQuote', terms: { kind: 'place', intervals } })
      .then((v) => {
        if (live) show(v)
      })
      .catch((e) => {
        if (live) report(e.message)
      })
    return () => {
      live = false
    }
  }, [intervals, epoch, refresh, s.pending?.ticket, panel.read, stale])
  const pending = requested?.kind === 'place'
  const amount = pending ? s.pending.edit.quote.amount : current ? quote.amount : null
  const short = amount != null && amount > wallet
  const retry = () => {
    show(null)
    bump((n) => n + 1)
  }
  function change(next) {
    if (next === value) return
    show(null)
    set(next)
    lock(false)
  }
  return (
    <>
      <Head title="Новый заказ" caption="Хранение · Studio 01 · Бесплатный расчёт">
        <To page="storage">К файлам</To>
      </Head>
      <div className="rw-split">
        <div className="rw-stack">
          <Block title="Файл и размещение" cls="rw-flush" extra={<Badge color="blue">Две реплики</Badge>}>
            <div className="sw-input">
              <FileIcon />
              <div>
                <strong>Тестовый файл RGBA</strong>
                <small>256 МиБ · 256 частей по 1 МиБ</small>
              </div>
            </div>
            <CopyDiagram />
            <div className="rw-pad">
              <p>
                Выберите файл и режим в Desktop перед подтверждением. Web получит только название из каталога
                и размер.
              </p>
              <small>Модель имитирует кодирование. Два хранителя могут использовать один диск.</small>
            </div>
          </Block>
          <Block
            title="Срок хранения"
            extra={<span className="rw-muted">От 1 до {vault.maxIntervals} интервалов</span>}
          >
            <div className="rw-stack">
              <div className="rw-between">
                <div className="button-row" role="group" aria-label="Варианты срока">
                  {[2, 4, 30].map((n, i) => (
                    <button
                      className="btn"
                      key={n}
                      type="button"
                      aria-pressed={intervals === n}
                      disabled={!!s.pending}
                      onClick={() => change(n)}
                    >
                      {n} · {['Расчёт', 'Сбой', 'Серия'][i]}
                    </button>
                  ))}
                </div>
                {s.pending ? (
                  <strong>{intervals}</strong>
                ) : (
                  <Stepper
                    label="Число интервалов"
                    min={1}
                    max={vault.maxIntervals}
                    value={intervals}
                    onChange={change}
                  />
                )}
              </div>
              <p className="rw-muted">
                Один интервал длится {vault.heights.toLocaleString('ru-RU')} рабочих высот. В опыте вы сами
                переходите к осмотру и приёмке.
              </p>
            </div>
          </Block>
        </div>
        <div className="rw-stack">
          <Block title="Расчёт" extra={<CoinsIcon size={19} className="rw-muted" />}>
            <div className="rw-stack">
              <div aria-live="polite" className="sw-amount">
                <small>Резерв на весь срок</small>
                <b>{amount == null ? '—' : cash(amount)}</b>
                <small>
                  {cash(vault.rate)} × 2 × {intervals}
                </small>
              </div>
              <Pairs
                items={[
                  ['За реплику и интервал', cash(vault.rate)],
                  ['За обе реплики', cash(2 * vault.rate)],
                  ['Свободно', cash(wallet)],
                  [
                    short ? 'Не хватает' : 'После резерва',
                    amount == null ? '—' : cash(Math.abs(wallet - amount)),
                  ],
                ]}
              />
              <small>Ставка тестовая. Комиссии и стоимость проверок в расчёт не входят.</small>
              {short && <Notice tone="red">Доступного остатка не хватает. Уменьшите срок.</Notice>}
              {(stale || error) && !s.pending && (
                <Notice tone="orange" action={<Btn onClick={retry}>Пересчитать</Btn>}>
                  {error || 'Состояние хранения изменилось. Обновите расчёт.'}
                </Notice>
              )}
              {pending ? (
                <Notice>Запрос отправлен в Desktop. До подтверждения средства свободны.</Notice>
              ) : (
                <Btn
                  icon={ArrowRightIcon}
                  kind="primary"
                  disabled={disabled || !current || locked || short || !!error}
                  onClick={async () => {
                    lock(true)
                    try {
                      await propose(quote.terms, quote.epoch)
                    } finally {
                      lock(false)
                    }
                  }}
                >
                  Отправить в Desktop
                </Btn>
              )}
              {!pending && (
                <small>
                  {s.pending
                    ? 'Другой запрос ждёт решения. Этот черновик останется в текущей вкладке.'
                    : 'При отказе резерв не создаётся.'}
                </small>
              )}
            </div>
          </Block>
          <Block title="Условия отмены">
            <p>Начатый интервал оплачивается по итогам проверки. После расчёта кошелёк вернёт остаток.</p>
            <p className="rw-muted">
              Файл можно получить до последней приёмки. При споре выдача закончится после сбора ответов.
            </p>
          </Block>
        </div>
      </div>
    </>
  )
}

function Statement({ o, vault }) {
  const [page, turn] = useState(1)
  const pending = o.checks.at(-1)?.paid === null
  return (
    <Block
      title="Выплаты по интервалам"
      cls="rw-flush"
      extra={<span className="rw-muted">{cash(vault.rate)} за реплику</span>}
    >
      <div className="sw-statement" role="table" aria-label="Выплаты по интервалам">
        <div className="sw-line sw-keys" role="row">
          <span role="columnheader">Интервал</span>
          {o.replicas.map((r) => (
            <span key={r.operator} role="columnheader">
              {r.operator}
            </span>
          ))}
          <span role="columnheader">Всего</span>
        </div>
        {!o.checks.length && (
          <div role="row">
            <div role="cell" aria-colspan="4" className="rw-pad rw-muted">
              После первого осмотра здесь появятся суммы по каждому хранителю.
            </div>
          </div>
        )}
        {o.checks
          .slice()
          .reverse()
          .slice((page - 1) * 6, page * 6)
          .map((c) => (
            <div key={c.interval} className="sw-line" role="row">
              <strong role="rowheader">
                {c.interval}
                <small>
                  {c.paid ? (c.disputed ? 'После спора' : 'Принят') : c.disputed ? 'Спор' : 'Ждёт приёмки'}
                </small>
              </strong>
              {o.replicas.map((r, i) => {
                const amount = c.paid ? cash(c.paid[i]) : '—'
                const detail =
                  c.correct[i] !== vault.sample
                    ? 'Осмотр не прошёл'
                    : c.full[i] === false
                      ? 'Ошибка сверки'
                      : 'Осмотр пройден'
                return (
                  <span
                    key={r.operator}
                    data-key={r.operator}
                    role="cell"
                    aria-label={['Интервал ' + c.interval, r.operator, amount, detail].join(' · ')}
                  >
                    {amount}
                    <small>{detail}</small>
                  </span>
                )
              })}
              <span role="cell" data-key="Всего">
                {c.paid ? cash(c.paid[0] + c.paid[1]) : '—'}
              </span>
            </div>
          ))}
        <div className="sw-line sw-total" role="row">
          <strong role="rowheader">Итого</strong>
          {o.replicas.map((r, i) => (
            <span
              role="cell"
              key={r.operator}
              data-key={r.operator}
              aria-label={['Итого', r.operator, cash(o.earnings[i])].join(' · ')}
            >
              {cash(o.earnings[i])}
            </span>
          ))}
          <span role="cell" data-key="Всего">
            {cash(earned(o))}
          </span>
        </div>
      </div>
      {o.checks.length > 6 && <Paginator page={page} limit={6} total={o.checks.length} setPage={turn} />}
      <div className="rw-pad rw-muted">
        {pending && <p>До приёмки деньги остаются в резерве. </p>}
        <p>
          Плата за проверки и комиссии в расчёт не входят. За пропавшую реплику хранитель не получает оплату
          за этот интервал.
        </p>
      </div>
    </Block>
  )
}

export function Billing({ o, vault, propose, advance, disabled }) {
  const { s } = useSession()
  const closed = ended(o)
  const dispute = o.phase === 'disputed'
  const complete = closed && o.inspection?.disputed
  return (
    <>
      <FileHead {...{ o, vault }} />
      <Stats
        items={[
          ['В резерве', <Money n={o.held} />, 'Из ' + cash(o.funded), LockKeyIcon],
          ['Выплачено', <Money n={earned(o)} />, 'Оба хранителя', CoinsIcon, 'purple'],
          [
            'Возврат',
            <Money n={o.returned} />,
            closed ? 'В кошелёк' : 'После расчёта',
            HandCoinsIcon,
            'teal',
          ],
          ['Свободно', <Money n={s.data.account.available} />, 'Кошелёк Studio 01', WalletIcon, 'orange'],
        ]}
      />
      {!closed && <StageBar {...{ o, advance, disabled }} />}
      {dispute && (
        <Notice
          tone="orange"
          title="Ждём ответы хранителей"
          action={
            <To page="recovery" order={o}>
              Получить файл
            </To>
          }
        >
          Выдача открыта. До сбора ответов заблокировано {cash(o.held)}.
        </Notice>
      )}
      {complete && (
        <Notice tone="green" title="Ответы собраны. Выдача закрыта.">
          По решению спора за интервал {o.interval} хранители получили {cash(o.inspection.paid[0])} и{' '}
          {cash(o.inspection.paid[1])}. В кошелёк вернулось {cash(o.returned)}.
        </Notice>
      )}
      <div className="rw-split">
        <div className="rw-stack">
          <Statement {...{ o, vault }} />
          <div className="rw-between">
            <To page="replicas" order={o}>
              Проверки реплик
            </To>
            <AppLink page={'wallet/storage/' + o.id}>Журнал в Desktop</AppLink>
          </div>
        </div>
        <Block title={closed ? 'Итог заказа' : 'Отмена заказа'} extra={<Badge value={stage(o)} />}>
          <div className="rw-stack">
            <div>
              <strong>{deadline(o)}</strong>
              <p className="rw-muted">
                {closed
                  ? o.localCopy
                    ? 'В Desktop осталась копия из попытки ' + o.localCopy + '.'
                    : 'Выдача закрыта. Desktop не получил копию.'
                  : dispute
                    ? 'Пока хранители отвечают, вы можете получить файл. После сбора ответов кошелёк вернёт остаток.'
                    : 'Примите текущий интервал. Если откроете спор, выдача закончится при сборе ответов.'}
              </p>
            </div>
            <Pairs
              items={
                closed
                  ? [
                      ['Начальный резерв', cash(o.funded)],
                      ['Итоговые расходы', cash(earned(o))],
                      ['Вернулось', cash(o.returned)],
                    ]
                  : [
                      ['Уже выплачено', cash(earned(o))],
                      ['Максимум за интервал', cash(2 * vault.rate)],
                      ['Минимальный возврат', cash(repayment(o, vault.rate))],
                    ]
              }
            />
            {!closed && !o.cancelled && !dispute && (
              <p>Desktop запросит подтверждение. Начатый интервал сохранится. Новых интервалов не будет.</p>
            )}
            {!closed && o.cancelled && (
              <Notice>Desktop подтвердил отмену. Новые интервалы не начнутся.</Notice>
            )}
            {!closed && !o.cancelled && !dispute && (
              <Btn
                icon={XCircleIcon}
                disabled={disabled || reading(o)}
                onClick={() => propose({ kind: 'cancel', order: o.id })}
              >
                Запросить отмену
              </Btn>
            )}
            {!closed && finalInterval(o) && (
              <To page="recovery" order={o}>
                Восстановить до закрытия
              </To>
            )}
            {closed && <Btn href={route('storage')}>К файлам</Btn>}
          </div>
        </Block>
      </div>
    </>
  )
}
