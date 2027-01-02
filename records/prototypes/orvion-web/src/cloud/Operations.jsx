import { useState } from 'react'
import {
  ArrowClockwiseIcon,
  ArrowCounterClockwiseIcon,
  CheckIcon,
  CubeIcon,
  DatabaseIcon,
  DownloadSimpleIcon,
  GraphIcon,
  HardDrivesIcon,
  PlusIcon,
  PulseIcon,
  SlidersHorizontalIcon,
  GlobeHemisphereWestIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Modal, Notice, Pairs, Select, Stepper, Trend, useSession } from '../ui.jsx'
import { Head, Stats, AppLink, Block, Switch } from '../render/parts.jsx'
import { route } from '../render/domain.js'
import { saveFile } from '../../../orvion-simulator/ui/Details.jsx'
import { amount, names, checkExport, areas } from './shop.js'
import {
  Advance,
  Deadline,
  Health,
  Intent,
  phases,
  serviceState,
  gateways,
  host,
  slotName,
} from './parts.jsx'

const region = (host) => (host ? Object.values(areas)[Math.floor((host - 1) / 10)] : '—')
const disabled = ({ panel, s }) => panel.busy || !!s.pending

function useCommand(c) {
  const session = useSession()
  const act = async (command) => session.panel.send({ type: 'cloudManage', command, epoch: c.epoch })
  return [act, disabled(session)]
}

function Slots({ c }) {
  const [act, locked] = useCommand(c)
  const [restart, ask] = useState(null)
  const [type, filter] = useState('all')
  const selected = c.slots.filter((s) => type === 'all' || Boolean(s.slot) === (type === 'api'))
  return (
    <Block
      cls="rw-flush"
      title="Размещение"
      extra={
        <Switch items={{ all: 'Все', api: 'API', db: 'База' }} value={type} choose={filter} label="Сервис" />
      }
    >
      <div className="cw-replicas">
        <div className="cw-row cw-columns">
          <span>Реплика</span>
          <span>Нода</span>
          <span>Ресурсы</span>
          <span>Состояние</span>
          <span />
        </div>
        {selected.map((slot) => {
          const Icon = slot.slot ? CubeIcon : DatabaseIcon
          return (
            <div className="cw-row" key={slot.slot}>
              <div className="cw-service">
                <span className={'cw-glyph ' + (slot.slot ? '' : 'purple')}>
                  <Icon size={19} weight="duotone" />
                </span>
                <span>
                  <strong>{slotName(slot.slot)}</strong>
                  <small>{slot.slot ? names[c.spec.image] : names[0]}</small>
                </span>
              </div>
              <span>
                <strong>{host(slot.host)}</strong>
                <small>{slot.host ? region(slot.host) + ' · №' + slot.lease : 'Без аренды'}</small>
              </span>
              <span>
                {slot.cpu} mCPU<small>{slot.ram} МиБ</small>
              </span>
              <span>
                <Badge value={phases[slot.stage]} />
                <small>
                  {slot.restarts ? 'Перезапусков · ' + slot.restarts : amount(slot.rate) + ' / ч'}
                </small>
              </span>
              <Btn
                className="cw-restart"
                icon={ArrowClockwiseIcon}
                title={'Перезапустить ' + slotName(slot.slot)}
                aria-label={'Перезапустить ' + slotName(slot.slot)}
                disabled={locked || slot.stage !== 'ready'}
                onClick={() => ask(slot)}
              />
            </div>
          )
        })}
      </div>
      <div className="rw-list-foot">
        <span>Сеть private · {c.restarts} перезапусков</span>
        <AppLink app="operator" page="cloud">
          Ноды в Operator
        </AppLink>
      </div>
      {restart && (
        <Modal
          title={'Перезапустить ' + slotName(restart.slot) + '?'}
          close={() => ask(null)}
          footer={
            <>
              <Btn onClick={() => ask(null)}>Отмена</Btn>
              <Btn
                kind="primary"
                disabled={locked || !c.slots.some((s) => s.lease === restart.lease && s.stage === 'ready')}
                onClick={async () => {
                  if (await act({ kind: 'restart', slot: restart.slot })) ask(null)
                }}
              >
                Перезапустить
              </Btn>
            </>
          }
        >
          <p>
            Реплика на {host(restart.host)} временно перестанет отвечать.{' '}
            {restart.slot
              ? 'Остальные реплики продолжат работу.'
              : 'Запросы магазина остановятся до готовности базы.'}
          </p>
        </Modal>
      )}
    </Block>
  )
}

function ChangeSize({ c, prepare, close }) {
  const [count, set] = useState(c.spec.replicas)
  return (
    <Modal
      title="Масштабирование API"
      close={close}
      eyebrow="shop · Standard"
      footer={
        <>
          <Btn onClick={close}>Отмена</Btn>
          <Btn
            kind="primary"
            disabled={count === c.spec.replicas}
            onClick={() => prepare({ ...c.spec, replicas: count }, 'plan')}
          >
            Сравнить план
          </Btn>
        </>
      }
    >
      <div className="rw-stack">
        <p>Изменение войдёт в новую ревизию после подтверждения в Desktop. База и том останутся прежними.</p>
        <div className="rw-between">
          <strong>Реплики API</strong>
          <Stepper label="Реплики API" min={3} max={5} value={count} onChange={set} />
        </div>
        <Pairs
          items={[
            ['Сейчас', c.spec.replicas + ' × ' + amount(c.spec.apiRate) + ' / ч'],
            ['После изменения', count + ' × ' + amount(c.spec.apiRate) + ' / ч'],
          ]}
        />
      </div>
    </Modal>
  )
}

function Metrics({ c }) {
  const plots = [
    ['cpu', 'CPU', 'blue'],
    ['ram', 'Память', 'purple'],
    ['disk', 'Диск', 'teal'],
  ]
  return (
    <Block
      title="Загрузка ресурсов"
      extra={<span className="rw-muted">Последние {c.samples.length} замеров</span>}
    >
      <div className="cw-graphs">
        {plots.map(([key, title, tone]) => {
          const points = c.samples.map((s) => s[key])
          return (
            <div className="cw-graph" key={key}>
              <div className="rw-between">
                <strong>{title}</strong>
                <span>{points.at(-1)}%</span>
              </div>
              <div className="cw-plot">
                <Trend
                  large
                  label={title + ' · загрузка в процентах'}
                  data={points}
                  tone={tone}
                  ticks={points.map((_, i) => '№' + (i + 1))}
                  suffix="%"
                />
              </div>
            </div>
          )
        })}
      </div>
    </Block>
  )
}

function Activity({ c }) {
  const [source, filter] = useState('')
  const sources = {
    shop: 'Приложение',
    node: 'Ноды',
    api: 'API',
    db: 'База данных',
    data: 'Том',
    wallet: 'Оплата',
    budget: 'Бюджет',
    check: 'Проверка',
    https: 'Шлюзы',
  }
  const list = c.log.filter((e) => !source || e.source === source)
  return (
    <Block
      cls="rw-flush"
      title="Журнал приложения"
      extra={
        <Select label="Источник журнала" value={source} onChange={(e) => filter(e.target.value)}>
          <option value="">Все события</option>
          {Object.entries(sources).map(([k, name]) => (
            <option key={k} value={k}>
              {name}
            </option>
          ))}
        </Select>
      }
    >
      <div className="cw-events" tabIndex={0} aria-label="События Cloud" role="region">
        {list.map((e, i) => (
          <div key={i}>
            <time>{e.hour} ч</time>
            <strong>{sources[e.source]}</strong>
            <span>
              {e.label}
              {e.amount ? ' · ' + amount(e.amount) : ''}
            </span>
          </div>
        ))}
        {!list.length && <p className="rw-pad rw-muted">Для выбранного источника записей нет.</p>}
      </div>
    </Block>
  )
}

export function Services({ c, prepare }) {
  const measured = c.samples.filter((s) => s.ok != null)
  const result = measured.length
    ? 'Успешно ' + measured.filter((s) => s.ok).length + ' из ' + measured.length + ' замеров'
    : 'Ещё нет замеров'
  const [scale, show] = useState(false)
  const [act, locked] = useCommand(c)
  const previous = c.revisions
    .slice(0, -1)
    .reverse()
    .find(
      (v) =>
        !v.stopped &&
        v.spec.disk <= c.spec.disk &&
        Object.keys(c.spec).some(
          (k) => k !== 'disk' && JSON.stringify(c.spec[k]) !== JSON.stringify(v.spec[k]),
        ),
    )
  const rollback = () =>
    prepare(
      { ...previous.spec, disk: c.spec.disk },
      'plan',
      'Возврат к конфигурации ревизии ' + previous.number + '. Том и его данные сохранятся.',
    )
  const api = c.ready - Number(c.db)
  return (
    <>
      <Head title="Сервисы и мониторинг" caption={'shop · Ревизия ' + c.revision + ' принята · Economy'}>
        <div className="button-row">
          <Btn icon={SlidersHorizontalIcon} disabled={locked || !!c.deleteAt} onClick={() => show(true)}>
            Масштабировать
          </Btn>
          <Btn icon={HardDrivesIcon} href={route('data')}>
            Данные
          </Btn>
        </div>
      </Head>
      <Deadline c={c} />
      <Stats
        items={[
          ['Приложение', <Badge value={serviceState(c)} />, 'Ревизия ' + c.revision, GraphIcon, 'blue'],
          ['API', api + ' / ' + c.spec.replicas, 'Реплики готовы', CubeIcon, 'purple'],
          ['PostgreSQL', Number(c.db) + ' / 1', 'Поколение ' + (c.generation || '—'), DatabaseIcon, 'teal'],
          [
            'Запрос к БД',
            c.available == null ? 'Нет данных' : c.available ? 'Успешно' : 'Сбой',
            result,
            PulseIcon,
            c.available ? 'green' : 'orange',
          ],
        ]}
      />
      <Advance c={c} />
      {c.slots.length > 0 && <Slots c={c} />}
      <div className="cw-two">
        <Block title="Проверка доступности" extra={<Badge value={serviceState(c)} />}>
          <div className="rw-stack">
            <Health c={c} />
            <p className="rw-muted">
              Запрос к /ready читает контрольную запись PostgreSQL. Живой API без базы не подтверждает
              доступность.
            </p>
            <Pairs
              items={[
                ['Подтверждено записей', c.deleted ? '—' : c.writes.toLocaleString('ru-RU')],
                ['Простой БД в опыте', c.downtime + ' с'],
                ['Потеряно при последнем восстановлении', c.loss],
              ]}
            />
            <div className="button-row">
              <Btn
                icon={PulseIcon}
                disabled={locked || c.available == null}
                onClick={() => act({ kind: 'probe' })}
              >
                Проверить сервис
              </Btn>
              <AppLink app="simulator" page="cloud">
                Смоделировать отказ
              </AppLink>
            </div>
          </div>
        </Block>
        <Block title="Версия приложения">
          <div className="rw-stack">
            <Pairs
              items={[
                ['Текущая', 'Ревизия ' + c.revision],
                ['Образ API', names[c.spec.image]],
                ['Сеть', 'private · ' + c.spec.port],
                ['Предыдущая конфигурация', previous ? 'Ревизия ' + previous.number : 'Пока нет'],
              ]}
            />
            <p className="rw-muted">Возврат создаст новый план. Состояние тома не изменится.</p>
            <div className="button-row">
              <Btn
                icon={ArrowCounterClockwiseIcon}
                disabled={locked || !previous || c.deleted}
                onClick={rollback}
              >
                Вернуть версию
              </Btn>
              {!c.deleted && <Btn href={route('deploy')}>Изменить YAML</Btn>}
            </div>
          </div>
        </Block>
      </div>
      <Metrics c={c} />
      <Activity c={c} />
      {scale && <ChangeSize c={c} prepare={prepare} close={() => show(false)} />}
    </>
  )
}

function Disk({ c }) {
  const { panel } = useSession()
  const [result, set] = useState(null)
  const [pending, wait] = useState(false)
  const save = async () => {
    wait(true)
    try {
      const file = await panel.read({ type: 'cloudExport' })
      const data = checkExport(file, c)
      saveFile(
        new Blob([JSON.stringify(file, null, 2)], { type: 'application/json' }),
        'shop-data-' + data.checkpoint + '.json',
      )
      set({ point: data.checkpoint, crc: file.crc32 })
    } catch (e) {
      set({ error: e.message })
    } finally {
      wait(false)
    }
  }
  const writable = c.db && !c.deleted
  return (
    <Block
      title="Том data"
      extra={
        <Badge
          value={
            c.deleted
              ? ['Удалён', 'grey']
              : c.deleteAt
                ? ['Только чтение', 'orange']
                : writable
                  ? ['Запись разрешена', 'green']
                  : ['Ждём писателя', 'orange']
          }
        />
      }
    >
      <div className="rw-stack">
        <div className="cw-volume">
          <span className="cw-glyph">
            <HardDrivesIcon size={23} weight="duotone" />
          </span>
          <span>
            <strong>
              {c.spec.disk} ГиБ · {c.deleted ? 'Копий нет' : '3 копии'}
            </strong>
            <small>/var/lib/postgresql/data</small>
          </span>
        </div>
        <div className="cw-copies">
          {[1, 2, 3].map((n) => (
            <div key={n}>
              <DatabaseIcon size={20} />
              <strong>S0{n}</strong>
              <small>{c.deleted ? 'Удалена' : c.spec.disk + ' ГиБ'}</small>
            </div>
          ))}
        </div>
        <Pairs
          items={[
            ['Писатель', writable ? host(c.slots.find((s) => !s.slot)?.host) : 'Нет'],
            ['Поколение', c.generation || '—'],
            ['Подтверждённая точка', c.deleted ? '—' : c.writes],
            ['Отклонено старых записей', c.denied],
          ]}
        />
        <Btn
          kind="primary"
          icon={DownloadSimpleIcon}
          disabled={panel.busy || pending || c.deleted || !c.generation}
          onClick={save}
        >
          {pending ? 'Сверяем данные…' : 'Выгрузить данные'}
        </Btn>
        <small>
          Тестовый JSON с контрольной точкой и последними десятью записями. Перед загрузкой Web проверит
          CRC-32.
        </small>
        {!c.deleted &&
          result &&
          (result.error ? (
            <Notice tone="red">{result.error}</Notice>
          ) : (
            <Notice tone="green">
              Выгружена точка {result.point} · CRC-32 {result.crc}
            </Notice>
          ))}
      </div>
    </Block>
  )
}

function Connections({ c }) {
  const [act, locked] = useCommand(c)
  if (c.deleted)
    return (
      <Block title="Имя и доступ" extra={<Badge value={['Нет сервиса', 'grey']} />}>
        <div className="rw-stack">
          <Pairs
            items={[
              ['Имя', c.domain.name],
              ['Владелец', c.domain.owner],
              ['Версия записи', c.domain.version],
              ['HTTPS', 'Недоступен'],
            ]}
          />
          <p className="rw-muted">
            Том удалён. Имя сохранилось за владельцем. Для нового магазина создайте отдельный запуск.
          </p>
          <AppLink app="simulator" page="cloud">
            К опытам в Simulator
          </AppLink>
        </div>
      </Block>
    )
  const gateway = (id) => 'shop.' + gateways[id]
  return (
    <Block
      title="Имя и доступ"
      extra={
        <Badge
          value={
            c.browserUp
              ? ['HTTPS доступен', 'green']
              : c.browser && c.failed[c.gateway]
                ? ['Нет ответа', 'red']
                : ['Без HTTPS', 'grey']
          }
        />
      }
    >
      <div className="rw-stack">
        <div className="cw-volume">
          <span className="cw-glyph">
            <GlobeHemisphereWestIcon size={23} />
          </span>
          <span>
            <strong>{c.domain.name}</strong>
            <small>
              {c.domain.owner} · Запись версии {c.domain.version}
            </small>
          </span>
        </div>
        <p className="rw-muted">
          Имя уже закреплено за владельцем. Резолвер Orvion направляет запросы к API. Для браузера выберите
          шлюз.
        </p>
        <div className="cw-gates">
          {gateways.map((_, i) => (
            <div className={c.gateway === i ? 'selected' : ''} key={i}>
              <span>
                <strong>{gateway(i)}</strong>
                <small>{c.failed[i] ? 'Нет связи' : c.gateway === i && c.browser ? 'Выбран' : 'Готов'}</small>
              </span>
              <Btn
                icon={c.gateway === i ? CheckIcon : undefined}
                disabled={locked || !c.browser || c.deleted || c.gateway === i || c.failed[i]}
                onClick={() => act({ kind: 'select', gateway: i })}
                aria-label={'Выбрать шлюз ' + (i + 1)}
              >
                Шлюз {i + 1}
              </Btn>
            </div>
          ))}
        </div>
        <Pairs
          items={[
            ['Сеть', 'private'],
            ['API', 'TCP · ' + c.spec.port],
            ['PostgreSQL', 'Только через API'],
            ['Регионы', c.spec.regions.map((k) => areas[k]).join(', ')],
          ]}
        />
        <div className="button-row">
          <Btn icon={SlidersHorizontalIcon} href={route('deploy')}>
            Изменить сеть
          </Btn>
          <AppLink app="simulator" page="cloud">
            Отказ шлюза
          </AppLink>
        </div>
      </div>
    </Block>
  )
}

export function Data({ c, propose }) {
  const [act, locked] = useCommand(c)
  return (
    <>
      <Head
        title="Данные и доступ"
        caption={
          'shop · Ревизия ' +
          c.revision +
          ' · ' +
          (c.deleted ? 'Том удалён' : c.deleteAt ? 'Окно выдачи' : c.db ? 'Один писатель' : 'Ждём писателя')
        }
      >
        <Btn icon={PulseIcon} href={route('services')}>
          К сервисам
        </Btn>
      </Head>
      {c.deleteAt ? (
        <Notice
          tone={c.deleted ? 'red' : 'orange'}
          title={c.deleted ? 'Том удалён' : 'Скачайте данные до часа ' + c.deleteAt}
        >
          {c.deleted
            ? 'Окно выдачи закрылось в час ' + c.deleteAt + '. Снимки и выгрузка недоступны.'
            : 'Осталось ' + (c.deleteAt - c.hour) + ' ч. Копии оплачиваются из отдельного резерва.'}
        </Notice>
      ) : (
        <Deadline c={c} />
      )}
      <div className="cw-two">
        <Disk c={c} />
        <Connections c={c} />
      </div>
      <Block
        title="Снимки тома"
        extra={
          <Btn
            icon={PlusIcon}
            disabled={locked || !c.db || c.snapshots.length >= 12}
            onClick={() => act({ kind: 'snapshot' })}
          >
            Создать снимок
          </Btn>
        }
      >
        {c.snapshots.length === 0 ? (
          <p className="rw-muted">
            {c.deleted
              ? 'Снимки удалены вместе с томом.'
              : 'Снимков пока нет. Сохраните точку перед изменением приложения.'}
          </p>
        ) : (
          <div className="cw-history">
            {[...c.snapshots].reverse().map((item) => (
              <div key={item.id} className="cw-revision">
                <span className="cw-glyph">
                  <DatabaseIcon size={18} />
                </span>
                <span>
                  <strong>
                    Снимок №{item.id} · точка {item.writes}
                  </strong>
                  <small>
                    Час {item.hour} · Поколение {item.generation}
                  </small>
                </span>
                <Intent key={c.epoch} kind="restore" snapshot={item} c={c} propose={propose} />
              </div>
            ))}
          </div>
        )}
      </Block>
      <Advance c={c} />
    </>
  )
}
