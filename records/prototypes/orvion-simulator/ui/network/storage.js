// The protocol returns typed facts. All four clients use these labels.
export const fileLabel = (file) => ({ atlas: 'Atlas.rgba', halo: 'Halo.rgba' })[file]
export const storageId = (n) => 'S' + String(n).padStart(3, '0')
export const storageAction = { place: 'Размещение', recover: 'Восстановление', cancel: 'Отмена заказа' }
export const orderById = (orders, id) => (id ? orders.find((o) => o.id === id) : orders.at(-1))
export const ended = (o) => o.phase === 'closed'
export const finalInterval = (o) => o.cancelled || o.interval === o.intervals
export const reading = (o) => o.attempt?.outcome === 'reading'
export const earned = (o) => o.earnings[0] + o.earnings[1]
export const repayment = (o, rate) => (ended(o) ? o.returned : Math.max(0, o.held - 2 * rate))
export const deadline = (o) => {
  if (ended(o)) return o.inspection?.disputed ? 'Ответы собраны' : 'Последний интервал принят'
  if (o.phase === 'disputed') return 'До сбора ответов'
  return 'До приёмки интервала ' + (o.cancelled ? o.interval : o.intervals)
}
export const stage = (o) => {
  if (ended(o)) return [o.cancelled ? 'Отменён' : 'Завершён', 'grey']
  if (o.phase === 'disputed') return ['Идёт спор', 'orange']
  if (o.cancelled) return ['До конца интервала', 'orange']
  if (o.phase === 'checked') return ['Ждёт приёмки', 'blue']
  return ['На хранении', 'green']
}
export const condition = (o, index) => {
  const r = o.replicas[index]
  if (ended(o)) return ['Выдача закрыта', 'grey']
  if (r.removed) return ['Удалена', 'red']
  if (r.corrupt) return ['Изменён байт', 'red']
  if (r.missing.length) return ['Нет ' + r.missing.length + ' частей', 'orange']
  return ['Доступна', 'green']
}
export const availability = (o) => o.replicas.filter((_, i) => condition(o, i)[1] === 'green').length
export const attemptState = {
  reading: ['Идёт передача', 'blue'],
  accepted: ['Файл принят', 'green'],
  wrongRoot: ['Корень не совпал', 'red'],
  wrongOriginal: ['Хеш не совпал', 'red'],
  incomplete: ['Не хватает частей', 'red'],
  expired: ['Срок истёк', 'grey'],
}
export const fullLabel = (r) =>
  r.lastFull
    ? (r.lastFull.valid ? 'Успешно' : 'Ошибка') + ' · интервал ' + r.lastFull.interval
    : 'Ещё не было'
export const evidence = (o, i) => {
  const c = o.inspection
  return c ? c.correct[i] + ' из ' + c.selected.length + ' · интервал ' + c.interval : 'Ещё не было'
}
export const risk = (missing, parts = 256, count = 30) => {
  let miss = 1
  for (let i = 0; i < count; i++) miss *= Math.max(0, 1 - missing / (parts - i))
  return 100 * (1 - miss)
}
