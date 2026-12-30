export { orv, money, frameCount } from '../../orvion-web/src/model.js'
export const apps = {
  simulator: 'Simulator',
  web: 'Web',
  desktop: 'Desktop',
  operator: 'Operator',
}
// Navigation is descriptive. Only the Rust model can advance the order.
const phases = {
  idle: [
    'Новый заказ',
    'web',
    'Создайте заказ',
    'Проверьте сцену и отправьте запрос на резерв в Desktop.',
  ],
  approval: [
    'Ждёт подтверждения',
    'desktop',
    'Подтвердите резерв',
    'Проверьте заказ в кошельке. Средства пока доступны.',
  ],
  funded: [
    'Резерв открыт',
    'operator',
    'Начните рендер',
    'Две домашние ноды готовы принять по 50 кадров.',
  ],
  rendering: [
    'Рендер',
    'operator',
    'Ноды выполняют заказ',
    'После 66 кадров можно отключить Atlas или продолжить без сбоя.',
  ],
  checkpoint: [
    'Сдано 66 кадров',
    'operator',
    'Выберите ход рендера',
    'Отключите Atlas, чтобы проверить повторную выдачу кадров.',
  ],
  offline: [
    'Atlas не в сети',
    'operator',
    'Передайте работу Vega',
    'Дождитесь конца аренды. Atlas уже сдала 36 кадров.',
  ],
  reassigned: [
    'Повторная выдача',
    'operator',
    'Проверьте поздний кадр',
    'Vega получила кадры 37–50. Отправьте старый результат Atlas.',
  ],
  finishing: [
    'Рендер',
    'operator',
    'Идёт рендер оставшихся кадров',
    'Симулятор остановится, когда ноды сдадут все 100 кадров.',
  ],
  review: [
    'Ожидает проверки',
    'web',
    'Проверьте результаты',
    'Ноды сдали 100 кадров. Сверьте номера и попытки.',
  ],
  accepted: [
    'Принято 100 кадров',
    'web',
    'Завершите расчёт',
    'Можно скачать кадры, открыть спор по кадру № 37 или завершить срок спора.',
  ],
  disputed: [
    'Открыт спор',
    'web',
    'Оплатите остальные кадры',
    'До решения спора контракт удержит только стоимость кадра № 37.',
  ],
  checking: [
    'Проверка спора',
    'web',
    'Получите решение по кадру № 37',
    'Повторная проверка определит судьбу последней выплаты.',
  ],
  paid: [
    'Оплачено',
    'operator',
    'Заказ выполнен',
    'Контракт оплатил 100 кадров. Остаток резерва вернулся в кошелёк.',
  ],
  declined: [
    'Отклонён',
    'simulator',
    'Кошелёк отклонил запрос',
    'Средства остались доступны. Можно начать заново.',
  ],
  cancelled: ['Отменён', 'simulator', 'Заказ отменён', 'Контракт вернул весь резерв в кошелёк.'],
}
export const finished = (s) => ['paid', 'cancelled', 'declined'].includes(s.phase)
export function step(s) {
  const [label, target, title, body] = phases[s.phase]
  const index =
    s.phase === 'idle'
      ? 0
      : ['approval', 'declined'].includes(s.phase)
        ? 1
        : ['funded', 'cancelled'].includes(s.phase)
          ? 2
          : ['review', 'accepted', 'disputed', 'checking'].includes(s.phase)
            ? 4
            : s.phase === 'paid'
              ? 5
              : 3
  return { label, target, title, body, index }
}

export const statusLabel = {
  funded: 'В резерве',
  leased: 'В работе',
  submitted: 'Сдан',
  accepted: 'Принят',
  disputed: 'Открыт спор',
  paid: 'Оплачен',
  refunded: 'Возврат',
  empty: 'Ожидает заказа',
}
export const nodeName = { atlas: 'Atlas GPU', vega: 'Vega GPU' }
export function nodeStats(s, id) {
  const frames = s.frames.filter((f) => f.node === id)
  const done = frames.filter((f) => !['leased', 'funded', 'refunded'].includes(f.status))
  const paid = frames.filter((f) => f.status === 'paid').length
  return {
    name: nodeName[id],
    id,
    total: frames.length,
    done: done.length,
    paid,
    credit: s.payouts[id === 'atlas' ? 0 : 1],
    offline: id === 'atlas' && s.offline,
    retry: frames.filter((f) => f.attempt === 2).length,
  }
}
export const hasResults = (s) => ['accepted', 'disputed', 'checking', 'paid'].includes(s.phase)
export function eventName(e) {
  const labels = {
    create: 'Web отправил запрос на резерв',
    approve: 'Desktop подтвердил резерв',
    decline: 'Desktop отклонил запрос',
    start: 'Atlas и Vega получили по 50 кадров',
    tick: 'Ноды сдали ' + e.submitted + ' из 100 кадров',
    continue: 'Обе ноды продолжили рендер',
    disconnect: 'Atlas потеряла связь после кадра № 36',
    reassign: 'Срок аренды истёк. Vega получила кадры 37–50',
    late: 'Кадр № 37 от Atlas отклонён. Срок первой попытки истёк',
    verify: 'Проверка подтвердила 100 уникальных кадров',
    collect: 'Web получил ZIP со 100 кадрами',
    dispute: 'Открыт спор по кадру № 37',
    cancel: 'Заказчик отменил заказ до начала рендера',
    settle:
      e.paid === 99
        ? 'Контракт оплатил 99 кадров. Кадр № 37 на проверке'
        : 'Контракт оплатил все кадры и вернул остаток',
    resolve: 'Повторная проверка подтвердила кадр № 37. Контракт оплатил его',
  }
  return labels[e.action]
}
