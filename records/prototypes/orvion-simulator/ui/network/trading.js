export const strategies = { queue: 'Очередь', price: 'Минимальная ставка', value: 'Ожидаемая цена' }
export const shortNames = { queue: 'Очередь', price: 'По ставке', value: 'По оценке' }
export const rules = {
  queue: 'Первая подходящая нода по номеру.',
  price: 'Минимальная ставка среди подходящих нод.',
  value: 'Учитывает ставку, проверку и риск повторной попытки.',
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
export const estimate = (bid) => Math.round(bid.score.num / bid.score.den)
export const openBid = (node) => node.online && !node.history.restricted
export const freeBid = (node) => openBid(node) && !node.active && !node.reviewing
export const ranking = (strategy) => (a, b) => {
  if (!!a.reason !== !!b.reason) return a.reason ? 1 : -1
  let order = a.node - b.node
  if (strategy === 'price') order = a.rate - b.rate
  if (strategy === 'value')
    order = Number(BigInt(a.score.num) * BigInt(b.score.den) - BigInt(b.score.num) * BigInt(a.score.den))
  return order || a.tie - b.tie || a.node - b.node
}
export const charges = (o) => o.costs.checks + o.costs.panels + o.costs.fees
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
