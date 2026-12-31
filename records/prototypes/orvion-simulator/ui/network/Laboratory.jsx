import { useState } from 'react'
import {
  ArrowsClockwiseIcon,
  DownloadSimpleIcon,
  FlaskIcon,
  GitBranchIcon,
  PlayIcon,
  SlidersHorizontalIcon,
} from '@phosphor-icons/react'
import { Header, Card, Badge } from '../Workspace.jsx'
import { useSim } from '../session.jsx'
import { saveFile } from '../Details.jsx'
import { Bar, Empty, Field, Switch, useResource } from './parts.jsx'
import { cash, clock, number, unit } from './model.js'
import { charges, shortNames, formatSeconds, fraction } from './trading.js'
import { StudyEditor, validation } from './MarketInputs.jsx'
import { Plot } from './Market.jsx'

const presets = {
  free: ['Свободный рынок', 'Обычный поток заказов и несколько классов GPU.'],
  competition: ['Ценовая конкуренция', 'Ограниченный бюджет и большой выбор недорогих GPU.'],
  scarcity: ['Дефицит GPU', 'Мало карт от 16 ГБ. У заказов короткий срок.'],
  surplus: ['Избыток GPU', 'За небольшие заказы конкурирует много нод.'],
  newcomers: ['Новые операторы', 'Большинство нод начинают без истории.'],
  unreliable: ['Дешёвый ненадёжный оператор', 'Нестабильные ноды ставят минимальную цену.'],
  outage: ['Массовое отключение', 'Часть нод теряет связь в начале периода.'],
  invalid: ['Неверные результаты', 'Часть нод сдаёт ошибочные кадры. Модель открывает споры.'],
  power: ['Рост тарифа на электричество', 'Во второй половине периода цена энергии меняется.'],
  concentration: ['Концентрация рынка', 'Заказы доступны малой группе мощных GPU.'],
}
// The preset and result use different JSON serializers. Object key order has no meaning here.
function sameSettings(a, b) {
  if (a === b) return true
  if (!a || !b || typeof a !== 'object' || typeof b !== 'object') return false
  const keys = Object.keys(a)
  return keys.length === Object.keys(b).length && keys.every((k) => sameSettings(a[k], b[k]))
}

const colors = ['blue', 'teal', 'purple']
const outlay = (r) => r.turnover + charges(r)
const compact = (v, digits = 3) => v.toLocaleString('ru-RU', { maximumFractionDigits: digits })
const dollars = (v) => (v == null ? '—' : compact(v / unit, 5) + ' $')
const duration = (d) => (d === 1 ? '24 часа' : d + ' дней')
const cost = (v) => cash(v, false)
const average = (r) => (r.paid ? outlay(r) / r.paid : null)
const rate = (v) => (v == null ? '—' : cash(v, false))
const title = (c) => (c.id ? 'Опыт №' + c.id : 'Пример')

const isControl = ({ preset, plan }) =>
  preset === 'free' &&
  plan.nodes === 1000 &&
  plan.orders === 500 &&
  plan.customers === 100 &&
  plan.frames === 200
const studyName = (s) => (isControl(s) ? 'Контроль · 100 000 кадров' : presets[s.preset][0])

function exportResult(result, format) {
  const name = 'Orvion-Market-' + (result.id || 'example') + '-' + result.study.plan.seed + '.' + format
  if (format === 'json')
    return saveFile(new Blob([JSON.stringify(result, null, 2)], { type: 'application/json' }), name)
  const flat = (obj, prefix = '') =>
    Object.fromEntries(
      Object.entries(obj).flatMap(([key, v]) => {
        if (Array.isArray(v)) return []
        return v && typeof v === 'object'
          ? Object.entries(flat(v, prefix + key + '_'))
          : [[prefix + key, v ?? '']]
      }),
    )
  // The model emits only enum keys, booleans and numbers. JSON additionally carries the time series.
  // The comparison counts faulty providers. Each strategy counts rejected submissions.
  const { invalid: invalidProviders, ...common } = flat(result)
  const rows = result.rows.map(({ invalid: rejectedResults, ...r }) => ({
    ...common,
    invalidProviders,
    ...flat(r),
    rejectedResults,
  }))
  const csv = [Object.keys(rows[0]), ...rows.map((r) => Object.values(r))]
    .map((a) => a.join(','))
    .join('\r\n')
  saveFile(new Blob([csv + '\r\n'], { type: 'text/csv;charset=utf-8' }), name)
}
function StrategyChart({ result: c }) {
  const [metric, set] = useState('cost')
  const [kind, choose] = useState('bars')
  const money = (v) => cash(v, false) + ' ORV'
  const [get, render] = {
    cost: [average, (v) => (v == null ? '—' : money(v))],
    completion: [(r) => r.paid, (v) => fraction(v, c.rows[0].frames, 3)],
    wait: [(r) => (r.assigned ? r.waitMs : null), (v) => (v == null ? '—' : formatSeconds(v / 1000))],
    power: [(r) => r.powerCost, dollars],
    top: [(r) => (r.turnover ? r.topTen / r.turnover : null), (v) => fraction(v, 1)],
  }[metric]
  const max = Math.max(...c.rows.map(get))
  const base = get(c.rows[0])
  const difference = (r) => {
    const value = get(r)
    if (value == null || !base || r.strategy === 'queue') return null
    const change = (100 * (value - base)) / base
    return change.toLocaleString('ru-RU', { maximumFractionDigits: 3, signDisplay: 'exceptZero' }) + ' %'
  }
  return (
    <Card
      cls="mx-strategy"
      title="Сравнение стратегий"
      extra={
        <Switch label="Вид графика" value={kind} set={choose} values={{ bars: 'Итог', time: 'По времени' }} />
      }
    >
      <div className="nl-pair mx-result-name">
        <b>
          {title(c)} · {studyName(c.study)}
        </b>
        <small>Seed {c.study.plan.seed}</small>
      </div>
      {kind === 'bars' ? (
        <>
          <div className="nl-tools">
            <select aria-label="Метрика для сравнения" value={metric} onChange={(e) => set(e.target.value)}>
              <option value="cost">Расход на оплаченный кадр</option>
              <option value="completion">Доля оплаченных кадров</option>
              <option value="wait">Среднее ожидание аренды</option>
              <option value="top">Доля дохода первых 10 нод</option>
              <option value="power">Затраты на энергию</option>
            </select>
          </div>
          <div className="mx-bars">
            {c.rows.map((r, i) => (
              <div key={r.strategy}>
                <div className="nl-pair">
                  <span className={'nl-dot nl-' + colors[i]}>{shortNames[r.strategy]}</span>
                  <span className="mx-value">
                    {difference(r) && <small>{difference(r)}</small>}
                    <b>{render(get(r))}</b>
                  </span>
                </div>
                <Bar value={max ? (100 * get(r)) / max : 0} tone={colors[i]} />
              </div>
            ))}
          </div>
        </>
      ) : (
        <>
          <small>Оплаченные кадры с начала периода</small>
          <Plot
            samples={[{ time: 0 }, ...c.rows[0].series]}
            series={c.rows.map((r, i) => [
              shortNames[r.strategy],
              colors[i],
              (_, idx) => (idx ? r.series[idx - 1].paid : 0),
            ])}
            label="Момент опыта"
            timeLabel={(v) => v.time / 3600 + ' ч'}
            format={(v) => number(Math.round(v))}
          />
        </>
      )}
      <p className="mx-note">
        Одинаковые заказы, оборудование и сбои.{' '}
        {kind === 'bars' && !!base && 'Изменения в процентах указаны относительно очереди. '}
        {kind === 'bars' && metric === 'cost' && 'Цена кадра включает проверки, споры и комиссии.'}
      </p>
    </Card>
  )
}

function Metrics({ result: c }) {
  const [tab, pick] = useState('customer')
  const data = {
    customer: [
      ['Кадры к концу периода', (r) => number(r.atHorizon)],
      ['Кадры после расчёта', (r) => number(r.paid)],
      ['Доля оплаченных кадров', (r) => fraction(r.paid, r.frames, 3)],
      ['Кадры без выплаты', (r) => number(r.unfilled)],
      ['Незавершённые заказы', (r) => number(r.failed)],
      ['Ожидание аренды · среднее', (r) => (r.assigned ? formatSeconds(r.waitMs / 1000) : '—')],
      ['Ожидание аренды · p95', (r) => (r.assigned ? formatSeconds(r.p95) : '—')],
      ['Расходы · ORV', (r) => cost(outlay(r))],
      ['На оплаченный кадр · ORV', (r) => rate(average(r))],
      ['Возврат · ORV', (r) => cost(r.refund)],
    ],
    operator: [
      ['Ноды с доходом', (r) => number(r.active)],
      ['Новички с доходом', (r) => number(r.entrants)],
      ['Занято GPU·ч', (r) => compact(r.seconds / 3600)],
      ['Загрузка GPU', (r) => fraction(r.seconds, Math.max(c.horizon, r.settled) * c.providers, 4)],
      ['Доход нод · ORV', (r) => cost(r.turnover)],
      ['На GPU·ч · ORV', (r) => (r.seconds ? cost(Math.round((r.turnover * 3600) / r.seconds)) : '—')],
      ['Энергия · кВт·ч', (r) => compact(r.energy / 3600000, 5)],
      ['Затраты на энергию', (r) => dollars(r.powerCost)],
      ['Доход после энергии', (r) => dollars(r.margin)],
      ['Убыточные ноды', (r) => r.lossMaking ?? '—'],
    ],
    network: [
      ['Оборот исполнителей · ORV', (r) => cost(r.turnover)],
      ['Доля первой ноды', (r) => fraction(r.top, r.turnover)],
      ['Доля первых 10 нод', (r) => fraction(r.topTen, r.turnover)],
      ['Кадры без назначения', (r) => number(r.frames - r.assigned)],
      ['Истёкшие аренды', (r) => number(r.failedLeases)],
      ['Повторные назначения', (r) => number(r.retries)],
      ['Повторные сдачи', (r) => number(r.duplicates)],
      ['Проверки', (r) => number(r.checked)],
      ['Споры', (r) => number(r.disputes)],
      ['Ошибки подтверждены', (r) => number(r.invalid)],
      ['Ноды под ограничением', (r) => number(r.restricted)],
    ],
    money: [
      ['Исходный резерв', (r) => cost(r.budget)],
      ['Выплаты нодам', (r) => cost(r.turnover)],
      ['Проверки', (r) => cost(r.costs.checks)],
      ['Споры', (r) => cost(r.costs.panels)],
      ['Комиссии', (r) => cost(r.costs.fees)],
      ['Возврат', (r) => cost(r.refund)],
      ['В резерве на границе периода', (r) => cost(r.heldAtHorizon)],
      ['Резерв после расчёта', (r) => cost(r.reserved)],
      ['Расхождение', (r) => cost(r.budget - outlay(r) - r.refund - r.reserved)],
      ['Последний расчёт', (r) => clock(r.settled)],
    ],
  }
  const spec = c.study
  return (
    <Card
      title="Показатели опыта"
      cls="mx-metrics"
      extra={
        <Switch
          label="Участники"
          values={{ customer: 'Заказчик', operator: 'Оператор', network: 'Сеть', money: 'Баланс' }}
          value={tab}
          set={pick}
        />
      }
    >
      <div className="mx-facts">
        {[
          number(c.providers) + ' GPU',
          number(c.customers) + ' заказчиков',
          number(c.orders) + ' заказов',
          number(c.rows[0].frames) + ' кадров',
          duration(spec.days),
        ].map((v) => (
          <span key={v}>{v}</span>
        ))}
      </div>
      <div className="mx-compare-row mx-compare-head">
        <span>Показатель</span>
        {c.rows.map((r, i) => (
          <span key={r.strategy} className={'nl-dot nl-' + colors[i]}>
            {shortNames[r.strategy]}
          </span>
        ))}
      </div>
      {data[tab].map(([name, read]) => (
        <div className="mx-compare-row" key={name}>
          <span>{name}</span>
          {c.rows.map((r) => (
            <b key={r.strategy}>
              <small>{shortNames[r.strategy]}</small>
              {read(r)}
            </b>
          ))}
        </div>
      ))}
      <p className="mx-note">
        {
          {
            customer:
              'Время ожидания учитывает первое назначение каждого кадра. p95 — время, за которое 95 % назначенных кадров получили ноду.',
            operator:
              'Мощность ' +
              number(spec.watts) +
              ' Вт. Тариф ' +
              spec.cents +
              ' ¢ за кВт·ч, затем ' +
              compact((spec.cents * spec.shock) / 100) +
              ' ¢. ' +
              (spec.orvCents
                ? 'Условный курс 1 ORV = ' + spec.orvCents + ' ¢.'
                : 'Пересчёт ORV в доллары отключён.') +
              ' Модель учитывает только время аренды.',
            network:
              'До начала опыта · ' +
              c.novices +
              ' новичков, ' +
              c.unstable +
              ' нестабильных нод, ' +
              c.invalid +
              ' нод с ошибками, ' +
              c.high +
              ' GPU от 16 ГБ.',
            money:
              'Все суммы в тестовых ORV. По завершении периода модель обрабатывает оставшиеся заказы до окончательного расчёта.',
          }[tab]
        }
      </p>
    </Card>
  )
}

function Experiment({ config, results }) {
  const { state: s, send, ready } = useSim()
  const [selection, choose] = useState(null)
  const [draft, set] = useState(results[0]?.study || config.presets[0])
  const [source, branch] = useState(null)
  const [edit, toggle] = useState(null)
  const [waiting, wait] = useState(false)
  const result = results.find((r) => r.id === selection) || results[0] || config.example
  const update = (spec, id = null) => {
    set(spec)
    branch(id)
  }
  const plan = draft.plan
  const refreshing = s.studyId > (results[0]?.id ?? 0)
  const busy = waiting || refreshing
  const changed = !sameSettings(draft, result.study)
  const control = isControl(draft)
  const error = validation(draft)
  const run = async (spec, parent) => {
    if (busy) return
    wait(true)
    try {
      if (await send({ type: 'compare', spec, source: parent })) {
        choose(null)
        update(spec)
      }
    } finally {
      wait(false)
    }
  }
  return (
    <>
      <Header
        title="Лаборатория экономики"
        subtitle="Три стратегии на общих входных данных · Отдельный расчёт"
      >
        <button className="btn" disabled={busy} onClick={() => exportResult(result, 'json')}>
          <DownloadSimpleIcon size={17} />
          JSON
        </button>
        <button className="btn" disabled={busy} onClick={() => exportResult(result, 'csv')}>
          <DownloadSimpleIcon size={17} />
          CSV
        </button>
      </Header>
      <div className="mx-lab">
        <Card
          title="Условия опыта"
          extra={source ? <Badge>Ветка №{source}</Badge> : <small>10 сценариев</small>}
          cls="mx-options"
        >
          <form
            onSubmit={(e) => {
              e.preventDefault()
              run(draft, source)
            }}
          >
            <label className="nl-field">
              <span>Сценарий</span>
              <select
                aria-label="Сценарий опыта"
                disabled={busy}
                value={control ? 'control' : draft.preset}
                onChange={(e) =>
                  update(
                    e.target.value === 'control'
                      ? config.control
                      : config.presets.find((p) => p.preset === e.target.value),
                    source,
                  )
                }
              >
                {config.presets.map((p) => (
                  <option key={p.preset} value={p.preset}>
                    {presets[p.preset][0]}
                  </option>
                ))}
                <option value="control">{studyName(config.control)}</option>
              </select>
            </label>
            <p className="mx-note">
              {control ? '1 000 GPU, 100 заказчиков, 500 заказов по 200 кадров.' : presets[draft.preset][1]}
            </p>
            <div className="nl-form">
              <Field
                title="Период"
                disabled={busy}
                value={draft.days}
                set={(days) => set({ ...draft, days })}
                values={{ 1: '24 часа', 7: '7 дней', 30: '30 дней' }}
              />
              <Field
                title="Seed"
                disabled={busy}
                value={plan.seed}
                min={0}
                max={4294967295}
                set={(seed) => set({ ...draft, plan: { ...plan, seed } })}
              />
            </div>
            <button
              type="button"
              className="mx-param-button"
              disabled={busy}
              onClick={() => toggle({ draft, source })}
            >
              <SlidersHorizontalIcon size={18} />
              <span>
                Все параметры
                <small>
                  {number(plan.nodes)} GPU · {number(plan.orders * plan.frames)} кадров
                </small>
              </span>
            </button>
            {error && (
              <p className="mx-error" role="alert">
                {error}
              </p>
            )}
            <button className="btn primary" disabled={!ready || busy || !!error}>
              <PlayIcon weight="fill" size={15} />
              {waiting ? 'Идёт расчёт…' : 'Сравнить стратегии'}
            </button>
          </form>
        </Card>
        <StrategyChart result={result} />
      </div>
      {busy || changed ? (
        <div className="nl-hint" role="status">
          {waiting
            ? 'Модель считает три стратегии. Часы сети продолжают работать.'
            : refreshing
              ? 'Загружаем результаты…'
              : 'Условия изменились. Нажмите «Сравнить стратегии», чтобы обновить результаты.'}
        </div>
      ) : null}
      <Card cls="mx-history-bar">
        <div className="nl-entity">
          <FlaskIcon size={21} />
          <div>
            <b>
              {title(result)}
              {result.parent ? ' · из №' + result.parent : ''}
            </b>
            <small>
              {number(result.rows[0].frames)} кадров · {duration(result.study.days)} · Seed{' '}
              {result.study.plan.seed}
            </small>
          </div>
        </div>
        <div className="nl-tools">
          {results.length > 0 && (
            <select
              aria-label="История опытов"
              disabled={busy}
              value={result.id}
              onChange={(e) => {
                const r = results.find((v) => v.id === +e.target.value)
                choose(r.id)
                update(r.study)
              }}
            >
              {results.map((r) => (
                <option key={r.id} value={r.id}>
                  №{r.id} · {studyName(r.study)}
                </option>
              ))}
            </select>
          )}
          <button
            className="btn"
            disabled={!ready || busy}
            onClick={() => run(result.study, result.id ?? null)}
          >
            <ArrowsClockwiseIcon size={16} />
            Повторить
          </button>
          {result.id && (
            <button
              className="btn"
              disabled={!ready || busy}
              onClick={() => toggle({ draft: result.study, source: result.id })}
            >
              <GitBranchIcon size={16} />
              Создать ветку
            </button>
          )}
        </div>
      </Card>
      <Metrics result={result} />
      <small>
        Сервер хранит 12 последних опытов. Ветка и повтор сохраняют исходный опыт. Экспорт относится к
        выбранному результату.
      </small>
      {edit && (
        <StudyEditor
          source={edit.draft}
          apply={(v) => {
            update(v, edit.source)
            toggle(null)
          }}
          close={() => toggle(null)}
        />
      )}
    </>
  )
}

export function Laboratory() {
  const { state: s } = useSim()
  const [config, , error] = useResource('market')
  const [results, , message] = useResource('studies', s.studyId)
  if (error || message) return error || message
  if (!config || !results) return <Empty>Загружаем параметры лаборатории…</Empty>
  return <Experiment config={config} results={results} />
}
