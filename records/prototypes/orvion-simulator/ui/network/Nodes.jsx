import { displayFrame } from './render/terms.js'
import { devices } from './admission/model.js'
import { auctionLink, reviewOf, levelOf } from './trading.js'
import { frameCount } from '../scenario.js'
import { useState } from 'react'
import {
  ArrowRightIcon,
  CaretRightIcon,
  CoinsIcon,
  GraphicsCardIcon,
  PencilSimpleIcon,
  PlusIcon,
  StackPlusIcon,
  PlugsConnectedIcon,
  PowerIcon,
  WarningCircleIcon,
} from '@phosphor-icons/react'
import { useSim } from '../session.jsx'
import { Badge, Card, Dialog, Header } from '../Workspace.jsx'
import { Rows } from '../Details.jsx'
import { Field, Find, Glyph, Jump, KPI, Listing, Switch, roleColors, roleIcons } from './parts.jsx'
import { cash, clock, jobId, number, profiles, types, unit } from './model.js'

function profileLabel(s, n) {
  const lab = s.net.admission
  return n.id === lab?.gpu ? devices[lab.spec.device] : profiles[n.profile]
}
function status(n) {
  if (n.history.restricted) return 'Ограничена'
  if (!n.online) return 'Нет связи'
  if (n.reviewing) return 'Проверка'
  return n.active ? 'В работе' : 'Свободна'
}
function info(n) {
  return {
    compute: n.gpu + ' · ' + n.vram + ' ГБ',
    storage: number(n.disk) + ' ГБ',
    hosting: n.cores + ' CPU · ' + n.ram + ' ГБ',
    validator: n.latency + ' мс',
  }[n.kind]
}
function Status({ n }) {
  const tone =
    !n.online || n.history.restricted ? 'red' : n.reviewing ? 'orange' : n.active ? 'blue' : 'green'
  return <Badge tone={tone}>{status(n)}</Badge>
}
function Name({ n }) {
  return (
    <span className="nl-entity">
      <Glyph tone={roleColors[n.kind]} icon={roleIcons[n.kind]} />
      <span>
        <b>{n.name}</b>
        <small>
          №{n.id} · {types[n.kind]}
        </small>
      </span>
    </span>
  )
}
export function Nodes({ open }) {
  const { state: s, role } = useSim()
  const { nodes, stats } = s.net
  const [group, filter] = useState('all')
  const [query, search] = useState('')
  const [health, setHealth] = useState('all')
  const [sort, orderBy] = useState('id')
  const active = nodes.filter((n) => n.active && n.online).length
  const filtered = nodes
    .filter(
      (n) =>
        (group === 'all' || n.kind === group) &&
        (health === 'all' ||
          (health === 'online' ? n.online : health === 'working' ? n.online && n.active : !n.online)) &&
        (n.name + ' ' + n.gpu + ' ' + n.id + ' ' + types[n.kind])
          .toLowerCase()
          .includes(query.trim().toLowerCase()),
    )
    .sort((a, b) =>
      sort === 'earned' ? b.earned - a.earned : sort === 'rate' ? a.rate - b.rate : a.id - b.id,
    )
  return (
    <>
      <Header
        title={role === 'operator' ? 'Мои ноды' : 'Ноды'}
        subtitle="Четыре роли · Задания Blender получают вычислительные ноды"
      >
        {s.net.admission ? (
          <a className="btn primary" href="#/admission">
            К условиям допуска
          </a>
        ) : (
          <>
            <button className="btn" onClick={() => open('generate')}>
              <StackPlusIcon size={18} />
              Сгенерировать
            </button>
            <button className="btn primary" onClick={() => open('newNode')}>
              <PlusIcon size={17} />
              Добавить ноду
            </button>
          </>
        )}
      </Header>
      <KPI
        items={[
          [
            'В сети',
            nodes.filter((n) => n.online).length,
            'Всего · ' + nodes.length,
            PlugsConnectedIcon,
            'green',
          ],
          [
            'Рендерят',
            active,
            'GPU · ' + nodes.filter((n) => n.kind === 'compute').length,
            GraphicsCardIcon,
            'blue',
          ],
          ['Истекло аренд', stats.expired, 'Поздние ответы · ' + stats.late, WarningCircleIcon, 'orange'],
          [
            'Начислено',
            cash(nodes.reduce((sum, n) => sum + n.earned, 0), false),
            'ORV · ' + frameCount(stats.paid),
            CoinsIcon,
            'purple',
          ],
        ]}
      />
      <Card cls="nl-data">
        <div className="nl-tools">
          <Switch label="Роль" values={{ all: 'Все ноды', ...types }} value={group} set={filter} />
          <Find placeholder="Нода или GPU" value={query} set={search} />
        </div>
        <div className="nl-tools compact">
          <small>
            {number(filtered.length)} из {nodes.length}
          </small>
          <span className="nl-spacer" />
          <select aria-label="Доступность" value={health} onChange={(e) => setHealth(e.target.value)}>
            <option value="all">Все статусы</option>
            <option value="online">В сети</option>
            <option value="working">В работе</option>
            <option value="offline">Нет связи</option>
          </select>
          <select aria-label="Сортировка" value={sort} onChange={(e) => orderBy(e.target.value)}>
            <option value="id">По номеру</option>
            <option value="earned">По доходу</option>
            <option value="rate">По ставке</option>
          </select>
        </div>
        <Listing key={group + query + health + sort} items={filtered}>
          {(list) => (
            <>
              <div className="nl-grid-row nl-node-row nl-labels">
                <span>Нода</span>
                <span>Оборудование</span>
                <span>Статус</span>
                <span>Задание</span>
                <span>Ставка, ORV</span>
                <span>Доход, ORV</span>
                <span />
              </div>
              {list.map((n) => (
                <button
                  key={n.id}
                  className="nl-grid-row nl-node-row"
                  aria-label={'Открыть ноду ' + n.id + ' · ' + n.name}
                  onClick={() => open('node', n.id)}
                >
                  <Name n={n} />
                  <span>
                    {info(n)}
                    <small>{profileLabel(s, n)}</small>
                  </span>
                  <Status n={n} />
                  <span>{n.active ? jobId(n.active.job) + ' / ' + n.active.frame : '—'}</span>
                  <span>{cash(n.rate, false)}</span>
                  <b>{cash(n.earned, false)}</b>
                  <CaretRightIcon />
                </button>
              ))}
            </>
          )}
        </Listing>
      </Card>
    </>
  )
}

const defaults = {
  kind: 'compute',
  profile: 'reliable',
  gpu: 'RTX 4090',
  vram: 24,
  cores: 16,
  ram: 64,
  disk: 2048,
  mbps: 1000,
  latency: 20,
  seconds: 3,
  rate: 150000,
}
const machineFields = ['name', ...Object.keys(defaults)]
const machineOf = (node) => Object.fromEntries(machineFields.map((k) => [k, node[k]]))

function NodeForm({ close, node, generate }) {
  const { send, ready, state: s } = useSim()
  const [source, setSource] = useState(() => (node ? machineOf(node) : null))
  const outdated = node && machineFields.some((k) => source[k] !== node[k])
  const [draft, set] = useState(() =>
    generate
      ? { count: 10, kind: 'compute', profile: 'reliable' }
      : (source ?? { ...defaults, name: 'Orvion ' + (s.net.nodes.length + 1) }),
  )
  const field = (key, title, props = {}) => (
    <Field title={title} value={draft[key]} set={(x) => set({ ...draft, [key]: x })} {...props} />
  )
  const submit = async (e) => {
    e.preventDefault()
    if (outdated) return
    const edit = generate
      ? { type: 'generate', ...draft }
      : node
        ? { type: 'update', node: node.id, machine: draft }
        : { type: 'add', machine: draft }
    if (await send({ type: 'edit', edit })) close()
  }
  const compute = draft.kind === 'compute'
  return (
    <Dialog
      cls="nl-wide"
      close={close}
      title={generate ? 'Группа нод' : node ? 'Параметры ноды' : 'Новая нода'}
      footer={
        <>
          <button className="btn" onClick={close}>
            Отмена
          </button>
          <button
            className="btn primary"
            disabled={!ready || outdated || (s.net.nodes.length >= 256 && !node)}
            type="submit"
            form="machine"
          >
            {generate ? 'Добавить группу' : node ? 'Сохранить изменения' : 'Создать ноду'}
          </button>
        </>
      }
    >
      <form className="nl-form" id="machine" onSubmit={submit}>
        {outdated && (
          <div className="nl-full nl-hint" role="alert">
            Параметры изменились в другом окне. При загрузке вы потеряете несохранённые изменения.{' '}
            <button
              type="button"
              className="nl-jump"
              onClick={() => {
                const current = machineOf(node)
                setSource(current)
                set(current)
              }}
            >
              Загрузить актуальные параметры
            </button>
          </div>
        )}
        {generate
          ? field('count', 'Количество', { min: 1, max: 256 - s.net.nodes.length })
          : field('name', 'Название', { type: 'text', maxLength: 64 })}
        {field('kind', 'Роль', { values: types, disabled: !!node })}
        <div className="nl-full">
          {field('profile', 'Поведение', {
            values: profiles,
            set: (profile) =>
              set({
                ...draft,
                profile,
                ...(!generate && profile === 'expensive'
                  ? { rate: Math.min(10 * unit, s.net.plan.limit * 2) }
                  : {}),
              }),
          })}
        </div>
        {generate ? (
          <p className="nl-full nl-hint">
            Сервер подберёт характеристики по seed {s.net.plan.seed}. Свободных мест —{' '}
            {256 - s.net.nodes.length}.
          </p>
        ) : (
          <>
            {compute && (
              <>
                {field('gpu', 'Видеокарта', { type: 'text', maxLength: 64 })}
                {field('vram', 'Видеопамять', { unit: 'ГБ', min: 1, max: 512 })}
              </>
            )}
            {field('cores', 'Ядра CPU', { min: 1, max: 512 })}
            {field('ram', 'Память', { unit: 'ГБ', min: 1, max: 4096 })}
            {field('disk', 'Диск', { min: 1, max: 1000000, unit: 'ГБ' })}
            {field('mbps', 'Сеть', { min: 1, max: 1000000, unit: 'Мбит/с' })}
            {compute
              ? field('seconds', 'Время на кадр 1080p', { min: 1, max: 3600, unit: 'с' })
              : field('latency', 'Задержка', { min: 0, max: 60000, unit: 'мс' })}
            <Field
              title={compute ? 'Ставка за кадр' : 'Ставка за единицу'}
              step={0.000001}
              min={0.000001}
              max={10}
              unit="ORV"
              value={draft.rate === '' ? '' : draft.rate / unit}
              set={(v) => set({ ...draft, rate: v === '' ? '' : Math.round(v * unit) })}
            />
            <p className="nl-full nl-note">
              {compute
                ? 'Профиль доступности действует сразу. Новая ставка и время на кадр действуют со следующей аренды.'
                : 'В этом выпуске роль видна на карте и в списке. Работу и выплаты моделируют только вычислительные ноды.'}
            </p>
          </>
        )}
      </form>
    </Dialog>
  )
}
export function NodeOverlay({ type, id, open, close }) {
  const { state: s, role, send, ready } = useSim()
  const n = s.net.nodes[id - 1]
  if (type !== 'node') return <NodeForm node={n} generate={type === 'generate'} close={close} />
  const a = n.active
  const canManage = !s.net.admission && (role === 'operator' || role === 'simulator')
  const profileDown = n.enabled && !n.online && !n.interrupted
  const change = () => send({ type: 'edit', edit: { type: 'toggle', node: n.id, enabled: !n.online } })
  return (
    <Dialog
      title={'Нода №' + n.id}
      close={close}
      footer={
        canManage && (
          <>
            <button className="btn" onClick={() => open('editNode', id)}>
              <PencilSimpleIcon size={16} />
              Изменить
            </button>
            <button
              className={'btn ' + (n.online ? 'red-text' : 'primary')}
              title={profileDown ? 'Измените профиль или дождитесь восстановления связи' : undefined}
              disabled={!ready || profileDown}
              onClick={change}
            >
              <PowerIcon size={17} />
              {n.online ? 'Отключить' : 'Подключить'}
            </button>
          </>
        )
      }
    >
      <div className="nl-pair">
        <Name n={n} />
        <Status n={n} />
      </div>
      <Rows
        items={[
          ['Профиль', profileLabel(s, n)],
          ['Оборудование', info(n)],
          ['CPU и память', n.cores + ' CPU · ' + n.ram + ' ГБ'],
          ['Диск и сеть', number(n.disk) + ' ГБ · ' + number(n.mbps) + ' Мбит/с'],
          ...(n.kind === 'compute'
            ? [
                ['Ставка за кадр', cash(n.rate)],
                [
                  'Задание',
                  a ? (
                    <button className="nl-jump" onClick={() => open('order', a.job, a.frame)}>
                      {jobId(a.job)} · Кадр {displayFrame(s.net, a)}
                      <ArrowRightIcon />
                    </button>
                  ) : (
                    '—'
                  ),
                ],
                ...(a
                  ? [
                      ['Попытка', a.attempt],
                      ['Ставка аренды', cash(a.rate)],
                      ['Срок аренды', clock(a.expires)],
                    ]
                  : []),
                ['Оплачено кадров', n.paid],
                ['Начислено', cash(n.earned)],
                ['Истекло аренд', n.lost],
                ['Репутация', 'Уровень ' + levelOf(n.history) + ' · ' + reviewOf(n.history) + '% проверок'],
                [
                  'Доступ',
                  n.history.restricted ? 'Ограничен' : n.history.ok < 10 ? 'До 1 ORV за кадр' : 'Открыт',
                ],
                ['Заявка №' + (n.history.revision + 1), 'от ' + clock(n.history.offeredAt)],
              ]
            : [['Задержка', n.latency + ' мс']]),
        ]}
      />
      {!n.online && (
        <p className="nl-hint">
          {n.interrupted
            ? 'Действует отключение по сценарию. '
            : n.enabled
              ? 'Действует профиль доступности. '
              : ''}
          {a ? 'После истечения аренды сервер вернёт кадр в очередь.' : 'Новых заданий нет.'}
        </p>
      )}
      {n.kind === 'compute' && role !== 'desktop' && (
        <div className="sr-actions">
          <a className="nl-jump" onClick={close} href={'#/first/' + n.id}>
            Первая работа <ArrowRightIcon />
          </a>
          <a className="nl-jump" onClick={close} href={'#/reputation/' + n.id}>
            Репутация ноды <ArrowRightIcon />
          </a>
          {s.net.admission ? (
            <a className="nl-jump" onClick={close} href="#/admission">
              Разбор выдачи <ArrowRightIcon />
            </a>
          ) : (
            a && (
              <a className="nl-jump" onClick={close} href={auctionLink(a.job, a.frame, a.attempt)}>
                Аукцион кадра <ArrowRightIcon />
              </a>
            )
          )}
        </div>
      )}
      {role === 'simulator' && <Jump to={'operator/nodes/' + n.id}>Открыть в Operator</Jump>}
    </Dialog>
  )
}
