// The preset and result use different JSON serializers. Object key order has no meaning here.
export function sameSettings(a, b) {
  if (a === b) return true
  if (!a || !b || typeof a !== 'object' || typeof b !== 'object') return false
  const keys = Object.keys(a)
  return (
    keys.length === Object.keys(b).length &&
    keys.every((k) => Object.hasOwn(b, k) && sameSettings(a[k], b[k]))
  )
}

export const strategies = {
  queue: 'Очередь',
  price: 'Минимальная ставка',
  value: 'Ожидаемая цена',
  adaptive: 'Адаптивный риск',
  entry: 'Пробный доступ',
}
export const shortNames = {
  queue: 'Очередь',
  price: 'По ставке',
  value: 'По оценке',
  adaptive: 'Адаптивный риск',
  entry: 'Пробный доступ',
}
export const rules = {
  queue: 'Первая подходящая нода по номеру.',
  price: 'Минимальная ставка среди подходящих нод.',
  value: 'Учитывает ставку, проверку и риск повторной попытки.',
  adaptive: 'Опыт 0.4. Четыре условных успеха смягчают оценку риска. История выплат остаётся прежней.',
  entry:
    'Опыт 0.4. На кадрах 1, 11, 21 и далее у подходящих новичков есть приоритет. Действуют лимит и полная проверка.',
}
export const reasons = {
  OFFLINE: 'Нет связи',
  BANNED: 'Доступ ограничен',
  MODE: 'Другой режим данных',
  RESOURCE: 'Мало видеопамяти',
  TERM: 'Не успеет за срок аренды',
  PRICE: 'Ставка выше лимита',
  HISTORY: 'Новичку доступен лимит до 1 ORV',
  EXCLUDED: 'Срыв на этом кадре',
  BUSY: 'Нода или место новичка заняты',
}
// A funded order can close at t = 0 and still have refunded frames.
export const hasFrameHistory = (order) => order.expires > 0 || order.refunded > 0
export const levelOf = ({ ok, failures, invalid, restricted }) => {
  const grade = ok >= 1000 ? 3 : ok >= 100 ? 2 : ok >= 10 ? 1 : 0
  return invalid || restricted ? 0 : Math.max(0, grade - Number(failures * 20 > ok + failures))
}
export const reviewOf = (h) => [100, 50, 20, 10][levelOf(h)]
export const effective = (bid, strategy) => (strategy === 'adaptive' ? bid.adaptive : bid.score)
export const estimate = (bid, strategy) => {
  const score = effective(bid, strategy)
  return Math.round(score.num / score.den)
}
export const openBid = (node) => node.online && !node.history.restricted
export const freeBid = (node) => openBid(node) && !node.active && !node.reviewing
export const ranking = (strategy) => (a, b) => {
  if (!!a.reason !== !!b.reason) return a.reason ? 1 : -1
  let order = a.node - b.node
  if (strategy === 'price') order = a.rate - b.rate
  if (strategy === 'entry') {
    if (a.starter !== b.starter) return a.starter ? -1 : 1
    if (a.starter && a.ok !== b.ok) return a.ok - b.ok
  }
  if (['value', 'adaptive', 'entry'].includes(strategy)) {
    const x = effective(a, strategy),
      y = effective(b, strategy)
    order = Number(BigInt(x.num) * BigInt(y.den) - BigInt(y.num) * BigInt(x.den))
  }
  return order || a.tie - b.tie || a.node - b.node
}
export const charges = (o) => o.costs.checks + o.costs.panels + o.costs.fees + (o.costs.readiness || 0) + (o.costs.retries || 0)
export const overhead = (terms) => (terms ? Number(terms.check) + Number(terms.panel) + Number(terms.fee) : 0)
export const fraction = (num, den, decimals = 1) =>
  den ? ((100 * num) / den).toLocaleString('ru-RU', { maximumFractionDigits: decimals }) + ' %' : '—'
export const routeId = (pos, otherwise = 0) => {
  const n = Number(location.hash.split('/')[pos])
  return Number.isSafeInteger(n) && n > 0 && n <= 4294967295 ? n : otherwise
}
export const auctionLink = (job, frame = 1, attempt = 0) =>
  '#/auction/' + job + '/' + frame + (attempt ? '/' + attempt : '')
export const formatSeconds = (n) => n.toLocaleString('ru-RU', { maximumFractionDigits: 2 }) + ' с'
