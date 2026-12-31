import { useState } from 'react'
import { Field } from './parts.jsx'
import { unit, cash } from './model.js'
import { strategies, overhead } from './trading.js'
import { Dialog } from '../Workspace.jsx'
export function MoneyField({ label, amount, change, max = 10, min = 0.000001 }) {
  return (
    <Field
      title={label}
      value={amount === '' ? '' : amount / unit}
      set={(v) => change(v === '' ? '' : Math.round(v * unit))}
      unit="ORV"
      min={min}
      max={max}
      step={0.000001}
    />
  )
}
export function CostFields({ terms: t, change }) {
  return (
    <>
      {Object.entries({
        check: 'Проверка кадра',
        panel: 'Решение спора',
        fee: 'Комиссия за кадр',
        delay: 'Цена задержки',
      }).map(([key, label]) => (
        <MoneyField
          key={key}
          label={label}
          amount={t[key]}
          change={(v) => change({ ...t, [key]: v })}
          min={0}
          max={1}
        />
      ))}
      <small className="nl-full">
        Цена задержки влияет только на отбор. Резерв на расходы одного кадра · {cash(overhead(t))}.
      </small>
    </>
  )
}
export function MarketFields({ market: m, change, batch = false }) {
  const t = m.terms
  const field = (k, label) => (
    <Field title={label} min={0} max={100} unit="%" value={m[k]} set={(v) => change({ ...m, [k]: v })} />
  )
  return (
    <>
      {!batch && (
        <Field
          title="Отбор исполнителя"
          values={strategies}
          value={t.strategy}
          set={(strategy) => change({ ...m, terms: { ...t, strategy } })}
        />
      )}
      {field('novices', 'Новички')}
      {field('unstable', 'Нестабильная связь')}
      {field('invalid', 'Неверные результаты')}
      {batch && field('high', 'GPU от 16 ГБ')}
      <b className="nl-caption nl-full">Расходы и риск</b>
      <CostFields terms={t} change={(terms) => change({ ...m, terms })} />
    </>
  )
}
export function validation(s) {
  const p = s.plan
  if (p.orders * p.frames > 100000) return 'Уменьшите число кадров до 100 000 или меньше.'
  if (p.orders > s.days * 24 * s.hourly)
    return 'Не все заказы успеют поступить. Увеличьте частоту или период.'
  if (p.market.invalid + p.market.unstable > 100)
    return 'Сумма долей нестабильных и ошибочных нод превышает 100 %.'
  if (p.minRate > p.maxRate) return 'Минимальная ставка выше максимальной.'
  if (p.failAt >= p.restoreAt) return 'Восстановление должно быть позже отключения.'
  if (p.funds < Math.ceil(p.orders / p.customers) * p.frames * (p.limit + overhead(p.market.terms)))
    return 'Увеличьте баланс заказчика для резерва всех заказов.'
  return ''
}
export function StudyEditor({ source, apply, close }) {
  const [s, set] = useState(source)
  const p = s.plan
  const update = (values) => set({ ...s, plan: { ...p, ...values } })
  const field = (key, title, min, max, unit) => {
    const local = key in s
    return (
      <Field
        title={title}
        value={local ? s[key] : p[key]}
        min={min}
        max={max}
        unit={unit}
        set={(v) => (local ? set({ ...s, [key]: v }) : update({ [key]: v }))}
      />
    )
  }
  const money = (k, label, max) => (
    <MoneyField label={label} amount={p[k]} change={(v) => update({ [k]: v })} max={max} />
  )
  const error = validation(s)
  return (
    <Dialog
      cls="nl-wide"
      title="Параметры опыта"
      close={close}
      footer={
        <>
          <button className="btn" onClick={close}>
            Отмена
          </button>
          <button className="btn primary" form="mx-edit" disabled={!!error} type="submit">
            Применить параметры
          </button>
        </>
      }
    >
      <form
        className="nl-form"
        id="mx-edit"
        onSubmit={(e) => {
          e.preventDefault()
          if (!error) apply(s)
        }}
      >
        <b className="nl-full">Сеть и заказы</b>
        <Field
          title="Период"
          values={{ 1: '24 часа', 7: '7 дней', 30: '30 дней' }}
          value={s.days}
          set={(days) => set({ ...s, days })}
        />
        {field('seed', 'Seed', 0, 4294967295)}
        {field('nodes', 'Вычислительные ноды', 1, 1000)}
        {field('customers', 'Заказчики', 1, 100)}
        {field('orders', 'Всего заказов', 1, 500)}
        {field('hourly', 'Заказов в час', 1, 3600)}
        {field('frames', 'Кадров на заказ', 1, 10000)}
        {field('vram', 'Минимум VRAM', 1, 512, 'ГБ')}
        {field('lease', 'Аренда кадра', 1, 3600, 'с')}
        {field('deadline', 'Срок заказа', 1, 86400, 'с')}
        {money('minRate', 'Минимальная ставка')}
        {money('maxRate', 'Максимальная ставка')}
        {money('limit', 'Лимит за кадр')}
        {money('funds', 'Баланс заказчика', 1000000)}
        <b className="nl-full nl-caption">Оборудование и поведение нод</b>
        <MarketFields market={p.market} batch change={(market) => update({ market })} />
        {field('reviewPct', 'Минимум проверок', 0, 100, '%')}
        {field('duplicates', 'Повторные сдачи', 0, 100, '%')}
        {field('failPct', 'Массовое отключение', 0, 100, '%')}
        <small>Массовое отключение происходит один раз в первые сутки опыта.</small>
        {field('failAt', 'Начало отключения', 1, 86399, 'с')}
        {field('restoreAt', 'Восстановление', 2, 86400, 'с')}
        <b className="nl-full nl-caption">Энергия и доход</b>
        {field('watts', 'Потребление GPU', 1, 5000, 'Вт')}
        {field('cents', 'Тариф за кВт·ч', 0, 1000, '¢')}
        {field('shock', 'Тариф во второй половине', 0, 1000, '%')}
        {field('orvCents', 'Условная цена 1 ORV', 0, 100000, '¢')}
        <small className="nl-full">
          100 % сохраняет исходный тариф. При курсе 0 модель отключает пересчёт ORV в доллары. Все цены
          условные.
        </small>
        {error && (
          <p className="mx-error nl-full" role="alert">
            {error}
          </p>
        )}
      </form>
    </Dialog>
  )
}
