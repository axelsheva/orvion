import { saveFile } from '../Details.jsx'
import { cash, number } from './model.js'
import { fraction } from './trading.js'

export const labels = {
  flood: 'Поток регистраций',
  honest: 'Честный новичок',
  book: 'Полный список',
  purchased: 'Купленная история',
  unreliable: 'Ненадёжные ноды',
  outage: 'Массовый уход',
  concentration: 'Концентрация рынка',
  invalid: 'Возврат к работе',
}
export const cases = {
  flood: 'Завершится ли заказ на 100 кадров за 20 сроков аренды при потоке пустых заявок?',
  honest: 'Получит ли каждый честный новичок хотя бы один кадр среди пустых заявок?',
  book: 'Сможет ли честная заявка с меньшей оценкой вытеснить худшую из заполненного списка?',
  purchased: 'Покрывает ли стоимость искусственной истории потери заказчика при срыве?',
  unreliable: 'Сравните срывы аренды при низких ставках и нестабильной связи.',
  outage: 'Часть нод отключается и возвращается позже. Сравните долю готовых заказов.',
  concentration: 'Мощные GPU принадлежат группе операторов. Сравните доход лидера и число получателей.',
  invalid: 'После ограничения оператор исправляет ошибку. Модель принимает апелляцию через заданное время.',
}
export const caseOf = (spec) => spec.probe?.case || spec.policies?.study.preset
export const policyName = (spec) =>
  spec.study.plan.nodes === 1000 && spec.study.plan.orders === 500 && spec.study.plan.frames === 200
    ? 'Контроль · 100 000 кадров'
    : labels[spec.study.preset] || 'Свободный рынок'
export const researchName = (x) => (x.policies ? policyName(x.policies) : labels[x.probe.case])
export const subtitle = (result) =>
  result.id ? 'Опыт №' + result.id + (result.parent ? ' · ветка №' + result.parent : '') : 'Пример'
export const strategies = ['queue', 'price', 'value', 'adaptive', 'entry']
export const tones = ['blue', 'teal', 'purple', 'orange', 'green']
export const digits = (n, places = 2) =>
  n == null ? '—' : n.toLocaleString('ru-RU', { maximumFractionDigits: places })
export const score = (q) => q.num / q.den
export const money = (n) => (n == null ? '—' : cash(n, false))
const duration = (n) => (n == null ? '—' : digits(n, 1) + ' с')
const by = (a, b) => (b ? a / b : null)
const percent = (v) => (v == null ? '—' : fraction(v, 1, 2))

export const metrics = {
  entrants: ['С первой выплатой', 'Нод', digits],
  assigned: ['С первым кадром', 'Нод', digits],
  tenth: ['С десятью выплатами', 'Нод', digits],
  firstTime: ['До первой выплаты', 'Секунды', duration],
  cost: ['Расход на оплаченный кадр', 'ORV', money],
  retries: ['Повторные назначения', 'Попытки', digits],
  completed: ['Завершили заказ', 'Доля заказов', percent],
  topTen: ['Доход топ-10 операторов', 'Доля', percent],
  leader: ['Доход лидера', 'Доля', percent],
  recovered: ['Вернулись к работе', 'Нод', digits],
  failedLeases: ['Срывы аренды', 'Кадры', digits],
}

export function aggregate(rows, seed = 'all') {
  return strategies.map((strategy, index) => {
    const samples = rows.filter((r) => r.strategy === strategy && (seed === 'all' || r.seed === Number(seed)))
    const sum = (key) => samples.reduce((v, r) => v + r[key], 0)
    const total = (key) => samples.reduce((v, r) => v + r.access[key], 0)
    const mean = (key) => sum(key) / samples.length
    const avg = (key) => total(key) / samples.length
    const fees = (key) => samples.reduce((v, r) => v + r.costs[key], 0) / samples.length
    const spent = sum('budget') - sum('refund')
    return {
      strategy,
      tone: tones[index],
      samples: samples.length,
      entrants: mean('entrants'),
      assigned: avg('assigned'),
      novices: avg('novices'),
      eligible: avg('eligible'),
      tenth: avg('tenth'),
      cost: by(spent, sum('paid')),
      budget: mean('budget'),
      spent: spent / samples.length,
      refund: mean('refund'),
      reserved: mean('reserved'),
      charges: fees('checks') + fees('panels') + fees('fees'),
      paid: mean('paid'),
      unfilled: mean('unfilled'),
      retries: mean('retries'),
      completed: by(sum('complete'), sum('complete') + sum('failed')),
      failed: mean('failed'),
      turnover: mean('turnover'),
      firstTime: by(total('firstPaidTotal'), sum('entrants')),
      firstLease: by(total('firstLeaseTotal'), total('assigned')),
      tenthTime: by(total('tenthTotal'), total('tenth')),
      newIncome: avg('newcomerIncome'),
      active: mean('active'),
      checked: mean('checked'),
      disputes: mean('disputes'),
      invalid: mean('invalid'),
      failedLeases: mean('failedLeases'),
      duplicates: mean('duplicates'),
      offline: avg('peakOffline'),
      restrictions: avg('restrictions'),
      recovered: avg('recovered'),
      after: avg('paidAfterRecovery'),
      operators: avg('operators'),
      earning: avg('earningOperators'),
      leader: by(total('leader'), sum('turnover')),
      topTen: by(total('topTenOperators'), sum('turnover')),
      share: by(total('newcomerIncome'), sum('turnover')),
      low: Math.min(...samples.map((r) => r.entrants)),
      high: Math.max(...samples.map((r) => r.entrants)),
    }
  })
}

export const dimensions = {
  customer: [
    ['budget', 'Резерв на старте · ORV', money],
    ['spent', 'Расходы · ORV', money],
    ['cost', 'На готовый кадр · ORV', money],
    ['charges', 'Проверки, споры и сборы · ORV', money],
    ['paid', 'Оплаченные кадры'],
    ['unfilled', 'Кадры без выплаты'],
    ['completed', 'Полностью выполненные заказы', percent],
    ['refund', 'Возврат · ORV', money],
    ['reserved', 'Осталось в резерве · ORV', money],
  ],
  operator: [
    ['novices', 'Новые ноды'],
    ['eligible', 'Прошли фильтры'],
    ['assigned', 'Получили кадр'],
    ['entrants', 'Получили выплату'],
    ['tenth', 'Получили десять выплат'],
    ['firstLease', 'До первой аренды', duration],
    ['firstTime', 'До первой выплаты', duration],
    ['tenthTime', 'До десятой выплаты', duration],
    ['newIncome', 'Доход новых нод · ORV', money],
    ['turnover', 'Всего выплат · ORV', money],
  ],
  network: [
    ['offline', 'Пик отключений'],
    ['failedLeases', 'Срывы аренды'],
    ['retries', 'Повторные назначения'],
    ['duplicates', 'Повторные сдачи'],
    ['checked', 'Проверки'],
    ['disputes', 'Споры'],
    ['invalid', 'Отклонённые результаты'],
    ['restrictions', 'Ноды с ограничением'],
    ['recovered', 'Восстановили доступ'],
    ['after', 'Оплачено после возврата'],
  ],
  market: [
    ['operators', 'Операторы'],
    ['earning', 'Операторы с доходом'],
    ['active', 'Ноды с доходом'],
    ['leader', 'Доля лидера', percent],
    ['topTen', 'Доля топ-10 операторов', percent],
    ['share', 'Доля выплат новичкам', percent],
    ['low', 'Минимум новичков с оплатой'],
    ['high', 'Максимум новичков с оплатой'],
  ],
}

function flatten(obj, prefix = '') {
  const out = {}
  for (const [key, v] of Object.entries(obj)) {
    if (Array.isArray(v)) continue
    if (v && typeof v === 'object') Object.assign(out, flatten(v, prefix + key + '_'))
    else out[prefix + key] = v ?? ''
  }
  return out
}

export function exportResearch(result, ext) {
  const name = 'Orvion-Access-' + (result.id || 'example') + '-' + caseOf(result.research) + '.' + ext
  if (ext === 'json')
    return saveFile(new Blob([JSON.stringify(result, null, 2)], { type: 'application/json' }), name)
  const base = { id: result.id || 0, parent: result.parent || '', ...flatten(result.research, 'input_') }
  const records = result.rows || (result.probe.rounds.length ? result.probe.rounds : [{}])
  const all = records.map((row) => ({ ...base, ...flatten(result.probe || {}, 'probe_'), ...flatten(row) }))
  const csv = [Object.keys(all[0]), ...all.map((row) => Object.values(row))]
    .map((line) => line.join(','))
    .join('\r\n')
  saveFile(new Blob([csv + '\r\n'], { type: 'text/csv;charset=utf-8' }), name)
}

export const configError = ({ study, seeds }) => {
  const p = study.plan
  if (p.seed + seeds - 1 > 4294967295) return 'Последний seed должен быть не больше 4 294 967 295.'
  if (p.nodes * p.orders * p.frames * seeds > 100000000)
    return (
      'Уменьшите число запусков или нагрузку. Максимум для этих параметров · ' +
      number(Math.floor(100000000 / (p.nodes * p.orders * p.frames))) +
      '.'
    )
  return ''
}
