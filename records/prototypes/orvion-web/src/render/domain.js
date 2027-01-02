export const scenes = {
  bridge: ['Лунный мост', 'MoonBridge.blend', '12 текстур', '124 МБ'],
  dunes: ['Золотые дюны', 'Dunes.blend', '8 текстур', '86 МБ'],
  orbit: ['Орбита', 'Orbit.blend', '16 текстур', '208 МБ'],
}
export const demo = {
  title: scenes.bridge[0],
  scene: 'bridge',
  blender: '4.3',
  first: 1,
  last: 100,
  resolution: 1080,
  vram: 8,
  deadline: 3600,
  budget: '25',
  risk: '0,02',
  outage: true,
}
export const cloudPages = {
  cloud: 'Приложения',
  deploy: 'Развёртывание',
  plan: 'План и бюджет',
  services: 'Сервисы и мониторинг',
  data: 'Данные и доступ',
}
export const inferencePages = {
  inference: 'Запуски',
  inferenceNew: 'Новый запуск',
  progress: 'Ход выполнения',
  compare: 'Сверка результата',
  settlement: 'Расчёт и споры',
}
const inferenceRoutes = {
  inference: '',
  inferenceNew: 'new',
  progress: 'progress',
  compare: 'compare',
  settlement: 'billing',
}
export const storagePages = {
  storage: 'Файлы',
  storageNew: 'Новый заказ',
  replicas: 'Реплики и проверки',
  recovery: 'Восстановление',
  storageBilling: 'Расходы и отмена',
}
const storageRoutes = {
  storage: '',
  storageNew: 'new',
  replicas: 'replicas',
  recovery: 'recovery',
  storageBilling: 'billing',
}
export const pages = {
  ...storagePages,
  ...inferencePages,
  ...cloudPages,
  overview: 'Обзор',
  orders: 'Заказы',
  new: 'Студия заказа',
  job: 'Мониторинг',
  results: 'Результаты',
  billing: 'Расходы и споры',
}
export function route(page = 'overview', job = 0, fields = {}) {
  if (Object.hasOwn(cloudPages, page)) return '#/cloud' + (page === 'cloud' ? '' : '/' + page)
  if (Object.hasOwn(inferenceRoutes, page)) {
    const name = inferenceRoutes[page]
    const q = new URLSearchParams(Object.entries(fields).filter(([, v]) => v))
    const path = name ? '/' + name + (name !== 'new' && job ? '/' + job : '') : ''
    return '#/inference' + path + (q.size ? '?' + q : '')
  }
  if (Object.hasOwn(storageRoutes, page)) {
    if (page === 'storage' && fields.file) return '#/storage?file=' + fields.file
    const name = storageRoutes[page]
    return '#/storage' + (name ? '/' + name : '') + (job && name && name !== 'new' ? '/' + job : '')
  }
  const base = '#/workspace' + (page === 'overview' ? '' : '/' + page) + (job ? '/' + job : '')
  const q = new URLSearchParams(Object.entries(fields).filter(([, v]) => v))
  return base + (q.size ? '?' + q : '')
}
const id = (v, max) => (/^\d+$/.test(v) && +v <= max ? +v : 0)
export function readRoute(hash) {
  const [path, q] = hash.split('?')
  const [, area, name, n] = path.split('/')
  if (area === 'cloud') return { page: Object.hasOwn(cloudPages, name) ? name : 'cloud', job: 0, cloud: true }
  if (area === 'inference') {
    const page = Object.keys(inferenceRoutes).find((k) => inferenceRoutes[k] === name) || 'inference'
    const qv = new URLSearchParams(q)
    const number = (v, max) => (v == null ? 0 : id(v, max) || -1)
    const launch =
      page === 'inference'
        ? number(qv.get('order'), 100)
        : page === 'inferenceNew'
          ? 0
          : path.split('/').length > 4
            ? -1
            : number(n, 100)
    return {
      page,
      job: 0,
      inference: true,
      ...(page === 'inferenceNew' && qv.has('ticket') ? { ticket: qv.get('ticket') } : {}),
      launch,
      unit: number(qv.get('unit'), 10),
      attempt: number(qv.get('attempt'), 2),
    }
  }
  if (area === 'storage') {
    const page = Object.keys(storageRoutes).find((k) => storageRoutes[k] === name) || 'storage'
    const selected = new URLSearchParams(q).get('file')
    const file =
      page === 'storage' && selected
        ? id(selected, 1e6) || -1
        : page === 'storage' || page === 'storageNew' || !n
          ? 0
          : path.split('/').length === 4
            ? id(n, 1e6) || -1
            : -1
    return { page, job: 0, storage: true, file }
  }
  const page =
    Object.hasOwn(pages, name) &&
    !Object.hasOwn(cloudPages, name) &&
    !Object.hasOwn(storagePages, name) &&
    !Object.hasOwn(inferencePages, name)
      ? name
      : 'overview'
  const params = new URLSearchParams(q)
  return {
    page,
    job: id(n, 1e6),
    frame: id(params.get('frame'), 10000),
    tab: params.get('tab') || '',
    dispute: id(params.get('dispute'), 0xffffffff),
    ticket: params.get('ticket') || '',
    connect: name === 'connect',
  }
}

// Only the submitting page or an explicit "К запросу" link should follow a wallet decision.
export function requestRoute(pending) {
  const { approval, quote, run } = pending?.edit || {}
  if (approval) {
    const pages = { deploy: 'plan', topUp: 'plan', refund: 'plan', restore: 'data', stop: 'services' }
    return route(pages[approval.change.kind] || 'cloud')
  }
  if (quote) {
    if (quote.terms.kind === 'place') return route('storage')
    return route(quote.terms.kind === 'recover' ? 'recovery' : 'storageBilling', quote.order)
  }
  if (!run) return route('new')
  const { kind, unit, attempt } = run.terms
  if (kind === 'launch') return route('inferenceNew', 0, { ticket: pending.ticket })
  if (kind === 'collect') return route('compare', run.order, { unit, attempt })
  return route('settlement', run.order)
}

export function toMicros(value) {
  const [n, d = ''] = String(value).trim().replace(',', '.').split('.')
  return /^\d{1,7}([.,]\d{1,6})?$/.test(String(value).trim())
    ? Number(n) * 1e6 + Number(d.padEnd(6, '0'))
    : NaN
}
export function cleanBrief(form) {
  const { scene, blender, title } = form
  const first = Number(form.first),
    count = Number(form.last) - first + 1
  const vram = Number(form.vram),
    resolution = Number(form.resolution),
    deadline = Number(form.deadline)
  const budget = toMicros(form.budget),
    risk = toMicros(form.risk)
  if (!title.trim() || title.length > 64 || !Object.hasOwn(scenes, scene))
    throw new Error('Укажите название и сцену.')
  if (
    ![first, count].every(Number.isInteger) ||
    first < 1 ||
    count < 1 ||
    count > 10000 ||
    first + count > 1_000_001
  )
    throw new Error('Укажите от 1 до 10 000 кадров. Последний номер не должен превышать 1 000 000.')
  if (!(Number.isInteger(vram) && vram >= 1 && vram <= 512))
    throw new Error('Укажите целое число от 1 до 512 ГБ.')
  if (!(Number.isInteger(deadline) && deadline > 0 && deadline <= 86400))
    throw new Error('Срок должен составлять от 1 до 86 400 секунд.')
  if (!(budget > risk && budget <= 1e12))
    throw new Error(
      'Укажите до 6 знаков после запятой. Бюджет должен превышать запас и составлять до 1 000 000 ORV.',
    )
  return {
    title: title.trim(),
    scene,
    blender,
    first,
    count,
    vram,
    resolution,
    deadline,
    budget,
    risk,
    outage: form.outage && first <= 37 && first + count > 37,
  }
}
export const sum = (values) => values.reduce((s, v) => s + v, 0)
export const sequence = (frames, seen, missing) =>
  frames.filter((f) => f.state === 'paid' && (!missing || !seen.has(f.number)))
export const plan = (frames, seen, from, to) =>
  sequence(frames, seen, true)
    .filter((f) => f.number >= from && f.number <= to)
    .map((f) => f.number)
export const mark = (s, o) => JSON.stringify([s.workspace, s.run, o.id, o.render?.ticket || o.created])
export const sceneOf = (o) =>
  o.render?.offer.brief.scene ||
  (o.title.startsWith('Затмение') ? 'orbit' : o.title.startsWith('Долина') ? 'dunes' : 'bridge')

export function totals(o) {
  const original =
    ['approval', 'declined'].includes(o.state) ||
    (o.state === 'cancelled' && !o.returned && !o.spent && !o.reserved)
      ? 0
      : o.budget
  const spent = o.spent,
    checks = o.costs.checks || 0,
    panels = o.costs.panels || 0,
    fees = o.costs.fees || 0
  const other = (o.costs.readiness || 0) + (o.costs.retries || 0)
  const expense = spent + checks + panels + fees + other
  const { reserved, returned, paid } = o
  const difference = original - expense - reserved - returned
  return { original, spent, checks, panels, fees, other, expense, reserved, returned, difference, paid }
}
export function combine(orders) {
  const results = orders.map(totals)
  return Object.fromEntries(
    [
      'original',
      'spent',
      'checks',
      'panels',
      'fees',
      'other',
      'expense',
      'reserved',
      'returned',
      'difference',
      'paid',
    ].map((key) => [key, sum(results.map((item) => item[key]))]),
  )
}
const numeric = (n) => (n / 1e6).toFixed(6)
const cell = (text) =>
  '"' + (/^\s*[-+@=]/.test(text) ? "'" : '') + text.replaceAll('"', '""').replace(/[\r\n]/g, ' ') + '"'
export function rowsCSV(orders) {
  const rows = [
    [
      'Заказ',
      'Проект',
      'Кадров оплачено',
      'Прогноз ORV',
      'Начальный резерв ORV',
      'Исполнители ORV',
      'Проверки ORV',
      'Споры ORV',
      'Комиссия ORV',
      'Пробы и повторы ORV',
      'Расход ORV',
      'Остаток ORV',
      'Возврат ORV',
      'Разница ORV',
    ],
  ]
  for (const o of orders) {
    const t = totals(o)
    rows.push([
      'B' + (o.id + 200),
      cell(o.title),
      o.paid,
      o.render ? numeric(o.render.offer.estimate) : '',
      ...[
        t.original,
        t.spent,
        t.checks,
        t.panels,
        t.fees,
        t.other,
        t.expense,
        t.reserved,
        t.returned,
        t.difference,
      ].map(numeric),
    ])
  }
  return '\ufeff' + rows.map((row) => row.join(';')).join('\r\n') + '\r\n'
}
