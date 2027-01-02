import { useState, useEffect } from 'react'
import {
  ArrowRightIcon,
  ArrowsClockwiseIcon,
  CaretRightIcon,
  CheckIcon,
  CopyIcon,
  DownloadSimpleIcon,
  FlaskIcon,
  GitBranchIcon,
  ListChecksIcon,
  PlayIcon,
  SlidersHorizontalIcon,
} from '@phosphor-icons/react'
import { Header, Card, Badge, Dialog } from '../../Workspace.jsx'
import { saveFile, Rows } from '../../Details.jsx'
import { useSim } from '../../session.jsx'
import { Field, Glyph, Jump, More, Empty } from '../parts.jsx'
import { MoneyField } from '../MarketInputs.jsx'
import { cash, stages, number } from '../model.js'
import {
  rules,
  explain,
  bounded,
  queueFields,
  testFields,
  moneyFields,
  topologies,
  devices,
  request,
} from './model.js'
import { Queue } from './Queue.jsx'
import { Readiness, Owners, Risk } from './Experiments.jsx'
import { Runner } from './Runner.jsx'
import { Parameters } from './Parameters.jsx'

function usePreview(spec, order) {
  const [data, set] = useState(null)
  const [error, fail] = useState('')
  const [attempt, retry] = useState(0)
  const key = JSON.stringify({ spec, order })
  useEffect(() => {
    const controller = new AbortController()
    fail('')
    const timer = setTimeout(() => {
      request('admission', JSON.parse(key), controller.signal)
        .then((value) => {
          if (!controller.signal.aborted) set({ key, value })
        })
        .catch((e) => {
          if (!controller.signal.aborted)
            fail(
              e instanceof TypeError
                ? 'Нет связи с симулятором.'
                : e instanceof SyntaxError
                  ? 'Симулятор вернул неполный расчёт.'
                  : e.message,
            )
        })
    }, 60)
    return () => {
      clearTimeout(timer)
      controller.abort()
    }
  }, [key, attempt])
  return { data: data?.value, pending: data?.key !== key, error, retry: () => retry((v) => v + 1) }
}

function Settings({ close, model }) {
  const [s, set] = useState(model.spec)
  return (
    <Dialog
      title="Параметры опыта"
      close={close}
      footer={
        <>
          <button className="btn" onClick={close}>
            Назад
          </button>
          <button className="btn primary" form="al-settings">
            Применить к копии
          </button>
        </>
      }
    >
      <form
        id="al-settings"
        className="fa-stack"
        onSubmit={(e) => {
          e.preventDefault()
          model.inspect(s)
          close()
        }}
      >
        <p>
          Параметры меняют только расчёт в этом окне. Чтобы увидеть результат во всех приложениях, начните
          запуск.
        </p>
        <Field title="Правило допуска" value={s.rule} values={rules} set={(rule) => set({ ...s, rule })} />
        <Field
          title="Владельцы и оборудование"
          value={s.topology}
          values={topologies}
          set={(topology) => set({ ...s, topology })}
        />
        <h3>Очередь и места</h3>
        <Parameters fields={queueFields} spec={s} set={set} />
        <h3>Проба готовности</h3>
        <Field
          title="Профиль Aurora 01"
          value={s.device}
          values={devices}
          set={(device) => set({ ...s, device })}
        />
        <Parameters fields={testFields} spec={s} set={set} />
        <h3>Условия заказа</h3>
        <Parameters fields={moneyFields} spec={s} set={set} />
      </form>
    </Dialog>
  )
}
function Start({ close, model, branch = false }) {
  const { send, ready, state } = useSim()
  const { spec: s, current } = model
  const [rule, choose] = useState(s.rule === 'j1' ? 'hybrid' : 'j1')
  const [risk, limit] = useState(s.risk)
  const submit = async (action) => {
    if (await send(action)) {
      close()
      location.hash = '#/admission'
    }
  }
  return (
    <Dialog
      title={branch ? 'Ветка до подтверждения' : 'Общий запуск'}
      close={close}
      footer={
        <>
          <button className="btn" onClick={close}>
            Назад
          </button>
          {branch ? (
            <button className="btn primary" disabled={!ready} form="al-branch">
              Создать ветку
            </button>
          ) : (
            <>
              <button
                className="btn"
                disabled={!ready}
                onClick={() => submit({ type: 'admission', spec: s, example: false })}
              >
                Пройти по шагам
              </button>
              <button
                className="btn primary"
                disabled={!ready}
                onClick={() => submit({ type: 'admission', spec: s, example: true })}
              >
                Открыть пример
              </button>
            </>
          )}
        </>
      }
    >
      <div className="fa-stack">
        <Rows
          items={[
            ['Заказ', 'B201 · Blender · 100 кадров'],
            ['Опытные GPU', s.workers],
            ['Новички с GPU', s.honest],
            ['Дополнительные заявки', number(s.empty)],
            ['Правило', rules[s.rule]],
            ['Резерв', cash(current.budget)],
          ]}
        />
        {branch ? (
          <form
            id="al-branch"
            className="fa-stack"
            onSubmit={(e) => {
              e.preventDefault()
              submit({ type: 'forkAdmission', rule, risk })
            }}
          >
            <Field title="Новое правило" value={rule} values={rules} set={choose} />
            <MoneyField label="Лимит риска" amount={risk} min={0} max={100} change={limit} />
            <small>
              {bounded(rule)
                ? 'Сервер ограничит сумму проб и срывов.'
                : 'Лимит служит ориентиром для сравнения.'}
            </small>
            <p>Ветка сохранит ноды и ставку. Подтвердите новый резерв в Desktop.</p>
          </form>
        ) : (
          <>
            <b>Пройти по шагам</b>
            <p>
              Подключите Aurora 01 в Desktop. Укажите ставку в Operator. Создайте заказ в Web и подтвердите
              резерв в Desktop.
            </p>
            <b>Открыть пример</b>
            <p>
              Модель выполнит эти шаги и остановит часы на первой выдаче. Для общего запуска она возьмёт
              первый заказ опыта.
            </p>
          </>
        )}
        <small>
          Все окна переключатся на новый запуск. Запуск №{state.run} останется в истории. Все суммы условны.
        </small>
      </div>
    </Dialog>
  )
}

function useBidReview(spec) {
  const { state, ready, send } = useSim()
  const [accepted, accept] = useState(spec.bid)
  const current = state.net.admission.spec.bid
  const closed = state.net.orders.length > 0
  const changed = current !== accepted
  return {
    current,
    accept,
    send,
    closed,
    changed,
    ready: ready && !closed && !changed && spec.bid === current,
  }
}

function Bid({ close, spec }) {
  const [rate, set] = useState(spec.bid)
  const { send, ready, closed, changed, current, accept } = useBidReview(spec)
  return (
    <Dialog
      title="Заявка Aurora 01"
      close={close}
      footer={
        <>
          <button className="btn" onClick={close}>
            Назад
          </button>
          <button form="al-bid" className="btn primary" disabled={!ready}>
            Опубликовать ставку
          </button>
        </>
      }
    >
      <form
        id="al-bid"
        className="fa-stack"
        onSubmit={async (e) => {
          e.preventDefault()
          if (ready && (await send({ type: 'edit', edit: { type: 'labBid', rate } }))) close()
        }}
      >
        <b>RTX 4080 · 16 ГБ · Blender Cycles</b>
        {closed ? (
          <p role="alert">Заказ уже создан. Ставку изменить нельзя.</p>
        ) : (
          changed && (
            <p role="alert" className="al-error">
              Ставка изменилась в другом окне. Сейчас она равна {cash(current)}.{' '}
              <button
                type="button"
                className="nl-jump"
                onClick={() => {
                  set(current)
                  accept(current)
                }}
              >
                Загрузить ставку
              </button>
            </p>
          )
        )}
        <MoneyField label="Ставка за кадр" amount={rate} change={set} max={0.2} />
        <p>Опытные исполнители предлагают 0,15 ORV. При более высокой ставке Aurora уступит им кадр.</p>
      </form>
    </Dialog>
  )
}
function Order({ close, spec }) {
  const { send, ready, closed, changed, current, accept } = useBidReview(spec)
  const [rule, choose] = useState(spec.rule)
  const [risk, limit] = useState(spec.risk)
  const { data, pending, error } = usePreview({ ...spec, rule, risk: risk || 0 }, 1)
  const quote = data?.comparison.find((c) => c.rule === rule)
  return (
    <Dialog
      title="Заказ B201 · Blender"
      close={close}
      footer={
        <>
          <button className="btn" onClick={close}>
            Назад
          </button>
          <button className="btn primary" form="al-order" disabled={!ready || pending}>
            Отправить в Desktop
          </button>
        </>
      }
    >
      <form
        id="al-order"
        className="fa-stack"
        onSubmit={async (e) => {
          e.preventDefault()
          if (ready && !pending && (await send({ type: 'edit', edit: { type: 'labOrder', rule, risk } })))
            close()
        }}
      >
        <b>Лунный мост · 100 кадров · 1920 × 1080</b>
        {closed ? (
          <p role="alert">Заказ уже создан в другом окне.</p>
        ) : (
          changed && (
            <p role="alert" className="al-error">
              Ставка изменилась. Aurora 01 запрашивает {cash(current)} за кадр.{' '}
              <button type="button" className="nl-jump" onClick={() => accept(current)}>
                Принять новую ставку
              </button>
            </p>
          )
        )}
        <Field title="Правило для заказа" values={rules} value={rule} set={choose} />
        <MoneyField label="Лимит риска на заказ" min={0} max={100} amount={risk} change={limit} />
        <small>
          {bounded(rule)
            ? 'Лимит включает пробы и срывы аренды.'
            : 'Для жёсткого ограничения выберите «Лимит риска» или «Гибридное».'}
        </small>
        {error ? (
          <p role="alert">{error}</p>
        ) : quote && !pending ? (
          <Rows
            items={[
              ['Ставка Aurora 01', cash(data.spec.bid)],
              ['Предел за кадр', cash(data.rates.ceiling)],
              ['Проверка и комиссия', cash(data.rates.verify + data.rates.fee)],
              ['Запас на риск', cash(quote.exposure)],
              ['Итого к резерву', cash(quote.budget)],
            ]}
          />
        ) : (
          <small>Обновляем расчёт…</small>
        )}
        <p>До подтверждения средства останутся на счёте. После закрытия заказа кошелёк вернёт остаток.</p>
      </form>
    </Dialog>
  )
}

function Workflow({ model, dialog, open }) {
  const { state: s, role, ready, send } = useSim()
  const { live, job, spec, shared } = model
  if (!shared) return null
  const steps = ['Подключение', 'Проба GPU', 'Ставка', 'Заказ', 'Резерв', 'Рендер', 'Выплата']
  const stage = !live.gpu
    ? 0
    : !live.reading
      ? 1
      : !live.offered
        ? 2
        : !job
          ? 3
          : job.state === 'approval'
            ? 4
            : job.state === 'active'
              ? 5
              : 6
  const closed = ['cancelled', 'declined'].includes(job?.state)
  const owner = ['desktop', 'desktop', 'operator', 'web', 'desktop', 'simulator', 'simulator'][stage]
  const captions = [
    'Подключить RTX 4080',
    'Проверить GPU',
    'Задать ставку',
    'Создать заказ',
    'Проверить резерв',
    'Следующий раунд',
    'Разобрать итог',
  ]
  const paths = { desktop: 'Desktop', operator: 'Operator', web: 'Web', simulator: 'Simulator' }
  const prompts = [
    'Подключите Aurora 01 в Desktop.',
    'Проверьте, как Aurora 01 отвечает на тестовую задачу.',
    (live.reading?.passed ? 'Проба прошла. ' : 'Проба не прошла. Для опыта можно продолжить. ') +
      'Опубликуйте ставку в Operator.',
    'Ставка Aurora 01 — ' + cash(spec.bid) + '. Задайте условия заказа в Web.',
    'Подтвердите резерв ' + cash(job?.budget || 0) + ' в Desktop.',
    'Раунд ' +
      live.round +
      ' · оплачено ' +
      (job?.paid || 0) +
      ' из 100 кадров · срывов ' +
      s.net.stats.expired,
    'Заказ ' +
      (stages[job?.state] || '').toLowerCase() +
      ' · выплаты ' +
      cash(job?.spent || 0) +
      ' · возврат ' +
      cash(job?.returned || 0),
  ]
  function act() {
    if (stage < 2) return send({ type: 'edit', edit: { type: stage ? 'labTest' : 'labConnect' } })
    if (stage === 2) return dialog('bid')
    if (stage === 3) return dialog('order')
    if (stage === 4) return open('order', 1)
    if (stage === 5) return send({ type: s.playing ? 'pause' : 'nextLease' })
    location.hash = '#/risk'
  }
  return (
    <section className="al-workflow" aria-label="Шаги общего запуска">
      <div className="al-steps">
        {steps.map((name, i) => (
          <div key={name} className={i === stage ? 'here' : i < stage ? 'done' : ''}>
            <span>{i < stage ? <CheckIcon weight="bold" size={13} /> : i + 1}</span>
            {i === 6 && closed ? 'Закрыт' : name}
          </div>
        ))}
      </div>
      <div className="al-line">
        <div>
          <b>{prompts[stage]}</b>
          {job && (
            <button className="nl-jump" onClick={() => open('order', 1)}>
              Заказ B201 <CaretRightIcon />
            </button>
          )}
        </div>
        {live.offered && !job && role === 'operator' && (
          <button className="btn" disabled={model.pending} onClick={() => dialog('bid')}>
            Изменить ставку
          </button>
        )}
        {stage === 6 ? (
          <More to={model.page === 'risk' ? 'admission' : 'risk'}>
            {model.page === 'risk' ? 'К очереди' : 'Итог заказа'}
          </More>
        ) : owner === role ? (
          <button disabled={!ready || model.pending} className="btn primary" onClick={act}>
            {stage === 5 && s.playing ? 'Приостановить' : captions[stage]}
            <ArrowRightIcon size={16} />
          </button>
        ) : (
          <Jump to={owner + '/admission'} primary>
            Открыть {paths[owner]}
          </Jump>
        )}
      </div>
    </section>
  )
}

function Compare({ model }) {
  const { data, spec, adjust } = model
  return (
    <Card title="Семь правил на одних данных" extra={<Badge>{number(spec.orders)} × 100 кадров</Badge>}>
      <p className="mx-note">
        Seed {spec.seed} · Охват за весь опыт. Время и риск показывают худший заказ. Выберите правило для
        разбора копии.
      </p>
      <div className="al-table al-comparison">
        <div className="al-columns">
          <span>Правило · v{spec.version}</span>
          <span>С работой</span>
          <span>Срывы</span>
          <span>Время</span>
          <span>Риск, ORV</span>
        </div>
        {data.comparison.map(({ rule, stats: m }) => (
          <button key={rule} aria-pressed={spec.rule === rule} onClick={() => adjust({ rule })}>
            <strong>{rules[rule]}</strong>
            <span data-label="С работой">
              {m.reached} / {spec.honest}
            </span>
            <span data-label="Срывы">{number(m.missed)}</span>
            <span data-label="Время">{m.worst} L</span>
            <span data-label="Риск, ORV">{cash(m.worstRisk, false)}</span>
          </button>
        ))}
      </div>
    </Card>
  )
}

const panels = { admission: Queue, readiness: Readiness, owners: Owners, risk: Risk, runner: Runner }
export function AdmissionLab({ open, page, title, showClock }) {
  const { state: s, role } = useSim()
  const live = s.net.admission
  const [draft, setDraft] = useState(null)
  const [modal, dialog] = useState('')
  const [order, choose] = useState(1)
  const [cursor, seek] = useState(null)
  const [selected, pick] = useState(null)
  const [origin, setOrigin] = useState('')
  const { data, pending, error, retry } = usePreview(draft || live?.spec || null, order)
  // Keep open price dialogs mounted for explicit review, but never attach a stale
  // copy's node numbers, projected payments or actions to the shared order.
  const common = !!live && !draft && order === 1
  const waiting = common && pending
  const shared = common && !pending
  useEffect(() => {
    showClock(shared && page !== 'runner')
    return () => showClock(false)
  }, [showClock, shared, page])
  const close = () => dialog('')
  function inspect(spec, source = '') {
    setDraft(spec)
    choose(1)
    seek(null)
    pick(null)
    setOrigin(source)
  }
  if (!data)
    return (
      <>
        <Header title={title} />
        {error ? (
          <button className="btn" onClick={retry}>
            {error} Повторить
          </button>
        ) : (
          <Empty>Рассчитываем очередь…</Empty>
        )}
      </>
    )
  const { spec, trial, comparison } = data
  const current = comparison.find((c) => c.rule === spec.rule)
  const job = shared ? s.net.orders[0] : null
  const sim = role === 'simulator'
  const adjust = (change) => inspect({ ...spec, ...change })
  const model = {
    page,
    time: s.net.time,
    live,
    job,
    shared,
    open,
    spec,
    data,
    trial,
    current,
    adjust,
    inspect,
    pending,
    selected,
    pick,
    cursor,
    seek,
    dialog,
    changeOrder: (value, id = null) => {
      choose(value)
      seek(null)
      pick(id)
    },
  }
  const Panel = panels[page]
  const detail = page !== 'runner'
  const save = () =>
    saveFile(
      new Blob(
        [
          JSON.stringify({
            admission: spec,
            order: trial.order,
            stats: current.stats,
            trial,
            outcomes: data.outcomes,
          }),
        ],
        {
          type: 'application/json',
        },
      ),
      'Orvion-' + spec.rule + '-' + spec.seed + '-' + trial.order + '.json',
    )
  return (
    <>
      <Header
        title={title}
        subtitle={
          waiting
            ? 'Общий запуск №' + s.run
            : detail
              ? 'Blender · 100 кадров · ' +
                (shared ? 'Запуск №' + s.run : 'Расчёт на копии') +
                ' · seed ' +
                spec.seed
              : 'Сравнение правил на одинаковых данных · Отдельно от кошелька'
        }
      >
        {sim && page === 'admission' && <More to="runner">Серии опытов</More>}
        <button className="btn" disabled={pending} onClick={() => dialog('settings')}>
          <SlidersHorizontalIcon size={17} />
          Параметры
        </button>
        {sim && detail && shared && job && (
          <button className="btn" disabled={pending} onClick={() => dialog('branch')}>
            <GitBranchIcon size={17} />
            Ветка
          </button>
        )}
        {sim && detail && (
          <button className="btn primary" disabled={pending} onClick={() => dialog('start')}>
            <PlayIcon size={15} weight="fill" />
            Новый запуск
          </button>
        )}
      </Header>
      <div className="al-lab">
        {error && (
          <div className="al-error" role="alert">
            {error}{' '}
            <button className="nl-jump" onClick={retry}>
              Повторить
            </button>{' '}
            {!common && (
              <button className="nl-jump" onClick={() => inspect(null)}>
                Сбросить условия
              </button>
            )}
          </div>
        )}
        {waiting && !error && <Empty>Загружаем общий расчёт…</Empty>}
        {detail && !waiting && (
          <div className="fa-pick al-tools">
            <Glyph icon={FlaskIcon} />
            <select
              aria-label="Правило допуска"
              value={spec.rule}
              disabled={pending}
              onChange={(e) => adjust({ rule: e.target.value })}
            >
              {Object.entries(rules).map(([id, value]) => (
                <option key={id} value={id}>
                  {value} · v{spec.version}
                </option>
              ))}
            </select>
            <span className="fa-pick-meta">
              Опытные GPU · {spec.workers} &nbsp; Новички · {spec.honest} &nbsp; Доп. заявки ·{' '}
              {number(spec.empty)}
            </span>
            {draft || order !== 1 ? (
              <button className="nl-jump" onClick={() => inspect(null)}>
                <ArrowsClockwiseIcon size={16} />
                {live ? 'Вернуться к запуску' : 'Базовый пример'}
              </button>
            ) : shared ? (
              <Badge tone="green">Общие данные</Badge>
            ) : (
              <Badge>Пример</Badge>
            )}
            {pending && <small role="status">Пересчёт…</small>}
            <button className="nl-jump al-right" onClick={save} disabled={pending}>
              <DownloadSimpleIcon size={16} />
              JSON опыта
            </button>
          </div>
        )}
        {detail && origin && (
          <div className="fa-verdict">
            <Glyph icon={CopyIcon} />
            <div>
              <b>{origin}</b>
              <p className="mx-note">Вы разбираете копию. Общий заказ не изменился.</p>
            </div>
            <More to="runner">К серии</More>
          </div>
        )}
        {detail && <Workflow model={model} open={open} dialog={dialog} />}
        {detail &&
          shared &&
          s.summary.parent &&
          s.history.find((h) => h.id === s.summary.parent)?.admission && <Source model={model} />}
        {!sim && !live && (
          <div className="fa-verdict">
            <Glyph icon={ListChecksIcon} />
            <div>Откройте запуск допуска в Simulator. Все окна получат один заказ.</div>
            <Jump to="simulator/admission">Simulator</Jump>
          </div>
        )}
        {!waiting && <Panel model={model} />}
        {!waiting && ['admission', 'risk'].includes(page) && <Compare model={model} />}
        {detail && !waiting && (
          <div className="al-foot">
            <small>
              Модель v{spec.version} · {explain[spec.rule]}
            </small>
            <More
              to={
                {
                  admission: 'readiness',
                  readiness: 'owners',
                  owners: 'risk',
                  risk: sim ? 'runner' : 'admission',
                }[page]
              }
            >
              {
                {
                  admission: 'Готовность GPU',
                  readiness: 'Владельцы',
                  owners: 'Риск заказчика',
                  risk: sim ? 'Серии опытов' : 'Очередь допуска',
                }[page]
              }
            </More>
          </div>
        )}
      </div>
      {modal === 'settings' && <Settings close={close} model={model} />}
      {['branch', 'start'].includes(modal) && (
        <Start close={close} model={model} branch={modal === 'branch'} />
      )}
      {modal === 'bid' && <Bid close={close} spec={spec} />}
      {modal === 'order' && <Order close={close} spec={spec} />}
    </>
  )
}
function Source({ model }) {
  const { state: s, role } = useSim()
  const base = s.history.find((h) => h.id === s.summary.parent)
  const b = base.admission
  return (
    <div className="fa-verdict">
      <Glyph icon={GitBranchIcon} />
      <div>
        <b>
          Исходный запуск №{base.id} · {rules[b.spec.rule]}
        </b>
        <p className="mx-note">
          {base.stats.paid} / 100 оплачено · срывов {base.stats.expired} · риск {cash(b.riskUsed)}. Сейчас{' '}
          {rules[model.spec.rule]} · срывов {s.net.stats.expired} · риск {cash(model.live.riskUsed)}.
        </p>
      </div>
      {role === 'simulator' ? (
        <More to="results">Сравнить запуски</More>
      ) : (
        <Jump to="simulator/results">Сравнить запуски</Jump>
      )}
    </div>
  )
}
