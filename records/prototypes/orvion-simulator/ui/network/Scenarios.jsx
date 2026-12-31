import { MarketFields } from './MarketInputs.jsx'
import { overhead } from './trading.js'
import { frameCount } from '../scenario.js'
import { useState } from 'react'
import {
  ArrowsClockwiseIcon,
  BroadcastIcon,
  CaretRightIcon,
  CheckCircleIcon,
  ClockCounterClockwiseIcon,
  CopyIcon,
  FlaskIcon,
  GraphIcon,
  LightningIcon,
  PlayIcon,
  PlugsIcon,
  ScalesIcon,
  UserPlusIcon,
  WalletIcon,
  WarningCircleIcon,
  FilmStripIcon,
} from '@phosphor-icons/react'
import { useSim, endpoint } from '../session.jsx'
import { Header, Card, Badge } from '../Workspace.jsx'
import { Field, Glyph, Empty, useResource } from './parts.jsx'
import { cash, number, scenarios, unit } from './model.js'

const art = {
  normal: [CheckCircleIcon, 'green'],
  control: [FlaskIcon, 'blue'],
  failure: [PlugsIcon, 'orange'],
  outage: [BroadcastIcon, 'red'],
  late: [ClockCounterClockwiseIcon, 'purple'],
  invalid: [WarningCircleIcon, 'red'],
  dispute: [ScalesIcon, 'orange'],
  duplicate: [CopyIcon, 'blue'],
  budget: [WalletIcon, 'orange'],
  surge: [LightningIcon, 'purple'],
  partition: [GraphIcon, 'teal'],
  newcomer: [UserPlusIcon, 'green'],
  recovery: [ArrowsClockwiseIcon, 'teal'],
}
function Settings({ template }) {
  const { state: s, send, ready } = useSim()
  const [p, change] = useState(template)
  const [play, toggle] = useState(false)
  const f = (key, title, min, max, unitLabel) => (
    <Field
      title={title}
      value={p[key]}
      set={(value) => change({ ...p, [key]: value })}
      min={min}
      max={max}
      unit={unitLabel}
    />
  )
  const price = (key, title, max = 10) => (
    <Field
      title={title}
      value={p[key] === '' ? '' : p[key] / unit}
      set={(v) => change({ ...p, [key]: v === '' ? '' : Math.round(v * unit) })}
      min={0.000001}
      max={max}
      step={0.000001}
      unit="ORV"
    />
  )
  const [label, text] = scenarios[p.scenario]
  const [config] = useResource('market')
  const perFrame = p.limit + overhead(p.market?.terms)
  const funds = perFrame * p.frames * p.orders
  const invalid =
    p.market && p.market.invalid + p.market.unstable > 100
      ? 'Сумма долей нестабильных и ошибочных нод превышает 100 %.'
      : p.nodes + 3 * p.support > 256
        ? 'Максимум 256 нод с учётом всех ролей.'
        : p.orders * p.frames > 50000
          ? 'Максимум 50 000 кадров за запуск.'
          : p.minRate > p.maxRate
            ? 'Минимальная ставка выше максимальной.'
            : p.restoreAt <= p.failAt
              ? 'Восстановление должно быть позже отключения.'
              : p.funds < Math.ceil(p.orders / p.customers) * perFrame * p.frames
                ? 'Увеличьте начальный баланс заказчика.'
                : ''
  const go = async (e) => {
    e.preventDefault()
    if (await send({ type: 'run', plan: p, play: play && p.orders > 0 })) location.hash = '#/network'
  }
  return (
    <Card
      cls="nl-settings"
      title={label}
      extra={
        <button className="nl-jump" onClick={() => change(template)}>
          Сбросить поля
        </button>
      }
    >
      <p>{text}</p>
      <form className="nl-form" onSubmit={go}>
        <div className="nl-pair nl-full">
          <b>Сеть и нагрузка</b>
          <span className="nl-soft">Seed {p.seed}</span>
        </div>
        {f('nodes', 'Вычислительные ноды', 1, 256)}
        {f('support', 'Нод каждой другой роли', 0, 32)}
        {f('customers', 'Заказчики', 1, 50)}
        {f('orders', 'Заказы', 0, 100)}
        {f('frames', 'Кадров на заказ', 1, 10000)}
        {f('seed', 'Seed', 0, 4294967295)}
        <b className="nl-full nl-caption">События</b>
        {f('failPct', 'Доля отключений', 0, 100, '%')}
        {f('duplicates', 'Повторная доставка', 0, 100, '%')}
        {f('failAt', p.scenario === 'recovery' ? 'Перезапуск модели' : 'Отключение', 1, 86399, 'с')}
        {f('restoreAt', 'Возврат нод', 2, 86400, 'с')}
        <details className="nl-full nl-extra-settings">
          <summary>Бюджет, сроки и проверка</summary>
          <div className="nl-form">
            {price('minRate', 'Ставка от')}
            {price('maxRate', 'Ставка до')}
            {price('limit', 'Лимит за кадр')}
            {price('funds', 'Баланс на кошелёк', 1000000)}
            {f('deadline', 'Срок заказа', 1, 86400, 'с')}
            {f('lease', 'Аренда кадра', 1, 3600, 'с')}
            {f('reviewPct', 'Доля проверок', 0, 100, '%')}
          </div>
        </details>
        {config && (
          <label className="nl-full nl-consent">
            <input
              type="checkbox"
              checked={!!p.market}
              onChange={(e) =>
                change({ ...p, market: e.target.checked ? template.market || config.demo : undefined })
              }
            />
            Рыночный отбор, репутация и расходы
          </label>
        )}
        {p.market && <MarketFields market={p.market} change={(market) => change({ ...p, market })} />}
        <div className="nl-full nl-summary">
          <div className="nl-pair">
            <b>{frameCount(p.orders * p.frames)}</b>
            <strong>{cash(funds)}</strong>
          </div>
          <small>
            {p.orders
              ? 'Готовые заказы начнутся с подтверждённым резервом.'
              : 'В пустой сети создайте заказ через Web.'}
          </small>
        </div>
        {invalid && (
          <p className="nl-full nl-error" role="alert">
            {invalid}
          </p>
        )}
        <label className="nl-full nl-consent">
          <input
            type="checkbox"
            checked={play}
            onChange={(e) => toggle(e.target.checked)}
            disabled={!p.orders}
          />
          Сразу запустить часы
        </label>
        <button type="submit" className="btn primary nl-full" disabled={!ready || !!invalid}>
          <PlayIcon size={17} weight="fill" />
          Создать запуск
        </button>
        <small className="nl-full">
          Все приложения перейдут в новый запуск. №{s.run} останется в результатах. История хранит 15 прошлых
          запусков.
        </small>
      </form>
    </Card>
  )
}

export function Scenarios() {
  const { state: s } = useSim()
  const [presets, , message] = useResource('catalog')
  const [which, choose] = useState('control')
  const [custom, select] = useState(null)
  const active = custom || presets?.find((p) => p.scenario === which)
  return (
    <>
      <Header title="Сценарии" subtitle="Измените параметры эксперимента или повторите его с тем же seed">
        <a className="btn" href={endpoint + '/?b101=1'}>
          <FilmStripIcon size={18} />
          Демо B101
        </a>
      </Header>
      {message ||
        (!presets ? (
          <Empty>Загрузка сценариев…</Empty>
        ) : (
          <div className="nl-scenarios">
            <Card
              title="Библиотека"
              extra={<Badge tone="grey">{presets.length} сценариев</Badge>}
              cls="nl-library"
            >
              <button className="nl-jump nl-clone" onClick={() => select(s.net.plan)}>
                <CopyIcon size={17} />
                Параметры запуска №{s.run}
              </button>
              {presets.map((p) => {
                const [icon, tone] = art[p.scenario]
                return (
                  <button
                    key={p.scenario}
                    className="nl-preset"
                    aria-label={scenarios[p.scenario][0]}
                    aria-pressed={p === active}
                    onClick={() => {
                      select(null)
                      choose(p.scenario)
                      if (window.innerWidth < 900)
                        requestAnimationFrame(() =>
                          document.querySelector('.nl-settings')?.scrollIntoView({ block: 'start' }),
                        )
                    }}
                  >
                    <Glyph icon={icon} tone={tone} />
                    <span>
                      <b>{scenarios[p.scenario][0]}</b>
                      <small>
                        GPU · {p.nodes}　Кадры · {number(p.orders * p.frames)}
                      </small>
                    </span>
                    <CaretRightIcon size={16} />
                  </button>
                )
              })}
            </Card>
            <Settings template={active} key={(custom ? 'custom' : 'template') + active.scenario} />
          </div>
        ))}
    </>
  )
}
