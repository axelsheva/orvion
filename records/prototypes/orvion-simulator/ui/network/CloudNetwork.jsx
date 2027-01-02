import { useState } from 'react'
import { CloudIcon, CoinsIcon, CubeIcon, HardDrivesIcon, PowerIcon, PlayIcon } from '@phosphor-icons/react'
import { useSim } from '../session.jsx'
import { Badge, Card, Header, LinkTo } from '../Workspace.jsx'
import { Rows } from '../Details.jsx'
import { Bar, Jump, KPI, Confirm } from './parts.jsx'
import { cash, number } from './model.js'
import './cloud-network.css'

const host = (n) => (n ? 'H' + String(n).padStart(2, '0') : '—')
const stages = {
  waiting: 'В очереди',
  starting: 'Запуск',
  ready: 'Готова',
  lost: 'Нет сигнала',
  silent: 'Молчит',
  vacant: 'Идёт замена',
}
const areas = { north: 'Север', west: 'Запад', east: 'Восток' }
export const cloudAction = {
  deploy: 'Развёртывание',
  restore: 'Восстановление',
  topUp: 'Пополнение',
  stop: 'Остановка',
  refund: 'Возврат',
}

export function CloudTerms({ cloud: q, wallet, current }) {
  const { change, price } = q
  const spec = change.spec
  return (
    <>
      <Rows
        items={[
          ['Заказчик', wallet.name],
          ['Доступно в кошельке', cash(wallet.available)],
          ['Внести в резерв', cash(q.amount)],
          ['Возврат', cash(q.refund)],
          ['После операции в кошельке', cash(wallet.available - q.amount + q.refund)],
        ]}
      />
      {spec && (
        <>
          <Rows
            items={[
              [
                'API',
                spec.replicas +
                  ' × NestJS ' +
                  (spec.image === 1 ? '1.0' : '1.1') +
                  ' · ' +
                  cash(spec.apiRate) +
                  ' / ч',
              ],
              ['Ресурсы API', spec.cpu + ' mCPU · ' + spec.memory + ' МиБ'],
              ['PostgreSQL 16', spec.dbCpu + ' mCPU · ' + spec.dbMemory + ' МиБ'],
              ['Хранение', spec.disk + ' ГиБ × 3 · ' + cash(price.storage) + ' / ч'],
              ['Сеть', 'private · ' + spec.regions.map((r) => areas[r]).join(', ')],
              ['Вход', 'shop.orvion · ' + spec.port + (spec.browser ? ' · HTTPS' : ' · без HTTPS')],
              ['Проверка', spec.check ? 'API → БД' : 'Отключена'],
              ['Запас запуска', spec.startExtra],
            ]}
          />
          <Rows
            items={[
              ['За час', cash(price.hourly)],
              ['Минимум', cash(price.minimum)],
              ['Резерв на хранение', cash(price.tail)],
              ['Прогноз за 720 ч с хранением', cash(price.forecast)],
              ['Предел периода', cash(spec.cap)],
              ['Свободно в приложении', cash(q.freeAfter)],
            ]}
          />
          <p>
            Средства получат ноды хостинга и хранения. Класс Economy. Отказ единственной базы остановит
            магазин.
          </p>
          {price.forecast > Math.min(spec.cap, (current?.held || 0) + q.amount) && (
            <p role="alert">Резерв или предел периода меньше прогноза.</p>
          )}
        </>
      )}
      {current && !spec && (
        <Rows
          items={[
            ['В резерве сейчас', cash(current.held)],
            ['Предел периода', cash(current.spec.cap)],
            ['Час Cloud', current.hour],
          ]}
        />
      )}
      {change.kind === 'stop' && (
        <p role="alert">Аренды завершатся. Выгрузите данные до часа {q.until}. Потом модель удалит том.</p>
      )}
      {change.kind === 'restore' && (
        <p role="alert">
          Снимок №{change.snapshot} · точка {q.point}. Будет потеряно записей — {q.loss}. У тома сменится
          поколение.
        </p>
      )}
      {change.kind === 'topUp' && (
        <p>Средства перейдут из кошелька в резерв shop. Предел периода останется прежним.</p>
      )}
      {change.kind === 'refund' && <p>Остаток после удаления тома вернётся в Studio 01.</p>}
      {q.amount > wallet.available && <p role="alert">Недостаточно средств в кошельке. Отклоните запрос.</p>}
      <small className="sr-muted">Локальная модель · Без комиссий и переводов в сети.</small>
    </>
  )
}

export function CloudHistory({ c, compact = false }) {
  return (
    <Card
      title="Cloud · shop"
      cls="cn"
      extra={<Badge tone={c.deleteAt ? 'orange' : 'blue'}>Ревизия {c.revision}</Badge>}
    >
      <div className="sr-stack">
        <Rows
          items={[
            ['Внесено', cash(c.funded)],
            ['В резерве', cash(c.held)],
            ['Из них на хранение', cash(c.tail)],
            ['Выплачено за хостинг', cash(c.hostingPaid)],
            ['За копии тома', cash(c.copiesPaid)],
            ['Возвращено', cash(c.refunded)],
          ]}
        />
        {!compact && (
          <>
            <h3>Операции Cloud</h3>
            <div className="cn-money">
              {c.log
                .filter((e) => ['wallet', 'budget', 'shop'].includes(e.source))
                .slice(0, 12)
                .map((e, i) => (
                  <div key={i}>
                    <small>{e.hour} ч</small>
                    <span>{e.label}</span>
                    <b>{e.amount ? cash(e.amount) : '—'}</b>
                  </div>
                ))}
            </div>
            <LinkTo primary={false} app="web" page="cloud">
              Управление резервом в Web
            </LinkTo>
          </>
        )}
      </div>
    </Card>
  )
}

function Rental({ c, simulate, pulse, ready }) {
  return (
    <Card title="Хостинг · контейнеры" cls="cn" extra={<Badge tone="blue">Слотов · {c.slots.length}</Badge>}>
      {!c.slots.length ? (
        <p>Активных аренд нет.</p>
      ) : (
        <div className="cn-slots">
          {c.slots.map((s) => (
            <div className="cn-line" key={s.slot}>
              <span>
                <b>{s.slot ? 'api-' + s.slot : 'db-1'}</b>
                <small>{s.slot ? 'NestJS' : 'PostgreSQL'}</small>
              </span>
              <span>
                <b>{host(s.host)}</b>
                <small>{s.lease ? 'Аренда №' + s.lease : 'Без аренды'}</small>
              </span>
              <span>
                {s.cpu} mCPU<small>{s.ram} МиБ</small>
              </span>
              <span>
                <Badge tone={s.stage === 'ready' ? 'green' : s.stage === 'starting' ? 'blue' : 'orange'}>
                  {stages[s.stage]}
                </Badge>
                <small>{cash(s.rate)} / ч</small>
              </span>
              {simulate ? (
                <button
                  className="btn"
                  disabled={!ready || s.stage !== 'ready'}
                  onClick={() => pulse({ kind: 'disconnect', host: s.host })}
                >
                  <PowerIcon size={16} />
                  Отключить {s.slot ? 'api-' + s.slot : 'db-1'}
                </button>
              ) : (
                <span>
                  <b>{cash(c.earnings[s.host] || 0)}</b>
                  <small>Доход ноды</small>
                </span>
              )}
            </div>
          ))}
        </div>
      )}
    </Card>
  )
}

function TestControls({ c }) {
  const { send, ready } = useSim()
  const [hours, set] = useState('1')
  const pulse = (event) => send({ type: 'edit', edit: { type: 'cloudTime', event } })
  const needs = c.slots.some((s) => s.stage !== 'ready')
  const jump = Number(hours)
  const canRun = ready && !needs && !c.deleted
  return (
    <>
      <Card title="Логические часы Cloud" cls="cn" extra={<Badge tone="blue">Час {c.hour}</Badge>}>
        <div className="sr-stack">
          <p className="sr-muted">
            Один шаг меняет этап размещения. Часы оплачивают завершённые интервалы. Секунды рендера идут
            отдельно.
          </p>
          <div className="sr-actions">
            <button
              className="btn primary"
              disabled={!ready || !needs}
              onClick={() => pulse({ kind: 'step' })}
            >
              <PlayIcon size={15} />
              Следующий этап
            </button>
            <label>
              Часы{' '}
              <input type="number" min="1" max="1000" value={hours} onChange={(e) => set(e.target.value)} />
            </label>
            <button
              className="btn"
              disabled={!canRun || !Number.isInteger(jump) || jump < 1 || jump > 1000}
              onClick={() => pulse({ kind: 'tick', hours: jump })}
            >
              Продвинуть часы
            </button>
            {[24, 72].map((n) => (
              <button
                key={n}
                className="btn"
                disabled={!canRun}
                onClick={() => pulse({ kind: 'tick', hours: n })}
              >
                +{n} ч
              </button>
            ))}
          </div>
        </div>
      </Card>
      <Rental {...{ c, simulate: true, ready, pulse }} />
      <div className="nl-halves">
        <Card cls="cn" title="Замена и защита записи">
          <div className="sr-stack">
            <Rows
              items={[
                ['База', c.db ? 'Готова' : 'Недоступна'],
                ['Поколение', c.generation || '—'],
                ['Простой БД', c.downtime + ' с'],
                ['Потеряно записей', c.loss],
                ['Отклонено старых записей', c.denied],
              ]}
            />
            <div className="sr-actions">
              {c.offline.map((id) => (
                <button
                  className="btn"
                  key={id}
                  disabled={!ready}
                  onClick={() => pulse({ kind: 'reconnect', host: id })}
                >
                  Вернуть {host(id)}
                </button>
              ))}
              <button
                className="btn"
                disabled={!ready || !c.previous || c.previous[1] >= c.generation || c.deleted}
                onClick={() => pulse({ kind: 'oldWriter' })}
              >
                Запись старого писателя
              </button>
            </div>
            <p className="sr-muted">
              После отказа пройдите четыре этапа. В окне k + 4 нода замолчит. В k + 7 освободится слот. Затем
              другая нода получит аренду и пройдёт проверку.
            </p>
          </div>
        </Card>
        <Card cls="cn" title="HTTPS-шлюзы">
          <div className="sr-stack">
            <Rows
              items={[
                ['Выбранный шлюз', c.browser ? c.gateway + 1 : 'Отключён'],
                ['Вход через браузер', c.browserUp ? 'Доступен' : 'Нет ответа'],
                [
                  'Проверка API → БД',
                  !c.check
                    ? 'Отключена'
                    : c.available == null
                      ? 'Нет данных'
                      : c.available
                        ? 'Успешно'
                        : 'Нет ответа',
                ],
              ]}
            />
            <div className="sr-actions">
              {c.failed.map((bad, i) => (
                <button
                  key={i}
                  className="btn"
                  disabled={!ready || !c.browser || c.deleted}
                  onClick={() => pulse({ kind: 'gateway', gateway: i, online: bad })}
                >
                  {bad ? 'Вернуть' : 'Отключить'} шлюз {i + 1}
                </button>
              ))}
            </div>
            <Jump to="web/cloud/data">Выбрать другой шлюз в Web</Jump>
          </div>
        </Card>
      </div>
    </>
  )
}

function Resources({ c }) {
  return (
    <>
      <Rental c={c} />
      <div className="nl-halves">
        <Card
          title="Хранение · том data"
          extra={
            <Badge tone={c.deleted ? 'orange' : 'green'}>
              {c.deleted ? 'Удалён' : c.deleteAt ? 'Выдача' : '3 копии'}
            </Badge>
          }
          cls="cn"
        >
          {[1, 2, 3].map((n) => (
            <div className="cn-storage" key={n}>
              <span>
                <strong>S0{n}</strong>
                <small>{c.deleted ? 'Удалено' : c.disk + ' ГиБ'}</small>
              </span>
              <span>
                {cash(c.copyRate)} / ч<small>Ставка за копию</small>
              </span>
              <span>
                <b>{cash(c.copiesPaid / 3)}</b>
                <small>Доход</small>
              </span>
            </div>
          ))}
          <p className="sr-muted">
            {c.deleted
              ? 'Хранение завершено'
              : c.deleteAt
                ? 'Оплачено до часа ' + c.deleteAt
                : 'Поколение писателя · ' + c.generation}
          </p>
        </Card>
        <Card title="Загрузка приложения" cls="cn">
          <div className="sr-stack">
            {[
              ['CPU', 'cpu', 'blue'],
              ['Память', 'ram', 'purple'],
              ['Диск', 'disk', 'green'],
            ].map(([name, key, color]) => (
              <div key={key}>
                <div className="cn-level">
                  <span>{name}</span>
                  <strong>{c.load[key]}%</strong>
                </div>
                <Bar value={c.load[key]} tone={color} />
              </div>
            ))}
            <p className="sr-muted">
              Тестовые замеры на момент последнего шага. Выплаты за час поступают после его завершения.
            </p>
          </div>
        </Card>
      </div>
      <Card title="Доход нод хостинга за весь запуск" cls="cn">
        {Object.keys(c.earnings).length ? (
          <Rows items={Object.entries(c.earnings).map(([id, value]) => [host(id), cash(value)])} />
        ) : (
          <p>Пока нет оплаченных часов.</p>
        )}
      </Card>
    </>
  )
}

export function CloudNetwork() {
  const { role, state: s } = useSim()
  const [fresh, setFresh] = useState(false)
  const c = s.cloud
  const simulate = role === 'simulator'
  return (
    <>
      <Header
        title={simulate ? 'Cloud · сценарий shop' : 'Cloud · аренда ресурсов'}
        subtitle={'Запуск №' + s.run + ' · Тестовые ноды хостинга и хранения'}
      >
        {simulate && c && (
          <button className="btn" onClick={() => setFresh(true)}>
            Новый опыт shop
          </button>
        )}
        <LinkTo app="web" page={c ? 'cloud/services' : 'cloud'}>
          Открыть Web
        </LinkTo>
      </Header>
      {fresh && (
        <Confirm
          close={() => setFresh(false)}
          title="Начать новый опыт shop?"
          label="Создать запуск"
          action={{ type: 'run', plan: s.net.plan, play: false }}
        >
          <p>
            Все приложения перейдут в новый запуск с исходным балансом. В Web выберите тариф API до расчёта
            первого плана.
          </p>
          <p>
            Запуск №{s.run} останется в истории. Если в истории уже 15 запусков, Simulator удалит самый
            старый.
          </p>
        </Confirm>
      )}
      {!c ? (
        <Card title="Приложение ещё не размещено">
          <p>
            Подключите Desktop в Web. Рассчитайте план shop и подтвердите резерв. Здесь появятся общие данные.
          </p>
        </Card>
      ) : (
        <>
          <KPI
            items={[
              ['Ревизия', '№' + c.revision, 'Час ' + c.hour, CloudIcon, 'blue'],
              [
                'Готовность',
                c.ready + ' / ' + c.desired,
                c.deleted
                  ? 'Том удалён'
                  : c.deleteAt
                    ? 'Остановка'
                    : !c.check
                      ? 'Нет проверки'
                      : c.available == null
                        ? 'Нет данных'
                        : c.available
                          ? 'API отвечает'
                          : 'Нет ответа',
                CubeIcon,
                'purple',
              ],
              ['Хостинг', cash(c.hostingPaid, false), 'Доход · ORV', CoinsIcon, 'green'],
              ['Хранение', cash(c.copiesPaid, false), 'Доход · ORV', HardDrivesIcon, 'orange'],
            ]}
          />
          {c.deleteAt && (
            <div className="sr-next">
              {c.deleted
                ? 'Том удалён в час ' + c.deleteAt
                : 'Окно выдачи до часа ' + c.deleteAt + ' · осталось ' + (c.deleteAt - c.hour) + ' ч'}
            </div>
          )}
          {simulate ? <TestControls c={c} /> : <Resources c={c} />}
        </>
      )}
    </>
  )
}
