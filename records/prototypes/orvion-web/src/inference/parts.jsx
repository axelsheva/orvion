import { useEffect, useState } from 'react'
import {
  ArrowRightIcon,
  CpuIcon,
  DesktopIcon,
  FlaskIcon,
  PlayIcon,
  PlusIcon,
  WalletIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Notice, Select, useSession } from '../ui.jsx'
import { AppLink, Head, Tabs } from '../render/parts.jsx'
import { inferencePages, route } from '../render/domain.js'
import {
  faults,
  guidance,
  labLink,
  models,
  nextStep,
  runId,
  stage,
} from '../../../orvion-simulator/ui/network/inference.js'
import { cash } from '../../../orvion-simulator/ui/network/model.js'

// Match both the displayed inputs and the current panel generation. Never keep
// a stale quote or a comparison from another attempt on screen during a read.
export function useInferenceRead(action) {
  const { panel } = useSession()
  const [reply, set] = useState(null)
  const [version, refresh] = useState(0)
  const body = action ? JSON.stringify(action) : ''
  const key = body && [panel.stamp, panel.state?.data?.inference?.epoch, body, version].join(':')
  useEffect(() => {
    if (!key) return
    const abort = new AbortController()
    const signal = AbortSignal.any([abort.signal, AbortSignal.timeout(12000)])
    const done = (value) => {
      if (!abort.signal.aborted) set({ key, ...value })
    }
    panel.read(JSON.parse(body), signal).then(
      (result) => done({ result }),
      (err) => done({ error: err.name === 'TimeoutError' ? 'Нет ответа от Simulator.' : err.message }),
    )
    return () => abort.abort()
  }, [key, body, panel.read])
  return { ...(key && key === reply?.key ? reply : {}), retry: () => refresh((v) => v + 1) }
}

export function Action({ o }) {
  const { s, pair, panel } = useSession()
  if (s.public.admission)
    return (
      <AppLink app="simulator" page="network">
        К сети
      </AppLink>
    )
  if (!s.linked)
    return (
      <Btn kind="primary" icon={DesktopIcon} onClick={pair}>
        Подключить Desktop
      </Btn>
    )
  if (s.pending || panel.uncertain) return null
  if (o)
    return (
      <Btn href={route('progress', o.id)} icon={ArrowRightIcon}>
        Ход выполнения
      </Btn>
    )
  if (s.data.inference?.series?.closed)
    return (
      <AppLink app="simulator" page="inference">
        К проверке профиля
      </AppLink>
    )
  return (
    <Btn kind="primary" icon={PlusIcon} href={route('inferenceNew')}>
      Новый запуск
    </Btn>
  )
}

export function RunHead({ v, o }) {
  const { r } = useSession()
  return (
    <>
      <Head
        title={inferencePages[r.page]}
        caption={'Инференс · ' + models[o.model].name + ' · Seed ' + o.passport.seed + ' · Демо'}
      >
        <div className="button-row iw-actions">
          <Select
            label="Выберите запуск"
            value={o.id}
            onChange={(e) => (location.hash = route(r.page, +e.target.value))}
          >
            {[...v.orders].reverse().map((item) => (
              <option value={item.id} key={item.id}>
                {runId(item.id)} · {models[item.model].name}
              </option>
            ))}
          </Select>
          <Btn icon={CpuIcon} href={route('inference', 0, { order: o.id })}>
            Все запуски
          </Btn>
        </div>
      </Head>
      <Tabs
        items={{ progress: 'Ход выполнения', compare: 'Сверка', settlement: 'Расчёт' }}
        value={r.page}
        to={(p) => route(p, o.id, p === 'settlement' ? {} : { unit: r.unit, attempt: r.attempt })}
      />
    </>
  )
}

export function Related({ o }) {
  const { s } = useSession()
  return (
    <div className="rw-between iw-related">
      <span className="rw-muted">Общие тестовые данные · {runId(o.id)}</span>
      <div className="button-row">
        <AppLink app="operator" page={labLink(o)}>
          Доходы в Operator
        </AppLink>
        <AppLink page={'wallet/inference/' + o.id + '?run=' + s.run} icon={WalletIcon}>
          Кошелёк Desktop
        </AppLink>
      </div>
    </div>
  )
}
export function Demo({ v, o, disabled, advance }) {
  const { r } = useSession()
  const step = nextStep(o)
  const target =
    o.phase === 'disputed'
      ? 'compare'
      : o.phase === 'retry' || o.phase === 'paid' || o.phase === 'refunded'
        ? 'settlement'
        : null
  const current = r.unit === 0 || r.unit === v.count
  const live = current && (!r.attempt || r.attempt === o.last?.id)
  const go = (target && r.page === 'progress') || (!live && r.page !== 'settlement')
  const lab = !o.invalid && (o.phase === 'funded' || (o.phase === 'leased' && o.last.id === 1))
  return (
    <section className="iw-demo" aria-label="События Simulator">
      <div className="iw-demo-body">
        <div className="iw-line">
          <span className="iw-caption">
            <FlaskIcon size={17} weight="duotone" /> Simulator · Высота {o.height}
          </span>
          {!live && o.last && (
            <strong>
              Запрос №{v.count} · Текущая попытка №{o.last.id}
            </strong>
          )}
          <Badge value={stage(o)} />
          <span>
            В резерве <strong>{cash(o.totals.held)}</strong>
          </span>
        </div>
        <p aria-live="polite">{guidance(o, v.times)}</p>
        {lab && <small>Сценарий №10 · {faults[o.fault]}. Измените его до сдачи ответа.</small>}
      </div>
      <div className="iw-demo-buttons">
        {go ? (
          <Btn
            kind={disabled ? '' : 'primary'}
            icon={ArrowRightIcon}
            href={route(target || 'progress', o.id)}
          >
            {target === 'compare'
              ? 'Сверить ответ №10'
              : target === 'settlement'
                ? 'К расчёту'
                : 'К текущей попытке'}
          </Btn>
        ) : step ? (
          <Btn
            kind={disabled ? '' : 'primary'}
            icon={PlayIcon}
            disabled={disabled}
            onClick={() => advance(step[0])}
          >
            {step[1]}
          </Btn>
        ) : r.page !== 'settlement' ? (
          <Btn href={route('settlement', o.id)} icon={ArrowRightIcon}>
            К расчёту
          </Btn>
        ) : null}
        {(lab || o.phase === 'disputed') && (
          <AppLink app="simulator" page={labLink(o)} icon={FlaskIcon}>
            {lab ? 'Сменить сценарий' : 'Проверить срок спора'}
          </AppLink>
        )}
      </div>
    </section>
  )
}

export function Profile({ v }) {
  const series = v.series
  if (!series) return null
  return (
    <Notice
      tone={series.closed ? 'red' : 'green'}
      title={series.closed ? 'Профиль A закрыт' : 'Профиль A прошёл проверку'}
      action={
        <AppLink app="simulator" page="inference">
          Открыть серию
        </AppLink>
      }
    >
      {series.differences} из {series.requests} повторов с расхождением.{' '}
      {series.closed
        ? 'Чтобы создать заказ, начните новый запуск Simulator.'
        : 'Ошибки в заказах не входят в эту серию.'}
    </Notice>
  )
}
export const outcome = (a) =>
  !a
    ? 'Ожидает назначения'
    : a.invalid
      ? 'Ошибка входа'
      : a.comparison
        ? a.comparison.first
          ? 'Различие №' + a.comparison.first
          : 'Все ID совпали'
        : a.refused
          ? 'Профиль B отклонён'
          : 'Нет вердикта'
export const unitId = (id) => '№' + String(id).padStart(2, '0')
