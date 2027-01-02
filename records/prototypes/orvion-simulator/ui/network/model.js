import { displayFrame } from './render/terms.js'
import { endpoint } from '../session.jsx'
import { saveFile } from '../Details.jsx'

export const types = {
  compute: 'Вычисления',
  storage: 'Хранение',
  hosting: 'Хостинг',
  validator: 'Валидаторы',
}
export const profiles = {
  reliable: 'Надёжная',
  slow: 'Медленная',
  unstable: 'Нестабильная связь',
  periodic: 'Периодические сбои',
  invalid: 'Неверные результаты',
  expensive: 'Высокая ставка',
  limited: 'Ограниченное время',
}
export const stages = {
  approval: 'Ждёт резерва',
  active: 'В работе',
  paid: 'Выплачен',
  closed: 'Закрыт',
  declined: 'Отклонён',
  cancelled: 'Отменён',
}
export const frames = {
  waiting: 'В очереди',
  leased: 'В аренде',
  checking: 'Проверка',
  disputed: 'Спор',
  paid: 'Оплачен',
  refunded: 'Возврат',
}
export const scenarios = {
  normal: ['Штатная работа', 'Ноды делят задания. Проверьте оплату всех кадров и возврат остатка.'],
  control: [
    'Контрольный прогон',
    'Массовый сбой и повторные доставки. У каждого кадра должна быть одна выплата.',
  ],
  failure: ['Отключение ноды', 'Исполнитель пропадает во время работы. Проверьте повторную выдачу кадров.'],
  outage: ['Массовый сбой', 'Часть сети отключается. Оставшиеся исполнители завершают работу.'],
  late: ['Поздний результат', 'Истёкшая аренда исключает выплату за старую попытку.'],
  invalid: ['Неверный кадр', 'Проверка отклоняет первый результат кадра №37. Нужна новая попытка.'],
  dispute: ['Спор о результате', 'Проверяющий задерживает выплату за один кадр до решения.'],
  duplicate: ['Повторная доставка', 'Сервер отклоняет повторные результаты без второй выплаты.'],
  budget: ['Низкая цена', 'Ставки выше лимита. После срока весь резерв возвращается.'],
  surge: ['Всплеск спроса', 'Очередь заказов конкурирует за свободные GPU.'],
  partition: ['Разделение сети', 'Первая группа нод теряет связь до восстановления сети.'],
  newcomer: ['Новый оператор', 'Одна нода с малым заказом. Каждый кадр проходит проверку.'],
  recovery: ['Восстановление', 'Модель заново читает журнал на выбранной секунде и продолжает заказ.'],
}
export const eventNames = {
  started: 'Запуск создан',
  recovery: 'Модель восстановлена',
  reserve: 'Открыт резерв',
  lease: 'Кадр выдан',
  payment: 'Кадр оплачен',
  refund: 'Остаток возвращён',
  finished: 'Заказ завершён',
  offline: 'Нода отключилась',
  online: 'Нода в сети',
  expired: 'Срок аренды истёк',
  late: 'Поздний результат',
  duplicate: 'Повтор отклонён',
  review: 'Проверка кадра',
  dispute: 'Открыт спор',
  invalid: 'Результат отклонён',
  resolved: 'Спор решён',
  closed: 'Работа остановлена',
  created: 'Запрос в Desktop',
  declined: 'Резерв отклонён',
  cancelled: 'Заказ отменён',
  added: 'Нода добавлена',
  updated: 'Параметры ноды',
  readinessFee: 'Пробы готовности',
  retryFee: 'Срыв аренды',
  checkFee: 'Плата за проверку',
  panelFee: 'Плата за решение спора',
  commission: 'Комиссия',
  objection: 'Возражение заказчика',
  timeout: 'Срок спора истёк',
  restricted: 'Доступ ограничен',
  appealed: 'Нода подала апелляцию',
  reinstated: 'Апелляция принята',
  denied: 'Апелляция отклонена',
}
export const financial = ['reserve', 'payment', 'refund', 'closed', 'readinessFee', 'retryFee', 'checkFee', 'panelFee', 'commission']
export const unit = 1_000_000
export const number = (n) =>
  Number(n)
    .toLocaleString('ru-RU')
    .replace(/\u00a0/g, ' ')
export const cash = (n, currency = true) =>
  (n / unit).toLocaleString('ru-RU', { minimumFractionDigits: 2, maximumFractionDigits: 6 }) +
  (currency ? ' ORV' : '')
export const pct = (n, d) => (d ? Math.round((100 * n) / d) : 0)
export const clock = (v) =>
  [Math.floor(v / 3600), Math.floor(v / 60) % 60, v % 60].map((d) => String(d).padStart(2, '0')).join(':')
export const jobId = (n) => 'B' + (200 + n)
export const nameOf = (n) => scenarios[n][0]
export const nodeName = (net, id) => net.nodes[id - 1]?.name || 'Нода ' + id
export const tone = (type) =>
  ({ active: 'blue', paid: 'green', approval: 'orange', closed: 'grey', declined: 'red', cancelled: 'grey' })[
    type
  ] || 'grey'
export const load = async (path, signal) => {
  const res = await fetch(endpoint + '/api/network/' + path, { signal })
  if (!res.ok) throw new Error('Не удалось загрузить данные. Проверьте запуск и связь с сервером.')
  return res.json()
}
export function eventInfo(net, e) {
  const cause = e.kind === 'late' ? 'LEASE_EXPIRED' : e.kind === 'duplicate' ? 'Повтор' : null
  return (
    [
      e.job ? jobId(e.job) : null,
      e.frame ? 'Кадр ' + displayFrame(net, e) : null,
      e.node ? nodeName(net, e.node) : null,
      cause,
    ]
      .filter(Boolean)
      .join(' · ') || 'Сценарий · ' + nameOf(net.plan.scenario)
  )
}
export function download(report, format) {
  const file = 'Orvion-' + report.record.id + '-' + report.net.time
  if (format === 'json')
    return saveFile(new Blob([JSON.stringify(report)], { type: 'application/json' }), file + '.json')
  const rows = ['event,second,kind,job_id,unit_id,node_id,attempt_id,micro_orv']
  for (const e of report.events)
    rows.push([e.id, e.time, e.kind, e.job, e.frame, e.node, e.attempt, e.amount].join(','))
  return saveFile(new Blob([rows.join('\r\n') + '\r\n'], { type: 'text/csv;charset=utf-8' }), file + '.csv')
}
export function checks(s) {
  const a = s.stats,
    p = s.plan
  const list = [
    ['Баланс всех участников сходится', s.balanced],
    ['После завершения резерв пуст', s.complete ? s.balance.reserved === 0 : null],
  ]
  const expected = s.frames - (s.excludedFrames || 0)
  if (!expected) return list
  if (p.scenario === 'budget')
    list.push([
      'Срок истёк, все средства вернулись',
      s.complete ? a.paid === 0 && s.balance.returned > 0 : null,
    ])
  else
    list.push([
      s.excludedFrames ? 'Все оставшиеся кадры оплачены один раз' : 'Все кадры оплачены один раз',
      s.complete ? s.balanced && a.paid === expected : null,
    ])
  const see = (title, ok) => list.push([title, ok || (!s.complete ? null : false)])
  if (p.failPct) see('Сбой и повторная выдача', a.peak_offline > 0 && a.expired > 0 && a.late === a.expired)
  if (p.duplicates)
    see(
      'Повторные результаты отклонены',
      a.duplicates > 0 && a.duplicates === Math.floor((a.submitted * p.duplicates) / 100),
    )
  if (p.scenario === 'invalid') see('Отклонение ошибочного кадра', a.invalid > 0)
  if (p.scenario === 'dispute') see('Отдельный спор', a.disputes > 0)
  if (p.scenario === 'newcomer') see('Проверка каждого кадра', a.checked === a.paid && a.paid > 0)
  if (p.scenario === 'recovery') see('Восстановление модели', s.time >= p.failAt)
  return list
}
