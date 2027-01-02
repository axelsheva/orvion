import { useState } from 'react'
import { useSim } from '../session.jsx'
import { Header, Card, Badge, LinkTo, Dialog } from '../Workspace.jsx'
import { Rows } from '../Details.jsx'
import { CoinsIcon, HardDrivesIcon, LockKeyIcon, TimerIcon } from '@phosphor-icons/react'
import { KPI } from './parts.jsx'
import { cash } from './model.js'
import {
  attemptState,
  availability,
  condition,
  deadline,
  earned,
  ended,
  evidence,
  finalInterval,
  fullLabel,
  orderById,
  reading,
  stage,
  storageId,
} from './storage.js'
import './storage-network.css'

function Controls({ o }) {
  const { send, ready } = useSim()
  const [closing, confirmEnd] = useState(false)
  const fire = (kind, fields = {}) =>
    send({ type: 'edit', edit: { type: 'storageTime', order: o.id, event: { kind, ...fields } } })
  const first = o.replicas[0]
  const second = o.replicas[1]
  const active = o.phase === 'active'
  const checked = o.phase === 'checked'
  const blocked = !ready || reading(o)
  const intact = !second.corrupt && !second.missing.length
  if (ended(o))
    return <div className="sr-next">Выдача закрыта. Для другого опыта создайте новый заказ в Web.</div>
  return (
    <Card title="Ход опыта" extra={<Badge tone={stage(o)[1]}>{stage(o)[0]}</Badge>} cls="sn">
      <div className="sr-stack">
        <p>
          {reading(o)
            ? 'Откройте восстановление в Web и дождитесь конца передачи.'
            : active
              ? first.removed
                ? 'Первая реплика удалена. Прежние выплаты сохранились. Для проверки восстановления выберите вторую реплику в Web.'
                : 'До осмотра можно удалить первую реплику. Оплата за прошлые интервалы сохранится.'
              : checked
                ? 'Число закреплено. Проверьте результат перед приёмкой. После последней приёмки выдача закончится.'
                : 'Срок выдачи закончится после сбора ответов. Средства пока заблокированы.'}
        </p>
        <div className="sr-actions">
          {active && (
            <button className="btn primary" disabled={blocked} onClick={() => fire('inspect')}>
              Осмотреть 30 частей
            </button>
          )}
          {checked && (
            <button
              className="btn primary"
              disabled={blocked}
              onClick={() => (finalInterval(o) ? confirmEnd(true) : fire('accept'))}
            >
              Принять интервал {o.interval}
            </button>
          )}
          {checked && finalInterval(o) && (
            <button className="btn" disabled={blocked} onClick={() => fire('dispute')}>
              Открыть спор
            </button>
          )}
          {o.phase === 'disputed' && (
            <button className="btn primary" disabled={blocked} onClick={() => confirmEnd(true)}>
              Собрать ответы
            </button>
          )}
          <LinkTo primary={false} app="web" page={'storage/recovery/' + o.id}>
            Восстановление в Web
          </LinkTo>
        </div>
        {closing && (
          <Dialog
            title="Завершить выдачу?"
            close={() => confirmEnd(false)}
            footer={
              <>
                <button className="btn" onClick={() => confirmEnd(false)}>
                  Назад
                </button>
                <button
                  className="btn primary"
                  disabled={blocked}
                  onClick={() => {
                    confirmEnd(false)
                    fire(checked ? 'accept' : 'collect')
                  }}
                >
                  Завершить выдачу
                </button>
              </>
            }
          >
            <p>
              {storageId(o.id)} · {checked ? 'Последняя приёмка' : 'Сбор ответов'} завершит расчёт. После
              этого получить файл из сети нельзя.
            </p>
            <p>Если в Desktop ещё нет копии, сначала запросите файл в Web.</p>
            <LinkTo primary={false} app="web" page={'storage/recovery/' + o.id}>
              Восстановление в Web
            </LinkTo>
          </Dialog>
        )}
        <div className="sn-faults">
          <div>
            <strong>Потеря и порча файла</strong>
            <p className="sr-muted">
              Удалите первую реплику. Получите файл со второй в Web. Затем измените один байт второй реплики и
              запросите файл повторно.
            </p>
            <div className="sr-actions">
              <button
                className="btn"
                disabled={blocked || !active || first.removed}
                onClick={() => fire('remove')}
              >
                Удалить реплику 1
              </button>
              <button
                className="btn"
                disabled={blocked || !intact || o.phase === 'disputed'}
                onClick={() => fire('corrupt')}
              >
                Испортить 1 байт
              </button>
            </div>
          </div>
          <div>
            <strong>Потеря 26 частей из 256</strong>
            <p className="sr-muted">
              Выберите, попадёт ли потеря второй реплики в выборку. Это два отдельных опыта. После осмотра
              сверьте реплику целиком.
            </p>
            <div className="sr-actions">
              <button className="btn" disabled={blocked || !active || !intact} onClick={() => fire('hit')}>
                Потеря в выборке
              </button>
              <button className="btn" disabled={blocked || !active || !intact} onClick={() => fire('miss')}>
                Потеря вне выборки
              </button>
            </div>
          </div>
        </div>
      </div>
    </Card>
  )
}

export function StorageNetwork() {
  const { role, state: s, ready, send } = useSim()
  const v = s.storage
  const simulate = role === 'simulator'
  const id = Number(location.hash.split('/')[2] || 0)
  const o = v && orderById(v.orders, id)
  const check = o?.inspection
  return (
    <>
      <Header
        title={simulate ? 'Хранение · опыт с репликами' : 'Хранение · заказы нод'}
        subtitle={'Запуск №' + s.run + ' · Тестовые данные'}
      >
        {!!v?.orders.length && (
          <select
            value={o?.id || ''}
            aria-label="Заказ хранения"
            onChange={(e) => {
              location.hash = '#/storage/' + e.target.value
            }}
          >
            {!o && <option value="">Выберите заказ</option>}
            {v.orders
              .slice()
              .reverse()
              .map((item) => (
                <option key={item.id} value={item.id}>
                  {storageId(item.id)} · {stage(item)[0]}
                </option>
              ))}
          </select>
        )}
        <LinkTo primary={!o} app="web" page={o ? 'storage/replicas/' + o.id : 'storage'}>
          Открыть Web
        </LinkTo>
      </Header>
      {!o ? (
        <Card title={v?.orders.length ? 'Заказ не найден' : 'Заказов хранения пока нет'}>
          <p>Откройте «Файлы» в Web. Подключите Desktop, выберите тестовый файл и подтвердите резерв.</p>
        </Card>
      ) : (
        <>
          <KPI
            items={[
              [
                'Интервал',
                o.interval + ' / ' + o.intervals,
                'Хранение · ' + storageId(o.id),
                TimerIcon,
                'blue',
              ],
              ['Реплики', availability(o) + ' / 2', 'По 256 МиБ', HardDrivesIcon, 'purple'],
              ['В резерве', cash(o.held, false), 'Остаток · ORV', LockKeyIcon, 'orange'],
              ['Хранителям', cash(earned(o), false), 'Доход · ORV', CoinsIcon, 'green'],
            ]}
          />
          {simulate && <Controls key={[s.run, o.id, v.epoch].join('-')} o={o} />}
          <div className="nl-columns">
            {o.replicas.map((r, i) => (
              <Card
                key={i}
                cls="sn"
                title={r.operator + ' · Реплика ' + (i + 1)}
                extra={<Badge tone={condition(o, i)[1]}>{condition(o, i)[0]}</Badge>}
              >
                <div className="sr-stack">
                  <Rows
                    items={[
                      ['Объём', r.removed ? '0 МиБ' : 256 - r.missing.length + ' из 256 МиБ'],
                      ['Осмотр', evidence(o, i)],
                      ['Полная сверка', fullLabel(r)],
                      ['За интервал', cash(v.rate)],
                      [
                        'Последний расчёт',
                        o.lastPayment
                          ? cash(o.lastPayment.paid[i]) + ' · интервал ' + o.lastPayment.interval
                          : 'Ещё нет',
                      ],
                      ['Доход по заказу', cash(o.earnings[i])],
                    ]}
                  />
                  {simulate && !ended(o) && (
                    <div className="sr-actions">
                      <button
                        className="btn"
                        disabled={!ready || reading(o) || r.removed}
                        onClick={() =>
                          send({
                            type: 'edit',
                            edit: {
                              type: 'storageTime',
                              order: o.id,
                              event: { kind: 'full', replica: i + 1 },
                            },
                          })
                        }
                      >
                        Сверить реплику {i + 1}
                      </button>
                    </div>
                  )}
                </div>
              </Card>
            ))}
          </div>
          <Card cls="sn" title="Срок и расчёт" extra={<Badge tone={stage(o)[1]}>{stage(o)[0]}</Badge>}>
            <Rows
              items={[
                ['Срок выдачи', deadline(o)],
                ['Резерв при размещении', cash(o.funded)],
                ['Возврат', cash(o.returned)],
                ...(check
                  ? [
                      [
                        'Первое число · интервал ' + check.interval,
                        check.number + ' · высота ' + check.height,
                      ],
                    ]
                  : []),
                ...(simulate && o.attempt
                  ? [
                      [
                        'Передача ' + o.attempt.number,
                        attemptState[o.attempt.outcome][0] + ' · ' + o.attempt.parts + ' МиБ',
                      ],
                    ]
                  : []),
              ]}
            />
            <p className="sr-muted">
              Два оператора могут хранить реплики на одном диске. Проверки и комиссии не входят в ставку.
            </p>
          </Card>
        </>
      )}
    </>
  )
}
