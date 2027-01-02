export const tiers = { price: 'Экономия', value: 'Баланс', adaptive: 'Скорость' }
export const reasons = {
  difference: 'Кадр отличается от пробы',
  artifacts: 'Артефакты изображения',
  missing: 'Файл недоступен',
}
export const outcomes = {
  accepted: 'Desktop подтвердил запрос',
  declined: 'Desktop отклонил запрос',
  withdrawn: 'Запрос отозван',
  expired: 'Срок возражения истёк',
}
export const frameNumber = (order, number) => (order?.render?.offer.brief.first ?? 1) + number - 1
// Commands and the replay journal refer to positions in the job, starting at 1.
// Customer-facing labels refer to the original frame in the scene.
export const displayFrame = (net, point) => frameNumber(net.orders[point.job - 1], point.frame)
export const publicInfo =
  'Участники видят номер заказа, параметры GPU, число кадров, ставки, сроки, попытки, проверки, споры и суммы операций.'
export const accessInfo =
  'В режиме Public исполнители и проверяющие видят входные данные. Если сцена содержит ошибку, за выполненную работу всё равно надо заплатить.'
export function amounts({ draft, terms, brief }) {
  return [
    ['Работа GPU', draft.limit * draft.count],
    ['Проверки', terms.check * draft.count],
    ['Споры', terms.panel * draft.count],
    ['Комиссии', terms.fee * draft.count],
    ['Запас на повторы', brief.risk],
  ]
}
export const duration = (sec) => {
  if (sec == null) return 'Нет оценки'
  if (sec < 60) return sec + ' с'
  if (sec < 3600) return Math.floor(sec / 60) + ' мин' + (sec % 60 ? ' ' + (sec % 60) + ' с' : '')
  return Math.floor(sec / 3600) + ' ч' + (sec % 3600 ? ' ' + duration(sec % 3600) : '')
}
export function times(offer) {
  return [
    ['Срок назначений', duration(offer.brief.deadline)],
    ['Аренда кадра', duration(offer.draft.lease)],
    ['Проверка и возражение', '6 с с момента сдачи'],
    ['Решение спора', '12 с с момента спора'],
  ]
}
