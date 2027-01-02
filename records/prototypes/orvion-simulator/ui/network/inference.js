// Shared copy and arithmetic for the four clients. The Rust journal owns all state.
import { cash } from './money.js'

export const models = {
  lyra: { name: 'Lyra 7B', weights: 'lyra-7b.v3', tokenizer: 'L-32 v2', size: '14 ГБ' },
  orion: { name: 'Orion 13B', weights: 'orion-13b.v1', tokenizer: 'O-48 v1', size: '26 ГБ' },
}
export const samples = { brief: 'Краткая сводка', report: 'Отчёт за смену', broken: 'Нечитаемые веса' }
export const modes = { encrypted: 'Encrypted', public: 'Public' }
export const faults = {
  last: 'Изменён токен №512',
  clean: 'Полное совпадение',
  smaller: 'Подмена модели',
  short: 'Ответ короче на один токен',
  foreign: 'Другой профиль GPU',
}
export const runId = (id) => 'I' + String(id).padStart(3, '0')
export const runById = (orders, id) => (id ? orders.find((o) => o.id === id) : orders.at(-1))
export const spent = (t) => t.work + t.checks + t.disputes + t.fees
export const labLink = (o) => 'inference' + (o ? '/' + o.id : '')
export const intentName = {
  launch: 'Резерв на инференс',
  close: 'Закрытие заказа',
  collect: 'Получение ответа',
}
export function serviceReserves(data) {
  const rows = [
    ['Рендер', data.orders.reduce((s, o) => s + o.reserved, 0), 'orders'],
    ['Cloud', data.cloud?.held ?? 0, 'cloud'],
    ['Хранение', data.storage?.totals.held ?? 0, 'storage'],
    ['Инференс', data.inference?.totals.held ?? 0, 'inference'],
  ]
  return { rows, total: rows.reduce((n, [, held]) => n + held, 0) }
}
export function rateRows({ price: p, amount }, count) {
  return [
    ['Работа · ' + count + ' × ' + cash(p.work), cash(p.work * count)],
    ['Повторная проверка', cash(p.check * count)],
    ['Споры', cash(p.dispute * count)],
    ['Комиссии', cash(p.fee * count)],
    ['Новички и хранение входа', cash(0)],
    ['Резерв', cash(amount)],
  ]
}
export function passRows(pass) {
  const m = models[pass.model]
  return [
    ['Веса', m.weights + ' · ' + m.size],
    ['Токенизатор', m.tokenizer],
    ['Среда', 'orv-runner 1.2 · образ v3'],
    ['Профиль A', 'x86-64 · A100 · драйвер 550.54'],
    ['Выбор токена', 'Жадный · seed ' + pass.seed],
    ['Размер пакета', '1 запрос'],
    ['Критерий v1', 'Длина и все ID токенов'],
    ['Кеш ответов', 'Выключен'],
  ]
}
export const durations = (t) => [
  ['Аренда', t.lease],
  ['Проверка', t.review],
  ['Возражение', t.objection],
  ['Решение спора', t.dispute],
  ['Последнее назначение', 'Высота ' + t.assign],
]
export const costRows = (t) => [
  ['Начальный резерв', cash(t.funded)],
  ['Работа', cash(t.work)],
  ['Проверки', cash(t.checks)],
  ['Споры', cash(t.disputes)],
  ['Комиссии', cash(t.fees)],
  ['Расходы', cash(spent(t))],
  ['В резерве', cash(t.held)],
  ['Возврат', cash(t.returned)],
]
export function stage(o) {
  if (o.closing && o.phase === 'disputed') return ['Закрытие после спора', 'orange']
  return {
    funded: ['К запуску', 'blue'],
    leased: ['В работе', 'blue'],
    delivered: ['Ответ сдан', 'blue'],
    submitted: ['На проверке', 'blue'],
    incompatible: ['Нужен повтор', 'orange'],
    disputed: ['Открыт спор', 'red'],
    retry: ['Новая попытка', 'orange'],
    accepted: [o.invalid ? 'Ошибка входа подтверждена' : 'Принято', 'green'],
    payable: ['К оплате', 'green'],
    paid: ['Оплачено', 'green'],
    refunded: ['Закрыто', 'grey'],
    rejected: ['Отклонено', 'red'],
  }[o.phase]
}
export function nextStep(o) {
  if (o.phase === 'retry' && !o.canRetry) return null
  return {
    funded: ['batch', 'Выполнить 9 запросов'],
    leased: ['submit', 'Сдать ответ №10'],
    delivered: ['publish', 'Подтвердить доступность'],
    submitted: ['verify', 'Повторить на другом узле'],
    incompatible: ['verify', 'Повторить на профиле A'],
    disputed: ['resolve', 'Получить решение'],
    retry: ['retry', 'Начать попытку №2'],
    accepted: ['wait', 'Завершить срок возражения'],
    payable: ['pay', 'Провести выплату'],
  }[o.phase]
}
export function guidance(o, times) {
  const a = o.last
  switch (o.phase) {
    case 'funded':
      return 'Резерв подтверждён. Девять запросов пройдут до оплаты. Десятый можно проверить по шагам.'
    case 'leased':
      return (
        a.executor +
        ' выполняет запрос №10. Попытка №' +
        a.id +
        ' · аренда до высоты ' +
        (a.assigned + times.lease) +
        '.'
      )
    case 'delivered':
      return 'Исполнитель сдал результат. До проверки нужно убедиться, что другие узлы его получили.'
    case 'submitted':
      return (
        'Результат доступен. Второй узел заново выполнит тот же запрос без кеша до высоты ' +
        (a.available + times.review) +
        '.'
      )
    case 'incompatible':
      return 'Профиль B не подходит. Проверяющий не вынес вердикт. Спора нет. Плата за проверку равна 0 ORV.'
    case 'disputed':
      return (
        'Заморожено ' +
        cash(o.frozen) +
        ' по запросу №10. Срок решения трёх независимых нод — до высоты ' +
        (a.verified + times.dispute) +
        '.'
      )
    case 'retry':
      return (
        (a.decision === 'timeout' ? 'Срок решения истёк.' : 'Решение «Неверно».') +
        ' Первая попытка без оплаты исполнителю. ' +
        (o.canRetry
          ? 'Доля восстановлена. Запрос №10 снова в очереди.'
          : 'Не хватает средств на повтор. Закройте заказ для возврата.')
      )
    case 'accepted':
      return (
        (a.invalid
          ? 'Повтор подтвердил ошибку входа. Работа подлежит оплате.'
          : 'Повтор подтвердил все токены.') +
        ' Возражение возможно до высоты ' +
        (a.verified + times.objection) +
        '.'
      )
    case 'payable':
      return 'Срок возражения завершён. Получение ответа в Desktop не влияет на выплату.'
    case 'paid':
      return o.invalid
        ? 'Исполнитель получил оплату за подтверждённую ошибку входа. Текста для получения нет.'
        : 'Все 10 запросов оплачены по одному разу. В кошелёк вернулось ' + cash(o.totals.returned) + '.'
    case 'refunded':
      return 'Заказ закрыт. Возврат ' + cash(o.totals.returned) + '. Прежние выплаты сохранены.'
  }
}
export function pointer(o) {
  const a = o.last
  if (o.phase === 'disputed') return 'compare'
  if (['paid', 'refunded', 'retry', 'payable'].includes(o.phase)) return 'settlement'
  return a?.verified ? 'compare' : 'progress'
}
