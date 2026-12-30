import { useState } from 'react'
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  LockKeyIcon,
  SlidersHorizontalIcon,
  CaretRightIcon,
} from '@phosphor-icons/react'
import {
  roles,
  integer,
  orv,
  nodeLink,
  clock,
  work,
  usage,
  usageName,
  due,
  periods,
  available,
  canRunSmall,
} from './model.js'
import {
  Button,
  Empty,
  Panel,
  PageTitle,
  Pairs,
  Bar,
  Badge,
  State,
  Stat,
  Notice,
  EventList,
  TabBar,
  useUI,
  roleIcons,
} from './ui.jsx'
import { Machine } from './Machine.jsx'
import { Action } from './Actions.jsx'
import { AddButton } from './Dashboard.jsx'
const taskStates = {
  submitted: ['Сдано', 'blue'],
  accepted: ['Принято', 'orange'],
  paid: ['Оплачено', 'green'],
}
const workTitles = { compute: 'Задания', storage: 'Копии', hosting: 'Реплики', validator: 'Комитет' }
function Compute({ node: n }) {
  const { state } = useUI()
  const hasResults = n.results.some((t) => t.stage === 'submitted')
  const eligible = available(n.limits, state.minute)
  const enough = canRunSmall(n.limits)
  const running = n.mode === 'active' || n.mode === 'idle'
  const finished = n.results.filter((t) => t.stage === 'paid').length
  return (
    <>
      {n.mode === 'drain' && (
        <Notice title="Узел завершает работу" level="warn">
          Новые заявки остановлены. Текущие задания продолжаются.{' '}
          {n.offer && n.offerUntil > state.minute
            ? 'До ' + clock(n.offerUntil) + ' UTC возможны новые назначения.'
            : ''}
        </Notice>
      )}
      {n.mode === 'idle' && (
        <Notice
          title={enough ? 'Нет спроса в ваших классах' : 'Задания не подходят по лимитам'}
          level={enough ? 'info' : 'warn'}
        >
          {enough
            ? 'Клиент проверил все части рынка. Исполнитель ждёт подходящее задание.'
            : 'Для примера нужны 2 ядра, 4 ГиБ памяти и 6 ГиБ диска.'}
        </Notice>
      )}
      {n.mode === 'paused' && (
        <Notice title={n.schedule ? 'Пауза по расписанию' : 'Исполнитель на паузе'}>
          {n.schedule
            ? 'Следующее начало работы в ' + n.limits.start + ' UTC.'
            : 'Новых заявок и действующих аренд нет. Сданные работы продолжают проверять.'}
        </Notice>
      )}
      <div className="stats strip">
        <Stat name="Сдано" value={n.results.length} />
        <Stat name="Файл доступен" value={n.results.length} />
        <Stat name="Принято" value={n.results.filter((t) => t.stage !== 'submitted').length} />
        <Stat name="Оплачено" value={finished} />
      </div>
      <Panel title="Текущие задания" extra={<span className="count">{n.tasks.length}</span>}>
        {n.tasks.map((t) => (
          <div className="work-item" key={t.id + t.frame}>
            <div className="item-head">
              <div>
                <b>
                  {t.title} · кадр {t.frame}
                </b>
                <small>
                  {t.id} · Blender {(t.gpu ?? true) ? 'GPU' : 'CPU'}
                </small>
              </div>
              <b>{t.progress} %</b>
            </div>
            <Bar label={'Кадр ' + t.frame} value={t.progress} />
            <div className="subrow">
              <small>Аренда до {clock(t.deadline)} UTC</small>
              <small>{orv(t.price)} ORV за кадр</small>
            </div>
          </div>
        ))}
        {!n.tasks.length && (
          <p className="hint row-gap">
            {n.mode === 'off'
              ? 'Исполнитель выключен. Связь с сетью сохранена.'
              : 'Нет активных заданий.'}
          </p>
        )}
        <div className="actions row-gap">
          {n.tasks.length > 0 && <Action node={n} op="submit" kind="primary" />}
          {n.mode === 'idle' && (
            <Action node={n} op="job" kind="primary" disabled={!enough || !eligible} />
          )}
          {running && <Action node={n} op="pause" />}
          {['paused', 'off'].includes(n.mode) && (
            <Action node={n} op="resume" disabled={!eligible} kind="primary" />
          )}
          {n.mode !== 'off' && <Action node={n} op="stop" kind="danger-link" />}
        </div>
        {!eligible && (
          <p className="hint row-gap">Вне рабочего окна. Измените расписание в разделе «Ресурсы».</p>
        )}
      </Panel>
      {n.results.length > 0 && (
        <Panel title="Результаты" extra={<small>Ждёт оплаты {orv(due(n))} ORV</small>}>
          <div className="records">
            {n.results.map((t, i) => (
              <div key={i}>
                <div>
                  <b>Кадр {t.frame}</b>
                  <small>
                    {t.id} · {t.title}
                  </small>
                </div>
                <Badge hue={taskStates[t.stage][1]}>{taskStates[t.stage][0]}</Badge>
                <strong>{orv(t.price)} ORV</strong>
              </div>
            ))}
          </div>
          {(hasResults || due(n) > 0) && (
            <div className="actions row-gap">
              {hasResults && <Action node={n} op="verify" />}
              {due(n) > 0 && <Action node={n} op="pay" />}
            </div>
          )}
          <p className="hint row-gap">
            Строки показывают этапы одних и тех же кадров. После приёмки ещё идёт срок возражения.
          </p>
        </Panel>
      )}
      {n.failures > 0 && (
        <Notice level="warn" title={'Срывов в этом сеансе — ' + n.failures}>
          Узел освободил задания без оплаты.
        </Notice>
      )}
    </>
  )
}
function Storage({ node: n }) {
  const percent = usage(n)
  return (
    <>
      {n.copies.some((c) => c.stale) && (
        <Notice level="warn" title="Нужна проверка копий">
          Связь восстановлена. Запросите проверку, чтобы обновить состояние каждой копии.
        </Notice>
      )}
      {percent >= 90 && (
        <Notice level="warn" title="Диск почти заполнен">
          Проверьте лимит и свободное место на диске.
        </Notice>
      )}
      <Panel title="Место на диске" extra={<b>{percent} %</b>}>
        <div className="disk">
          <Bar label="Занято на диске" value={percent} color={percent >= 90 ? 'orange' : 'teal'} />
        </div>
        <div className="stats">
          <Stat name="Занято" value={integer(n.used)} unit="ГиБ" />
          <Stat name="Свободно" value={integer(n.limits.disk - n.used)} unit="ГиБ" />
          <Stat name="Лимит" value={integer(n.limits.disk)} unit="ГиБ" />
        </div>
      </Panel>
      <Panel title="Копии файлов" extra={<span className="count">{n.copies.length}</span>}>
        {n.copies.map((c) => (
          <div className="work-item" key={c.id}>
            <div className="item-head">
              <div>
                <b>
                  {c.id} · {integer(c.size)} ГиБ
                </b>
                <small>До конца интервала · {clock(c.due)} UTC</small>
              </div>
              <Badge hue={c.stale ? 'orange' : 'green'}>{c.stale ? 'Нет проверки' : c.result}</Badge>
            </div>
            <div className="subrow">
              <small>
                {c.method} · {clock(c.checked)} UTC
              </small>
              <Action node={n} op="storageCheck" kind="text" meta={c} label="Полное чтение" />
            </div>
          </div>
        ))}
        {n.copies.length ? (
          <div className="actions row-gap">
            <Action node={n} op="storageCheck" kind="primary" />
          </div>
        ) : (
          <>
            <p className="hint row-gap">
              {n.limits.disk < 32
                ? 'Для копии нужно 32 ГиБ. Увеличьте лимит диска.'
                : n.accept
                  ? 'Действующих договоров нет.'
                  : 'Новые предложения отключены.'}
            </p>
            <div className="actions row-gap">
              <Action node={n} op="contract" kind="primary" disabled={n.limits.disk < 32 || !n.accept} />
            </div>
          </>
        )}
        <p className="hint row-gap">
          Осмотр проверяет 30 частей. Полное чтение сверяет корень всей копии. Содержимое зашифровано
          заказчиком.
        </p>
      </Panel>
    </>
  )
}
function Hosting({ node: n }) {
  const ready = n.slots.filter((s) => s.up).length
  const missed = n.slots.reduce((v, s) => v + s.missed, 0)
  return (
    <>
      {ready < n.slots.length && (
        <Notice level="error" title="Нет сигнала готовности">
          Клиент перезапускает процесс. Повторите проверку реплик. За окно без сигнала нет оплаты.
        </Notice>
      )}
      <div className="stats strip">
        <Stat name="Готовы" value={ready + ' / ' + n.slots.length} />
        <Stat name="Загрузка CPU" value={n.load} unit="%" />
        <Stat name="Трафик" value={n.traffic} unit="ГиБ" />
      </div>
      <Panel title="Реплики сервисов" extra={<span className="count">{n.slots.length}</span>}>
        {n.slots.map((s) => (
          <div key={s.name} className="work-item">
            <div className="item-head">
              <div>
                <b>{s.name}</b>
                <small>Последняя проверка · {clock(s.checked)} UTC</small>
              </div>
              <Badge hue={s.up ? 'green' : 'red'}>{s.up ? 'Готова' : 'Нет сигнала'}</Badge>
            </div>
            <div className="subrow">
              <small>Загрузка CPU · {s.up ? s.load + ' %' : 'нет данных'}</small>
              <small>{s.up ? 'Ответ за ' + s.delay + ' мс' : 'Перезапуск'}</small>
            </div>
          </div>
        ))}
        {n.slots.length ? (
          <div className="actions row-gap">
            <Action node={n} op="health" kind="primary" />
            {ready === n.slots.length && <Action node={n} op="outage" />}
          </div>
        ) : (
          <>
            <p className="hint row-gap">
              {n.accept ? 'Площадка ждёт назначения.' : 'Новые предложения отключены.'}
            </p>
            <div className="actions row-gap">
              <Action node={n} op="host" kind="primary" disabled={!n.accept} />
            </div>
          </>
        )}
        <p className="hint row-gap">
          Проверка показывает доступность процессов на этой площадке. Приложение зависит также от других
          сервисов и базы данных.
        </p>
      </Panel>
      {n.slots.length > 0 && (
        <Panel title="Окна аренды" extra={<small>Демо · C1</small>}>
          <div className="records">
            {n.slots.map((s) => {
              const current = s.signals.length
                ? s.signals.slice(-(((s.signals.length - 1) % 30) + 1))
                : []
              return (
                <div key={s.name}>
                  <div>
                    <b>{s.name}</b>
                    <small>
                      {current.length
                        ? 'Сигналов в текущем интервале — ' +
                          current.filter(Boolean).length +
                          ' из ' +
                          current.length
                        : 'Первое окно ещё не закончилось'}
                    </small>
                  </div>
                  <Badge hue={s.missed ? 'orange' : 'green'}>
                    {s.missed ? 'Пропуски · ' + s.missed : 'Без пропусков'}
                  </Badge>
                </div>
              )
            })}
          </div>
          <p className="hint row-gap">
            В интервале 30 окон.{' '}
            {missed
              ? 'Окон без оплаты за сеанс — ' +
                missed +
                '. После восстановления пропуски остаются в истории.'
              : 'Клиент ждёт сигнал готовности в каждом окне. За пропуски нет оплаты.'}
          </p>
        </Panel>
      )}
    </>
  )
}
function Validator({ node: n }) {
  const { open } = useUI()
  const running = n.height === 9000 && n.journal && n.assigned
  return (
    <>
      <Notice
        level={running ? 'ok' : n.assigned ? 'warn' : 'info'}
        title={
          running
            ? 'Валидатор голосует'
            : n.assigned
              ? 'Голосование приостановлено'
              : 'Узел пока не назначен'
        }
      >
        {n.height < 9000
          ? 'Сначала нужно догнать реестр. Затем клиент проверит журнал голосов.'
          : !n.journal
            ? 'Клиент догнал реестр. Осталась сверка журнала голосов.'
            : !n.assigned
              ? 'В демо можно показать назначение из тестового состава.'
              : 'Журнал сверён. Ключ голоса работает только на одном устройстве.'}
      </Notice>
      <Panel title="Синхронизация" extra={<b>{(n.height / 90).toFixed(1).replace('.', ',')} %</b>}>
        <div className="disk">
          <Bar
            label="Проверено высот"
            value={n.height / 90}
            color={n.height < 9000 ? 'orange' : 'green'}
          />
        </div>
        <div className="subrow">
          <small>Высота {integer(n.height)} из 9 000</small>
          <small>6 пиров</small>
        </div>
        <Pairs
          items={[
            ['Журнал голосов', n.journal ? 'Сверён' : 'Нужно сверить'],
            ['Голосование', running ? 'Включено' : 'Отключено'],
          ]}
        />
        {!running && (
          <Action
            node={n}
            op={n.height < 9000 ? 'sync' : !n.journal ? 'journal' : 'assign'}
            kind="primary"
          />
        )}
      </Panel>
      <Panel
        title={n.assigned ? 'Комитет 3 · Эпоха 41' : 'Назначение'}
        extra={<Badge hue="purple">TEST</Badge>}
      >
        {n.assigned ? (
          <>
            <div className="stats compact">
              <Stat name="Подписано высот" value={n.votes} unit="%" />
              <Stat name="Порог в демо" value="90" unit="%" />
              <Stat name="Вес" value="5" />
            </div>
            <div className="signatures" aria-label={n.votes + ' % высот подписано'}>
              {Array.from({ length: 100 }, (_, i) => (
                <i key={i} className={n.votes < 100 && [28, 54, 84].includes(i) ? 'miss' : ''} />
              ))}
            </div>
            <p className="hint">
              {n.votes} из 100 высот с начала эпохи. Пропущено — {100 - n.votes}.
            </p>
          </>
        ) : (
          <p className="hint row-gap">До назначения нет голоса и награды за участие в комитете.</p>
        )}
        <Pairs
          items={[
            ['Условный залог', integer(n.pledge) + ' ORV'],
            ['Режим назначения', 'Preferred'],
            ['Ключ голоса', 'Только на устройстве'],
          ]}
        />
        <Button icon={LockKeyIcon} onClick={() => open('stake', n)}>
          Условия залога
        </Button>
      </Panel>
    </>
  )
}
function Resources({ node: n }) {
  const { open } = useUI()
  const l = n.limits
  const adjustable = n.role === 'storage' || n.role === 'compute'
  const time = l.window === 'always' ? 'Круглосуточно' : l.start + '–' + l.end + ' UTC'
  return (
    <Panel
      title="Лимиты ресурсов"
      extra={
        adjustable && (
          <Button icon={SlidersHorizontalIcon} kind="small" onClick={() => open('limits', n)}>
            Изменить
          </Button>
        )
      }
    >
      <Pairs
        items={[
          ['Устройство', n.device],
          ['CPU', l.cpu + ' из 16 ядер'],
          ['Память', l.ram + ' из 64 ГиБ'],
          ['Диск', integer(l.disk) + ' из 4 096 ГиБ'],
          ['GPU', l.gpu ? 'Карта целиком' : 'Не используется'],
          ['Трафик за 30 дней', n.traffic + ' из ' + integer(l.traffic) + ' ГиБ'],
          ['Расписание', time],
          ['Среда', 'Linux · x86-64'],
        ]}
      />
      <p className="hint">
        {adjustable
          ? 'Пределы проверяет клиент перед началом работы.'
          : 'В этой роли параметры оборудования доступны только для просмотра.'}
      </p>
    </Panel>
  )
}
const screens = { compute: Compute, storage: Storage, hosting: Hosting, validator: Validator }
function Details({ node: n, roleMode = false }) {
  const { state, route, open, cash, hours } = useUI()
  const [page, setPage] = useState('work')
  const tab = roleMode ? page : route.tab
  const Current = screens[n.role]
  const related = state.entries.filter((e) => e.node === n.id)
  if (n.offline)
    return (
      <div className="offline-box">
        <Notice level="error" title={'Нет связи с ' + n.name}>
          Последний ответ от узла получен в {clock(n.since)} UTC. Данные о текущей работе и нагрузке
          недоступны.
        </Notice>
        <Panel title="Последние сведения">
          <Pairs
            items={[
              ['Роль', roles[n.role].name],
              ['Оборудование', n.device],
              ['На момент обрыва', work({ ...n, offline: false })],
              ['Подтверждённые начисления', orv(cash.byNode[n.id]) + ' ORV'],
            ]}
          />
          <Action node={n} op="restore" kind="primary" />
        </Panel>
        <Panel title="Журнал">
          <EventList items={related.slice(0, 5)} showNode={false} />
        </Panel>
      </div>
    )
  return (
    <>
      <TabBar
        options={[
          ['work', workTitles[n.role]],
          ['resources', 'Ресурсы'],
          ['events', 'События', related.length],
        ]}
        current={tab}
        onChange={(v) => (roleMode ? setPage(v) : (location.hash = nodeLink(n, v === 'work' ? '' : v)))}
      />
      <div className="details">
        <div className="column-stack">
          {tab === 'resources' ? (
            <Resources node={n} />
          ) : tab === 'events' ? (
            <Panel title="Журнал узла" extra={<small>30 декабря · UTC</small>}>
              <EventList items={related} showNode={false} />
            </Panel>
          ) : (
            <Current node={n} />
          )}
        </div>
        <div className="column-stack">
          <Panel title="Сведения об узле">
            <Pairs
              items={[
                ['Роль', roles[n.role].name],
                ['Оборудование', n.device],
                ['Нагрузка · ' + usageName(n), usage(n) + ' %'],
                ['Клиент', 'В сети'],
                ['Данные на', clock(state.minute) + ' UTC'],
              ]}
            />
            <div className="settled">
              <small>Начислено за {periods.find((p) => p.hours === hours).name}</small>
              <b>
                {orv(cash.byNode[n.id])} <span>ORV</span>
              </b>
            </div>
            <button className="text-link" onClick={() => open('income', n)}>
              По источникам <ArrowRightIcon />
            </button>
          </Panel>
          {['storage', 'hosting'].includes(n.role) && (
            <Panel title="Новые предложения">
              <p className="hint row-gap">
                {n.accept
                  ? 'Клиент предлагает свободные ресурсы.'
                  : 'Новые предложения на паузе. Договоры остаются в силе.'}
              </p>
              <div className="row-gap">
                <Action node={n} op="availability" kind="small" />
              </div>
            </Panel>
          )}
          {n.role === 'compute' && tab !== 'resources' && (
            <Panel title="Лимиты">
              <Pairs
                items={[
                  ['CPU', n.limits.cpu + ' ядер'],
                  ['GPU', n.limits.gpu ? 'Карта целиком' : 'Выключен'],
                  ['Память', n.limits.ram + ' ГиБ'],
                  [
                    'Расписание',
                    n.limits.window === 'always' ? 'Круглосуточно' : n.limits.start + '–' + n.limits.end,
                  ],
                ]}
              />
              <Button icon={SlidersHorizontalIcon} kind="small" onClick={() => open('limits', n)}>
                Настроить
              </Button>
            </Panel>
          )}
          <Action node={n} op="disconnect" kind="subtle" />
        </div>
      </div>
    </>
  )
}
export function NodePage({ node }) {
  return (
    <>
      <a className="text-link back" href="#/nodes">
        <ArrowLeftIcon />
        Все узлы
      </a>
      <div className="node-heading">
        <Machine role={node.role} muted={node.offline} large />
        <div>
          <h1>{node.name}</h1>
          <a href={'#/' + node.role}>
            {roles[node.role].menu}
            <CaretRightIcon />
          </a>
        </div>
        <State node={node} />
      </div>
      <Details node={node} />
    </>
  )
}
export function RolePage({ role }) {
  const { state } = useUI()
  const items = state.nodes.filter((n) => n.role === role)
  const [id, setId] = useState(null)
  const node = items.find((x) => x.id === id) || items[0]
  const data = roles[role]
  return (
    <>
      <PageTitle title={data.menu} subtitle={data.subtitle}>
        {node && <AddButton role={role} />}
      </PageTitle>
      {!node ? (
        <Empty
          icon={roleIcons[role]}
          title="Пока нет узлов этой роли"
          body="Добавьте тестовое устройство, чтобы увидеть его задачи и показатели."
        >
          <AddButton role={role} />
        </Empty>
      ) : (
        <>
          <div className="role-pick">
            {items.map((n) => (
              <button key={n.id} aria-pressed={node.id === n.id} onClick={() => setId(n.id)}>
                <Machine role={role} muted={n.offline} />
                <span>
                  <b>{n.name}</b>
                  <small>{n.device}</small>
                </span>
                <State node={n} />
              </button>
            ))}
          </div>
          <Details key={node.id} node={node} roleMode />
        </>
      )}
    </>
  )
}
