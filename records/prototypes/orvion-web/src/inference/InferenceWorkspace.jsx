import { useEffect, useState } from 'react'
import {
  CaretRightIcon,
  CoinsIcon,
  CpuIcon,
  DesktopIcon,
  GitDiffIcon,
  ListChecksIcon,
  PlusCircleIcon,
  ReceiptIcon,
  ShieldCheckIcon,
  StackIcon,
  VaultIcon,
  WarningCircleIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Empty, Modal, Notice, Pairs, Paginator, useSession } from '../ui.jsx'
import { Block, Head, Money, Stats, Switch } from '../render/parts.jsx'
import { inferencePages, route } from '../render/domain.js'
import { cash } from '../../../orvion-simulator/ui/network/model.js'
import {
  models,
  pointer,
  runById,
  runId,
  spent,
  stage,
} from '../../../orvion-simulator/ui/network/inference.js'
import { Action, Demo, Profile, Related, RunHead } from './parts.jsx'
import { NewRun } from './NewRun.jsx'
import { Progress, Settlement } from './Run.jsx'
import { Compare, TokenPairs, Ribbon } from './Compare.jsx'
import './inference.css'

const icons = [CpuIcon, PlusCircleIcon, ListChecksIcon, GitDiffIcon, ReceiptIcon]
export function InferenceLinks() {
  const { s, r, close } = useSession()
  const orders = s?.data?.inference?.orders || []
  const selected = runById(orders, r.launch)
  return (
    <div className="nav-group cw-nav">
      <h2>Инференс</h2>
      {Object.entries(inferencePages)
        .slice(0, r.inference ? 5 : 1)
        .map(([p, label], i) => {
          const Icon = icons[i]
          return (
            <a
              key={p}
              className="nav-item"
              aria-current={p === r.page ? 'page' : undefined}
              onClick={close}
              href={route(p, selected?.id, p === 'inference' ? { order: selected?.id } : {})}
            >
              <Icon size={20} weight={p === r.page ? 'duotone' : 'regular'} />
              <span>{label}</span>
              {p === 'inference' &&
                (orders.length ? <b>{orders.length}</b> : !r.inference && <CaretRightIcon size={15} />)}
            </a>
          )
        })}
    </div>
  )
}

export function InferenceHelp() {
  const { close, s, pair } = useSession()
  return (
    <Modal title="Сверить 512 токенов" eyebrow="Web 0.5 · Инференс" close={close}>
      <div className="rw-stack">
        <ol className="rw-guide">
          <li>Подключите Desktop по коду. Оставьте обе вкладки открытыми.</li>
          <li>
            Создайте запуск Lyra 7B с seed 42. В Desktop выберите «Краткая сводка». Проведите пробу и
            подтвердите резерв.
          </li>
          <li>В Web выполните девять запросов. Сдайте последний ответ и подтвердите его доступность.</li>
          <li>Повторите запрос на другом узле. Сравните токены на позиции 512.</li>
          <li>Откройте расчёт. Получите решение по спору и начните вторую попытку.</li>
          <li>Повторите сверку. Получите ответ в Desktop и проверьте выплату после срока возражения.</li>
        </ol>
        <Notice>
          Для другого опыта смените сценарий в Simulator до сдачи последнего ответа. В опыте нет реальных
          моделей и платежей.
        </Notice>
        {s?.linked ? (
          <Btn kind="primary" href={route('inference')} onClick={close}>
            К запускам
          </Btn>
        ) : (
          <Btn kind="primary" onClick={pair}>
            Подключить Desktop
          </Btn>
        )}
      </div>
    </Modal>
  )
}

// A labelled, interactive example only. No data from a paired account.
function Example() {
  const [kind, choose] = useState('last')
  const changed = kind === 'last'
  return (
    <div className="iw-example">
      <div className="iw-sample panel rw-stack">
        <div className="rw-between">
          <strong>Запрос №10</strong>
          <Switch
            value={kind}
            choose={choose}
            items={{ last: 'Ошибка', clean: 'Совпадение' }}
            label="Пример сверки"
          />
        </div>
        <div className="iw-line" aria-live="polite">
          <b>
            {changed ? 511 : 512} <small>/ 512</small>
          </b>
          <Badge value={changed ? ['Различие №512', 'red'] : ['Все ID совпали', 'green']} />
        </div>
        <Ribbon differences={changed ? [512] : []} size={512} />
        <TokenPairs
          rows={[
            [510, 328, 328],
            [511, 715, 715],
            [512, changed ? 461 : 416, 416],
          ]}
          focus={512}
        />
      </div>
    </div>
  )
}

function Intro({ v }) {
  const { r, s, show } = useSession()
  return (
    <>
      <Head
        title={inferencePages[r.page]}
        caption={'Инференс · ' + (s.linked ? s.data.account.name : 'Открытый пример') + ' · Тестовые данные'}
      >
        <Action />
      </Head>
      {s.public.admission ? (
        <Notice tone="orange">Для инференса нужен обычный запуск Simulator вне Admission Lab.</Notice>
      ) : (
        v && <Profile v={v} />
      )}
      {!s.linked && r.page !== 'inference' && (
        <Notice>
          Подключите Desktop, чтобы открыть {r.page === 'inferenceNew' ? 'форму запуска' : 'данные заказа'}.
          Доступ нужен только для своей студии.
        </Notice>
      )}
      <div className="cw-intro">
        <div className="cw-description">
          <span className="cw-label">
            <CpuIcon size={19} weight="duotone" />
            Проверка инференса
          </span>
          <h2>Найдите один неверный токен из 512</h2>
          <p>
            Закажите десять ответов модели. Сравните последний ответ с повтором на другой ноде. При
            расхождении спор задержит оплату только одного запроса.
          </p>
          <div className="cw-facts">
            <span>Lyra 7B</span>
            <span>10 запросов</span>
            <span>Без кеша</span>
          </div>
        </div>
        <Example />
      </div>
      <div className="cw-steps">
        {[
          [
            DesktopIcon,
            'Проверьте вход',
            'Выберите модель в Web. Проведите бесплатную пробу в Desktop и подтвердите резерв.',
          ],
          [
            GitDiffIcon,
            'Сравните два ответа',
            'Сначала проверьте профиль ноды. Сверьте длину и каждый номер токена.',
          ],
          [
            ShieldCheckIcon,
            'Проверьте выплату',
            'Проследите за решением по спору и повторной попыткой. Сверьте расходы и возврат с кошельком.',
          ],
        ].map(([Icon, title, text], i) => (
          <div key={title}>
            <div className="cw-step-icon">
              <Icon size={22} weight="duotone" />
              <small>0{i + 1}</small>
            </div>
            <h3>{title}</h3>
            <p>{text}</p>
          </div>
        ))}
      </div>
      <div className="rw-between">
        <span className="rw-muted">
          {s.linked && !s.public.admission ? 'В этой студии пока нет запусков. ' : ''}Пример не меняет баланс.
          Реальные веса и GPU не нужны.
        </span>
        <Btn onClick={() => show('help')}>Как пройти пример</Btn>
      </div>
    </>
  )
}

function Runs({ v, o }) {
  const { r, s } = useSession()
  const items = [...v.orders].reverse()
  const index = items.indexOf(o)
  const page = Math.floor(index / 6) + 1
  const total = v.totals
  const disputes = items.filter((row) => row.phase === 'disputed')
  const open = items.filter((row) => row.totals.held)
  const go = (item) => route('inference', 0, { order: item.id })
  return (
    <>
      <Head
        title={inferencePages[r.page]}
        caption={'Инференс · ' + s.data.account.name + ' · Тестовые данные'}
      >
        <Action />
      </Head>
      <Profile v={v} />
      <Stats
        items={[
          ['Запуски', items.length, 'открыто ' + open.length, StackIcon],
          ['В резерве', <Money n={total.held} />, 'на инференс', VaultIcon, 'violet'],
          [
            'Споры',
            disputes.length,
            'открыто сейчас',
            WarningCircleIcon,
            disputes.length ? 'orange' : 'green',
            disputes.length ? route('settlement', disputes[0].id) : undefined,
          ],
          ['Расходы', <Money n={spent(total)} />, 'включая проверки', CoinsIcon, 'green'],
        ]}
      />
      <div className="rw-split">
        <Block title="Все запуски" cls="rw-flush" extra={<small>Сначала новые</small>}>
          <div className="iw-list">
            {items.slice((page - 1) * 6, page * 6).map((row) => (
              <a
                key={row.id}
                className="iw-order"
                aria-current={row.id === o.id ? 'true' : undefined}
                href={go(row)}
              >
                <span>
                  <strong>
                    {runId(row.id)} · {models[row.model].name}
                  </strong>
                  <small>
                    Seed {row.passport.seed} · Оплачено {row.paid} из {v.count}
                  </small>
                </span>
                <Badge value={stage(row)} />
                <span>
                  <strong>{cash(row.totals.held)}</strong>
                  <small>в резерве</small>
                </span>
                <CaretRightIcon size={16} />
              </a>
            ))}
          </div>
          {items.length > 6 && (
            <Paginator
              page={page}
              limit={6}
              total={items.length}
              setPage={(p) => (location.hash = go(items[(p - 1) * 6]))}
              unit="запусков"
            />
          )}
        </Block>
        <Block title={'Заказ ' + runId(o.id)} extra={<Badge value={stage(o)} />}>
          <div className="rw-stack">
            <div className="iw-ten" aria-label="Состояния десяти запросов">
              {o.units.map((u) => (
                <a
                  href={route('compare', o.id, { unit: u.id })}
                  key={u.id}
                  className={u.attempts.at(-1)?.phase || ''}
                  aria-label={
                    'Запрос №' +
                    u.id +
                    ' · ' +
                    (u.attempts.length ? stage(u.attempts.at(-1))[0] : 'Без назначения')
                  }
                >
                  {u.id}
                </a>
              ))}
            </div>
            <Pairs
              items={[
                [models[o.model].name, 'Seed ' + o.passport.seed],
                ['Запрос №' + v.count, stage(o)[0]],
                ['Оплачено', o.paid + ' из ' + v.count],
                ['Полезные ответы', o.useful],
                ['В резерве', cash(o.totals.held)],
                ['Расходы', cash(spent(o.totals))],
                ['Возврат', cash(o.totals.returned)],
              ]}
            />
            <Btn href={route(pointer(o), o.id)} icon={CaretRightIcon}>
              {inferencePages[pointer(o)]}
            </Btn>
          </div>
        </Block>
      </div>
    </>
  )
}

export function InferenceWorkspace() {
  const { s, r, panel, replaceRoute } = useSession()
  const v = s.data?.inference
  const o = runById(v?.orders || [], r.launch)
  const proposed = r.page === 'inferenceNew' ? r.ticket : null
  const pending = proposed && s.pending?.ticket === proposed && s.pending.edit.run?.terms.kind === 'launch'
  const receipt =
    proposed && v?.receipts.find((rec) => rec.ticket === proposed && rec.terms.kind === 'launch')
  const refused = proposed && s.receipt?.ticket === proposed && s.receipt.status !== 'accepted'
  useEffect(() => {
    if (!v || panel.busy || !proposed) return
    if (receipt) replaceRoute(route('progress', receipt.order))
    else if (refused) replaceRoute(route('inferenceNew'))
  }, [v, proposed, panel.busy, receipt, refused])
  const disabled = panel.busy || !!s.pending
  const propose = (quote) => {
    if (disabled || !s.ticketPrefix || quote.epoch !== v.epoch) return
    const intent = crypto.randomUUID()
    if (quote.terms.kind === 'launch') {
      // A lost status or a reload unmounts this form. Keep its exact receipt reference in this tab's hash.
      replaceRoute(route('inferenceNew', 0, { ticket: s.ticketPrefix + '-inference-' + intent }))
    }
    window.scrollTo(0, 0)
    return panel.send({ type: 'inferencePropose', quote, intent })
  }
  const advance = (kind) => {
    if (!disabled) return panel.send({ type: 'inferenceStep', order: o.id, epoch: v.epoch, event: { kind } })
  }
  const Page = { progress: Progress, compare: Compare, settlement: Settlement }[r.page]
  const missing =
    (r.launch && !o) ||
    (o &&
      ((![0, undefined].includes(r.unit) && !o.units[r.unit - 1]) ||
        (r.attempt && !o.units[(r.unit || v.count) - 1]?.attempts[r.attempt - 1])))
  return (
    <div className="cw iw">
      {!s.inferenceVersion ? (
        <Notice tone="orange">Откройте сборку Simulator 0.5 с Web 0.5.</Notice>
      ) : !s.linked || s.public.admission ? (
        <Intro />
      ) : missing ? (
        <Empty title="Запуск или попытка недоступны" action={<Btn href={route('inference')}>К запускам</Btn>}>
          Проверьте номер заказа, запроса и попытки.
        </Empty>
      ) : proposed && !pending ? (
        panel.busy || receipt || refused ? (
          <p role="status">Сверяем запрос с кошельком…</p>
        ) : (
          <Empty title="Проверьте журнал запусков" action={<Btn href={route('inference')}>К запускам</Btn>}>
            Нет активного черновика или квитанции с этим номером. Сверьте заказы перед повторной отправкой.
          </Empty>
        )
      ) : r.page === 'inferenceNew' ? (
        <NewRun {...{ v, disabled, propose }} own={!!pending} />
      ) : !o ? (
        <Intro v={v} />
      ) : r.page === 'inference' ? (
        <Runs v={v} o={o} />
      ) : (
        <>
          <RunHead v={v} o={o} />
          <Demo {...{ v, o, advance, disabled }} />
          <Page {...{ v, o, disabled, propose }} />
          <Related o={o} />
        </>
      )}
    </div>
  )
}
