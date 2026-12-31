import { useState, useEffect, useRef } from 'react'
import {
  ArrowRightIcon,
  CaretRightIcon,
  DownloadSimpleIcon,
  FlaskIcon,
  PauseIcon,
  PlayIcon,
  PlusIcon,
  StopIcon,
  TrashIcon,
} from '@phosphor-icons/react'
import { useSim } from '../../session.jsx'
import { saveFile, Rows } from '../../Details.jsx'
import { Card, Badge, Dialog } from '../../Workspace.jsx'
import { Field, Bar, Glyph, More } from '../parts.jsx'
import { cash, number, pct, unit } from '../model.js'
import { api, request, rules, queueFields, testFields, topologies, ratio, price } from './model.js'

const labels = {
  idle: 'Ещё нет серии',
  running: 'Идёт расчёт',
  paused: 'Пауза',
  complete: 'Завершена',
  stopped: 'Остановлена',
}
const axes = {
  slots: queueFields.slots,
  workers: queueFields.workers,
  records: queueFields.records,
  batch: queueFields.batch,
  ttl: queueFields.ttl,
  ...testFields,
  risk: ['Лимит риска', 0, 100 * unit, 'ORV'],
}
const names = Object.fromEntries(Object.keys(axes).map((k) => [k, axes[k][0]]))
const firstAxis = (parameter) => {
  const [, start, end] = axes[parameter]
  return parameter === 'slots'
    ? { parameter, start: 10, end: 40, step: 10 }
    : parameter === 'risk'
      ? { parameter, start: 0, end: 100000, step: 50000 }
      : { parameter, start, end: Math.min(start + 1, end), step: 1 }
}
const conditions = (g, series) =>
  series.sweep.axes
    .map(({ parameter: k }) => names[k] + ' ' + (k === 'risk' ? cash(g.spec[k]) : g.spec[k]))
    .join(' · ')
function Range({ axis, change, remove }) {
  const { parameter } = axis
  const [, min, max] = axes[parameter]
  const scale = parameter === 'risk' ? unit : 1
  return (
    <div className="al-range">
      <select
        aria-label="Параметр диапазона"
        value={parameter}
        onChange={(e) => change(firstAxis(e.target.value))}
      >
        {Object.entries(names).map(([id, text]) => (
          <option key={id} value={id}>
            {text}
            {id === 'risk' ? ' · ORV' : ''}
          </option>
        ))}
      </select>
      <button className="sr-tool" type="button" onClick={remove} aria-label="Убрать диапазон">
        <TrashIcon size={16} />
      </button>
      <div>
        {Object.entries({ start: 'От', end: 'До', step: 'Шаг' }).map(([key, label]) => (
          <Field
            key={key}
            title={label}
            min={(key === 'step' ? 1 : min) / scale}
            max={max / scale}
            step={1 / scale}
            value={axis[key] === '' ? '' : axis[key] / scale}
            set={(v) => change({ ...axis, [key]: v === '' ? '' : Math.round(v * scale) })}
          />
        ))}
      </div>
    </div>
  )
}
function Setup({ model, start, active, busy, series }) {
  const spec = active ? series.sweep.spec : model.spec
  const [selected, pick] = useState(series.sweep?.rules || Object.keys(rules))
  const [seeds, count] = useState(series.sweep?.seeds || 100)
  const [ranges, set] = useState(series.sweep?.axes || [])
  const [scenario, scenarioSet] = useState(null)
  const plan = {
    spec: { ...spec, topology: scenario || spec.topology },
    rules: selected,
    seeds,
    axes: ranges,
  }
  let n = selected.length
  for (const a of ranges) n *= a.step ? (a.end - a.start) / a.step + 1 : 0
  const invalid =
    !selected.length ||
    !Number.isInteger(n) ||
    n <= 0 ||
    n > 28 ||
    n * seeds > 70000 ||
    ranges.some((a) => a.step <= 0 || a.start > a.end || (a.end - a.start) % a.step !== 0) ||
    (ranges.length === 2 && ranges[0].parameter === ranges[1].parameter)
  const next = Object.keys(axes).find((k) => !ranges.some((a) => a.parameter === k))
  return (
    <Card title="План серии" cls="al-setup" extra={<Badge>v{spec.version}</Badge>}>
      <form
        onSubmit={(e) => {
          e.preventDefault()
          if (!invalid && !busy && !active) start(plan)
        }}
      >
        <fieldset className="fa-stack" disabled={active || busy || model.pending}>
          <Field title="Сценарий" values={topologies} value={plan.spec.topology} set={scenarioSet} />
          <div className="al-fields">
            <Field
              title="Число seed"
              values={{ 100: '100', 1000: '1 000', 10000: '10 000' }}
              value={seeds}
              set={count}
            />
            <div className="al-spec">
              <small>Начало</small>
              <b>{spec.seed}</b>
            </div>
          </div>
          <div className="al-line">
            <b>Правила</b>
            <button
              type="button"
              className="nl-jump"
              onClick={() => pick(selected.length === 7 ? [] : Object.keys(rules))}
            >
              {selected.length === 7 ? 'Снять выбор' : 'Выбрать все'}
            </button>
          </div>
          <div className="al-rules">
            {Object.entries(rules).map(([k, label]) => (
              <label key={k}>
                <input
                  type="checkbox"
                  checked={selected.includes(k)}
                  onChange={(e) => {
                    const value = e.target.checked ? [...selected, k] : selected.filter((r) => r !== k)
                    pick(Object.keys(rules).filter((id) => value.includes(id)))
                  }}
                />
                {label}
              </label>
            ))}
          </div>
          {ranges.map((r, i) => (
            <Range
              key={i}
              axis={r}
              change={(v) => set(ranges.map((r, j) => (j === i ? v : r)))}
              remove={() => set(ranges.filter((_, j) => i !== j))}
            />
          ))}
          {ranges.length < 2 && (
            <button type="button" className="nl-jump" onClick={() => set([...ranges, firstAxis(next)])}>
              <PlusIcon size={15} />
              Добавить диапазон
            </button>
          )}
          <small>
            {spec.orders} × 100 кадров · опытные GPU {spec.workers} · новички {spec.honest} · доп. заявки{' '}
            {number(spec.empty)}
          </small>
          {invalid ? (
            <div className="al-error" role="alert">
              {!selected.length
                ? 'Выберите хотя бы одно правило.'
                : 'Проверьте шаги и разные параметры. Допустимо до 28 вариантов и 70 000 строк.'}
            </div>
          ) : (
            <div className="al-line">
              <small>
                {number(n)} × {number(seeds)} seed
              </small>
              <b>{number(n * seeds)} строк</b>
            </div>
          )}
          <button type="submit" className="btn primary" disabled={invalid || active || busy || model.pending}>
            <PlayIcon weight="fill" size={15} />
            Начать серию
          </button>
        </fieldset>
      </form>
    </Card>
  )
}

function Controls({ series, run, busy, save }) {
  const { status, count, total, id } = series
  const percent = total ? Math.floor((count * 100) / total) : 0
  const active = ['running', 'paused'].includes(status)
  return (
    <Card
      title={id ? 'Серия №' + id : 'Состояние серии'}
      extra={<Badge tone={active ? 'blue' : id ? 'green' : 'purple'}>{labels[status]}</Badge>}
    >
      {id ? (
        <div className="fa-stack">
          <div className="al-line">
            <strong>
              {number(count)} / {number(total)} строк
            </strong>
            <b>{percent} %</b>
          </div>
          <Bar value={percent} tone={active ? 'blue' : 'teal'} />
          <small>
            {topologies[series.sweep.spec.topology]} · seed {series.sweep.spec.seed} · заказов{' '}
            {series.sweep.spec.orders} · шаг seed {number(series.stride)}
          </small>
          <div className="fa-pick">
            {active && (
              <>
                <button
                  disabled={busy}
                  className="btn primary"
                  onClick={() => run(status === 'paused' ? 'resume' : 'pause')}
                >
                  {status === 'paused' ? (
                    <>
                      <PlayIcon size={16} />
                      Продолжить
                    </>
                  ) : (
                    <>
                      <PauseIcon size={16} />
                      Пауза серии
                    </>
                  )}
                </button>
                <button className="btn" disabled={busy} onClick={() => run('stop')}>
                  <StopIcon size={16} />
                  Остановить
                </button>
              </>
            )}
            {['json', 'csv'].map((k) => (
              <button key={k} className="btn" disabled={busy || !count} onClick={() => save(k)}>
                <DownloadSimpleIcon size={15} />
                {k.toUpperCase()}
              </button>
            ))}
          </div>
          {series.error && <p role="alert">{series.error}</p>}
        </div>
      ) : (
        <div className="fa-verdict">
          <Glyph icon={FlaskIcon} />
          <div>
            <b>Запустите сравнение</b>
            <p className="mx-note">
              Каждое правило получит одинаковые seed. Можно поставить серию на паузу и вернуться к ней позже.
            </p>
          </div>
        </div>
      )}
    </Card>
  )
}

function Distribution({ model, series, group }) {
  const [what, choose] = useState('reach')
  const { histogram: h, spec: s } = group
  const q = group[what]
  if (!group.count || !q) return <Card title="Распределение">Ждём первые результаты…</Card>
  const worst = group.worst
  const max = Math.max(...h, 1)
  const fmt = (v) => (['price', 'risk'].includes(what) ? cash(v, false) : number(v))
  function inspect(seed) {
    model.inspect({ ...s, seed }, 'Серия №' + series.id + ' · ' + rules[s.rule] + ' · seed ' + seed)
    location.hash = '#/admission'
  }
  return (
    <>
      <div className="al-line">
        <div>
          <strong>{rules[s.rule]}</strong>
          <p className="mx-note">
            {conditions(group, series) && conditions(group, series) + ' · '}
            {number(group.count)} seed
          </p>
        </div>
        <Badge tone={group.passed === group.count ? 'green' : 'orange'}>
          {ratio(group.passed, group.count)} по трём условиям
        </Badge>
      </div>
      <div
        className="al-hist"
        role="img"
        aria-label={'Распределение охвата, медиана ' + group.reach.median + ' из ' + s.honest}
      >
        {h.map((v, i) => (
          <div key={i} title={i + ' с работой · ' + v + ' опытов'}>
            <i
              className={i === s.honest ? 'full' : ''}
              style={{ height: v ? Math.max(2, (130 * v) / max) : 0 }}
            />
            <span>{!(i % Math.ceil(h.length / 9)) || i === s.honest ? i : ''}</span>
          </div>
        ))}
      </div>
      <small>Новички с работой · высота показывает число опытов. Максимум в столбце — {number(max)}.</small>
      <details className="al-frequencies">
        <summary>Число опытов по охвату</summary>
        <table aria-label="Распределение охвата">
          <thead>
            <tr>
              <th scope="col">Новички с работой</th>
              <th scope="col">Опыты</th>
              <th scope="col">Доля</th>
            </tr>
          </thead>
          <tbody>
            {h.map((value, i) => (
              <tr key={i}>
                <th scope="row">{i}</th>
                <td>{number(value)}</td>
                <td>{ratio(value, group.count)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
      <Rows
        items={[
          ['Все получили работу', ratio(group.all, group.count)],
          ['Каждый заказ ≤ 20 L', ratio(group.timely, group.count)],
          ['Риск ≤ ' + cash(s.risk), ratio(group.affordable, group.count)],
        ]}
      />
      <div className="fa-pick">
        <select aria-label="Показатель распределения" value={what} onChange={(e) => choose(e.target.value)}>
          <option value="reach">Охват, нод</option>
          <option value="risk">Риск, ORV</option>
          <option value="leases">Длительность, L</option>
          <option value="losses">Срывы за опыт</option>
          <option value="price">Кадр, ORV</option>
        </select>
      </div>
      <div className="al-quant">
        {Object.entries({
          min: 'Мин.',
          p05: 'P05',
          median: 'Медиана',
          p95: 'P95',
          p99: 'P99',
          max: 'Макс.',
        }).map(([k, name]) => (
          <div key={k}>
            <small>{name}</small>
            <b>{fmt(q[k])}</b>
          </div>
        ))}
      </div>
      <div className="al-line">
        <b>Худшие seed по охвату</b>
        <small>Показано {worst.length}</small>
      </div>
      <div className="al-worst">
        {worst.map(({ seed, stats }) => (
          <button key={seed} onClick={() => inspect(seed)} aria-label={'Разобрать seed ' + seed}>
            <b>{seed}</b>
            <span>
              {stats.reached} / {s.honest} нод
            </span>
            <span>{stats.worst} L</span>
            <CaretRightIcon size={16} />
          </button>
        ))}
      </div>
    </>
  )
}
function Initial({ model }) {
  return (
    <Card title="Пробный расчёт" extra={<Badge>seed {model.spec.seed}</Badge>}>
      <div className="fa-stack">
        <p className="mx-note">
          Один опыт на правило. Полосы показывают долю новичков с работой. Справа указана стоимость кадра.
        </p>
        {model.data.comparison.map(({ rule, stats: m }) => (
          <div key={rule}>
            <div className="al-line">
              <span>{rules[rule]}</span>
              <b>
                {m.reached} / {model.spec.honest} · {price(m)}
              </b>
            </div>
            <Bar
              value={pct(m.reached, model.spec.honest)}
              tone={m.reached === model.spec.honest ? 'teal' : 'blue'}
            />
          </div>
        ))}
        <More to="admission">Разобрать заказ</More>
      </div>
    </Card>
  )
}

export function Runner({ model }) {
  const { state, role } = useSim()
  const [series, set] = useState(null)
  const [selected, select] = useState(0)
  const [dialog, confirm] = useState(null)
  const [busy, work] = useState(false)
  const [error, fail] = useState('')
  const [offline, network] = useState('')
  const [refresh, poll] = useState(0)
  const revision = useRef(0)
  useEffect(() => {
    const controller = new AbortController()
    let timer
    const tick = async () => {
      let ms = 1500
      const generation = revision.current
      try {
        const next = await request('series', null, controller.signal)
        if (next.status === 'running') ms = 500
        if (!controller.signal.aborted && revision.current === generation) {
          set(next)
          network('')
        }
      } catch (e) {
        if (!controller.signal.aborted) network(e.message)
      }
      if (!controller.signal.aborted) timer = setTimeout(tick, ms)
    }
    tick()
    return () => {
      controller.abort()
      clearTimeout(timer)
    }
  }, [refresh])
  async function run(type, sweep, confirmed = false) {
    if (!confirmed && (type === 'stop' || (type === 'start' && series.id))) {
      confirm({ type, sweep, id: series.id, revision: series.revision })
      return
    }
    work(true)
    fail('')
    revision.current++
    try {
      const next = await request('series/control', {
        role,
        workspace: state.workspace,
        revision: dialog?.revision ?? series.revision,
        action: { type, sweep },
      })
      if (type === 'start') select(0)
      set(next)
    } catch (e) {
      fail(e.message)
    } finally {
      confirm(null)
      work(false)
      revision.current++
      poll((n) => n + 1)
    }
  }
  async function save(kind) {
    work(true)
    fail('')
    try {
      const result = await fetch(api + 'series/' + series.id + '/' + kind)
      if (!result.ok) throw Error('Не удалось выгрузить серию. Обновите данные.')
      saveFile(await result.blob(), 'Orvion-series-' + series.id + '.' + kind)
    } catch (e) {
      fail(e.message)
    } finally {
      work(false)
    }
  }
  if (!series) return <p>{offline || 'Читаем сохранённую серию…'}</p>
  const active = ['running', 'paused'].includes(series.status)
  const group = series.groups[selected] || series.groups[0]
  const args = { series, model, busy, active, run, save }
  return (
    <>
      {(error || offline) && (
        <div role="alert" className="al-error">
          {error || offline}
        </div>
      )}
      <div className="al-run">
        <div className="al-lab">
          <Setup
            {...args}
            key={series.id + '-' + JSON.stringify(model.spec)}
            start={(s) => run('start', s)}
          />
          <small>
            {state.persistent
              ? 'Серия сохраняется после каждой группы строк. После перезапуска нажмите «Продолжить».'
              : 'Сервер хранит данные только в памяти до остановки.'}{' '}
            Остановка серии сохранит готовые строки без возможности продолжения.
          </small>
        </div>
        <div className="al-lab">
          <Controls {...args} />
          {group ? (
            <Card
              title="Результаты"
              extra={
                <select
                  aria-label="Вариант серии"
                  value={group.index}
                  onChange={(e) => select(Number(e.target.value))}
                >
                  {series.groups.map((g) => (
                    <option key={g.index} value={g.index}>
                      {g.index + 1}. {rules[g.spec.rule]} {conditions(g, series)}
                    </option>
                  ))}
                </select>
              }
            >
              <div className="fa-stack">
                <Distribution model={model} group={group} series={series} />
              </div>
            </Card>
          ) : (
            <Initial model={model} />
          )}
        </div>
      </div>
      {group && (
        <Card title="Все варианты" extra={<small>Доля успешных опытов по каждому условию</small>}>
          <div className="al-table al-variants">
            <div className="al-columns">
              <span>Вариант</span>
              <span>Охват всех</span>
              <span>≤ 20 L</span>
              <span>В лимите</span>
              <span>Все условия</span>
            </div>
            {series.groups.map((g) => (
              <button
                key={g.index}
                aria-pressed={g.index === group.index}
                onClick={() => {
                  select(g.index)
                  document.querySelector('.al-run')?.scrollIntoView()
                }}
              >
                <strong>
                  {g.index + 1}. {rules[g.spec.rule]}
                  <small>{conditions(g, series)}</small>
                </strong>
                <span data-label="Охват всех">{ratio(g.all, g.count)}</span>
                <span data-label="≤ 20 L">{ratio(g.timely, g.count)}</span>
                <span data-label="В лимите">{ratio(g.affordable, g.count)}</span>
                <span data-label="Все условия">{ratio(g.passed, g.count)}</span>
              </button>
            ))}
          </div>
        </Card>
      )}
      {dialog && (
        <Dialog
          title={dialog.type === 'stop' ? 'Остановить серию?' : 'Заменить завершённую серию?'}
          close={() => confirm(null)}
          footer={
            <>
              <button className="btn" onClick={() => confirm(null)}>
                Назад
              </button>
              <button
                className="btn primary"
                disabled={busy}
                onClick={() => run(dialog.type, dialog.sweep, true)}
              >
                {dialog.type === 'stop' ? 'Завершить сейчас' : 'Заменить серию'}
              </button>
            </>
          }
        >
          {dialog.type === 'stop' ? (
            <p>Готовые строки останутся доступны для выгрузки. Для продолжения позднее выберите паузу.</p>
          ) : (
            <p>
              Серия №{dialog.id} перестанет быть доступна в приложении. Если она нужна, сохраните JSON или CSV
              до замены.
            </p>
          )}
        </Dialog>
      )}
    </>
  )
}
