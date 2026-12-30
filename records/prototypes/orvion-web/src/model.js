// UX-04. Fictional presets and prices for this session. Money is in millionths of ORV.
export const UNIT = 1_000_000
export const qty = (n) => n.toLocaleString('ru-RU')
const rules = new Intl.PluralRules('ru-RU')
const countText = (n, one, few, many) => qty(n) + ' ' + ({ one, few }[rules.select(n)] || many)
export const frameCount = (n) => countText(n, 'кадр', 'кадра', 'кадров')
export const durationText = (n) => countText(n, 'интервал', 'интервала', 'интервалов')
export const money = (micros, digits = 2) =>
  (micros / UNIT).toLocaleString('ru-RU', {
    minimumFractionDigits: digits,
    maximumFractionDigits: 6,
  })
export const orv = (micros, digits) => money(micros, digits) + ' ORV'
export function parseMoney(value) {
  const match = /^(\d{1,6})(?:[.,](\d{1,6}))?$/.exec(String(value).trim())
  return match ? Number(match[1]) * UNIT + Number((match[2] || '').padEnd(6, '0')) : null
}

export const scenes = {
  bridge: 'Лунный мост',
  orbit: 'Орбитальная станция',
  villa: 'Вилла у озера',
  dunes: 'Алые дюны',
  audio: 'Наушники Aura',
  train: 'Ночной экспресс',
  wave: 'Стеклянная волна',
  comet: 'Comet GT',
  loft: 'Интерьер лофта',
}

export const settings = {
  cpu: { name: 'CPU', rate: 120_000, chip: 'Blender Cycles · CPU' },
  gpu: { name: 'GPU', rate: 200_000, chip: 'Blender Cycles · GPU' },
}

export const initialDraft = (scene = 'bridge') => ({
  scene,
  title: scenes[scene],
  count: '100',
  device: 'gpu',
  quality: '1920 × 1080',
  rate: '0,20',
  duration: '24',
  mode: 'Public',
  trial: 'idle',
  accepted: false,
})

export function estimate(draft) {
  const count = Number(draft.count)
  const rate = parseMoney(draft.rate)
  const countValid = /^\d+$/.test(draft.count) && count >= 1 && count <= 1000
  const rateValid = rate !== null && rate >= 10_000 && rate <= 10 * UNIT
  const n = countValid ? count : 0
  const work = n * (rateValid ? rate : 0)
  const checks = n * 5_000,
    disputes = n * 2_000,
    fees = n * 1_000
  const retry = n ? Math.max(1, Math.floor(n / 10)) * 8_000 : 0
  const storage = n ? 120_000 : 0
  return {
    countValid,
    rateValid,
    count,
    rate,
    work,
    checks,
    disputes,
    fees,
    retry,
    storage,
    total: work + checks + disputes + fees + retry + storage,
  }
}

export const stats = [
  ['submitted', 'Сдано'],
  ['available', 'Доступно'],
  ['accepted', 'Принято'],
  ['paid', 'Оплачено'],
  ['downloaded', 'Скачано'],
]

// A17.1. Download and payment are independent. Attempts belong to the same frame.
function makeFrames({ count, sent, accepted, paid, got, contested, retried, working = 0, missing }) {
  return Array.from({ length: count }, (_, index) => {
    const n = index + 1
    const acceptedFrame = n <= accepted && n !== contested
    const downloaded = missing ? n <= accepted && n !== missing : n <= got
    return {
      n,
      submitted: n <= sent,
      available: n <= sent,
      accepted: acceptedFrame,
      paid: n <= paid && acceptedFrame,
      downloaded,
      working: n > sent && n <= sent + working,
      retry: n === retried,
      disputed: n === contested,
      decided: n === retried && n <= paid,
      reason: n === contested ? 'Артефакты на границе кадра' : '',
    }
  })
}

function fixture(id, scene, dates, flow, price, limit, options = {}) {
  const [count, sent, accepted, paid, got, working] = flow
  return {
    id,
    scene,
    title: scenes[scene],
    device: options.device || 'gpu',
    mode: 'Public',
    quality: options.quality || '1920 × 1080',
    duration: '24',
    created: dates[0],
    due: dates[1],
    rate: price,
    limit,
    pinned: !!options.pinned,
    closed: false,
    frames: makeFrames({ count, sent, accepted, paid, got, working, ...options }),
  }
}

export function initialOrders() {
  return [
    fixture(
      'B100',
      'orbit',
      ['Сегодня, 09:14', 'Сегодня, 18:00'],
      [100, 62, 60, 55, 48, 8],
      150_000,
      20 * UNIT,
      { retried: 37, pinned: true },
    ),
    fixture(
      'B099',
      'villa',
      ['Сегодня, 08:42', 'Сегодня, 20:30'],
      [240, 184, 181, 177, 170, 12],
      125_000,
      36 * UNIT,
      { contested: 180, quality: '3840 × 2160' },
    ),
    fixture(
      'B098',
      'dunes',
      ['Сегодня, 07:10', 'Сегодня, 16:00'],
      [120, 118, 115, 113, 110, 2],
      100_000,
      18 * UNIT,
      { device: 'cpu' },
    ),
    fixture('B097', 'audio', ['Вчера, 21:06', 'Завтра, 12:00'], [48, 0, 0, 0, 0, 0], 100_000, 6 * UNIT, {
      device: 'cpu',
    }),
    fixture('B096', 'train', ['Вчера, 17:32', 'Завтра, 14:00'], [180, 70, 70, 65, 65, 16], 200_000, 45 * UNIT, {
      quality: '3840 × 2160',
      pinned: true,
    }),
    fixture('B095', 'wave', ['Вчера, 14:06', 'Вчера, 23:40'], [84, 84, 84, 84, 84, 0], 100_000, 12 * UNIT, {
      device: 'cpu',
    }),
    fixture(
      'B094',
      'comet',
      ['28 дек, 12:30', 'Вчера, 16:20'],
      [100, 100, 100, 100, 99, 0],
      150_000,
      20 * UNIT,
      { retried: 37, missing: 37 },
    ),
    fixture('B093', 'loft', ['27 дек, 10:00', '28 дек, 10:00'], [72, 72, 72, 72, 72, 0], 175_000, 15 * UNIT, {
      quality: '3840 × 2160',
    }),
  ]
}

export function summary(order) {
  const count = order.frames.length
  const s = {
    count,
    submitted: 0,
    available: 0,
    accepted: 0,
    paid: 0,
    downloaded: 0,
    missing: 0,
    ready: 0,
    disputed: 0,
    eligible: 0,
    working: 0,
  }
  for (const frame of order.frames) {
    for (const [key] of stats) if (frame[key]) s[key]++
    if (frame.disputed) s.disputed++
    if (frame.working) s.working++
    if (matchesFrame(frame, 'missing')) s.missing++
    if (matchesFrame(frame, 'ready')) s.ready++
    if (canDispute(frame)) s.eligible++
  }
  s.spent = s.paid * order.rate
  s.done = s.paid === count || (order.closed && !s.disputed && !s.working && s.submitted === s.paid)
  s.locked = (s.submitted + s.working - s.paid) * order.rate
  s.reserve = s.done ? 0 : order.limit - s.spent
  s.returned = s.done ? order.limit - s.spent : 0
  s.status = s.disputed
    ? 'dispute'
    : s.done
      ? order.closed
        ? 'closed'
        : 'done'
      : order.closed
        ? 'closing'
        : !s.submitted && !s.working
          ? 'waiting'
          : s.submitted === count
            ? 'verifying'
            : 'active'
  return s
}

export const orderStates = {
  active: ['В работе', 'blue'],
  dispute: ['Спор', 'orange'],
  waiting: ['Ожидание', 'grey'],
  verifying: ['Проверка', 'purple'],
  done: ['Завершён', 'green'],
  closed: ['Закрыт', 'grey'],
  closing: ['Закрывается', 'grey'],
}

export function canDispute(f) {
  return f.accepted && !f.paid && !f.disputed && !f.decided
}

export function matchesFrame(f, key) {
  if (!key || key === 'all') return true
  if (key === 'missing') return f.paid && !f.downloaded
  if (key === 'ready') return f.available && f.accepted && !f.downloaded
  if (key === 'eligible') return canDispute(f)
  if (key === 'waiting') return !f.submitted && !f.working
  if (key === 'review') return f.submitted && !f.accepted && !f.disputed
  return !!f[key]
}

export function frameState(f, closed) {
  if (f.disputed) return ['Спор', 'orange']
  if (f.paid) return ['Оплачен', 'green']
  if (f.accepted) return ['Принят', 'teal']
  if (f.submitted) return ['Проверка', 'purple']
  if (f.working) return ['В работе', 'blue']
  return [closed ? 'Отменён' : 'В очереди', 'grey']
}

export function placeOrder(draft, id) {
  const e = estimate(draft)
  return {
    ...fixture(
      id,
      draft.scene,
      ['Сейчас', 'Через ' + draft.duration + ' ч'],
      [e.count, 0, 0, 0, 0, 0],
      Math.floor((e.rate * 3) / 4),
      e.total,
    ),
    ...draft,
    ceiling: e.rate,
    rate: Math.floor((e.rate * 3) / 4),
    simulatedStep: 0,
  }
}

// The demo clock advances only with user input, so key scenarios stay available.
export function advanceOrder(order) {
  const step = (order.simulatedStep ?? 0) + 1
  const count = order.frames.length
  const size = Math.ceil(count / 3)
  return {
    ...order,
    simulatedStep: step,
    frames: order.frames.map((f) => {
      if (f.disputed || f.paid || (order.closed && !f.submitted && !f.working)) return f
      const ready = f.n <= step * size || f.submitted || f.working
      const approved = ready && (step > 1 || f.n < step * size || f.accepted)
      const paid = approved && (f.accepted || step >= 3)
      return {
        ...f,
        submitted: ready,
        available: ready,
        accepted: approved,
        paid,
        working: !ready && f.n <= step * size + 8,
      }
    }),
  }
}

export const initialCloud = () => ({
  rev: 4,
  version: 4,
  replicas: 3,
  ready: 2,
  volume: 20,
  budget: 120 * UNIT,
  balance: 15_808_000,
  used: 41 * UNIT,
  check: true,
  db: true,
  stopped: false,
  deployed: false,
  backedUp: false,
})

export const cloudPlan = (cloud) => ({
  replicas: cloud.replicas,
  volume: cloud.volume,
  budget: String(cloud.budget / UNIT).replace('.', ','),
  check: cloud.check,
  update: true,
})

export function pricing(config) {
  const api = config.replicas * 30_000
  const db = 40_000,
    copies = config.volume * 3 * 400
  const period = (api + db + copies) * 720
  const hold = copies * 192
  const rate = api + db + copies
  return { api, db, copies, rate, period, hold, minimum: rate + hold, forecast: period + hold }
}

export function cloudState(c) {
  if (c.stopped) return ['Остановлено', 'grey']
  if (!c.db) return ['База недоступна', 'red']
  if (c.deployed) return ['Запуск', 'blue']
  if (c.ready < c.replicas) return ['Частично доступно', 'orange']
  return ['Работает', 'green']
}

export function horizon(c) {
  const p = pricing(c)
  const byReserve = Math.floor((c.balance - p.hold) / p.rate)
  const byBudget = Math.floor((c.budget - c.used) / p.rate)
  return { remaining: Math.max(0, Math.min(byReserve, byBudget)), byBudget, byReserve }
}
export const intervals = (c) => horizon(c).remaining
