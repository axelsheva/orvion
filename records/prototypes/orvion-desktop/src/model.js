// UX-01–UX-04. The entire demo, including the "backup", exists only in this window.
import { initial, transition, newNode, sum, UNIT, orv } from '../../orvion-operator/src/model.js'
import {
  initialOrders,
  summary,
  initialCloud,
  estimate,
  initialDraft,
} from '../../orvion-web/src/model.js'

// A wallet can exceed the six-digit price field in the Web order editor.
export function parseMoney(raw) {
  const match = /^(\d{1,9})(?:[.,](\d{1,6}))?$/.exec(String(raw).trim())
  if (!match) return null
  return Number(match[1]) * UNIT + Number((match[2] || '').padEnd(6, '0'))
}
export const amount = (n) => orv(n) + ' ORV'
export const contacts = [
  { name: 'Михаил Орлов', address: 'orv_demo_mikhail_4902' },
  { name: 'Елена Волкова', address: 'orv_demo_elena_8271' },
  { name: 'Atlas Lab', address: 'orv_demo_atlas_3370' },
]
export const addressOf = (w) => 'orv_demo_nova_' + String(w.address).padStart(4, '0')
export const statuses = {
  accepted: ['Принят', 'orange'],
  decided: ['Ждём применения', 'blue'],
  unknown: ['Исход неизвестен', 'orange'],
  incoming: ['Ожидается', 'blue'],
  applied: ['Завершено', 'green'],
  rejected: ['Не переведено', 'red'],
  reserved: ['В резерве', 'purple'],
}
export const classes = ['Economy', 'Standard', 'Priority']
export const feeFor = (tier, mode) => {
  const base = mode === 'private' ? 12000 : 8000
  const extra = tier === 'Priority' ? Math.ceil(base / 4) : 0
  return { base, extra, fee: base + extra }
}
export const active = (x) => ['accepted', 'decided', 'unknown', 'incoming'].includes(x.state)
export const spending = (x) => x.type === 'send' && active(x)
export function balance(w) {
  const orders = sum(w.orders, (o) => o.value)
  const payments = sum(w.list.filter(spending), (t) => t.value + t.fee)
  const expected = sum(
    w.list.filter((x) => x.state === 'incoming'),
    (x) => x.value,
  )
  const reserved = orders + w.cloud + payments
  return { payments, orders, expected, reserved, total: w.free + reserved + w.stake }
}
const fixtures = () =>
  [
    {
      title: 'Рендер кадра 55',
      subtitle: 'Atlas GPU · B100',
      value: 150000,
      type: 'earn',
      node: 'atlas',
      at: -47,
    },
    {
      title: 'Михаил Орлов',
      subtitle: 'Перевод',
      address: contacts[0].address,
      value: 12 * UNIT,
      fee: 12000,
      base: 12000,
      tier: 'Standard',
      mode: 'private',
      type: 'send',
      at: -124,
    },
    {
      title: 'Хостинг приложения',
      subtitle: 'Edge 01 · shop',
      value: 3200000,
      type: 'earn',
      node: 'edge',
      at: -146,
    },
    {
      title: 'Елена Волкова',
      subtitle: 'Входящий перевод',
      address: contacts[1].address,
      value: 45 * UNIT,
      type: 'receive',
      mode: 'private',
      at: -390,
    },
    {
      title: 'Резерв на рендер',
      subtitle: 'Орбитальная станция · B100',
      value: 11750000,
      type: 'order',
      state: 'reserved',
      at: -1350,
    },
    {
      title: 'Хранение файлов',
      subtitle: 'Vault 01 · S-842',
      value: 1840000,
      type: 'earn',
      node: 'vault',
      at: -1550,
    },
    {
      title: 'Пополнение Cloud',
      subtitle: 'Приложение shop',
      value: 15808000,
      type: 'cloud',
      state: 'reserved',
      at: -1872,
    },
    {
      title: 'Участие в комитете',
      subtitle: 'Sentinel · Выпуск',
      value: 4520000,
      type: 'earn',
      node: 'sentinel',
      at: -2790,
    },
    {
      title: 'Atlas Lab',
      subtitle: 'Перевод',
      address: contacts[2].address,
      value: 30 * UNIT,
      fee: 10000,
      base: 8000,
      tier: 'Priority',
      mode: 'public',
      type: 'send',
      at: -3320,
    },
    {
      title: 'Выплата за рендер',
      subtitle: 'Studio CPU · B097',
      value: 680000,
      type: 'earn',
      node: 'studio',
      at: -4320,
    },
  ].map((t, i) => ({ id: 'D-' + (4210 - i), state: 'applied', ...t }))
const wallet = (full = false) => ({
  free: full ? 248800000 : 0,
  address: full ? 1842 : 1,
  firstAddress: full ? 1842 : 1,
  locked: false,
  restoring: false,
  backup: full ? { position: 4210, at: -25, number: 1 } : null,
  position: full ? 4210 : 1,
  orders: full
    ? initialOrders()
        .map((o) => ({ id: o.id, title: o.title, value: summary(o).reserve }))
        .filter((o) => o.value)
    : [],
  cloud: full ? initialCloud().balance : 0,
  stake: full ? 5000 * UNIT : 0,
  list: full ? fixtures() : [],
})
export const exampleOrder = { ...initialDraft('bridge'), title: 'Лунный мост', id: 'B101' }
export const orderFunds = estimate(exampleOrder)
export const initialDesktop = (empty = false) => ({
  ...initial(empty),
  net: 'online',
  syncedAt: 0,
  w: empty ? null : wallet(true),
  outcome: 'success',
  privateMode: true,
  version: 1,
  approved: !empty,
  request: empty ? 'none' : 'pending',
  notification: null,
})
export const afterCopy = (w) =>
  w?.backup ? w.list.filter((x) => Number(x.id.slice(2)) > w.backup.position) : []
export const spendingReason = (s) => {
  if (!s.w) return 'Создайте кошелёк для отправки.'
  if (s.w.locked) return 'Сначала разблокируйте кошелёк.'
  if (s.w.restoring) return 'Сначала сверьте баланс после восстановления.'
  if (!s.w.backup) return 'Проверьте резервную копию перед первой отправкой.'
  if (s.net !== 'online') return 'Для отправки нужны свежие данные сети.'
  if (s.w.list.some(spending)) return 'Проверьте предыдущий перевод. Не отправляйте его повторно.'
  return ''
}
export function recipientError(w, address) {
  if (!/^orv_demo_[a-z0-9]{2,16}_[0-9]{4}$/.test(address))
    return 'Выберите контакт или укажите учебный адрес вида orv_demo_name_1234.'
  const own = address.match(/^orv_demo_nova_(\d+)$/)
  if (own && Number(own[1]) >= w.firstAddress && Number(own[1]) <= w.address)
    return 'Это адрес вашего кошелька. Выберите другого получателя.'
  return ''
}
export function paymentError(s, t) {
  const blocked = spendingReason(s)
  if (blocked) return blocked
  if (t.mode === 'private' && !s.privateMode)
    return 'Приватный режим недоступен. Закройте перевод и повторите позже.'
  if (t.mode !== 'private' && t.mode !== 'public') return 'Выберите режим.'
  const invalidAddress = recipientError(s.w, t.address)
  if (invalidAddress) return invalidAddress
  if (!Number.isSafeInteger(t.value) || t.value <= 0)
    return 'Укажите сумму больше нуля. Допустимо до 6 знаков после запятой.'
  const { fee } = feeFor(t.tier, t.mode)
  if (t.value + fee > s.w.free) return 'Недостаточно доступных ORV с учётом комиссии.'
  if (!Number.isSafeInteger(t.limit) || t.limit < fee)
    return 'Увеличьте лимит до ' + amount(fee) + ' или выше.'
  return ''
}
function addEntry(w, at, t) {
  w.position++
  w.list = [{ id: 'D-' + w.position, at, state: 'applied', ...t }, ...w.list]
}
function notice(s, text, type = 'ok') {
  return { ...s, notification: { text, type } }
}
export function nodeAction(s, { op, id, value }) {
  if (s.net !== 'online' && !['pause', 'limits', 'stop'].includes(op)) return s
  const next = transition(s, { op, id, value })
  if (next === s) return s
  if (op === 'add' && !s.w) next.w = wallet()
  if (op === 'pay') {
    const entry = next.credits[0]
    const n = next.nodes.find((n) => n.id === id)
    const w = { ...(s.w || wallet()) }
    w.free += entry.amount
    addEntry(w, next.minute, {
      type: 'earn',
      node: id,
      title: 'Выплата за рендер',
      subtitle: n.name,
      value: entry.amount,
    })
    next.w = w
  }
  return notice(next, next.entries[0].text, next.entries[0].level)
}
export function update(s, op, v) {
  if (op === 'reset') return initialDesktop(v === 'empty')
  if (op === 'node') return nodeAction(s, v)
  if (op === 'start' && s.nodes.length === 0 && s.net === 'online') {
    const node = newNode('compute', 'home', 'Домашний узел')
    node.limits.gpu = false
    return nodeAction(s, { op: 'add', value: node })
  }
  const at = s.minute + 1
  const n = { ...s, minute: at, notification: null }
  if (op === 'create' && !s.w)
    return notice({ ...n, w: wallet() }, 'Демо-кошелёк создан. Получение доступно.')
  if (op === 'restoreDemo' && !s.w) return { ...n, w: { ...wallet(true), restoring: true } }
  if (op === 'newVersion' && s.net === 'online')
    return notice({ ...n, version: 2 }, 'Тестовая версия 2 активна. Файлы компьютера не изменились.')
  if (op === 'network')
    return notice(
      { ...n, net: v, syncedAt: s.net === 'online' ? s.minute : s.syncedAt },
      v === 'online'
        ? 'Данные сети обновлены.'
        : v === 'stale'
          ? 'Нет новых блоков.'
          : 'Связь с демо-сетью прервана.',
      v === 'online' ? 'ok' : 'warn',
    )
  if (op === 'scenario') return { ...s, ...v }
  if (op === 'link')
    return notice({ ...n, approved: v }, v ? 'Панель подключена в демо.' : 'Доступ панели отозван.')
  if (op === 'decline' && s.request === 'pending')
    return notice({ ...n, request: 'declined' }, 'Запрос отклонён. Списаний нет.')
  if (!s.w) return s
  const w = { ...s.w }
  n.w = w
  if (op === 'lock') {
    w.locked = !w.locked
    return notice(
      n,
      w.locked ? 'Кошелёк заблокирован. Узлы продолжают работу.' : 'Демо-кошелёк разблокирован.',
    )
  }
  if (w.locked) return s
  if (op === 'restore' && w.backup) {
    w.restoring = true
    return n
  }
  if (op === 'syncWallet' && w.restoring && n.net === 'online') {
    w.restoring = false
    return notice(n, 'История и остатки сверены. Повторной отправки нет.')
  }
  if (w.restoring) return s
  if (op === 'backup') {
    w.backup = { position: w.position, at, number: (w.backup?.number || 0) + 1 }
    return notice(n, 'Резервная копия проверена.')
  }
  if (op === 'address') {
    w.address++
    return n
  }
  if (n.net !== 'online') return s
  if (
    op === 'reserve' &&
    s.approved &&
    s.request === 'pending' &&
    !spendingReason(s) &&
    v === true &&
    w.free >= orderFunds.total
  ) {
    const { title, id } = exampleOrder,
      value = orderFunds.total
    w.orders = [{ id, title, value }, ...w.orders]
    w.free -= value
    addEntry(w, at, {
      type: 'order',
      title: 'Резерв на рендер',
      subtitle: title + ' · ' + id,
      value,
      state: 'reserved',
    })
    n.request = 'accepted'
    return notice(n, 'Заказ B101 подтверждён. Средства в резерве.')
  }
  if (
    op === 'receive' &&
    Number.isSafeInteger(v) &&
    v > 0 &&
    v <= 999999 * UNIT &&
    !w.list.some((x) => x.state === 'incoming')
  ) {
    addEntry(w, at, {
      type: 'receive',
      title: contacts[1].name,
      subtitle: 'Входящий перевод',
      value: v,
      address: contacts[1].address,
      target: addressOf(w),
      state: 'incoming',
      mode: 'private',
    })
    w.address++
    return n
  }
  if (
    op === 'send' &&
    !paymentError(s, v) &&
    (v.mode !== 'public' || v.consent) &&
    classes.includes(v.tier)
  ) {
    const fee = feeFor(v.tier, v.mode)
    const contact = contacts.find((c) => c.address === v.address)
    w.free -= v.value + fee.fee
    addEntry(w, at, {
      ...v,
      ...fee,
      type: 'send',
      title: contact?.name || 'Перевод по адресу',
      subtitle: 'Перевод',
      state: s.outcome === 'lost' ? 'unknown' : 'accepted',
      outcome: s.outcome,
    })
    if (s.outcome === 'lost') {
      n.net = 'offline'
      n.syncedAt = at
    }
    n.outcome = 'success'
    return n
  }
  if (op === 'advance') {
    const x = w.list.find((t) => t.id === v)
    if (!x || !active(x)) return s
    const updated = { ...x }
    if (x.state === 'incoming') {
      updated.state = 'applied'
      w.free += x.value
    } else if (x.state === 'unknown') updated.state = 'accepted'
    else if (x.state === 'accepted') updated.state = 'decided'
    else if (x.outcome === 'abort') {
      updated.state = 'rejected'
      w.free += x.value + x.fee - x.base
    } else updated.state = 'applied'
    w.list = w.list.map((t) => (t.id === v ? updated : t))
    w.position++
    return n
  }
  return s
}
