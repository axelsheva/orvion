import { useState } from 'react'
import { CoinsIcon, CpuIcon, LockKeyIcon, ShieldCheckIcon } from '@phosphor-icons/react'
import { useSim } from '../session.jsx'
import { Header, Card, Badge, LinkTo, Dialog } from '../Workspace.jsx'
import { Rows } from '../Details.jsx'
import { KPI } from './parts.jsx'
import { cash } from './model.js'
import { costRows, faults, guidance, models, nextStep, runById, runId, stage } from './inference.js'
import './storage-network.css'

function Series({ v }) {
  const { send, ready, state: s } = useSim()
  const [warn, show] = useState(false)
  const run = (drift) => {
    show(false)
    send({ type: 'edit', edit: { type: 'inferenceSeries', epoch: v.epoch, drift } })
  }
  const check = v.series
  const open = v.orders.some((o) => o.totals.held)
  const disabled = !ready || open || check?.closed || !!s.net.admission
  return (
    <Card
      title="Проверка профиля A · T15"
      cls="sn"
      extra={
        check ? (
          <Badge tone={check.closed ? 'red' : 'green'}>{check.closed ? 'Закрыт' : 'Допущен'}</Badge>
        ) : (
          <Badge>Нет серии</Badge>
        )
      }
    >
      <div className="sr-stack">
        <p>
          Два совместимых узла выполнят по 1 000 одинаковых запросов без кеша. Для допуска все пары ответов
          должны совпасть. Серия не включает ошибки в заказах.
        </p>
        {check && (
          <Rows
            items={[
              ['Запросы', check.requests],
              ['Расхождения', check.differences],
              ['Первое расхождение', check.first ? 'Запрос №' + check.first : '—'],
            ]}
          />
        )}
        {check?.closed ? (
          <p>
            В этом запуске новые заказы недоступны. Начните новый запуск Simulator, чтобы проверить профиль
            заново.
          </p>
        ) : (
          <>
            <div className="sr-actions">
              <button className="btn" disabled={disabled || !!check} onClick={() => run(false)}>
                Проверить 1 000 запросов
              </button>
              <button className="btn" disabled={disabled} onClick={() => show(true)}>
                Внести одно расхождение
              </button>
            </div>
            {open && <small>Сначала завершите открытые заказы инференса.</small>}
            {s.net.admission && <small>Выберите обычный запуск вне Admission Lab.</small>}
          </>
        )}
        <small>Серия бесплатна. Реальные GPU в опыте не участвуют.</small>
      </div>
      {warn && (
        <Dialog
          title="Закрыть профиль A?"
          close={() => show(false)}
          footer={
            <>
              <button className="btn" onClick={() => show(false)}>
                Назад
              </button>
              <button className="btn primary" disabled={disabled} onClick={() => run(true)}>
                Проверить с расхождением
              </button>
            </>
          }
        >
          <p>
            Один ответ изменится. Профиль закроется до нового запуска Simulator. Вы не сможете оформить ещё
            один заказ в текущем запуске.
          </p>
        </Dialog>
      )}
    </Card>
  )
}

function Controls({ v, o }) {
  const { send, ready } = useSim()
  const [timeout, show] = useState(false)
  const step = nextStep(o)
  const fire = (kind, fields = {}) => {
    show(false)
    send({
      type: 'edit',
      edit: { type: 'inferenceTime', order: o.id, epoch: v.epoch, event: { kind, ...fields } },
    })
  }
  const editable = !o.invalid && (o.phase === 'funded' || (o.phase === 'leased' && o.last.id === 1))
  return (
    <Card title="Сценарий для запроса №10" extra={<small>Высота {o.height}</small>} cls="sn">
      <div className="sr-stack">
        {editable ? (
          <label>
            Условие опыта
            <select
              value={o.fault}
              disabled={!ready}
              onChange={(e) => fire('configure', { fault: e.target.value })}
            >
              {Object.entries(faults).map(([k, label]) => (
                <option key={k} value={k}>
                  {label}
                </option>
              ))}
            </select>
          </label>
        ) : (
          <strong>
            {o.invalid ? 'Проба пропущена · Нечитаемые веса' : 'Первая попытка · ' + faults[o.fault]}
          </strong>
        )}
        <p>{guidance(o, v.times)}</p>
        <div className="sr-actions">
          {step && (
            <button className="btn primary" disabled={!ready} onClick={() => fire(step[0])}>
              {step[1]}
            </button>
          )}
          {o.phase === 'disputed' && (
            <button className="btn" disabled={!ready} onClick={() => show(true)}>
              До конца срока без решения
            </button>
          )}
          <LinkTo app="web" page={'inference/compare/' + o.id} primary={false}>
            Сверка в Web
          </LinkTo>
        </div>
        {editable && (
          <small>
            Условие действует только на первую попытку. Его можно изменить до сдачи ответа. Для ошибки входа
            выберите нечитаемые веса в Desktop.
          </small>
        )}
      </div>
      {timeout && (
        <Dialog
          title="Завершить срок спора?"
          close={() => show(false)}
          footer={
            <>
              <button className="btn" onClick={() => show(false)}>
                Назад
              </button>
              <button className="btn primary" disabled={!ready} onClick={() => fire('expire')}>
                Завершить без решения
              </button>
            </>
          }
        >
          <p>
            Ноды не вынесут решение по расхождению до срока. Исполнитель первой попытки и арбитры не получат
            оплату. Проверяющий сохранит свою выплату.
          </p>
        </Dialog>
      )}
    </Card>
  )
}

function Income({ v, o }) {
  const t = o.totals,
    a = o.last
  const message = () => {
    if (o.invalid) return 'Повтор проверяет журнал ошибки входа. Работа подлежит оплате без полезного ответа.'
    if (a?.phase === 'incompatible') return 'Проверка с другим профилем не оплачивается.'
    if (a?.phase === 'disputed') return 'Проверяющий уже получил оплату. Оплата работы ждёт решения по спору.'
    if (a?.decision === 'timeout')
      return 'Срок решения истёк. Исполнитель этой попытки и арбитры не получили оплату. Плата за проверку сохраняется.'
    if (a?.phase === 'rejected')
      return 'Плата за проверку сохраняется. Оплата работы по отклонённой попытке равна нулю.'
    return 'Проверяющий получает плату за допустимый вердикт. Исполнитель получает оплату после срока возражения.'
  }
  return (
    <Card title="Доходы по заказу" cls="sn" extra={<Badge tone={stage(o)[1]}>{stage(o)[0]}</Badge>}>
      <div className="sr-stack">
        <Rows
          items={[
            ['Atlas 11 · Работа', cash(o.mainIncome)],
            ['Vega 03 · Повторная попытка', cash(o.retryIncome)],
            [v.verifier + ' · Проверки', cash(t.checks)],
            ...v.arbiters.map((name) => [name + ' · Спор', cash(t.disputes / 3)]),
            ['Комиссии сети', cash(t.fees)],
          ]}
        />
        <p>{message()}</p>
      </div>
    </Card>
  )
}

export function InferenceNetwork() {
  const { role, state: s } = useSim()
  const v = s.inference
  const lab = role === 'simulator'
  const id = Number(location.hash.split('/')[2] || 0)
  const o = v && Number.isInteger(id) && runById(v.orders, id)
  return (
    <>
      <Header
        title={lab ? 'Инференс · Сценарии' : 'Инференс · Доходы нод'}
        subtitle={'Запуск №' + s.run + ' · Тестовые данные'}
      >
        {!!v?.orders.length && (
          <select
            aria-label="Заказ инференса"
            value={o?.id || ''}
            onChange={(e) => (location.hash = '#/inference/' + e.target.value)}
          >
            {!o && <option value="">Выберите заказ</option>}
            {[...v.orders].reverse().map((row) => (
              <option key={row.id} value={row.id}>
                {runId(row.id)} · {models[row.model].name}
              </option>
            ))}
          </select>
        )}
        <LinkTo app="web" page={o ? 'inference/progress/' + o.id : 'inference'} primary={!o}>
          Открыть Web
        </LinkTo>
      </Header>
      {!v ? (
        <Card title="Инференс недоступен">Откройте Simulator 0.5 со сборкой Web 0.5.</Card>
      ) : (
        <>
          {o ? (
            <>
              <KPI
                items={[
                  [
                    'Оплачено',
                    o.paid + ' / ' + v.count,
                    runId(o.id) + ' · ' + models[o.model].name,
                    CpuIcon,
                    'blue',
                  ],
                  [
                    'В резерве',
                    cash(o.totals.held, false),
                    'Заморожено ' + cash(o.frozen),
                    LockKeyIcon,
                    'orange',
                  ],
                  ['Исполнителям', cash(o.totals.work, false), 'Доход · ORV', CoinsIcon, 'green'],
                  [
                    'Проверяющему',
                    cash(o.totals.checks, false),
                    v.verifier + ' · ORV',
                    ShieldCheckIcon,
                    'purple',
                  ],
                ]}
              />
              {lab && <Controls v={v} o={o} key={s.run + '-' + o.id + '-' + v.epoch} />}
              <div className="nl-columns">
                <Income v={v} o={o} />
                <Card title="Баланс заказа" cls="sn">
                  <Rows items={costRows(o.totals)} />
                  <div className="sr-actions">
                    <LinkTo app="web" page={'inference/billing/' + o.id}>
                      Расчёт в Web
                    </LinkTo>
                    <LinkTo app={lab ? 'operator' : 'simulator'} page={'inference/' + o.id} primary={false}>
                      {lab ? 'Доходы в Operator' : 'Сценарий в Simulator'}
                    </LinkTo>
                  </div>
                </Card>
              </div>
            </>
          ) : (
            <Card title={v.orders.length ? 'Заказ не найден' : 'Заказов инференса пока нет'}>
              <p>Откройте «Запуски» в Web. Выберите модель и подтвердите резерв в Desktop.</p>
            </Card>
          )}
          {lab && <Series v={v} key={s.run + '-' + v.epoch} />}
        </>
      )}
    </>
  )
}
