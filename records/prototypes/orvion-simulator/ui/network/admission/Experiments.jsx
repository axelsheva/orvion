import { useState } from 'react'
import {
  ArrowRightIcon,
  CoinsIcon,
  GaugeIcon,
  GraphicsCardIcon,
  IdentificationCardIcon,
  KeyIcon,
  PulseIcon,
  ShieldCheckIcon,
  TimerIcon,
  UsersThreeIcon,
  WarningCircleIcon,
} from '@phosphor-icons/react'
import { Badge, Card } from '../../Workspace.jsx'
import { Rows } from '../../Details.jsx'
import { Bar, Field, Glyph, KPI, More, Switch } from '../parts.jsx'
import { cash, number, pct } from '../model.js'
import {
  devices,
  topologies,
  topoText,
  testFields,
  moneyFields,
  label,
  bounded,
  screens,
  ratio,
  rules,
} from './model.js'
import { Parameters } from './Parameters.jsx'

const without = (fields, key) => Object.fromEntries(Object.entries(fields).filter(([id]) => id !== key))
function LocalForm({ model, mode }) {
  const [edits, set] = useState(null)
  const probe = mode === 'probe'
  const spec = edits || model.spec
  function apply(e) {
    e.preventDefault()
    model.inspect({
      ...spec,
      rule: probe ? (screens(spec.rule) ? spec.rule : 'ready') : bounded(spec.rule) ? spec.rule : 'risk',
    })
    set(null)
  }
  return (
    <form onSubmit={apply}>
      <fieldset className="fa-stack al-edit" disabled={model.pending}>
        {probe ? (
          <Field
            title="Профиль Aurora 01"
            values={devices}
            value={spec.device}
            set={(device) => set({ ...spec, device })}
          />
        ) : (
          <Field
            title="Правило с ограничением"
            values={{ risk: rules.risk, hybrid: rules.hybrid }}
            value={bounded(spec.rule) ? spec.rule : 'risk'}
            set={(rule) => set({ ...spec, rule })}
          />
        )}
        <Parameters
          spec={spec}
          set={set}
          fields={probe ? { ...testFields, checkCost: moneyFields.checkCost } : without(moneyFields, 'bid')}
        />
        <small>
          {probe
            ? 'Проба действует до истечения срока или до следующей проверки по числу выдач. Для опыта включим проверку готовности.'
            : 'Заказчик оплачивает каждую пробу и каждый срыв. Цена задержки нужна только для оценки ущерба.'}
        </small>
        <button className="btn primary" disabled={model.pending}>
          {probe ? 'Проверить на копии' : 'Проверить лимит'}
          <ArrowRightIcon size={16} />
        </button>
      </fieldset>
    </form>
  )
}

function ProbeMeter({ report, timeout }) {
  const length = (100 * report.elapsed) / timeout
  return (
    <div className="al-probe">
      <svg viewBox="0 0 240 138" aria-hidden>
        <path
          d="M24 113 A96 96 0 0 1 216 113"
          pathLength="100"
          stroke="var(--line)"
          strokeWidth="15"
          strokeLinecap="round"
          fill="none"
        />
        <path
          d="M24 113 A96 96 0 0 1 216 113"
          pathLength="100"
          stroke={report.passed ? 'var(--teal)' : 'var(--orange)'}
          strokeWidth="15"
          strokeLinecap="round"
          fill="none"
          strokeDasharray={length + ' 102'}
        />
        {Array.from({ length: 21 }, (_, i) => (
          <path
            key={i}
            transform={'rotate(' + (i * 9 - 90) + ' 120 113)'}
            d={i % 5 ? 'M120 33v4' : 'M120 33v8'}
            stroke="var(--soft)"
            opacity=".6"
            strokeWidth="1.4"
          />
        ))}
        <text x="120" y="95" className="main">
          {report.elapsed} мс
        </text>
        <text x="120" y="114">
          {report.timeout ? 'истёк срок' : 'ответ GPU'}
        </text>
        <text x="22" y="136">
          0
        </text>
        <text x="214" y="136">
          {timeout} мс
        </text>
      </svg>
    </div>
  )
}
export function Readiness({ model }) {
  const { spec: s, data, shared, live } = model
  const result = data.gpu
  const rule = screens(s.rule) ? s.rule : 'ready'
  const m = data.comparison.find((c) => c.rule === rule).stats
  const empty = m.tests - m.capable
  const good = result.passed
  return (
    <>
      {!screens(s.rule) && (
        <div className="al-line al-note">
          <span>
            Правило «{rules[s.rule]}» не проверяет GPU. Ниже показан опыт с проверкой для тех же {s.orders}{' '}
            заказов.
          </span>
          <button
            className="nl-jump"
            disabled={model.pending}
            onClick={() => model.adjust({ rule: 'ready' })}
          >
            Включить на копии <ArrowRightIcon size={14} />
          </button>
        </div>
      )}
      <KPI
        items={[
          ['Пробы готовности', number(m.tests), 'Принято · ' + number(m.accepted), GaugeIcon, 'blue'],
          [
            'Цена всех проб',
            cash(m.tests * s.checkCost, false),
            'По ' + cash(s.checkCost) + ' за пробу',
            CoinsIcon,
            'purple',
          ],
          [
            'Ложный допуск',
            ratio(m.falseAccept, empty),
            number(m.falseAccept) + ' из ' + number(empty) + ' неготовых',
            WarningCircleIcon,
            'orange',
          ],
          [
            'Ложный отказ',
            ratio(m.falseReject, m.capable),
            number(m.falseReject) + ' из ' + number(m.capable) + ' готовых',
            ShieldCheckIcon,
            'teal',
          ],
        ]}
      />
      <div className="al-pair al-equal">
        <Card
          title="Проба Aurora 01"
          extra={<Badge tone={good ? 'green' : 'orange'}>{good ? 'Проба пройдена' : 'Отказ'}</Badge>}
        >
          <div className="fa-pick">
            <Glyph icon={GraphicsCardIcon} tone="teal" />
            <div>
              <b>RTX 4080 · 16 ГБ</b>
              <p className="mx-note">{devices[s.device]}</p>
            </div>
          </div>
          <ProbeMeter report={result} timeout={s.timeout} />
          <Rows
            items={[
              ['Сложность', s.difficulty + ' из 10'],
              [
                'Ошибка ответа',
                result.timeout ? 'Нет ответа' : result.deviation + ' % из ' + s.tolerance + ' %',
              ],
              ['Срок действия', s.validity + ' L'],
              [
                'Проба в Desktop',
                shared && live.reading ? (live.reading.passed ? 'Успех' : 'Отказ') : 'Нет записи',
              ],
            ]}
          />
          <div className="al-inspect-info">
            <b>
              {s.device === 'late' && good
                ? 'Проба прошла, но аренда сорвётся'
                : good
                  ? 'Ответ укладывается в условия'
                  : result.timeout
                    ? 'Нет ответа в срок'
                    : 'Ошибка выше допуска'}
            </b>
            <span>
              Это контрольная проба первого раунда. Она не списывает ORV. Заказ платит за пробы при отборе.
            </span>
          </div>
        </Card>
        <Card title="Условия пробы" extra={<Badge>Модель GPU</Badge>}>
          <LocalForm key={JSON.stringify(s)} model={model} mode="probe" />
        </Card>
      </div>
      <Card title="Что меняет проверка" extra={<More to="risk">Стоимость</More>}>
        <p className="mx-note">
          Один seed · заказов {s.orders} · показатели вверху относятся к правилу «{rules[rule]}». Проба
          оценивает ответ, но не гарантирует выполнение кадра.
        </p>
        <div className="al-table al-tests">
          <div className="al-columns">
            <span>Правило</span>
            <span>Получили работу</span>
            <span>Срывы</span>
            <span>Пробы и срывы, ORV</span>
          </div>
          {data.comparison
            .filter((c) => ['j1', 'ready', 'hybrid'].includes(c.rule))
            .map(({ rule: id, stats }) => (
              <button
                key={id}
                disabled={model.pending}
                aria-pressed={s.rule === id}
                onClick={() => model.adjust({ rule: id })}
              >
                <strong>{rules[id]}</strong>
                <span data-label="Получили работу">
                  {stats.reached} / {s.honest}
                </span>
                <span data-label="Срывы">{number(stats.missed)}</span>
                <span data-label="Риск, ORV">{cash(stats.riskUsed, false)}</span>
              </button>
            ))}
        </div>
      </Card>
    </>
  )
}

function Connections({ rows, truth, selected, choose, spec }) {
  const key = truth ? 'owner' : 'address'
  const groups = [...new Set(rows.map((o) => o[key]))]
  const height = rows.length * 48
  const y = (i, n) => ((i + 0.5) * height) / n
  const tone = (o) => (o.id === selected ? 'var(--blue)' : truth ? 'var(--purple)' : 'var(--teal)')
  return (
    <div className="al-map">
      <div className="al-line">
        <small>Заявки</small>
        <small>{truth ? 'Владельцы модели' : 'Сетевые адреса'}</small>
      </div>
      <div className="al-graph" style={{ height }}>
        <div>
          {rows.map((o) => (
            <button key={o.id} onClick={() => choose(o.id)} aria-pressed={selected === o.id}>
              <KeyIcon size={14} />
              {label(o, spec)}
            </button>
          ))}
        </div>
        <svg
          viewBox={'0 0 100 ' + height}
          preserveAspectRatio="none"
          role="img"
          aria-label="Связи выбранных заявок"
        >
          {rows.map((o, i) => {
            const a = y(i, rows.length),
              b = y(groups.indexOf(o[key]), groups.length)
            return (
              <path
                key={o.id}
                d={'M0 ' + a + ' C47 ' + a + ' 53 ' + b + ' 100 ' + b}
                vectorEffect="non-scaling-stroke"
                stroke={tone(o)}
                strokeWidth={o.id === selected ? 2.8 : 1.5}
                fill="none"
                opacity={o.id === selected ? 1 : 0.55}
              />
            )
          })}
        </svg>
        <div>
          {groups.map((g) => (
            <div key={g} className={'al-group ' + (truth ? 'truth' : 'observed')}>
              {truth ? 'Оператор ' : 'Адрес '}
              {number(g)}
            </div>
          ))}
        </div>
      </div>
    </div>
  )
}
export function Owners({ model }) {
  const { spec: s, trial } = model
  const [mode, switchMode] = useState('truth')
  const [which, set] = useState('auto')
  const truth = mode === 'truth'
  const group = !s.empty
    ? 'group'
    : which === 'auto'
      ? (model.selected ? model.selected <= s.honest : s.topology === 'household')
        ? 'group'
        : 'other'
      : which
  const rows = trial.offers.filter((o) => (group === 'group' ? o.id <= s.honest : o.id > s.honest))
  const first =
    rows.find((o) => o.id === model.selected) || rows.reduce((a, b) => (a.id < b.id ? a : b), rows[0])
  const current = first || trial.offers[0]
  const sample = rows
    .slice()
    .sort((a, b) => a.id - b.id)
    .slice(0, 6)
  if (first && !sample.includes(first)) sample[sample.length - 1] = first
  const count = (key) => new Set(trial.offers.map((o) => o[key]).filter(Boolean)).size
  const lost = trial.rounds
    .flatMap((r) => r.picks)
    .filter((p) => !p.veteran && p.id === current.id && !p.success).length
  return (
    <>
      <div className="al-topologies">
        {Object.entries(topologies).map(([v, text]) => (
          <button
            key={v}
            disabled={model.pending}
            aria-pressed={v === s.topology}
            onClick={() => {
              set('auto')
              model.adjust({ topology: v })
            }}
          >
            {text}
          </button>
        ))}
      </div>
      <KPI
        items={[
          [
            'Открытые ключи',
            number(count('key')),
            'Заявок · ' + number(trial.offers.length),
            KeyIcon,
            'blue',
          ],
          ['Адреса', number(count('address')), 'Видит планировщик', PulseIcon, 'teal'],
          [
            'Владельцы',
            truth ? number(count('owner')) : 'Скрыто',
            'Только в модели',
            UsersThreeIcon,
            'purple',
          ],
          [
            'Разные GPU',
            truth ? number(count('gpu')) : 'Скрыто',
            'Без опытных нод',
            GraphicsCardIcon,
            'orange',
          ],
        ]}
      />
      <div className="al-pair">
        <Card
          title="Связи заявок"
          extra={
            <Switch
              label="Какие данные видны"
              values={{ truth: 'Модель', observed: 'Планировщик' }}
              value={mode}
              set={switchMode}
            />
          }
        >
          <div className="fa-pick">
            <select
              aria-label="Группа для карты"
              value={group}
              onChange={(e) => {
                set(e.target.value)
                model.pick(null)
              }}
            >
              <option value="group">Новички с GPU</option>
              {s.empty > 0 && <option value="other">Дополнительные заявки</option>}
            </select>
            <select
              aria-label="Номер заказа для карты"
              disabled={model.pending}
              value={trial.order}
              onChange={(e) => model.changeOrder(Number(e.target.value))}
            >
              {Array.from({ length: s.orders }, (_, i) => (
                <option key={i} value={i + 1}>
                  Заказ {i + 1}
                </option>
              ))}
            </select>
          </div>
          <Connections rows={sample} truth={truth} spec={s} selected={current.id} choose={model.pick} />
          <small>
            Показано {sample.length} из {number(rows.length)}. Выберите ключ, чтобы разобрать его историю.
          </small>
        </Card>
        <Card
          title="Карточка участника"
          extra={
            <Badge tone={truth ? 'purple' : 'green'}>{truth ? 'Внутри модели' : 'Открытые данные'}</Badge>
          }
        >
          <div className="fa-pick">
            <Glyph icon={IdentificationCardIcon} tone={truth ? 'purple' : 'teal'} />
            <strong>{label(current, s)}</strong>
          </div>
          <Rows
            items={[
              ['Ключ', number(current.key)],
              ['Адрес', number(current.address)],
              ['Кадры ранее', number(current.prior)],
              ['Успехи за заказ', current.wins],
              ['Срывы за заказ', lost],
              ['Владелец', truth ? 'Оператор ' + number(current.owner) : 'Неизвестен'],
              ['Оборудование', truth ? (current.gpu ? 'GPU ' + current.gpu : 'Нет GPU') : 'Неизвестно'],
            ]}
          />
          <div className="al-inspect-info">
            <b>{truth ? topologies[s.topology] : 'Границы наблюдения'}</b>
            <span>
              {truth
                ? topoText[s.topology]
                : 'Общий адрес не доказывает, что у заявок один владелец. Скрытые связи не входят в правила допуска.'}
            </span>
          </div>
          <button
            className="nl-jump"
            onClick={() => {
              model.pick(current.id)
              location.hash = '#/admission'
            }}
          >
            Показать в очереди <ArrowRightIcon size={15} />
          </button>
        </Card>
      </div>
    </>
  )
}

function Waterfall({ items, total }) {
  return (
    <div className="al-waterfall">
      <div className="al-stackbar" aria-hidden>
        {items
          .filter((r) => r[1])
          .map(([key, value, tone]) => (
            <span
              key={key}
              className={'nl-' + tone}
              style={{ width: (100 * value) / Math.max(total, 1) + '%' }}
            />
          ))}
      </div>
      {items.map(([key, value, tone]) => (
        <div key={key} className={'nl-' + tone}>
          <i />
          <span>{key}</span>
          <b>{cash(value)}</b>
        </div>
      ))}
      <div className="al-total">
        <strong>Всего</strong>
        <strong>{cash(total)}</strong>
      </div>
    </div>
  )
}
export function Risk({ model }) {
  const { spec: s, live, job, current, trial } = model
  const [mode, select] = useState('actual')
  const m = trial.stats
  const predicted = !job || mode === 'projection'
  const held =
    job &&
    job.state !== 'approval' &&
    job.state !== 'declined' &&
    (job.reserved || job.spent || job.returned || job.costs.readiness)
  const tests = predicted ? m.tests : live.tests
  const cost = predicted ? m.riskUsed : live.riskUsed
  const paid = predicted ? m.payments : job.spent
  const count = predicted ? m.paid : job.paid
  const denied = predicted ? m.denied : live.denied
  const total = predicted || held ? current.budget : 0
  const charges = predicted ? m.charges : job.costs.checks + job.costs.fees + cost
  const losses = cost - tests * s.checkCost
  const cap = bounded(s.rule)
  const elapsed = predicted ? m.worst * 5 : model.time
  const control = Math.ceil(100 / s.workers)
  const extraSeconds = Math.max(0, elapsed - control * 5)
  const [block, setBlock] = useState(0)
  const section = Math.min(block, Math.floor((trial.rounds.length - 1) / 10))
  const next = trial.rounds.find((r) => r.refused > 0)
  const verify = model.data.rates.verify * count
  const fees = model.data.rates.fee * count
  const delay = Math.round((extraSeconds * s.delayCost) / 5)
  return (
    <>
      <div className="al-line">
        <div className="fa-pick">
          {job ? (
            <Switch
              label="Состояние расчёта"
              value={mode}
              values={{ actual: 'Заказ B201', projection: 'Прогноз' }}
              set={select}
            />
          ) : (
            <Badge>Прогноз для заказа {trial.order}</Badge>
          )}
          <small>{cap ? 'Лимит действует до назначения' : 'Без ограничения расходов на допуск'}</small>
        </div>
        {job ? (
          <button className="nl-jump" onClick={() => model.open('order', 1)}>
            Условия B201 <ArrowRightIcon size={16} />
          </button>
        ) : (
          <More to="admission">К очереди</More>
        )}
      </div>
      <KPI
        items={[
          [
            'Цена кадра',
            count ? cash(Math.round((paid + charges) / count), false) : '—',
            'ORV · оплачено ' + count + ' из 100',
            CoinsIcon,
            'blue',
          ],
          [
            'Пробы и срывы',
            cash(cost, false),
            cap ? 'Из ' + cash(s.risk) : 'ORV · без лимита',
            ShieldCheckIcon,
            'orange',
          ],
          ['Отказ по лимиту', denied, 'До выдачи кадра', WarningCircleIcon, 'purple'],
          [
            'Время',
            number(elapsed / 5) + ' L',
            'Сверх ' + control + ' L · ' + extraSeconds + ' с',
            TimerIcon,
            'teal',
          ],
        ]}
      />
      <div className="al-pair al-equal">
        <Card
          title={predicted ? 'Прогноз расходов' : 'Сверка резерва'}
          extra={<Badge tone="green">{predicted ? 'Расчёт' : 'Общий счёт'}</Badge>}
        >
          <Waterfall
            total={total}
            items={[
              ['Выплаты за кадры', paid, 'blue'],
              ['Пробы готовности', tests * s.checkCost, 'purple'],
              ['Срывы аренды', losses, 'orange'],
              ['Проверки кадров', verify, 'teal'],
              ['Комиссии', fees, 'red'],
              ['Возврат', predicted ? m.returned : job.returned, 'green'],
              ['В резерве', predicted ? 0 : job.reserved, 'held'],
            ]}
          />
          <p className="mx-note">
            {total
              ? 'Резерв равен сумме выплат, расходов, возврата и остатка.'
              : 'Резерва нет. Для запуска нужен резерв ' + cash(current.budget) + '.'}
          </p>
        </Card>
        <Card
          title="Лимит на заказ"
          extra={<Badge tone={cap ? 'green' : 'orange'}>{cap ? 'Активен' : 'Для сравнения'}</Badge>}
        >
          <LocalForm key={JSON.stringify(s)} model={model} mode="risk" />
        </Card>
      </div>
      <div className="al-pair">
        <Card title="Расход риска по раундам" extra={<Badge>Прогноз · ORV</Badge>}>
          {trial.rounds.length > 10 && (
            <div className="fa-pick">
              <select
                aria-label="Раунды графика"
                value={section}
                onChange={(e) => setBlock(Number(e.target.value))}
              >
                {Array.from({ length: Math.ceil(trial.rounds.length / 10) }, (_, i) => (
                  <option key={i} value={i}>
                    Раунды {1 + i * 10}–{Math.min(trial.rounds.length, (i + 1) * 10)}
                  </option>
                ))}
              </select>
            </div>
          )}
          <div className="al-spend">
            {trial.rounds.slice(section * 10, section * 10 + 10).map((w) => (
              <button
                key={w.index}
                onClick={() => {
                  model.seek(w.index)
                  location.hash = '#/admission'
                }}
                aria-label={'Разобрать раунд ' + w.index + ' · ' + cash(w.expense)}
              >
                <span>{cash(w.expense, false)}</span>
                <i
                  className={w.refused ? 'refused' : ''}
                  style={{ height: Math.max(2, (128 * w.expense) / Math.max(1, m.riskUsed)) }}
                />
                <b>{w.index}</b>
              </button>
            ))}
          </div>
          <div className="al-line">
            <small>Накопленная сумма · 1 L = 5 с</small>
            <b>Предел по условиям · {cash(current.exposure)}</b>
          </div>
          <Bar value={pct(cost, cap ? s.risk : current.exposure)} tone="orange" />
          <div className="al-inspect-info">
            <b>{next ? 'Раунд ' + next.index + ' · отказ до списания' : 'Когда выдача остановится'}</b>
            <span>
              {next
                ? 'Если все открытые попытки сорвутся, для следующей не хватит лимита. Её получит опытная нода.'
                : cap
                  ? 'Перед выдачей сервер учитывает цену пробы и возможные срывы всех одновременных попыток.'
                  : 'У этого правила нет жёсткого лимита. Примените лимит к копии, чтобы ограничить расходы на пробы и срывы.'}
            </span>
          </div>
        </Card>
        <Card title="Время и ущерб">
          <Rows
            items={[
              ['Без новичков', control + ' L · ' + control * 5 + ' с'],
              [
                'Повторы',
                predicted
                  ? m.missed
                  : trial.rounds
                      .slice(0, live.round)
                      .flatMap((w) => w.picks)
                      .filter((p) => p.retry).length,
              ],
              ['Пробы GPU', tests],
              ['Задержка сверх ' + control + ' L', extraSeconds + ' с'],
              ['Оценка задержки', cash(delay)],
              ['Риск с задержкой', cash(cost + delay)],
              ['Худший риск в опыте', cash(current.stats.worstRisk)],
            ]}
          />
          <p className="mx-note">
            Оценка задержки не входит в списания. Опытные ноды работают параллельно. Повтор кадра может не
            увеличить время заказа.
          </p>
        </Card>
      </div>
    </>
  )
}
