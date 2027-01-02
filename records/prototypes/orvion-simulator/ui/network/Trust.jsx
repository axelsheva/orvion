import { displayFrame, frameNumber } from './render/terms.js'
import { useEffect, useState } from 'react'
import {
  ArrowRightIcon,
  CaretRightIcon,
  CheckCircleIcon,
  ClockIcon,
  GavelIcon,
  GraduationCapIcon,
  MedalIcon,
  ProhibitIcon,
  ScalesIcon,
  ShieldCheckIcon,
  UserPlusIcon,
  WarningCircleIcon,
} from '@phosphor-icons/react'
import { useSim } from '../session.jsx'
import { Header, Card, Badge } from '../Workspace.jsx'
import { Rows } from '../Details.jsx'
import { Bar, Confirm, Empty, Find, Glyph, Jump, KPI, Listing, Pager, useResource } from './parts.jsx'
import { cash, clock, number, jobId, nodeName, pct } from './model.js'
import { auctionLink, fraction, levelOf, reviewOf, routeId } from './trading.js'

const levels = ['Наблюдение', 'Базовый', 'Опытный', 'Проверенный']
const colors = ['orange', 'teal', 'blue', 'purple']
const appealStatus = {
  none: 'Нет заявки',
  pending: 'На рассмотрении',
  accepted: 'Принята',
  denied: 'Отклонена',
}
function Access({ node: n }) {
  const h = n.history
  return (
    <Badge tone={h.restricted ? 'red' : h.ok < 10 ? 'orange' : 'green'}>
      {h.restricted ? 'Ограничен' : h.ok < 10 ? 'До 1 ORV' : 'Открыт'}
    </Badge>
  )
}
function TrustCard({ node: n, open }) {
  const { role, state: s } = useSim()
  const [pending, ask] = useState(null)
  const h = n.history,
    level = levelOf(h)
  const next = [10, 100, 1000].find((x) => x > h.ok)
  const settings = s.net.plan.market
  const canEdit = role === 'simulator' || role === 'operator'
  return (
    <Card title="Карточка исполнителя" extra={<Access node={n} />} cls="mx-detail-card">
      <button className="nl-entity mx-title" onClick={() => open('node', n.id)}>
        <Glyph icon={MedalIcon} tone={colors[level]} size={22} />
        <span>
          <b>{n.name}</b>
          <small>
            {n.gpu} · {n.vram} ГБ
          </small>
        </span>
        <CaretRightIcon size={16} />
      </button>
      <div className="nl-pair">
        <b>
          {levels[level]} · {level}
        </b>
        <small>Проверка {reviewOf(h)}%</small>
      </div>
      <div className="mx-levels" aria-label={'Уровень ' + level}>
        {levels.map((v, i) => (
          <i key={v} className={'nl-' + (i <= level ? colors[level] : 'grey')} />
        ))}
      </div>
      <small>
        {h.restricted
          ? 'Новые задания недоступны.'
          : h.invalid
            ? 'При подтверждённых ошибках проверяем каждый кадр.'
            : h.failures * 20 > h.ok + h.failures
              ? 'Более 5 % срывов. Уровень снижен на одну ступень.'
              : next
                ? 'До следующего уровня осталось кадров · ' + number(next - h.ok)
                : 'Нода достигла высшего уровня.'}
      </small>
      <Rows
        items={[
          ['Оплачено за всю историю', number(h.ok)],
          ['Срывы за всю историю', number(h.failures)],
          ['Истекло аренд в запуске', number(n.lost)],
          ['Единогласные отказы', h.invalid + ' / 3'],
          ['Доход в запуске', cash(n.earned)],
          ...(h.appeal !== 'none' ? [['Апелляция', appealStatus[h.appeal]]] : []),
        ]}
      />
      {h.ok < 10 && (
        <p className="nl-hint">
          Новичок получает один кадр за раз. Лимит цены кадра в заказе не должен превышать 1 ORV.
        </p>
      )}
      {!settings && <small>Для заказов 0.2 без правил рынка действует исходная доля проверок.</small>}
      <div className="sr-actions">
        <a className="nl-jump" href={'#/checks/node/' + n.id}>
          Проверки ноды <ArrowRightIcon />
        </a>
        {canEdit && h.restricted && h.appeal === 'none' && (
          <button className="btn" onClick={() => ask(['Подать апелляцию', { type: 'appeal', node: n.id }])}>
            Подать апелляцию
          </button>
        )}
        {role === 'simulator' &&
          h.appeal === 'pending' &&
          [true, false].map((accept) => (
            <button
              className={'btn ' + (accept ? 'primary' : '')}
              key={String(accept)}
              onClick={() =>
                ask([
                  accept ? 'Снять ограничение' : 'Отклонить апелляцию',
                  { type: 'resolveAppeal', node: n.id, accept },
                ])
              }
            >
              {accept ? 'Снять ограничение' : 'Отклонить апелляцию'}
            </button>
          ))}
        {role === 'operator' && h.appeal === 'pending' && (
          <Jump to={'simulator/reputation/' + n.id}>Решение в Simulator</Jump>
        )}
      </div>
      {pending && (
        <Confirm
          close={() => ask(null)}
          title={pending[0] + '?'}
          label={pending[0]}
          action={{ type: 'edit', edit: pending[1] }}
        >
          <p>
            {n.name} ·{' '}
            {pending[1].type === 'appeal'
              ? 'Участники симуляции увидят запрос на пересмотр.'
              : pending[1].accept
                ? 'Нода вернётся к отбору. Счётчик отказов уменьшится на один.'
                : 'Нода останется под ограничением.'}
          </p>
          <p>Уже проведённые выплаты сохранятся.</p>
        </Confirm>
      )}
    </Card>
  )
}

export function Reputation({ open }) {
  const { state: s } = useSim()
  const pool = s.net.nodes.filter((n) => n.kind === 'compute')
  const [id, choose] = useState(routeId(2))
  const [query, search] = useState('')
  const [filter, select] = useState('all')
  const restricted = pool.filter((n) => n.history.restricted)
  const pending = restricted.filter((n) => n.history.appeal === 'pending')
  const novices = pool.filter((n) => n.history.ok < 10)
  const rows = { all: pool, new: novices, restricted, appeals: pending }[filter].filter((n) =>
    (n.name + ' ' + n.gpu).toLowerCase().includes(query.toLowerCase().trim()),
  )
  const selected =
    rows.find((n) => n.id === id) ||
    rows.find((n) => n.history.appeal === 'pending') ||
    rows.find((n) => n.history.restricted) ||
    rows[0]
  return (
    <>
      <Header title="Репутация нод" subtitle="История класса Blender · Доступ к заказам и частота проверок">
        <a className="btn" href="#/market">
          Ставки нод
        </a>
        <a className="btn primary" href="#/checks">
          <ShieldCheckIcon size={17} />
          Проверки
        </a>
      </Header>
      <KPI
        items={[
          ['С историей', number(pool.length - novices.length), 'От 10 оплаченных кадров', MedalIcon, 'blue'],
          ['Новички', novices.length, 'Проверка каждого кадра', UserPlusIcon, 'teal'],
          ['Ограничения', restricted.length, 'После трёх отказов', ProhibitIcon, 'red'],
          ['Апелляции', pending.length, 'Ожидают решения', ScalesIcon, 'orange'],
        ]}
      />
      <div className="nl-columns mx-duo">
        <Card
          title="Исполнители"
          extra={
            <small>
              {number(rows.length)} из {number(pool.length)}
            </small>
          }
          cls="nl-data"
        >
          <div className="nl-tools">
            <Find value={query} set={search} placeholder="Нода или GPU" />
            <select value={filter} aria-label="Группа исполнителей" onChange={(e) => select(e.target.value)}>
              <option value="all">Все ноды</option>
              <option value="new">Новички</option>
              <option value="restricted">Ограничения</option>
              <option value="appeals">Апелляции</option>
            </select>
          </div>
          <Listing
            items={rows}
            key={filter + query}
            limit={7}
            initial={Math.max(0, Math.floor(rows.indexOf(selected) / 7))}
          >
            {(items) => (
              <>
                <div className="nl-grid-row nl-labels mx-rep">
                  <span>Нода</span>
                  <span>Успех</span>
                  <span>Проверка</span>
                  <span>Доступ</span>
                  <span />
                </div>
                {items.map((n) => {
                  const h = n.history,
                    grade = levelOf(h)
                  return (
                    <button
                      className="nl-grid-row mx-rep"
                      key={n.id}
                      aria-pressed={selected?.id === n.id}
                      onClick={() => {
                        choose(n.id)
                        history.replaceState(null, '', '#/reputation/' + n.id)
                        if (innerWidth < 1071)
                          requestAnimationFrame(() =>
                            document.querySelector('.mx-detail-card')?.scrollIntoView({ block: 'start' }),
                          )
                      }}
                    >
                      <span className="nl-entity">
                        <Glyph icon={h.ok < 10 ? GraduationCapIcon : MedalIcon} tone={colors[grade]} />
                        <span>
                          <b>{n.name}</b>
                          <small>Уровень {grade}</small>
                        </span>
                      </span>
                      <span>
                        {fraction(h.ok, h.ok + h.failures)}
                        <small>Оплаты · {number(h.ok)}</small>
                      </span>
                      <span>
                        {reviewOf(h)}%<Bar value={reviewOf(h)} tone={colors[grade]} />
                      </span>
                      <span>
                        {h.appeal === 'pending' ? (
                          <Badge tone="orange">Апелляция</Badge>
                        ) : (
                          <Access node={n} />
                        )}
                      </span>
                      <CaretRightIcon />
                    </button>
                  )
                })}
              </>
            )}
          </Listing>
        </Card>
        {selected ? (
          <TrustCard key={selected.id} node={selected} open={open} />
        ) : (
          <Card title="Доступ">
            <Empty>Нет исполнителей с такими условиями.</Empty>
          </Card>
        )}
      </div>
      <Card title="Как меняется доля проверок" extra={<small>Минимум по уровню</small>}>
        <div className="mx-scale">
          {levels.map((title, i) => (
            <div key={title}>
              <span className={'nl-dot nl-' + colors[i]}>
                Уровень {i} · {title}
              </span>
              <b>{['0–9', '10–99', '100–999', 'От 1 000'][i]} оплат</b>
              <small>Проверка {[100, 50, 20, 10][i]}%</small>
            </div>
          ))}
        </div>
        <p className="mx-note">
          Если заказчик выбрал большую долю, действует его условие. Потеря связи влияет на долю срывов.
          Ограничение требует трёх единогласных решений о неверном результате.
        </p>
      </Card>
    </>
  )
}

const decisions = {
  accept: 'Принять кадр',
  reject: 'Отклонить кадр',
  timeout: 'Имитировать тайм-аут',
  challenge: 'Открыть спор',
}
function Verdict({ c }) {
  const [text, tone] = c.ruling
    ? { accept: ['Принят', 'green'], reject: ['Отклонён', 'red'], timeout: ['Нет решения', 'grey'] }[c.ruling]
    : c.disputed
      ? ['Спор', 'orange']
      : ['Проверка', 'blue']
  return <Badge tone={tone}>{text}</Badge>
}

// A schematic view of the mock comparison, without a render or external files.
function ComparisonTiles({ c }) {
  return (
    <div className="mx-tiles">
      {['Сдача', 'Повтор'].map((label, index) => (
        <div key={label}>
          <div aria-hidden="true">
            {Array.from({ length: 60 }, (_, i) => {
              const x = i % 10,
                y = Math.floor(i / 10)
              const mismatch = c.mismatch && !index && [23, 24, 33].includes(i)
              const height = 2 + Math.sin(x * 0.77 + c.frame * 0.07) * 0.85
              const shade = y >= height ? 0.46 + 0.08 * y : 0.13 + 0.03 * y
              return (
                <i
                  key={i}
                  style={{
                    background: mismatch ? 'var(--orange)' : 'var(--blue)',
                    opacity: mismatch ? 1 : shade,
                  }}
                />
              )
            })}
          </div>
          <small>{label}</small>
        </div>
      ))}
    </div>
  )
}

function CaseCard({ item: c, open, pin }) {
  const { state: s, role } = useSim()
  const [decision, choose] = useState(null)
  const order = s.net.orders[c.job - 1]
  const live = c.resolved == null
  const editable = live && order.terms
  const edit =
    decision === 'challenge' ? { type: 'challenge', id: c.id } : { type: 'rule', id: c.id, ruling: decision }
  const note = {
    challenge: 'Симулятор сохранит резерв до решения спора. Срок решения составит 12 секунд на часах сети.',
    accept: 'Исполнитель получит ставку. Из резерва также уйдут плата за решение и комиссия.',
    reject:
      'Три участника отклонят кадр. Исполнитель не получит выплату. Симулятор попробует выдать кадр другой ноде, если остались срок и средства.',
    timeout:
      'Модель завершит спор без решения и платы за спор. Счётчик единогласных отказов не изменится. Возможна повторная выдача.',
  }
  return (
    <Card cls="mx-detail-card mx-case" title={'Проверка №' + c.id} extra={<Verdict c={c} />}>
      <div className="mx-compare">
        <ComparisonTiles c={c} />
        <div>
          <b>{c.mismatch ? 'Есть расхождение' : 'Данные совпали'}</b>
          <small>Схема сравнения · мок</small>
          <button className="nl-jump" onClick={() => open('order', c.job, c.frame)}>
            {jobId(c.job)} · Кадр {displayFrame(s.net, c)}
            <ArrowRightIcon />
          </button>
        </div>
      </div>
      <Rows
        items={[
          [
            'Исполнитель',
            <button className="nl-jump" onClick={() => open('node', c.node)}>
              {nodeName(s.net, c.node)}
            </button>,
          ],
          ['Проверяющий', 'R' + c.reviewer],
          ['Доля проверок', c.samplePct + '%'],
          ['Начало', clock(c.time)],
          [live ? 'Срок решения' : 'Решение', clock(c.resolved ?? c.due)],
          ['Ставка', cash(c.rate)],
          ['Проверка', cash(c.costs.checks)],
          ...(c.disputed
            ? [['Решение спора', live ? 'До ' + cash(order.terms?.panel || 0) : cash(c.costs.panels)]]
            : []),
          ['Комиссия', cash(c.costs.fees)],
        ]}
      />
      {c.disputed && (
        <div className="mx-panel">
          <b>{c.challenged ? 'Возражение заказчика' : 'Независимое решение'}</b>
          {c.panel.map((n) => (
            <div className="nl-pair" key={n}>
              <span>R{n}</span>
              <small>
                {live
                  ? 'Ждём ответ'
                  : c.ruling === 'reject'
                    ? 'Неверно'
                    : c.ruling === 'accept'
                      ? 'Верно'
                      : 'Нет ответа'}
              </small>
            </div>
          ))}
        </div>
      )}
      <div className="sr-actions">
        {editable && !c.disputed && role !== 'operator' && (
          <button
            className="btn"
            onClick={() => {
              pin(c.id)
              choose('challenge')
            }}
          >
            Открыть спор
          </button>
        )}
        {editable &&
          c.disputed &&
          role === 'simulator' &&
          ['accept', 'reject', 'timeout'].map((key) => (
            <button
              key={key}
              className={'btn ' + (key === 'accept' ? 'primary' : key === 'reject' ? 'red-text' : '')}
              onClick={() => {
                pin(c.id)
                choose(key)
              }}
            >
              {decisions[key]}
            </button>
          ))}
        {editable && c.disputed && role !== 'simulator' && (
          <Jump to={'simulator/checks/case/' + c.id}>Решить в Simulator</Jump>
        )}
        <a className="nl-jump" href={auctionLink(c.job, c.frame, c.attempt)}>
          Аукцион · попытка {c.attempt}
          <ArrowRightIcon />
        </a>
        {c.ruling && c.ruling !== 'accept' && (
          <a className="nl-jump" href={auctionLink(c.job, c.frame)}>
            Итог кадра <ArrowRightIcon />
          </a>
        )}
      </div>
      {live && (
        <small>
          {order.terms
            ? 'На отметке срока модель применит результат сравнения.'
            : 'В запуске 0.2 решение принимает модель.'}
        </small>
      )}
      {decision && live && (
        <Confirm
          close={() => choose(null)}
          title={decisions[decision] + '?'}
          label={decisions[decision]}
          danger={decision === 'reject'}
          action={{ type: 'edit', edit }}
        >
          <p>
            {jobId(c.job)} · Кадр {displayFrame(s.net, c)} · {nodeName(s.net, c.node)}
          </p>
          <p>{note[decision]}</p>
        </Confirm>
      )}
    </Card>
  )
}

const casesPerPage = 10

export function Checks({ open }) {
  const { state: s } = useSim()
  const stats = s.net.stats
  const kind = location.hash.split('/')[2]
  const id = routeId(3),
    frame = routeId(4)
  const scope =
    id && ['node', 'case', 'job'].includes(kind)
      ? kind + '-' + id + (kind === 'job' && frame ? '-' + frame : '')
      : null
  const [filter, select] = useState(scope || 'all')
  const [page, setPage] = useState(0)
  const [choice, pick] = useState(null)
  const [data, , message] = useResource(
    'cases/' + s.run + '/' + filter + '/' + page,
    s.playing ? Math.floor(s.net.time / 3) : s.revision,
  )
  // A ruling can empty the current page. Keep the pinned case visible after the list moves.
  const lastPage = data ? Math.max(0, Math.ceil(data.total / casesPerPage) - 1) : page
  useEffect(() => {
    if (page > lastPage) setPage(lastPage)
  }, [page, lastPage])
  const [other] = useResource(
    choice && !data?.rows.some((c) => c.id === choice) ? 'cases/' + s.run + '/case-' + choice + '/0' : null,
    s.revision,
  )
  const current = choice
    ? data?.rows.find((c) => c.id === choice) || other?.rows[0]
    : data?.rows.find((c) => !c.ruling && c.disputed) || data?.rows[0]
  const change = (f) => {
    select(f)
    pick(null)
    setPage(0)
  }
  const scopedLabel =
    kind === 'node'
      ? nodeName(s.net, id)
      : kind === 'job'
        ? jobId(id) + (frame ? ' · ' + frameNumber(s.net.orders[id - 1], frame) : '')
        : 'Проверка №' + id
  return (
    <>
      <Header title="Проверки и споры" subtitle="Проверяющий и три участника спора · Условные результаты">
        <a className="btn" href="#/reputation">
          <MedalIcon />
          Репутация
        </a>
        <button className="btn primary" onClick={() => change('active')}>
          <GavelIcon size={17} />
          Открытые споры
        </button>
      </Header>
      <KPI
        items={[
          [
            'Проверки',
            number(stats.checked),
            fraction(stats.checked, stats.submitted) + ' сдач',
            ShieldCheckIcon,
            'teal',
          ],
          ['Споры', number(stats.disputes), 'За весь запуск', ScalesIcon, 'purple'],
          ['Ждут решения', data ? data.pending : '—', 'Открытые споры', ClockIcon, 'orange'],
          ['Отклонено', number(stats.invalid), 'Без выплаты ноде', WarningCircleIcon, 'red'],
        ]}
      />
      <div className="nl-columns mx-duo">
        <Card
          title={'Проверки' + (data ? ' · ' + number(data.total) : '')}
          cls="nl-data"
          extra={
            <div className="nl-tools">
              <select aria-label="Статус проверки" value={filter} onChange={(e) => change(e.target.value)}>
                {!!scope && <option value={scope}>{scopedLabel}</option>}
                <option value="all">Все проверки</option>
                <option value="active">Открытые споры</option>
                <option value="disputes">Все споры</option>
                <option value="pending">Без решения</option>
                <option value="resolved">Завершены</option>
              </select>
            </div>
          }
        >
          {message ||
            (!data || page > lastPage ? (
              <Empty>Загружаем проверки…</Empty>
            ) : !data.rows.length ? (
              <Empty>
                {scope && filter === scope
                  ? 'Для выбранной записи ещё нет проверок.'
                  : 'Нет проверок с такими условиями.'}
                {filter !== 'all' && (
                  <button className="nl-jump" onClick={() => change('all')}>
                    Показать все
                  </button>
                )}
              </Empty>
            ) : (
              <>
                <div className="nl-grid-row nl-labels mx-check">
                  <span>Заказ и кадр</span>
                  <span>Нода</span>
                  <span>Время</span>
                  <span>Статус</span>
                  <span />
                </div>
                {data.rows.map((c) => (
                  <button
                    className="nl-grid-row mx-check"
                    key={c.id}
                    aria-pressed={c.id === current?.id}
                    onClick={() => {
                      pick(c.id)
                      if (innerWidth < 1071)
                        requestAnimationFrame(() =>
                          document.querySelector('.mx-detail-card')?.scrollIntoView({ block: 'start' }),
                        )
                    }}
                  >
                    <span className="nl-entity">
                      <Glyph
                        icon={c.disputed ? GavelIcon : c.ruling ? CheckCircleIcon : ShieldCheckIcon}
                        tone={c.disputed ? 'orange' : c.ruling ? 'teal' : 'blue'}
                      />
                      <span>
                        <b>
                          {jobId(c.job)} · {displayFrame(s.net, c)}
                        </b>
                        <small>Попытка {c.attempt}</small>
                      </span>
                    </span>
                    <span>{nodeName(s.net, c.node)}</span>
                    <time>{clock(c.time)}</time>
                    <span>
                      <Verdict c={c} />
                    </span>
                    <CaretRightIcon size={15} />
                  </button>
                ))}
              </>
            ))}
          {data && page <= lastPage && (
            <Pager
              count={data.total}
              limit={casesPerPage}
              page={page}
              set={(n) => {
                setPage(n)
                pick(null)
              }}
            />
          )}
        </Card>
        {current ? (
          <CaseCard key={current.id} item={current} open={open} pin={pick} />
        ) : (
          <Card title="Сравнение">
            <Empty>Выберите проверку, чтобы увидеть результат и расходы.</Empty>
          </Card>
        )}
      </div>
    </>
  )
}
