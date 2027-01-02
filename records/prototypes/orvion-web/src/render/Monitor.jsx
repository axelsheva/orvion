import { useState } from 'react'
import {
  ArrowRightIcon,
  ClockIcon,
  FilmStripIcon,
  PauseIcon,
  PlayIcon,
  SkipForwardIcon,
  ArrowSquareOutIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Empty, Notice, Pairs, useSession, picture } from '../ui.jsx'
import { address } from '../../../orvion-simulator/ui/session.jsx'
import { cash, clock, jobId, nodeName, pct } from '../../../orvion-simulator/ui/network/model.js'
import { duration, frameNumber } from '../../../orvion-simulator/ui/network/render/terms.js'
import { totals, mark, route, sceneOf } from './domain.js'
import { useReceipts } from './store.js'
import { FrameMap, FrameDialog, frameLink } from './Frames.jsx'
import { AppLink, Block, FileStats, Head, Missing, State, Tabs } from './parts.jsx'
import { Events } from './Overview.jsx'

const tabs = { map: 'Кадры', nodes: 'Исполнители', checks: 'Проверки', costs: 'Расходы', history: 'Журнал' }
function Demo({ o, detail }) {
  const { s, panel } = useSession()
  const [notice, show] = useState('')
  const control = (control) => panel.send({ type: 'clock', control })
  const advance = async (stop) => {
    show('')
    const result = await panel.send({ type: 'advance', job: o.id, stop })
    if (result?.data.orders.some((j) => j.id === o.id && j.state === 'active') && result.time >= s.time + 600)
      show('Прошло 600 секунд. Проверьте доступность GPU или продолжите симуляцию.')
  }
  const target = 38 - frameNumber(o, 1)
  const retry = o.render?.offer.brief.outage && detail.frames[target - 1]?.attempt < 2
  const busy = panel.busy || !!s.pending
  return (
    <div className="rw-stack">
      <div className="rw-lab">
        <div className="rw-timebox">
          <ClockIcon size={19} />
          <span>
            <strong>{clock(s.time)}</strong>
            <small>Демо · {s.playing ? '×' + s.speed : 'Пауза'}</small>
          </span>
        </div>
        <div className="button-row">
          <Btn
            className="small"
            icon={s.playing ? PauseIcon : PlayIcon}
            onClick={() => control(s.playing ? 'pause' : 'play')}
            disabled={panel.busy}
          >
            {s.playing ? 'Пауза' : 'Запустить'}
          </Btn>
          <Btn className="small" disabled={busy || s.playing} onClick={() => control('step')}>
            +1 с
          </Btn>
          <Btn className="small" disabled={busy} onClick={() => control(s.speed === 10 ? 'normal' : 'fast')}>
            {s.speed === 10 ? '×1' : '×10'}
          </Btn>
        </div>
        {o.render && !s.playing && (
          <div className="button-row">
            {!detail.review && (
              <Btn className="small" disabled={busy} onClick={() => advance('review')}>
                До проверки
              </Btn>
            )}
            {retry && (
              <Btn className="small" disabled={busy} onClick={() => advance('recovery')}>
                К повтору кадра 37
              </Btn>
            )}
            <Btn
              kind="primary"
              className="small"
              icon={SkipForwardIcon}
              disabled={busy}
              onClick={() => advance('finish')}
            >
              До завершения
            </Btn>
          </div>
        )}
      </div>
      {notice && <Notice>{notice}</Notice>}
      {detail.gap && (
        <Notice
          tone="orange"
          title="В очереди нет подходящего исполнителя"
          action={
            <AppLink app="operator" page="nodes">
              Проверить GPU
            </AppLink>
          }
        >
          Сверьте ставки, доступность и память GPU.
        </Notice>
      )}
    </div>
  )
}

function Workers({ detail }) {
  const { s } = useSession()
  const ids = [...new Set(detail.frames.map((f) => f.node).filter(Boolean))]
  if (!ids.length)
    return <Empty title="Назначений пока нет">Продолжите симуляцию. Для кадра нужна свободная GPU.</Empty>
  return (
    <div className="rw-list">
      {ids.map((id) => {
        const n = s.data.nodes.find((n) => n.id === id)
        const items = detail.frames.filter((f) => f.node === id)
        return (
          <a
            key={id}
            className="rw-between"
            target="_blank"
            rel="noopener"
            href={address('operator', 'nodes/' + id)}
          >
            <div>
              <strong>{nodeName(s.data, id)}</strong>
              <small>
                {n?.gpu} · {n?.vram} ГБ
              </small>
            </div>
            <Badge color={n?.online ? 'green' : 'grey'}>{n?.online ? 'В сети' : 'Нет связи'}</Badge>
            <span>
              Оплачено {items.filter((f) => f.state === 'paid').length} из {items.length}
            </span>
            <ArrowSquareOutIcon size={17} />
          </a>
        )
      })}
    </div>
  )
}

function Details({ o, detail, tab }) {
  const { s } = useSession()
  if (tab === 'nodes') return <Workers detail={detail} />
  if (tab === 'checks') {
    const disputes = s.data.disputes.filter((c) => c.job === o.id)
    const checking = detail.frames.filter((f) => f.state === 'checking')
    return (
      <div className="rw-stack">
        <Pairs
          items={[
            ['Проверка', o.reviewPct + '% кадров'],
            ['Сейчас проверяют', checking.length],
            ['Споры', disputes.length],
            ['Оплата проверок', cash(o.costs.checks)],
          ]}
        />
        {checking.slice(0, 12).map((f) => (
          <a key={f.number} className="rw-link" href={frameLink(o, f.number, tab)}>
            Кадр {frameNumber(o, f.number)} · Проверить результат <ArrowRightIcon size={15} />
          </a>
        ))}
        {checking.length > 12 && (
          <a className="rw-link" href={route('job', o.id)}>
            Все кадры
          </a>
        )}
        {!checking.length && <p className="rw-muted">Сейчас нет открытых проверок.</p>}
        <div>
          <Btn href={route('billing', o.id, { tab: 'disputes' })}>К спорам</Btn>
        </div>
      </div>
    )
  }
  if (tab === 'costs')
    return (
      <div className="rw-stack">
        <Pairs
          items={[
            ['Начальный резерв', cash(totals(o).original)],
            ['Расход', cash(totals(o).expense)],
            ['Остаток', cash(o.reserved)],
            ['Возврат', cash(o.returned)],
          ]}
        />
        <div>
          <Btn href={route('billing', o.id)}>Сверить расходы</Btn>
        </div>
      </div>
    )
  if (tab === 'history')
    return (
      <>
        <p className="rw-muted">Последние 100 событий заказа</p>
        <Events byOrder events={detail.events.slice().reverse()} />
      </>
    )
  return <FrameMap o={o} frames={detail.frames} tab={tab} />
}
export function Monitor() {
  const { r, s, o } = useSession()
  const detail = s.data.detail
  const { seen, error } = useReceipts(o && mark(s, o))
  if (!detail || detail.job !== r.job) return <p role="status">Получаем кадры…</p>
  if (!o) return <Missing />
  const tab = Object.hasOwn(tabs, r.tab) ? r.tab : 'map'
  const review = detail.review
  const dispute = s.data.disputes.find((c) => c.job === o.id && c.resolved == null)
  const special = detail.frames.find((f) => f.attempt > 1 && frameNumber(o, f.number) === 37)
  const active = o.state === 'active'
  const eta = o.render ? Math.ceil((o.render.offer.seconds * (o.count - o.paid)) / o.count) : null
  const caption = [
    jobId(o.id),
    o.render ? 'Blender ' + o.render.offer.brief.blender : 'Blender',
    o.resolution + 'p',
    o.vram + ' ГБ',
  ].join(' · ')
  return (
    <>
      <Head title={o.title} caption={caption}>
        <Btn href={route('results', o.id)} icon={FilmStripIcon} kind="primary">
          Результаты
        </Btn>
      </Head>
      <FileStats o={o} seen={seen} />
      <div className="rw-stack">
        {error && <Notice tone="orange">{error}</Notice>}
        <Block>
          <div className="rw-stack">
            <div className="rw-monitor">
              <img src={picture(sceneOf(o))} alt="" />
              <div>
                <div className="rw-between">
                  <div className="button-row">
                    <State o={o} />
                    <strong>
                      {o.paid} из {o.count} кадров
                    </strong>
                  </div>
                  <strong>{pct(o.paid, o.count)}%</strong>
                </div>
                <progress aria-label="Оплата заказа" max={o.count} value={o.paid} />
                <div className="rw-between rw-muted">
                  <span>
                    {active
                      ? 'Осталось по прогнозу · ' + (detail.gap ? 'Нет оценки' : duration(eta))
                      : 'Расходы · ' + cash(totals(o).expense)}
                  </span>
                  <span>
                    {active ? 'Назначения до ' + clock(o.expires) : 'Возврат · ' + cash(o.returned)}
                  </span>
                </div>
              </div>
            </div>
            {active && <Demo o={o} detail={detail} />}
          </div>
        </Block>
        {dispute ? (
          <Notice
            tone="orange"
            title={'Открыт спор · Кадр ' + frameNumber(o, dispute.frame)}
            action={
              <Btn href={route('billing', o.id, { tab: 'disputes', dispute: dispute.id })}>К спору</Btn>
            }
          >
            Решение до {clock(dispute.due)}. Оплата ждёт решения.
          </Notice>
        ) : (
          review &&
          !s.pending &&
          o.render && (
            <Notice
              title={'Проверка кадра ' + frameNumber(o, review.frame)}
              action={<Btn href={frameLink(o, review.frame, tab)}>Проверить кадр</Btn>}
            >
              Возразить можно до {clock(review.due)} по часам Simulator.
            </Notice>
          )
        )}
        {special && (
          <Notice
            tone={special.state === 'paid' ? 'green' : 'orange'}
            title="Повтор кадра 37"
            action={<Btn href={frameLink(o, special.number, tab)}>Показать попытки</Btn>}
          >
            Попыток {special.attempt} ·{' '}
            {special.state === 'paid'
              ? 'Оплата прошла один раз.'
              : special.state === 'refunded'
                ? 'Кадр не оплачен. Остаток резерва возвращён.'
                : 'Повторная попытка ещё не завершена.'}
          </Notice>
        )}
        {detail.frames.length ? (
          <Block>
            <Tabs items={tabs} value={tab} to={(tab) => route('job', o.id, { tab })} />
            <Details o={o} tab={tab} detail={detail} />
          </Block>
        ) : (
          <Empty
            title={o.state === 'approval' ? 'Запрос ожидает решения в Desktop' : 'Кадры не назначены'}
            action={<AppLink page={'approvals/' + o.id}>Открыть запросы</AppLink>}
          />
        )}
        <div className="rw-between">
          <AppLink app="simulator" page={'orders/' + o.id}>
            Заказ в Simulator
          </AppLink>
          <AppLink app="operator" page={'orders/' + o.id}>
            Заказ в Operator
          </AppLink>
          <Btn href={route('billing', o.id)}>Расходы и споры</Btn>
        </div>
      </div>
      {r.frame > 0 && <FrameDialog key={r.frame} o={o} tab={tab} seen={seen} detail={detail} />}
    </>
  )
}
