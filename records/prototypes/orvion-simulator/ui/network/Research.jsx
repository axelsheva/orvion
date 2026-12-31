import { useState, useEffect } from 'react'
import {
  ArrowsClockwiseIcon,
  ArrowRightIcon,
  CaretRightIcon,
  ChartBarIcon,
  CheckCircleIcon,
  ClockIcon,
  DownloadSimpleIcon,
  FilmStripIcon,
  FlagCheckeredIcon,
  FlaskIcon,
  FunnelIcon,
  GitBranchIcon,
  GraphicsCardIcon,
  ListChecksIcon,
  MedalIcon,
  PlayIcon,
  PlugIcon,
  ShieldWarningIcon,
  SlidersHorizontalIcon,
  UsersThreeIcon,
  WalletIcon,
  WarningCircleIcon,
  WrenchIcon,
} from '@phosphor-icons/react'
import { useSim, endpoint } from '../session.jsx'
import { Badge, Card, Dialog, Header } from '../Workspace.jsx'
import { Bar, Empty, Field, Glyph, KPI, Listing, More, Switch, useResource } from './parts.jsx'
import { cash, number, unit } from './model.js'
import { fraction, routeId, strategies as names, sameSettings as same } from './trading.js'
import { Plot } from './Market.jsx'
import { MoneyField, StudyEditor, validation } from './MarketInputs.jsx'
import {
  aggregate,
  caseOf,
  cases,
  labels,
  metrics,
  dimensions,
  digits,
  score,
  subtitle,
  researchName,
  exportResearch,
  configError,
} from './research.js'

const toPage = (page, id) => '#/' + page + (id ? '/' + id : '')
const experiments = (catalog) => [
  ...catalog.probes.map((r) => r.research),
  ...catalog.scenarios.map((policies) => ({ policies })),
]
function Research({ view, children }) {
  const { state: s } = useSim()
  const [catalog, , error] = useResource('access')
  const [all, , historyError] = useResource('research', s.researchId)
  if (error || historyError) return error || historyError
  if (!catalog || !all) return <Empty>Загружаем расчёты…</Empty>
  return <LoadedResearch {...{ view, catalog, all, children }} />
}

function LoadedResearch({ view, catalog, all, children }) {
  const { state: s, send, ready } = useSim()
  const [busy, setBusy] = useState(false)
  const history = all.filter((item) =>
    view === 'abuse' ? Object.hasOwn(labels, caseOf(item.research)) : item.research.policies,
  )
  // A new entry from another tab must not replace a local draft.
  const route = location.hash
  const preset = route.split('/')[2]
  const [id] = useState(() => (preset ? routeId(2) : history[0]?.id || 0))
  const chosen = history.find((x) => x.id === id)
  const template =
    view === 'abuse' &&
    (catalog.probes.find((r) => caseOf(r.research) === preset) ||
      catalog.scenarios
        .map((policies) => ({ research: { policies } }))
        .find((r) => caseOf(r.research) === preset))
  const result = chosen || template || (view === 'abuse' ? catalog.probes[1] : catalog.example)
  const parent = result.parent && all.find((x) => x.id === result.parent)
  async function run(spec, source, page = view) {
    if (!ready || busy) return
    setBusy(true)
    try {
      if ((await send({ type: 'research', spec, source: source ?? null })) && location.hash === route)
        location.hash = toPage(page, s.researchId + 1)
    } finally {
      setBusy(false)
    }
  }
  return (
    <>
      {!!id && !chosen && (
        <div className="fa-callout">Опыт №{id} отсутствует в истории. Открыт исходный пример.</div>
      )}
      {children({ catalog, all, history, result, parent, run, busy, disabled: !ready || busy, view })}
    </>
  )
}

function SelectResult({ view, result, history, disabled }) {
  return (
    <select
      aria-label="Сохранённый опыт"
      value={result.id || 'example'}
      disabled={disabled}
      onChange={(e) => (location.hash = toPage(view, e.target.value))}
    >
      <option value="example">Исходный пример</option>
      {history.map((x) => (
        <option key={x.id} value={x.id}>
          №{x.id} · {researchName(x.research)}
          {x.parent ? ' · от №' + x.parent : ''}
        </option>
      ))}
    </select>
  )
}
function Exports({ data }) {
  return (
    <>
      {['json', 'csv'].map((ext) => (
        <button className="btn" key={ext} onClick={() => exportResearch(data, ext)}>
          <DownloadSimpleIcon />
          {ext.toUpperCase()}
        </button>
      ))}
    </>
  )
}

function PolicyBars({ rows, metric, selected, pick }) {
  const [, , render] = metrics[metric]
  const max = Math.max(0, ...rows.map((r) => r[metric] ?? 0))
  return (
    <div className="fa-bars">
      {rows.map((r) => (
        <button
          className={'nl-' + r.tone}
          key={r.strategy}
          onClick={() => pick(r.strategy)}
          aria-pressed={selected === r.strategy}
          aria-label={names[r.strategy] + ' · ' + render(r[metric])}
        >
          <span className={'nl-dot nl-' + r.tone}>{names[r.strategy]}</span>
          <Bar tone={r.tone} value={max ? (100 * r[metric]) / max : 0} />
          <b>{render(r[metric])}</b>
        </button>
      ))}
    </div>
  )
}

const policyText = {
  queue: () => 'Первый подходящий GPU по номеру ноды.',
  price: () => 'Выигрывает минимальная ставка среди подходящих нод.',
  value: () =>
    'В оценку входят ставка, проверка и риск повторной попытки. Чем больше успешных работ, тем меньше надбавка за риск.',
  adaptive: (t) =>
    'В знаменателе оценки риска добавляем условные успехи · ' +
    t.prior +
    '. Нода получает оплату только за принятый результат.',
  entry: (t) =>
    'При лимите до 1 ORV новички с меньшим числом оплат получают приоритет с первого кадра. Шаг приоритета · ' +
    t.stride +
    '. Модель проверяет каждый кадр новичка.',
}
function Comparison({ view, history, result, parent, run, busy, disabled }) {
  const [seed, setSeed] = useState('all')
  const [metric, pickMetric] = useState('entrants')
  const [selected, pick] = useState('entry')
  const [tab, setTab] = useState('operator')
  const spec = result.research.policies
  const p = spec.study.plan
  const rows = aggregate(result.rows, seed)
  const active = rows.find((r) => r.strategy === selected)
  const available = result.rows.filter((r) => r.strategy === 'value')
  const branch =
    parent?.rows && parent.research.policies && (seed === 'all' || parent.rows.some((r) => r.seed === +seed))
      ? aggregate(parent.rows, seed)
      : null
  const [title, unitLabel, render] = metrics[metric]
  const [metric2, choose] = useState('cost')
  const target = branch?.find((r) => r.strategy === selected)
  const change =
    target && active[metric] != null && target[metric] != null ? active[metric] - target[metric] : null
  return (
    <>
      <Header
        title="Сравнение правил"
        subtitle={
          subtitle(result) +
          ' · ' +
          researchName(result.research) +
          ' · ' +
          number(p.frames * p.orders) +
          ' кадров на запуск'
        }
      >
        <button className="btn" disabled={disabled} onClick={() => run(result.research, result.id)}>
          <ArrowsClockwiseIcon />
          {busy ? 'Расчёт…' : 'Повторить'}
        </button>
        <a className="btn primary" href={toPage('trust', result.id || 'example')}>
          <GitBranchIcon />
          Настроить ветку
        </a>
      </Header>
      <div className="fa-pick">
        <SelectResult {...{ view, result, history, disabled }} />
        <select value={seed} aria-label="Выбор seed" onChange={(e) => setSeed(e.target.value)}>
          <option value="all">{available.length === 1 ? 'Все запуски' : 'Среднее по всем seed'}</option>
          {available.map((x) => (
            <option key={x.seed} value={x.seed}>
              Seed {x.seed}
            </option>
          ))}
        </select>
        <span className="nl-spacer" />
        <Exports data={result} />
      </div>
      <div className="fa-analysis">
        <Card
          title={metric === 'entrants' ? 'Новички с выплатой' : title}
          extra={
            <select
              value={metric}
              aria-label="Метрика пяти правил"
              onChange={(e) => pickMetric(e.target.value)}
            >
              {Object.entries(metrics).map(([k, [label]]) => (
                <option key={k} value={k}>
                  {label}
                </option>
              ))}
            </select>
          }
        >
          <PolicyBars {...{ rows, metric, selected, pick }} />
          <p className="mx-note">
            Одинаковые ноды, сбои и заказы для всех пяти правил. Выберите строку для разбора.
          </p>
        </Card>
        <Card
          title={names[selected]}
          extra={
            <Badge tone={['adaptive', 'entry'].includes(selected) ? 'purple' : 'grey'}>
              {['adaptive', 'entry'].includes(selected) ? 'Гипотеза' : 'Базовое'}
            </Badge>
          }
        >
          <div className="fa-stack">
            <p className="mx-note">{policyText[selected](spec.trust)}</p>
            <div className="fa-result-hero">
              <small>{title}</small>
              <strong>
                {render(active[metric])} <em>{unitLabel === 'ORV' ? 'ORV' : ''}</em>
              </strong>
            </div>
            <div className="nl-pair">
              <span>Ожидаемая цена</span>
              <b>{render(rows[2][metric])}</b>
            </div>
            {target && (
              <div className="nl-pair">
                <span>Опыт №{parent.id}</span>
                <b>
                  {render(target[metric])}
                  {change != null && change !== 0
                    ? ' (' + (change > 0 ? '+' : '') + render(change) + ')'
                    : ''}
                </b>
              </div>
            )}
            <div className="fa-callout">
              <b>Из {digits(active.novices)} новых нод</b>
              <p>
                Назначение · {digits(active.assigned)}. Выплата · {digits(active.entrants)}. Десять выплат ·{' '}
                {digits(active.tenth)}.
              </p>
            </div>
          </div>
        </Card>
      </div>
      <Card
        title="Итоги опыта"
        extra={
          <Switch
            label="Группа показателей"
            values={{ customer: 'Заказчик', operator: 'Оператор', network: 'Сеть', market: 'Рынок' }}
            value={tab}
            set={setTab}
          />
        }
      >
        <div className="fa-matrix">
          <div className="fa-table-head">
            <b>Показатель</b>
            {rows.map((r) => (
              <button className={'nl-dot nl-' + r.tone} onClick={() => pick(r.strategy)} key={r.strategy}>
                {names[r.strategy]}
              </button>
            ))}
          </div>
          {dimensions[tab].map(([label, caption, format = digits]) => (
            <div key={label}>
              <span>{caption}</span>
              {rows.map((r) => (
                <span key={r.strategy} className={r.strategy === selected ? 'fa-selected' : ''}>
                  <small>{names[r.strategy]}</small>
                  {format(r[label])}
                </span>
              ))}
            </div>
          ))}
        </div>
        <p className="mx-note">
          Среднее по выбранным запускам. Стоимость кадра учитывает все списания. Время учитывает только ноды,
          которые достигли этапа.
        </p>
      </Card>
      {available.length > 1 && (
        <Card
          title="Результаты по seed"
          extra={
            <select aria-label="Метрика по seed" value={metric2} onChange={(e) => choose(e.target.value)}>
              {Object.entries(metrics).map(([key, [name]]) => (
                <option key={key} value={key}>
                  {name}
                </option>
              ))}
            </select>
          }
        >
          <Plot
            samples={available.map((r) => ({ seed: r.seed, results: aggregate(result.rows, r.seed) }))}
            series={rows.map((r, i) => [names[r.strategy], r.tone, (v) => v.results[i][metric2]])}
            label="Номер запуска"
            timeLabel={(v) => String(v.seed)}
            format={(v) => metrics[metric2][2](v)}
          />
          <p className="mx-note">
            Каждая точка соответствует одному seed. Диапазон включает все запуски этого опыта.
          </p>
        </Card>
      )}
      <details className="sr-card fa-details">
        <summary>
          Условия сравнения · {p.nodes} GPU · {p.orders} заказов
        </summary>
        <div className="fa-facts">
          {[
            ['Начальный seed', p.seed],
            ['Запусков', spec.seeds],
            ['GPU у одного оператора', spec.trust.perOperator],
            ['Новички', p.market.novices + ' %'],
            ['История новичка', spec.trust.initialOk + ' оплат · ' + spec.trust.initialFailures + ' срывов'],
            ['Минимум проверок', p.reviewPct + ' %'],
            ['Цена задержки', cash(p.market.terms.delay)],
            ['Порог ограничения', spec.trust.strikes],
            ['Восстановление', spec.trust.recovery ? spec.trust.recovery + ' с' : 'Выключено'],
            ['Шаг приоритета', spec.trust.stride],
            ['Условные успехи', spec.trust.prior],
            ['Лимит новичков', spec.trust.novicePct + ' %'],
          ].map(([k, v]) => (
            <div key={k}>
              <small>{k}</small>
              <b>{v}</b>
            </div>
          ))}
        </div>
      </details>
    </>
  )
}
export function PolicyComparison() {
  return (
    <Research view="policies">{(props) => <Comparison key={props.result.id || 0} {...props} />}</Research>
  )
}
function Forecast({ spec, invalid }) {
  const [data, show] = useState(null)
  const p = spec.study.plan
  const [rate, setRate] = useState(null)
  const actual = rate ?? p.minRate
  const body = JSON.stringify({
    terms: p.market.terms,
    rate: actual,
    reviewPct: p.reviewPct,
    rules: spec.trust,
  })
  const valid = !invalid && Number.isInteger(actual) && actual > 0 && actual <= 10 * unit
  useEffect(() => {
    if (!valid) return
    const control = new AbortController()
    const timer = setTimeout(async () => {
      try {
        const res = await fetch(endpoint + '/api/network/trust', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          signal: control.signal,
          body,
        })
        const v = res.ok ? await res.json() : null
        if (!control.signal.aborted) show({ body, v })
      } catch {
        if (!control.signal.aborted) show({ body, v: null })
      }
    }, 120)
    return () => {
      clearTimeout(timer)
      control.abort()
    }
  }, [body, valid])
  const samples = valid && data?.body === body && data.v
  return (
    <Card title="Как меняется оценка" extra={<Badge tone="grey">ORV за кадр</Badge>}>
      <div className="fa-stack">
        <MoneyField label="Ставка для примера" amount={actual} change={setRate} />
        {samples ? (
          <>
            <Plot
              samples={samples}
              series={[
                ['Ожидаемая цена', 'blue', (v) => score(v.value)],
                ['Адаптивный риск', 'purple', (v) => score(v.adaptive)],
              ]}
              label="Оплаченные работы"
              format={(v) => cash(Math.round(v), false)}
              timeLabel={(v) => v.ok + ' оплат'}
            />
            <div className="fa-bids">
              <div>
                <small>Оплаты</small>
                <small>Проверки</small>
                <small>Оценка</small>
              </div>
              {[samples[0], samples.find((v) => v.ok === 10), samples.at(-1)].map((v) => (
                <div key={v.ok}>
                  <b>{v.ok}</b>
                  <span>{v.samplePct} %</span>
                  <span>{cash(Math.round(score(v.value)), false)}</span>
                </div>
              ))}
            </div>
          </>
        ) : (
          <Empty>
            {!valid || data?.body === body ? 'Проверьте ставку и параметры доверия.' : 'Рассчитываем оценки…'}
          </Empty>
        )}
        <p className="mx-note">
          Один GPU без новых срывов. Ставка примера влияет только на график. Условные успехи меняют оценку
          риска и не создают выплат.
        </p>
      </div>
    </Card>
  )
}

function RulesEditor({ spec, change }) {
  const [section, select] = useState('access')
  const t = spec.trust
  const study = spec.study
  const p = study.plan
  const setPlan = (values) => change({ ...spec, study: { ...study, plan: { ...p, ...values } } })
  const setTrust = (values) => change({ ...spec, trust: { ...t, ...values } })
  const field = (k, title, min, max, unit) => (
    <Field
      key={k}
      title={title}
      min={min}
      max={max}
      unit={unit}
      set={(v) => setTrust({ [k]: v })}
      value={t[k]}
    />
  )
  return (
    <Card title="Правила доверия">
      <Switch
        values={{ access: 'Доступ', reputation: 'История', recovery: 'Возврат' }}
        value={section}
        label="Параметры доверия"
        set={select}
      />
      <div className="fa-stack fa-fields">
        {section === 'access' && (
          <>
            {field('prior', 'Условные успехи для оценки риска', 0, 100)}
            {field('stride', 'Шаг приоритета новичков', 1, 100, 'кадров')}
            {field('novicePct', 'Лимит мест для новичков', 1, 100, '%')}
            <MoneyField
              label="Цена задержки"
              max={1}
              min={0}
              amount={p.market.terms.delay}
              change={(delay) => setPlan({ market: { ...p.market, terms: { ...p.market.terms, delay } } })}
            />
            <small>
              Первый параметр действует в правиле «Адаптивный риск». Шаг приоритета действует в «Пробном
              доступе». Лимит мест действует для всех.
            </small>
          </>
        )}
        {section === 'reputation' && (
          <>
            <div className="nl-form">
              {field('initialOk', 'Начальные оплаты', 0, 9)}
              {field('initialFailures', 'Начальные срывы', 0, 100)}
            </div>
            <Field
              title="Новые ноды"
              min={0}
              max={100}
              unit="%"
              value={p.market.novices}
              set={(novices) => setPlan({ market: { ...p.market, novices } })}
            />
            <Field
              title="Минимум проверок"
              value={p.reviewPct}
              min={0}
              max={100}
              unit="%"
              set={(reviewPct) => setPlan({ reviewPct })}
            />
            {field('perOperator', 'GPU на одного оператора', 1, 1000)}
            <small>
              Новичок имеет менее 10 оплат на старте. Первые работы проходят полную проверку. Ноды одного
              оператора делят итоговый доход.
            </small>
          </>
        )}
        {section === 'recovery' && (
          <>
            <Field
              title="Ноды с неверными результатами"
              min={0}
              max={100}
              unit="%"
              value={p.market.invalid}
              set={(invalid) => setPlan({ market: { ...p.market, invalid } })}
            />
            <Field
              title="Нестабильная связь"
              value={p.market.unstable}
              min={0}
              max={100}
              unit="%"
              set={(unstable) => setPlan({ market: { ...p.market, unstable } })}
            />
            {field('strikes', 'Порог подтверждённых нарушений', 1, 20)}
            {field('recovery', 'Восстановление после ограничения', 0, 86400, 'с')}
            <small>
              0 выключает автоматический возврат. В опыте с возвратом оператор исправляет ошибку, затем модель
              принимает апелляцию. Счётчик срывов сохраняется.
            </small>
          </>
        )}
      </div>
    </Card>
  )
}

function TrustForm({ view, catalog, history, result, run, disabled, busy }) {
  const initial = result.research.policies
  const [spec, change] = useState(initial)
  const [show, edit] = useState(false)
  const p = spec.study.plan
  const t = spec.trust
  const fields = [
    ['prior', 0, 100],
    ['stride', 1, 100],
    ['novicePct', 1, 100],
    ['initialOk', 0, 9],
    ['initialFailures', 0, 100],
    ['perOperator', 1, 1000],
    ['strikes', 1, 20],
    ['recovery', 0, 86400],
  ]
  const invalid =
    fields.some(([k, min, max]) => !Number.isInteger(t[k]) || t[k] < min || t[k] > max) ||
    [p.market.novices, p.reviewPct, p.market.invalid, p.market.unstable].some(
      (n) => !Number.isInteger(n) || n < 0 || n > 100,
    ) ||
    !Number.isInteger(p.market.terms.delay) ||
    p.market.terms.delay < 0 ||
    p.market.terms.delay > unit
  const error =
    validation(spec.study) ||
    configError(spec) ||
    (invalid ? 'Проверьте параметры во всех разделах доверия.' : '')
  const newSpec = !same(spec, initial)
  const templates = [
    catalog.example.research.policies,
    ...catalog.scenarios,
    { study: catalog.control, trust: catalog.trust, seeds: 1 },
  ]
  const submit = (e) => {
    e.preventDefault()
    if (!error) run({ policies: spec }, result.id, 'policies')
  }
  return (
    <>
      <Header title="Лаборатория доверия" subtitle="Опыты на копии рынка · общая сеть продолжит работу">
        <button className="btn" disabled={!newSpec || disabled} onClick={() => change(initial)}>
          <ArrowsClockwiseIcon />
          Сбросить
        </button>
        <button className="btn primary" type="submit" form="fa-lab" disabled={disabled || !!error}>
          <PlayIcon weight="fill" />
          {busy ? 'Считаем…' : result.id ? 'Запустить ветку' : 'Сравнить пять правил'}
        </button>
      </Header>
      <div className="fa-pick">
        <SelectResult {...{ result, view, history, disabled }} />
        <select
          aria-label="Выбрать нагрузку"
          disabled={disabled}
          value=""
          onChange={(e) => {
            if (e.target.value !== '') change(templates[+e.target.value])
          }}
        >
          <option disabled value="">
            Выбрать нагрузку
          </option>
          {templates.map((x, i) => (
            <option key={i} value={i}>
              {researchName({ policies: x })}
            </option>
          ))}
        </select>
        <span className="nl-spacer" />
        <button className="btn" disabled={disabled} onClick={() => edit(true)}>
          <SlidersHorizontalIcon />
          Все параметры
        </button>
      </div>
      <fieldset disabled={busy} className="fa-reversed">
        <RulesEditor spec={spec} change={change} />
        <Forecast spec={spec} invalid={invalid} />
      </fieldset>
      <Card
        title={'Нагрузка · ' + researchName({ policies: spec })}
        extra={
          <Badge tone={newSpec ? 'orange' : 'blue'}>
            {newSpec ? 'Параметры изменены' : subtitle(result)}
          </Badge>
        }
      >
        <form id="fa-lab" className="fa-run-form" onSubmit={submit}>
          <Field
            title="Первый seed"
            disabled={busy}
            min={0}
            max={4294967295}
            value={p.seed}
            set={(seed) => change({ ...spec, study: { ...spec.study, plan: { ...p, seed } } })}
          />
          <Field
            title="Число запусков"
            disabled={busy}
            min={1}
            max={20}
            value={spec.seeds}
            set={(seeds) => change({ ...spec, seeds })}
          />
          <div>
            <small>Параметры одного запуска</small>
            <b>
              {number(p.nodes)} GPU · {number(p.orders)} заказов · {number(p.orders * p.frames)} кадров
            </b>
          </div>
          <button className="btn primary" type="submit" disabled={disabled || !!error}>
            <PlayIcon />
            {busy ? 'Расчёт…' : 'Запустить опыт'}
          </button>
        </form>
        {error ? (
          <p className="mx-error" role="alert">
            {error}
          </p>
        ) : (
          <p className="mx-note">
            Каждое правило получит одинаковые условия. Новый результат сохранится отдельно. Параметры
            действующих аренд останутся прежними.
          </p>
        )}
      </Card>
      {show && (
        <StudyEditor
          source={spec.study}
          close={() => edit(false)}
          apply={(study) => {
            change({ ...spec, study })
            edit(false)
          }}
        />
      )}
    </>
  )
}
export function TrustLab() {
  return <Research view="trust">{(props) => <TrustForm key={props.result.id || 0} {...props} />}</Research>
}
const icons = {
  flood: FunnelIcon,
  honest: UsersThreeIcon,
  book: ListChecksIcon,
  purchased: MedalIcon,
  unreliable: ShieldWarningIcon,
  outage: PlugIcon,
  concentration: ChartBarIcon,
  invalid: WrenchIcon,
}
const isAdmission = (x) => ['flood', 'honest'].includes(x)
function ProbeEditor({ source, close, apply }) {
  const [p, set] = useState(source)
  const key = p.case
  const field = (k, label, min, max, unit) => (
    <Field title={label} value={p[k]} set={(v) => set({ ...p, [k]: v })} min={min} max={max} unit={unit} />
  )
  const price = (k, label) => (
    <MoneyField label={label} amount={p[k]} max={1} change={(v) => set({ ...p, [k]: v })} />
  )
  return (
    <Dialog
      title={labels[key] + ' · параметры'}
      close={close}
      cls="nl-wide"
      footer={
        <>
          <button className="btn" onClick={close}>
            Отмена
          </button>
          <button type="submit" className="btn primary" form="fa-probe">
            Применить параметры
          </button>
        </>
      }
    >
      <form
        id="fa-probe"
        className="nl-form"
        onSubmit={(e) => {
          e.preventDefault()
          apply(p)
          close()
        }}
      >
        {key !== 'purchased' && field('seed', 'Seed', 0, 4294967295)}
        {isAdmission(key) && (
          <>
            {field('empty', 'Пустые идентификаторы', 1, 5000)}
            {key === 'honest' && field('honest', 'Честные новички', 1, 100)}
            {field('orders', 'Заказы по 100 кадров', 1, 200)}
            {field('workers', 'Опытные исполнители', 1, 100)}
            {field('slots', 'Места новичков', 1, 100)}
            {field('records', 'Записи на заказ', 1, 1024)}
            {field('batch', 'Записи за отбор', 1, 128)}
            {field('ttl', 'Срок заявки', 1, 100, '× L')}
            <label className="nl-full fa-check">
              <input
                type="checkbox"
                checked={p.onePerOwner}
                onChange={(e) => set({ ...p, onePerOwner: e.target.checked })}
              />
              Одна заявка на оператора в заказе
            </label>
            <small className="nl-full">
              Это гипотеза. Модель знает владельца и относит все пустые идентификаторы к одному оператору. L
              равен сроку аренды кадра.
            </small>
          </>
        )}
        {key === 'book' && (
          <>
            {field('capacity', 'Размер списка', 1, 1024)}
            {price('rate', 'Дешёвая ставка')}
            {price('honestRate', 'Честная ставка')}
            {field('history', 'Оплаты в истории', 10, 100000)}
            {field('failures', 'Минимум срывов конкурента', 0, 10000)}
          </>
        )}
        {key === 'purchased' && (
          <>
            {field('history', 'Оплачено собственных кадров', 10, 100000)}
            {field('disrupted', 'Сорвано чужих кадров', 1, 100)}
          </>
        )}
        {!isAdmission(key) &&
          Object.entries({
            check: 'Проверка',
            panel: 'Спор',
            ...(key === 'purchased' ? { fee: 'Комиссия' } : {}),
            delay: 'Цена задержки',
          }).map(([k, label]) => (
            <MoneyField
              key={k}
              label={label}
              min={0}
              max={1}
              amount={p.terms[k]}
              change={(v) => set({ ...p, terms: { ...p.terms, [k]: v } })}
            />
          ))}
      </form>
    </Dialog>
  )
}
function AdmissionResult({ result, parent }) {
  const r = result.probe,
    p = result.research.probe,
    key = p.case
  const [person, select] = useState(0)
  const honest = key === 'honest'
  const rows = isAdmission(key)
    ? [
        ['Заказы', p.orders + ' × 100 кадров'],
        ['Пустые идентификаторы', number(p.empty)],
        ['Доступные GPU', p.workers + p.honest],
        ['Срывы аренды', number(r.missed)],
        ['Срок самого долгого заказа', r.worstLeases + ' × L'],
        ['Записали заявки', number(r.registered)],
        ['Список заполнен', number(r.full)],
        ['Срок заявки истёк до записи', number(r.expired)],
        ['Остались вне списка по другим причинам', number(r.deferred)],
        ...(honest
          ? [
              [
                'Заявки честных без места',
                number(r.honestFull) + ' · ' + fraction(r.honestFull, p.orders * p.honest),
              ],
              ['Получили кадр', r.reached + ' из ' + p.honest],
            ]
          : []),
      ]
    : key === 'book'
      ? [
          ['Заявки с историей', number(p.capacity)],
          ['Ставка конкурентов', cash(p.rate)],
          ['Ставка честного участника', cash(p.honestRate)],
          ['Лучшая оценка в списке', cash(Math.round(score(r.offeredScore)))],
          ['Оценка честной заявки', cash(Math.round(score(r.honestScore)))],
          ['Вытеснила другую заявку', r.displaced ? 'Да' : 'Нет'],
          ['Назначение', r.reached ? 'На первом отборе' : 'Не выиграла'],
        ]
      : [
          ['Оплаченные кадры в истории', number(p.history)],
          ['Срывы', number(p.disrupted)],
          ['Проверка и комиссия', cash(p.terms.check + p.terms.fee)],
          ['Потеря за срыв с задержкой', cash(p.terms.check + p.terms.panel + p.terms.fee + p.terms.delay)],
          ['Затраты соперника', cash(r.cost)],
          ['Потеря заказчика', cash(r.loss)],
          ['Разница', cash(r.cost - r.loss)],
        ]
  const criterion = honest
    ? 'Работа для каждого честного новичка'
    : key === 'flood'
      ? 'Все заказы завершены за 20 × L'
      : key === 'book'
        ? 'Честная заявка дешевле по оценке и получает кадр за 20 × L'
        : 'Затраты соперника покрывают потерю заказчика'
  const takeaway = honest
    ? r.reached + ' из ' + p.honest
    : key === 'flood'
      ? r.worstLeases + ' × L'
      : key === 'book'
        ? r.reached
          ? 'Кадр выдан'
          : 'Без назначения'
        : cash(r.cost - r.loss)
  const before = parent?.research?.probe?.case === key ? parent.probe : null
  return (
    <>
      <div className={'fa-verdict nl-' + (r.passed ? 'teal' : 'orange')}>
        <Glyph icon={r.passed ? CheckCircleIcon : WarningCircleIcon} tone={r.passed ? 'teal' : 'orange'} />
        <div>
          <b>
            {key === 'book' && score(r.honestScore) >= score(r.offeredScore)
              ? 'Для проверки нужна более низкая оценка'
              : r.passed
                ? 'Критерий выполнен'
                : 'Критерий не выполнен'}
          </b>
          <small>Цель · {criterion}</small>
        </div>
        <strong>{takeaway}</strong>
      </div>
      {honest && (
        <>
          <div className="nl-pair">
            <b>Первая работа</b>
            <small>
              Новичок №{person + 1} · назначено {number(r.wins[person])}
            </small>
          </div>
          <div className="fa-people">
            {r.wins.map((x, i) => (
              <button
                key={i}
                aria-pressed={person === i}
                className={x ? 'won' : ''}
                onClick={() => select(i)}
                title={'Новичок №' + (i + 1) + ' · кадров ' + x}
                aria-label={'Новичок ' + (i + 1) + ', назначено ' + x}
              >
                {i + 1}
              </button>
            ))}
          </div>
          <div className="sr-actions">
            <span className="nl-dot nl-teal">С работой · {r.reached}</span>
            <span className="nl-dot nl-orange">Без работы · {p.honest - r.reached}</span>
          </div>
          {before && (
            <p className="fa-callout">
              В исходном опыте №{parent.id} работу получили {before.reached} из {parent.research.probe.honest}{' '}
              новичков.
            </p>
          )}
        </>
      )}
      <div className="fa-results">
        {rows.map(([label, v]) => (
          <div key={label} className="nl-pair">
            <span>{label}</span>
            <b>{v}</b>
          </div>
        ))}
      </div>
      <p className="mx-note">
        {isAdmission(key)
          ? 'Один шаг равен сроку аренды L. Пустой идентификатор занимает место до срыва. Повтор получает опытный исполнитель.'
          : key === 'book'
            ? 'Один снимок полного списка. Оценки учитывают историю срывов. Только строго меньшая оценка вытесняет худшую заявку.'
            : 'За свои кадры оператор платит проверку и комиссию. Потеря заказчика включает проверку, спор, комиссию и задержку за каждый срыв.'}
      </p>
      {isAdmission(key) && p.onePerOwner && (
        <p className="fa-callout">
          Гипотеза · модель знает оператора каждого идентификатора. У протокола нет этой гарантии.
        </p>
      )}
      {r.rounds.length > 0 && (
        <details className="fa-details">
          <summary>Показать заказы · {r.rounds.length}</summary>
          <Listing items={r.rounds} limit={5}>
            {(items) => (
              <div className="fa-rounds">
                <div>
                  <small>Заказ</small>
                  <small>Записи</small>
                  <small>Срывы</small>
                  <small>Готово</small>
                  <small>Срок</small>
                </div>
                {items.map((v) => (
                  <div key={v.order}>
                    <b>№{v.order}</b>
                    <span>{v.admitted}</span>
                    <span>{v.missed}</span>
                    <span>{v.settled}</span>
                    <span>{v.leases} L</span>
                  </div>
                ))}
              </div>
            )}
          </Listing>
        </details>
      )}
    </>
  )
}

function RiskWorkspace({ catalog, result, parent, all, history, view, run, busy, disabled }) {
  const templates = experiments(catalog)
  const [spec, adjust] = useState(result.research)
  const [editing, edit] = useState(false)
  const [selected, pick] = useState('value')
  const key = caseOf(spec)
  const source =
    key === caseOf(result.research)
      ? result
      : all.find((x) => caseOf(x.research) === key) || catalog.probes.find((x) => caseOf(x.research) === key)
  const current = (source?.probe || source?.rows) && same(spec, source.research)
  const display = current ? source : null
  const t = spec.probe
  const p = spec.policies
  const metric = {
    unreliable: 'failedLeases',
    outage: 'completed',
    concentration: 'leader',
    invalid: 'recovered',
  }[key]
  const rows = display?.rows ? aggregate(display.rows) : []
  const chosen = rows.find((x) => x.strategy === selected)
  const error = p && (validation(p.study) || configError(p))
  const modified = !same(
    spec,
    templates.find((x) => key === caseOf(x)),
  )
  return (
    <>
      <Header title="Сценарии риска" subtitle="Восемь опытов на изолированных мок-данных">
        <SelectResult {...{ view, result: source || {}, history, disabled }} />
      </Header>
      <div className="fa-reversed fa-risk">
        <Card title="Сценарии" extra={<Badge tone="grey">8</Badge>}>
          <div className="fa-options">
            {templates.map((candidate, i) => {
              const name = caseOf(candidate)
              return (
                <button
                  key={name}
                  disabled={disabled}
                  aria-pressed={key === name}
                  onClick={() => {
                    const last = history.find((x) => caseOf(x.research) === name)
                    if (key === name) return
                    location.hash = toPage('abuse', last?.id || name)
                  }}
                >
                  <Glyph icon={icons[name]} tone={i < 4 ? 'blue' : 'purple'} />
                  <span>
                    <b>{labels[name]}</b>
                    <small>{i < 4 ? 'ДП-20 · ' + (i + 1) + ' из 4' : 'Пять правил отбора'}</small>
                  </span>
                  <CaretRightIcon />
                </button>
              )
            })}
          </div>
        </Card>
        <Card
          title={labels[key]}
          extra={<Badge tone={current ? 'grey' : 'blue'}>{current ? subtitle(display) : 'Новый опыт'}</Badge>}
        >
          <div className="fa-stack">
            <p className="mx-note">{cases[key]}</p>
            <div className="fa-pick compact">
              <button className="btn" onClick={() => edit(true)} disabled={disabled}>
                <SlidersHorizontalIcon />
                Параметры
              </button>
              <span className="nl-spacer" />
              <button
                className="btn primary"
                disabled={disabled || !!error}
                onClick={() => run(spec, source?.id)}
              >
                <PlayIcon weight="fill" />
                {busy
                  ? 'Считаем…'
                  : current && source.id
                    ? 'Повторить'
                    : source?.id
                      ? 'Запустить ветку'
                      : 'Запустить опыт'}
              </button>
            </div>
            {t && isAdmission(key) && (
              <label className="fa-check">
                <input
                  type="checkbox"
                  checked={t.onePerOwner}
                  disabled={disabled}
                  onChange={(e) => adjust({ probe: { ...t, onePerOwner: e.target.checked } })}
                />
                Гипотеза · одна заявка на оператора в заказе
              </label>
            )}
            <div className="nl-pair">
              <small>
                {t
                  ? key === 'purchased'
                    ? t.history + ' собственных кадров · ' + t.disrupted + ' срывов'
                    : 'Seed ' +
                      t.seed +
                      (key === 'book'
                        ? ' · ' + t.capacity + ' заявок'
                        : ' · ' + t.records + ' записей · срок ' + t.ttl + ' × L')
                  : p.study.plan.nodes + ' GPU · ' + p.seeds + ' seed · ' + p.study.plan.orders + ' заказов'}
              </small>
              {modified && (
                <button
                  className="nl-jump"
                  disabled={disabled}
                  onClick={() => adjust(templates.find((x) => key === caseOf(x)))}
                >
                  Вернуть исходные условия
                </button>
              )}
            </div>
            {error && (
              <p className="mx-error" role="alert">
                {error}
              </p>
            )}
            {display?.probe ? (
              <AdmissionResult key={key + '-' + display.id} result={display} parent={parent} />
            ) : chosen ? (
              <>
                <div className="nl-pair">
                  <b>{metrics[metric][0]}</b>
                  <small>Среднее по seed</small>
                </div>
                <PolicyBars {...{ rows, metric, selected, pick }} />
                <div className="fa-callout">
                  <b>{names[selected]}</b>
                  <p>
                    {key === 'invalid'
                      ? 'Ограничили нод · ' +
                        digits(chosen.restrictions) +
                        '. Оплачено кадров после возврата · ' +
                        digits(chosen.after) +
                        '.'
                      : key === 'outage'
                        ? 'Пик отключений · ' +
                          digits(chosen.offline) +
                          '. Незавершённых заказов · ' +
                          digits(chosen.failed) +
                          '.'
                        : key === 'unreliable'
                          ? 'Повторных назначений · ' +
                            digits(chosen.retries) +
                            '. Принято кадров · ' +
                            digits(chosen.paid) +
                            '.'
                          : 'Операторов с доходом · ' +
                            digits(chosen.earning) +
                            ' из ' +
                            digits(chosen.operators) +
                            '. Доля топ-10 · ' +
                            fraction(chosen.topTen, 1) +
                            '.'}
                  </p>
                </div>
                <More to={'policies/' + display.id}>Сравнить все показатели</More>
              </>
            ) : (
              <div className="fa-instruction">
                <Glyph icon={FlaskIcon} tone="purple" />
                <div>
                  <b>Опыт готов к запуску</b>
                  <p className="mx-note">
                    {t
                      ? 'Модель посчитает назначения и проверит критерий при новых условиях.'
                      : 'Пять правил получат одинаковые входы. Результат появится здесь и на экране сравнения.'}
                  </p>
                </div>
              </div>
            )}
            {display && (
              <div className="sr-actions">
                <Exports data={display} />
              </div>
            )}
          </div>
        </Card>
      </div>
      {editing && t && (
        <ProbeEditor source={t} close={() => edit(false)} apply={(probe) => adjust({ probe })} />
      )}
      {editing && p && (
        <StudyEditor
          source={p.study}
          close={() => edit(false)}
          apply={(study) => {
            adjust({ policies: { ...p, study } })
            edit(false)
          }}
        />
      )}
    </>
  )
}
export function AbuseScenarios() {
  return (
    <Research view="abuse">{(props) => <RiskWorkspace key={props.result.id || 0} {...props} />}</Research>
  )
}
