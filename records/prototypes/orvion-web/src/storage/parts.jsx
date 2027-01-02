import { useState } from 'react'
import { useSession, Badge, Btn, Select, Modal } from '../ui.jsx'
import { route, storagePages } from '../render/domain.js'
import { AppLink, Block, Head } from '../render/parts.jsx'
import {
  ArrowRightIcon,
  ArrowSquareOutIcon,
  DesktopIcon,
  FileImageIcon,
  FilmStripIcon,
  FlaskIcon,
  HardDrivesIcon,
  CloudIcon,
  PlusIcon,
  MagnifyingGlassIcon,
  CheckIcon,
  ScalesIcon,
  ClockIcon,
} from '@phosphor-icons/react'
import {
  condition,
  deadline,
  ended,
  fileLabel,
  finalInterval,
  reading,
  storageId,
} from '../../../orvion-simulator/ui/network/storage.js'

export function FileIcon({ file }) {
  return (
    <span className={'sw-icon ' + (file || '')}>
      <FileImageIcon size={22} weight="duotone" />
    </span>
  )
}
export function To({ page, order, children }) {
  return (
    <a className="rw-link" href={route(page, order?.id)}>
      {children || storagePages[page]} <ArrowRightIcon size={15} />
    </a>
  )
}
export function NewFile({ first = false }) {
  const { s, pair, panel } = useSession()
  if (!s.linked)
    return (
      <Btn kind="primary" icon={DesktopIcon} onClick={pair}>
        Подключить Desktop
      </Btn>
    )
  if (s.public.admission)
    return (
      <AppLink app="simulator" page="scenarios">
        Выбрать сценарий
      </AppLink>
    )
  if (s.pending || panel.uncertain) return null
  return (
    <Btn kind="primary" href={route('storageNew')} icon={PlusIcon}>
      {first ? 'Создать заказ' : 'Новый заказ'}
    </Btn>
  )
}

export function FileHead({ o, vault }) {
  const { r } = useSession()
  return (
    <Head
      title={storagePages[r.page]}
      caption={'Хранение · ' + storageId(o.id) + ' · ' + fileLabel(o.file) + ' · 256 МиБ'}
    >
      <Select
        label="Заказ хранения"
        value={o.id}
        onChange={(e) => {
          location.hash = route(r.page, +e.target.value)
        }}
      >
        {vault.orders
          .slice()
          .reverse()
          .map((f) => (
            <option key={f.id} value={f.id}>
              {storageId(f.id)} · {fileLabel(f.file)}
            </option>
          ))}
      </Select>
    </Head>
  )
}

export function Related() {
  return (
    <div className="cw-two sw-related">
      {[
        [
          'results',
          FilmStripIcon,
          'Результаты Render',
          'В опыте архив доступен 16 суток после последнего исхода. При споре срок идёт со сбора ответов.',
        ],
        [
          'data',
          CloudIcon,
          'Данные Cloud',
          'Для тома действует отдельное окно после остановки. Оно длится от 168 до 191 часа до границы суток тома.',
        ],
      ].map(([page, Icon, title, text]) => (
        <a key={page} href={route(page)} className="panel rw-pad">
          <span className="sw-icon">
            <Icon size={20} weight="duotone" />
          </span>
          <span>
            <strong>{title}</strong>
            <small>{text}</small>
          </span>
          <ArrowRightIcon size={17} />
        </a>
      ))}
    </div>
  )
}

// The file and the two ends remain separate, readable DOM nodes at phone widths.
export function CopyDiagram({ o }) {
  const nodes = o?.replicas || [{ operator: 'Реплика 1' }, { operator: 'Реплика 2' }]
  return (
    <div className="sw-flow" aria-label="Размещение файла">
      <div className="sw-file">
        <FileIcon file={o?.file} />
        <div>
          <strong>{o ? fileLabel(o.file) : 'Файл RGBA'}</strong>
          <small>256 МиБ</small>
        </div>
      </div>
      <svg aria-hidden="true" viewBox="0 0 100 120" preserveAspectRatio="none">
        <path d="M0 60 C55 60 45 14 100 14 M0 60 C55 60 45 106 100 106" />
      </svg>
      <div className="sw-drives">
        {nodes.map((r, i) => {
          const [label, color] = o ? condition(o, i) : ['256 МиБ', 'green']
          return (
            <div key={i} className={'sw-drive sw-' + color}>
              <HardDrivesIcon weight="duotone" size={22} />
              <div>
                <strong>{r.operator}</strong>
                <small>{label}</small>
              </div>
            </div>
          )
        })}
      </div>
    </div>
  )
}

export function StageBar({ o, advance, disabled }) {
  const { s } = useSession()
  const [confirmation, confirm] = useState(null)
  const current = o.phase === 'active'
  const final = finalInterval(o)
  const action = current ? 'inspect' : o.phase === 'disputed' ? 'collect' : 'accept'
  const needsCopy = final && !current && !ended(o) && !o.localCopy
  const epoch = s.data.storage.epoch
  const caption = current
    ? 'Осмотреть 30 частей'
    : o.phase === 'disputed'
      ? 'Собрать ответы'
      : 'Принять интервал ' + o.interval
  return (
    <section className="panel sw-clock">
      <div className="sw-title">
        <span className="sw-icon">
          <ClockIcon size={20} weight="duotone" />
        </span>
        <div>
          <strong>{ended(o) ? 'Выдача закончилась' : 'Интервал ' + o.interval + ' из ' + o.intervals}</strong>
          <small>
            {deadline(o)}
            {!ended(o) && final ? ' · Последний интервал' : ''}
          </small>
        </div>
      </div>
      <div className="button-row">
        {!ended(o) && (
          <>
            <Btn
              icon={current ? MagnifyingGlassIcon : CheckIcon}
              disabled={disabled || reading(o)}
              onClick={() => (needsCopy ? confirm(epoch) : advance(action))}
            >
              {caption}
            </Btn>
            {final && o.phase === 'checked' && (
              <Btn icon={ScalesIcon} disabled={disabled || reading(o)} onClick={() => advance('dispute')}>
                Открыть спор
              </Btn>
            )}
          </>
        )}
        <AppLink icon={FlaskIcon} app="simulator" page={'storage/' + o.id}>
          Simulator
        </AppLink>
      </div>
      {needsCopy && confirmation === epoch && (
        <Modal
          eyebrow={storageId(o.id) + ' · ' + fileLabel(o.file)}
          title="Закрыть выдачу без копии?"
          close={() => confirm(null)}
          footer={
            <>
              <Btn onClick={() => confirm(null)}>Назад</Btn>
              <Btn
                disabled={disabled || reading(o)}
                onClick={() => {
                  confirm(null)
                  advance(action)
                }}
              >
                Закрыть без копии
              </Btn>
            </>
          }
        >
          <div className="rw-stack">
            <p>
              В Desktop нет принятой копии. {action === 'collect' ? 'Сбор ответов' : 'Приёмка интервала'}{' '}
              завершит расчёт. После этого получить файл из сети нельзя.
            </p>
            <Btn kind="primary" href={route('recovery', o.id)}>
              Сначала получить файл
            </Btn>
          </div>
        </Modal>
      )}
    </section>
  )
}

export function Horizon({ o }) {
  return (
    <Block title="Срок выдачи" extra={<ClockIcon size={19} className="rw-muted" />}>
      <div className="rw-stack">
        <div>
          <strong>{deadline(o)}</strong>
          <p className="rw-muted">
            {ended(o)
              ? 'Хранители могут удалить файл. Новая выдача закрыта.'
              : o.phase === 'disputed'
                ? 'Файл ещё можно получить. Деньги останутся в резерве до сбора ответов.'
                : 'При споре хранители отдают файл до сбора ответов. У заказа нет дополнительного окна выдачи.'}
          </p>
        </div>
        <To page="storageBilling" order={o} />
      </div>
    </Block>
  )
}

export function CheckMark({ value, title, skip }) {
  return (
    <div className="rw-between sw-match">
      <span>{title}</span>
      <Badge color={value == null ? 'grey' : value ? 'green' : 'red'}>
        {value == null ? (skip ? 'Не проверяли' : 'Ожидается') : value ? 'Совпал' : 'Не совпал'}
      </Badge>
    </div>
  )
}

export function TransferLink({ o }) {
  return (
    <Btn icon={ArrowSquareOutIcon} href={route('recovery', o.id)}>
      К передаче файла
    </Btn>
  )
}
