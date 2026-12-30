// All values are local examples. One ORV is represented by 1,000,000 integer units.
export const UNIT = 1_000_000
export const roles = {
  compute: {
    name: 'Исполнитель',
    menu: 'Исполнители',
    hue: 'blue',
    metric: 'GPU',
    thing: 'кадры Blender',
    subtitle: 'Задания, лимиты и расписание',
  },
  storage: {
    name: 'Хранение',
    menu: 'Хранение',
    hue: 'teal',
    metric: 'Диск',
    thing: 'копии файлов',
    subtitle: 'Договоры и проверки копий',
  },
  hosting: {
    name: 'Хостинг',
    menu: 'Хостинг',
    hue: 'purple',
    metric: 'CPU',
    thing: 'реплики сервисов',
    subtitle: 'Реплики и проверки доступности',
  },
  validator: {
    name: 'Валидатор',
    menu: 'Валидаторы',
    hue: 'orange',
    metric: 'CPU',
    thing: 'высоты комитета',
    subtitle: 'Комитеты, журнал голосов и залог',
  },
}
export const states = {
  active: { text: 'В работе', color: 'green' },
  idle: { text: 'Ожидание', color: 'blue' },
  sync: { text: 'Синхронизация', color: 'orange' },
  offline: { text: 'Нет связи', color: 'red' },
  drain: { text: 'Завершение', color: 'orange' },
  paused: { text: 'Пауза', color: 'grey' },
  off: { text: 'Выключен', color: 'grey' },
}
export const periods = [
  { hours: 24, name: '24 ч' },
  { hours: 168, name: '7 дней' },
  { hours: 720, name: '30 дней' },
]
export const integer = (n) => n.toLocaleString('ru-RU')
export const orv = (n) =>
  (n / UNIT).toLocaleString('ru-RU', { minimumFractionDigits: 2, maximumFractionDigits: 6 })
export const sum = (items, fn = (v) => v) => items.reduce((s, x) => s + fn(x), 0)
export const countWord = (n, one, few, many) =>
  n % 100 >= 11 && n % 100 <= 14 ? many : n % 10 === 1 ? one : n % 10 >= 2 && n % 10 <= 4 ? few : many
export const nodeWord = (n) => countWord(n, 'узел', 'узла', 'узлов')
const now = Date.UTC(2026, 11, 30, 14, 32)
export const dateAt = (minutes) => new Date(now + minutes * 60000)
export const clock = (minutes) => dateAt(minutes).toISOString().slice(11, 16)
const shortDay = new Intl.DateTimeFormat('ru-RU', { timeZone: 'UTC', day: 'numeric', month: 'short' })
export const day = (minutes) => shortDay.format(dateAt(minutes)).replace('.', '')
export const stamp = (minutes) => day(minutes) + ' · ' + clock(minutes)
export const roleKeys = Object.keys(roles)
export const usageName = (n) => (n.role === 'compute' && !n.limits.gpu ? 'CPU' : roles[n.role].metric)
export const usage = (n) =>
  n.offline
    ? null
    : n.role === 'storage'
      ? Math.round((100 * n.used) / n.limits.disk)
      : n.role === 'compute' && !n.tasks.length
        ? 0
        : n.load
export const stateOf = (n) =>
  n.offline
    ? 'offline'
    : n.role === 'validator' && (n.height < 9000 || !n.journal)
      ? 'sync'
      : n.role === 'compute'
        ? n.mode
        : n.role === 'validator'
          ? n.assigned
            ? 'active'
            : 'idle'
          : n.role === 'hosting'
            ? n.slots.length
              ? 'active'
              : n.accept
                ? 'idle'
                : 'paused'
            : n.copies.length
              ? 'active'
              : n.accept
                ? 'idle'
                : 'paused'
export const work = (n) => {
  if (n.offline) return 'Данные на ' + clock(n.since)
  if (n.role === 'compute') {
    if (n.mode === 'paused') return 'Приём заданий на паузе'
    if (n.mode === 'off') return 'Исполнитель выключен'
    if (n.mode === 'drain' && !n.tasks.length) return 'Ждём конца заявки'
    return n.tasks.length
      ? n.tasks.length + ' ' + countWord(n.tasks.length, 'кадр', 'кадра', 'кадров') + ' Blender'
      : canRunSmall(n.limits)
        ? 'Нет спроса в ваших классах'
        : 'Не хватает ресурсов'
  }
  if (n.role === 'storage')
    return n.copies.length ? integer(n.used) + ' из ' + integer(n.limits.disk) + ' ГиБ' : 'Нет договоров'
  if (n.role === 'hosting') {
    if (!n.slots.length) return 'Нет реплик'
    if (n.slots.length === 1) return n.slots[0].up ? 'Реплика готова' : 'Нет сигнала'
    const ready = n.slots.filter((s) => s.up).length
    return ready + ' из ' + n.slots.length + ' реплик ' + (ready === 1 ? 'готова' : 'готовы')
  }
  if (n.height < 9000) return integer(n.height) + ' / 9 000 высот'
  if (!n.journal) return 'Сверка журнала'
  return n.assigned ? 'Комитет 3 · ' + n.votes + ' %' : 'Ожидает назначения'
}
export const nodeLink = (n, tab = '') => '#/nodes/' + n.id + (tab ? '/' + tab : '')
export const baseLimits = (role, cpuOnly = false) => ({
  cpu: role === 'hosting' ? 12 : 8,
  ram: role === 'hosting' ? 32 : 16,
  disk: role === 'storage' ? 2048 : role === 'validator' ? 500 : role === 'hosting' ? 256 : 50,
  traffic: role === 'compute' ? 50 : 1500,
  gpu: role === 'compute' && !cpuOnly,
  window: 'always',
  start: '22:00',
  end: '07:00',
})
export const newNode = (role, id, name) => {
  const defaults = {
    compute: 'RTX 4090 · 24 ГиБ',
    storage: 'NVMe · 4 ТиБ',
    hosting: '16 ядер · 64 ГиБ',
    validator: '16 ядер · 64 ГиБ',
  }
  return {
    id,
    name,
    role,
    device: defaults[role],
    offline: false,
    accept: true,
    limits: baseLimits(role),
    load: 5,
    week: 0,
    gpuCapable: role === 'compute',
    mode: 'idle',
    tasks: [],
    results: [],
    failures: 0,
    traffic: 0,
    offer: false,
    copies: [],
    used: 0,
    slots: [],
    height: 8872,
    journal: false,
    assigned: false,
    pledge: 0,
    votes: 0,
    added: true,
  }
}
const example = (role, id, name, week, params) => ({
  ...newNode(role, id, name),
  ...params,
  week,
  added: false,
})
const task = (id, frame, progress, title, price = 150000) => ({
  id,
  frame,
  progress,
  title,
  price,
  deadline: frame === 63 ? 28 : 36,
})
const copy = (id, size, due) => ({
  id,
  size,
  due,
  checked: -40 - due,
  method: 'Осмотр',
  result: '30 из 30 частей',
})
const slot = (name, load, windows = 0) => ({
  name,
  load,
  up: true,
  checked: -1,
  delay: Math.round(load * 1.4),
  signals: Array(windows).fill(true),
  missed: 0,
})
export function fixtures() {
  return [
    example('compute', 'atlas', 'Atlas GPU', 72480000, {
      load: 76,
      mode: 'active',
      offer: true,
      offerUntil: 10,
      traffic: 12,
      tasks: [task('B100', 63, 74, 'Орбитальная станция'), task('B100', 64, 46, 'Орбитальная станция')],
      results: [
        { ...task('B100', 60, 100, 'Орбитальная станция'), stage: 'accepted' },
        { ...task('B100', 55, 100, 'Орбитальная станция'), stage: 'paid' },
        { ...task('B100', 37, 100, 'Орбитальная станция'), stage: 'paid' },
      ],
    }),
    example('storage', 'vault', 'Vault 01', 29180000, {
      used: 1434,
      traffic: 328,
      copies: [copy('S-842', 768, 48), copy('S-835', 410, 97), copy('S-817', 256, 132)],
    }),
    example('hosting', 'edge', 'Edge 01', 43900000, {
      load: 42,
      traffic: 117,
      slots: [slot('shop / api-1', 34, 18), slot('nova / web-2', 19, 12), slot('studio / jobs-1', 61, 9)],
    }),
    example('validator', 'sentinel', 'Sentinel', 31660000, {
      height: 8742,
      assigned: true,
      pledge: 5000,
      votes: 97,
      load: 31,
      traffic: 84,
    }),
    example('compute', 'studio', 'Studio CPU', 8560000, {
      gpuCapable: false,
      device: 'Ryzen 9 · 16 ядер',
      traffic: 5,
      load: 0,
      limits: { ...baseLimits('compute', true), window: 'custom', start: '09:00', end: '20:00' },
    }),
    example('storage', 'vault-02', 'Vault 02', 6720000, {
      device: 'SSD · 4 ТиБ',
      offline: true,
      since: -18,
      used: 690,
      copies: [copy('S-803', 512, 74), copy('S-734', 178, 129)],
      traffic: 123,
    }),
  ]
}
export function alerts(nodes) {
  return nodes.flatMap((n) => {
    const issue = (level, title, detail, action, tab = '') => ({
      node: n,
      level,
      title,
      detail,
      action,
      tab,
    })
    if (n.offline)
      return [
        issue(
          'error',
          'Нет связи с узлом',
          'Последний ответ в ' + clock(n.since) + '. Текущая нагрузка неизвестна.',
          'Проверить связь',
        ),
      ]
    if (n.role === 'validator' && n.height < 9000)
      return [
        issue(
          'warn',
          'Отставание на ' +
            integer(9000 - n.height) +
            ' ' +
            countWord(9000 - n.height, 'высоту', 'высоты', 'высот'),
          'Узел не голосует до синхронизации и сверки журнала.',
          'Синхронизация',
        ),
      ]
    if (n.role === 'validator' && !n.journal)
      return [
        issue(
          'warn',
          'Проверьте журнал голосов',
          'Реестр догнали. Узел пока не голосует.',
          'Сверить журнал',
        ),
      ]
    if (n.role === 'storage' && usage(n) >= 90)
      return [
        issue(
          'warn',
          'Диск заполнен на ' + usage(n) + ' %',
          'Резерв под действующие договоры уменьшить нельзя.',
          'Изменить лимит',
          'resources',
        ),
      ]
    if (n.role === 'storage' && n.copies.some((c) => c.stale))
      return [
        issue(
          'warn',
          'Нужна проверка копий',
          'После обрыва связи проверьте все копии.',
          'Проверить копии',
        ),
      ]
    if (n.role === 'hosting' && n.slots.some((s) => !s.up))
      return [
        issue(
          'error',
          'Реплика не отвечает',
          'Сигнал готовности не пришёл. Проверьте процесс в слоте.',
          'Открыть реплики',
        ),
      ]
    return []
  })
}

// Split the example totals into measured intervals, preserving integer totals exactly.
function history(n, seed) {
  if (!n.week) return []
  const values = []
  const pattern = [
    0.8, 0.74, 0.78, 0.92, 0.97, 1.14, 1.03, 0.86, 0.82, 0.91, 1.05, 1.23, 1.31, 1.14, 1.2, 1.47, 1.4,
    1.23, 0.95, 0.98, 1.03, 0.92, 0.84, 0.9, 1.06, 1.29, 1.15, 1.04, 1.27, 1.35, 1.2, 1.08, 0.96, 1.05,
    1.18, 1.35, 1.5, 1.36, 1.34, 1.48, 1.72, 1.65,
  ]
  for (let w = 0; w < 9; w++) {
    const period = Math.round(n.week * [1, 0.876, 0.93, 0.76, 0.78, 0.8, 0.65, 0.64, 0.75][w])
    const weights = Array.from({ length: 168 }, (_, i) => {
      const h = 167 - i
      const base =
        w === 0
          ? pattern[Math.floor(h / 4)]
          : 0.87 +
            0.21 * Math.sin(h / 11 + w * 3) +
            0.12 * Math.cos(h * 0.41 + seed) +
            0.15 * Math.cos(h / 4)
      const sleeping = n.id === 'studio' && (i < 6 || (i + 6) % 24 > 16)
      return sleeping
        ? 0
        : Math.max(0.06, base + 0.16 * Math.sin(i * 0.48 + seed * 2) + 0.08 * Math.cos(1.34 * i + seed))
    })
    let carry = 0,
      parts = 0
    const total = sum(weights)
    weights.forEach((weight, i) => {
      parts += weight
      const next = Math.round((period * parts) / total)
      const amount = next - carry
      carry = next
      if (amount > 0)
        values.push({
          hour: w * 168 + i,
          amount,
          source: n.role === 'validator' ? 'Выпуск' : n.role === 'hosting' ? 'Аренда' : 'Заказы',
          node: n.id,
        })
    })
  }
  return values
}
export function finance(state, hours, filter = 'all') {
  const bars = hours === 24 ? 24 : hours === 168 ? 42 : 30
  const points = Array(bars).fill(0),
    previous = Array(bars).fill(0)
  const sources = { Заказы: 0, Аренда: 0, Выпуск: 0 }
  const byNode = Object.fromEntries(state.nodes.map((n) => [n.id, 0]))
  const records = new Map()
  const stamps = new Map()
  for (const item of state.credits) {
    if ((filter !== 'all' && item.node !== filter) || item.hour >= hours * 2) continue
    const i = bars - 1 - Math.floor((item.hour % hours) / (hours / bars))
    if (item.hour >= hours) {
      previous[i] += item.amount
      continue
    }
    byNode[item.node] += item.amount
    sources[item.source] += item.amount
    points[i] += item.amount
    const time = item.at ?? -item.hour * 60
    if (!stamps.has(time)) stamps.set(time, hours === 24 ? clock(time) : day(time))
    const stamp = stamps.get(time)
    const key = stamp + ':' + item.node
    const bucket = records.get(key) || { stamp, time, node: item.node, source: item.source, amount: 0 }
    bucket.amount += item.amount
    records.set(key, bucket)
  }
  const labels = points.map((_, i) => {
    const t = ((-(bars - 1 - i) * hours) / bars) * 60
    return hours === 24 ? clock(t) : day(t)
  })
  const labelsFull = points.map((_, i) =>
    stamp(i === bars - 1 ? state.minute : ((-(bars - 1 - i) * hours) / bars) * 60),
  )
  return {
    points,
    previous,
    labels,
    labelsFull,
    total: sum(points),
    before: sum(previous),
    sources,
    byNode,
    records: [...records.values()].sort((a, b) => b.time - a.time),
  }
}
export const due = (n) =>
  sum(
    n.results.filter((t) => t.stage === 'accepted'),
    (t) => t.price,
  )
const message = (node, time, text, level = 'ok') => ({ node, time, text, level })
export function initial(empty = false) {
  const nodes = empty ? [] : fixtures()
  return {
    nodes,
    minute: 0,
    connected: true,
    credits: nodes.flatMap(history),
    entries: empty
      ? []
      : [
          message('sentinel', -2, 'Узел догоняет реестр. Голосование приостановлено.', 'warn'),
          message('atlas', -6, 'Кадр 60 принят. Идёт срок возражения.'),
          message('edge', -11, 'Три реплики передали сигнал готовности.'),
          message('vault-02', -18, 'Потеряна связь с узлом. Последние показания сохранены.', 'error'),
          message('studio', -31, 'Проверка пройдена. Нет спроса на задания для CPU.', 'info'),
          message('atlas', -47, 'За кадр 55 получено 0,15 ORV.'),
          message('vault', -88, 'S-842 · Все 30 частей прошли осмотр.'),
          message('atlas', -109, 'Кадр 37 принят после смены исполнителя. Одна выплата.'),
          message('sentinel', -128, 'Участие в комитете 3 за эпоху 41 подтверждено.'),
          message('edge', -146, 'Получена аренда реплики shop / api-1.'),
        ],
  }
}
export function available(limits, m) {
  if (limits.window === 'always') return true
  const at = clock(m)
  return limits.start < limits.end
    ? at >= limits.start && at < limits.end
    : at >= limits.start || at < limits.end
}
export function canRunSmall(limits) {
  return limits.cpu >= 2 && limits.ram >= 4 && limits.disk >= 6
}
export function interrupts(n, limits) {
  return n.tasks.some((t) =>
    t.id === 'B100'
      ? !limits.gpu || limits.cpu < 4 || limits.ram < 8 || limits.disk < 6
      : !canRunSmall(limits) || (t.gpu && !limits.gpu),
  )
}
export function limitError(n, limits) {
  const bounds = {
    cpu: [1, 16],
    ram: [1, 64],
    disk: [Math.max(n.used, 1), 4096],
    traffic: [Math.max(1, n.traffic), 10000],
  }
  const names = { cpu: 'Ядра', ram: 'Память', disk: 'Диск', traffic: 'Трафик' }
  for (const [key, [min, max]] of Object.entries(bounds)) {
    if (!Number.isInteger(limits[key]) || limits[key] < min || limits[key] > max)
      return names[key] + ' — укажите целое число от ' + integer(min) + ' до ' + integer(max) + '.'
  }
  if (limits.gpu && !n.gpuCapable) return 'На этом узле нельзя выделить GPU.'
  if (limits.window === 'custom' && (!limits.start || !limits.end || limits.start === limits.end))
    return 'Укажите разное время начала и конца.'
  return ''
}
export function transition(state, command) {
  const { id, op, value } = command
  if (op === 'reset') return initial(value === 'empty')
  if (op === 'connect') return { ...state, connected: !state.connected }
  if (!state.connected) return state
  const m = state.minute + 1
  if (op === 'add') {
    if (
      !value?.name?.trim() ||
      state.nodes.some(
        (x) => x.id === value.id || x.name.toLowerCase() === value.name.trim().toLowerCase(),
      )
    )
      return state
    const first = { ...value, name: value.name.trim() }
    const log = message(first.id, m, 'Узел добавлен. Клиент подтвердил связь с тестовым устройством.')
    return { ...state, nodes: [...state.nodes, first], minute: m, entries: [log, ...state.entries] }
  }
  const old = state.nodes.find((x) => x.id === id)
  if (!old || (old.offline && op !== 'restore')) return state
  const n = structuredClone(old)
  if (n.offer && n.offerUntil <= m) n.offer = false
  let detail = '',
    level = 'ok',
    credits = state.credits
  const log = (text, type = 'ok') => {
    detail = text
    level = type
  }
  const waiting = () => {
    n.mode = available(n.limits, m) ? 'idle' : 'paused'
    n.schedule = n.mode === 'paused'
  }
  switch (op) {
    case 'disconnect':
      n.offline = true
      n.since = m
      if (n.role === 'validator') n.journal = false
      log('Нет связи с узлом. Данные сохранены на ' + clock(m) + '.', 'error')
      break
    case 'restore':
      if (!n.offline) return state
      n.offline = false
      if (n.role === 'storage')
        n.copies.forEach((c) => {
          c.stale = true
        })
      if (n.role === 'validator') {
        n.height = 8760
        n.journal = false
      }
      log(
        'Связь восстановлена.' +
          (n.role === 'storage' && n.copies.length
            ? ' Проверьте копии после перерыва.'
            : n.role === 'validator'
              ? ' До сверки журнала голосование остановлено.'
              : ''),
      )
      break
    case 'limits':
      if (limitError(n, value)) return state
      n.limits = value
      if (n.role === 'compute' && n.mode !== 'off') {
        const active = n.tasks.length
        if (interrupts(n, value)) {
          n.failures += active
          n.tasks = []
          n.offer = false
          waiting()
          log('Лимиты изменены. Число прерванных заданий — ' + active + '.', 'warn')
          break
        }
        if (!available(value, m)) {
          n.schedule = true
          n.mode = n.tasks.length || n.offer ? 'drain' : 'paused'
        } else if (n.schedule) {
          n.schedule = false
          n.mode = active ? 'active' : 'idle'
        }
      }
      log('Клиент проверил оборудование и сохранил лимиты.')
      break
    case 'pause':
      if (!['active', 'idle'].includes(n.mode)) return state
      n.mode = n.tasks.length || n.offer ? 'drain' : 'paused'
      n.schedule = false
      log(
        n.mode === 'paused'
          ? 'Пауза. Новых заявок нет.'
          : 'Новые заявки прекращены. Ждём завершения работ и срока заявки.',
        'info',
      )
      break
    case 'stop':
      n.failures += n.tasks.length
      log('Остановка. Прервано заданий — ' + n.tasks.length + '. За них нет оплаты.', 'warn')
      n.mode = 'off'
      n.tasks = []
      n.offer = false
      n.schedule = false
      break
    case 'resume':
      if (!['off', 'paused'].includes(n.mode) || !available(n.limits, m)) return state
      waiting()
      log('Проверка среды пройдена. Исполнитель ищет работу.')
      break
    case 'job': {
      if (n.mode !== 'idle' || !canRunSmall(n.limits) || !available(n.limits, m)) return state
      const f = 1 + n.results.filter((t) => t.id === 'B120').length + n.failures
      n.tasks = [{ ...task('B120', f, 24, 'Пробная сцена', 100000), deadline: m + 26, gpu: n.limits.gpu }]
      n.offer = false
      n.mode = 'active'
      n.load = 63
      log('Назначен малый кадр ' + f + '. Залог и плата за заявку — 0 ORV.')
      break
    }
    case 'submit': {
      if (!n.tasks.length) return state
      n.results = [...n.tasks.map((t) => ({ ...t, progress: 100, stage: 'submitted' })), ...n.results]
      n.tasks = []
      if (n.mode === 'drain') {
        n.mode = 'paused'
        n.offer = false
      } else {
        waiting()
        n.offer = false
      }
      log('Работы сданы. Срок заявок истёк.' + (n.mode === 'paused' ? ' Пауза.' : '') + ' Ждём проверки.')
      break
    }
    case 'verify':
      if (!n.results.some((t) => t.stage === 'submitted')) return state
      n.results.forEach((t) => {
        if (t.stage === 'submitted') t.stage = 'accepted'
      })
      log('Работы приняты. Идёт срок возражения.')
      break
    case 'pay': {
      const amount = due(n)
      if (!amount) return state
      n.results.forEach((t) => {
        if (t.stage === 'accepted') t.stage = 'paid'
      })
      credits = [{ amount, node: n.id, hour: 0, at: m, source: 'Заказы' }, ...state.credits]
      log('Срок возражения прошёл. Оплачено ' + orv(amount) + ' ORV.')
      break
    }
    case 'availability':
      n.accept = !n.accept
      log(
        n.accept
          ? 'Клиент снова предлагает свободные ресурсы.'
          : 'Новые предложения отключены. Действующие договоры сохранены.',
        'info',
      )
      break
    case 'storageCheck': {
      const which = value?.id
      const selected = n.copies.filter((c) => !which || c.id === which)
      if (!selected.length) return state
      selected.forEach((c) => {
        c.stale = false
        c.checked = m
        c.method = which ? 'Полное чтение' : 'Осмотр'
        c.result = which ? 'Корень совпал' : '30 из 30 частей'
      })
      log(
        which
          ? which + ' · Полное чтение завершено. Корень совпал.'
          : 'Все копии прошли осмотр. По 30 частей из каждой.',
      )
      break
    }
    case 'contract':
      if (n.copies.length || !n.accept || n.limits.disk < 32) return state
      n.copies = [{ ...copy('S-' + (900 + n.id.length + m), 32, m + 87), checked: m }]
      n.used = 32
      log('Получена копия размером 32 ГиБ. Осмотр пройден.')
      break
    case 'host':
      if (n.slots.length || !n.accept) return state
      n.slots = [{ ...slot('demo / web-1', 17), checked: m }]
      n.load = 17
      log('Назначена аренда. Реплика demo / web-1 готова.')
      break
    case 'health':
      n.slots.forEach((s) => {
        s.checked = m
        s.up = true
        s.signals.push(true)
      })
      log('Каждая реплика передала сигнал готовности.')
      break
    case 'outage':
      if (!n.slots.length) return state
      n.slots[0].up = false
      n.slots[0].checked = m
      n.slots[0].missed++
      n.slots[0].signals.push(false)
      log(n.slots[0].name + ' · Нет сигнала готовности. Процесс перезапускается.', 'error')
      break
    case 'sync':
      n.height = 9000
      n.journal = false
      log('Реестр синхронизирован. Нужна сверка журнала голосов.', 'info')
      break
    case 'journal':
      if (n.height !== 9000) return state
      n.journal = true
      log(
        'Журнал сверён.' + (n.assigned ? ' Валидатор снова голосует.' : ' Голосование ждёт назначения.'),
      )
      break
    case 'assign':
      if (!n.journal || n.height < 9000 || n.assigned) return state
      n.assigned = true
      n.pledge = 5000
      n.votes = 100
      log('TEST · В тестовом составе узел назначен в комитет 3. Реального залога нет.')
      break
    default:
      return state
  }
  if (!detail) return state
  return {
    ...state,
    minute: m,
    nodes: state.nodes.map((x) => (x.id === id ? n : x)),
    entries: [message(n.id, m, detail, level), ...state.entries],
    credits,
  }
}
