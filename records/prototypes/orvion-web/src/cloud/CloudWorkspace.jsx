import { useEffect, useMemo, useState } from 'react'
import {
  ArrowRightIcon,
  CloudIcon,
  CloudArrowUpIcon,
  DesktopIcon,
  HardDrivesIcon,
  SquaresFourIcon,
  WalletIcon,
  FlaskIcon,
  DatabaseIcon,
  CubeIcon,
  CoinsIcon,
  ArrowClockwiseIcon,
  CaretRightIcon,
  PulseIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Notice, Pairs, useSession } from '../ui.jsx'
import { AppLink, Block, Head, Stats } from '../render/parts.jsx'
import { route, cloudPages } from '../render/domain.js'
import { orv, example, manifest } from './shop.js'
import { Deployment, Plan, PendingPlan } from './Deployment.jsx'
import { Services, Data } from './Operations.jsx'
import { Diagram, Funds, Advance, Deadline, Health, Replay, serviceState } from './parts.jsx'
import './cloud.css'

const links = [SquaresFourIcon, CloudArrowUpIcon, WalletIcon, PulseIcon, HardDrivesIcon]
export function CloudLinks() {
  const { s, r, close } = useSession()
  if (!r.cloud)
    return (
      <div className="nav-group cw-nav">
        <h2>Cloud</h2>
        <a className="nav-item" href={route('cloud')} onClick={close}>
          <CloudIcon size={20} />
          <span>Приложения</span>
          {s?.data?.cloud ? <b>1</b> : <CaretRightIcon size={15} />}
        </a>
      </div>
    )
  return (
    <div className="nav-group cw-nav">
      <h2>Cloud</h2>
      {Object.entries(cloudPages).map(([key, title], i) => {
        const Icon = links[i]
        return (
          <a
            key={key}
            className="nav-item"
            aria-current={key === r.page ? 'page' : undefined}
            onClick={close}
            href={route(key)}
          >
            <Icon size={20} weight={key === r.page ? 'duotone' : 'regular'} />
            <span>{key === 'services' ? 'Мониторинг' : title}</span>
          </a>
        )
      })}
    </div>
  )
}

function Start({ linked }) {
  const { s, pair, r } = useSession()
  const lab = s.public.admission
  return (
    <>
      <Head
        title={cloudPages[r.page]}
        caption={linked ? 'Cloud · Studio 01 · Тестовые данные' : 'Cloud · Открытый пример · Тестовые данные'}
      >
        {!linked ? (
          <Btn icon={DesktopIcon} kind="primary" onClick={pair}>
            Подключить Desktop
          </Btn>
        ) : lab ? (
          <AppLink app="simulator" page="scenarios">
            Выбрать сценарий
          </AppLink>
        ) : (
          <Btn icon={CloudArrowUpIcon} kind="primary" href={route('deploy')}>
            Развернуть из YAML
          </Btn>
        )}
      </Head>
      {lab && (
        <Notice tone="orange">
          Сейчас открыт Admission Lab. Выберите обычный запуск в Simulator для примера shop.
        </Notice>
      )}
      <div className="cw-intro">
        <div className="cw-description">
          <span className="cw-label">
            <CloudIcon size={18} weight="duotone" />
            Первое приложение
          </span>
          <h2>{linked ? 'Приложений ещё нет' : 'Магазин на Orvion'}</h2>
          <p>
            Разверните <strong>shop</strong> из готового YAML. Сравните расходы, проверьте API и верните базу
            после отказа ноды.
          </p>
          <div className="cw-facts">
            <span>3 реплики API</span>
            <span>PostgreSQL</span>
            <span>20 ГиБ</span>
          </div>
        </div>
        <Diagram />
      </div>
      <div className="cw-steps">
        {[
          [
            CloudArrowUpIcon,
            'Подготовьте YAML',
            'Выберите образы, регионы и ресурсы. Значения секретов останутся за пределами модели.',
          ],
          [
            WalletIcon,
            'Проверьте резерв',
            'Расчёт бесплатный. Сумму и предел расходов вы подтвердите в кошельке Desktop.',
          ],
          [
            FlaskIcon,
            'Отключите ноду',
            'Смоделируйте отказ в Simulator. Сверьте сохранённые записи и время простоя.',
          ],
        ].map(([I, title, body], i) => (
          <div key={title}>
            <div className="cw-step-icon">
              <I size={21} weight="duotone" />
              <small>0{i + 1}</small>
            </div>
            <h3>{title}</h3>
            <p>{body}</p>
          </div>
        ))}
      </div>
      {!linked && (
        <Notice title="Связь с кошельком" action={<AppLink />}>
          Получите одноразовый код в Desktop. После подключения откроются ваши приложения.
        </Notice>
      )}
    </>
  )
}

function Applications({ c, propose }) {
  const count = c.spec.replicas
  const api = c.ready - Number(c.db)
  return (
    <>
      <Head title="Приложения" caption={'Cloud · Studio 01 · Час ' + c.hour + ' · Тестовые данные'}>
        {!c.deleted && (
          <Btn kind="primary" icon={CloudArrowUpIcon} href={route('deploy')}>
            Изменить YAML
          </Btn>
        )}
      </Head>
      <Deadline c={c} />
      <Stats
        items={[
          ['Приложений', 1, 'shop · Economy', CloudIcon, 'blue'],
          [
            'Готовые реплики',
            c.ready + ' / ' + c.desired,
            'API ' + api + ' / ' + count + ' · БД ' + Number(c.db) + ' / 1',
            CubeIcon,
            'purple',
          ],
          [
            'Расходы',
            <span>
              {orv(c.spent)} <small>ORV</small>
            </span>,
            'За всё время',
            CoinsIcon,
            'green',
          ],
          [
            'Свободно',
            <span>
              {orv(c.free)} <small>ORV</small>
            </span>,
            c.deleteAt ? 'Аренды завершены' : 'Хватит на ' + c.runway + ' ч',
            WalletIcon,
            'orange',
          ],
        ]}
      />
      <div className="rw-split">
        <Block title="Мои приложения" cls="rw-flush" extra={<Badge value={serviceState(c)} />}>
          <a className="cw-app-row" href={route('services')}>
            <span className="cw-glyph">
              <CloudIcon size={24} weight="duotone" />
            </span>
            <span>
              <strong>shop</strong>
              <small>Ревизия {c.revision} принята</small>
            </span>
            <span>
              <strong>shop.orvion</strong>
              <small>API · PostgreSQL</small>
            </span>
            <CaretRightIcon size={18} />
          </a>
          <Diagram c={c} />
          <div className="cw-strip">
            <Health c={c} />
            <a className="rw-link" href={route('services')}>
              Сервисы и мониторинг <ArrowRightIcon size={16} />
            </a>
          </div>
        </Block>
        <Funds c={c} propose={propose} />
      </div>
      <Advance c={c} />
      <div className="rw-split">
        <Block title="Ревизии" extra={<span className="rw-muted">{c.revision} всего</span>}>
          <div className="cw-history">
            {c.revisions
              .slice(-4)
              .reverse()
              .map((rev) => (
                <div className="cw-revision" key={rev.number}>
                  <span className="cw-glyph">
                    <ArrowClockwiseIcon size={18} />
                  </span>
                  <span>
                    <strong>Ревизия {rev.number}</strong>
                    <small>
                      {rev.stopped ? 'Остановка' : rev.spec.replicas + ' API · ' + rev.spec.disk + ' ГиБ'} ·
                      час {rev.hour}
                    </small>
                  </span>
                  <Replay number={rev.number} />
                </div>
              ))}
          </div>
        </Block>
        <Block title="Данные и доступ" extra={<DatabaseIcon size={19} />}>
          <Pairs
            items={[
              ['Том data', c.deleted ? 'Удалён' : c.spec.disk + ' ГиБ · 3 копии'],
              ['Сеть', 'private'],
              ['HTTPS', !c.browser ? 'Выключен' : c.browserUp ? 'Доступен' : 'Нет ответа'],
            ]}
          />
          <a href={route('data')} className="rw-link">
            Том, снимки и шлюзы <ArrowRightIcon size={16} />
          </a>
        </Block>
      </div>
    </>
  )
}

export function CloudWorkspace() {
  const { r, s, panel, replaceRoute } = useSession()
  const c = s.data?.cloud
  const [draft, setDraft] = useState(null)
  const pending = s.pending?.edit.approval?.change.kind === 'deploy' ? s.pending : null
  const [submitted, sent] = useState(null)
  // A reload or an interrupted response can leave only the server's pending request.
  // A local editor update creates a new object, distinct from the submitted draft.
  useEffect(() => {
    if (pending) sent((prior) => (prior?.ticket === pending.ticket ? prior : { ticket: pending.ticket }))
  }, [pending?.ticket])
  const accepted =
    submitted &&
    (c?.ticket === submitted.ticket ||
      (s.receipt?.ticket === submitted.ticket && s.receipt.status === 'accepted'))
  useEffect(() => {
    if (!accepted) return
    setDraft((now) => (now === submitted.draft ? null : now))
    sent(null)
    if (r.page === 'plan') replaceRoute(route('services'))
  }, [accepted])
  const doc = pending?.edit.approval.change.spec || c?.spec || example
  const serialized = JSON.stringify(doc)
  const text = useMemo(() => manifest(JSON.parse(serialized)), [serialized])
  // Terms come from the accepted revision even when another tab submitted
  // the request or a lost reply kept this tab from seeing its ticket.
  const revision = c?.revision || 0
  const current = draft
    ? {
        ...draft,
        rate: c?.spec.apiRate ?? draft.rate,
        reserve: draft.revision === revision ? draft.reserve : '0',
      }
    : { text, rate: doc.apiRate, reserve: c ? '0' : '120', revision }
  const prepare = (spec, page = 'deploy', note = '') => {
    setDraft({
      text: manifest(spec),
      rate: spec.apiRate,
      reserve: c ? '0' : '120',
      revision: c?.revision || 0,
      note,
    })
    location.hash = route(page)
  }
  const propose = async (quote) => {
    const response = await panel.send({ type: 'cloudPropose', change: quote.change, epoch: quote.epoch })
    if (response?.pending?.edit.approval) {
      if (quote.change.kind === 'deploy') sent({ ticket: response.pending.ticket, draft })
      window.requestAnimationFrame(() => window.scrollTo(0, 0))
    }
    return !!response?.pending
  }
  const props = { c, prepare, draft: current, edit: setDraft, propose }
  if (!s.linked || s.public.admission || (!c && !['deploy', 'plan'].includes(r.page)))
    return (
      <div className="cw">
        <Start linked={s.linked} />
      </div>
    )
  const Page = {
    cloud: Applications,
    deploy: Deployment,
    plan: pending ? PendingPlan : Plan,
    services: Services,
    data: Data,
  }[r.page]
  return (
    <div className="cw">
      {pending && r.page === 'deploy' && (
        <Notice>Это отдельный черновик. Ваши правки не изменят запрос в Desktop.</Notice>
      )}
      <Page {...props} />
    </div>
  )
}
