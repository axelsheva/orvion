import { useEffect, useRef, useState } from 'react'
import {
  CaretRightIcon,
  CoinsIcon,
  DesktopIcon,
  DownloadSimpleIcon,
  FilePlusIcon,
  FolderOpenIcon,
  HardDrivesIcon,
  ReceiptIcon,
  WalletIcon,
  FlaskIcon,
  ShieldCheckIcon,
  ArchiveBoxIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Empty, Modal, Notice, Pairs, Paginator, useSession } from '../ui.jsx'
import { Block, Head, Money, Stats } from '../render/parts.jsx'
import { route, storagePages } from '../render/domain.js'
import {
  availability,
  deadline,
  earned,
  ended,
  fileLabel,
  orderById,
  stage,
  storageId,
} from '../../../orvion-simulator/ui/network/storage.js'
import { cash } from '../../../orvion-simulator/ui/network/model.js'
import { CopyDiagram, FileIcon, Horizon, NewFile, Related, To } from './parts.jsx'
import { NewOrder, Billing } from './Orders.jsx'
import { Replicas, Recovery } from './Recovery.jsx'
import './storage.css'

const icons = [FolderOpenIcon, FilePlusIcon, HardDrivesIcon, DownloadSimpleIcon, ReceiptIcon]
export function StorageLinks() {
  const { r, s, close } = useSession()
  const orders = s?.data?.storage?.orders || []
  const o = orderById(orders, r.file)
  return (
    <div className="nav-group cw-nav">
      <h2>Хранение</h2>
      {Object.entries(storagePages)
        .slice(0, r.storage ? 5 : 1)
        .map(([key, title], i) => {
          const Icon = icons[i]
          const active = key === r.page
          return (
            <a
              key={key}
              className="nav-item"
              href={route(key, o?.id, { file: o?.id })}
              onClick={close}
              aria-current={active ? 'page' : undefined}
            >
              <Icon size={20} weight={active ? 'duotone' : 'regular'} />
              <span>{title}</span>
              {key === 'storage' &&
                (orders.length ? <b>{orders.length}</b> : !r.storage && <CaretRightIcon size={15} />)}
            </a>
          )
        })}
    </div>
  )
}

export function StorageHelp() {
  const { close, s, pair } = useSession()
  return (
    <Modal title="Вернуть файл после сбоя" eyebrow="Web 0.4 · Simulator 0.5" close={close}>
      <div className="rw-stack">
        <ol className="rw-guide">
          <li>Подключите Desktop. Создайте заказ на четыре интервала.</li>
          <li>В Desktop выберите тестовый файл и режим. Подтвердите резерв.</li>
          <li>Осмотрите 30 частей и примите первый интервал.</li>
          <li>Через кнопку «Simulator» удалите первую реплику до следующего осмотра.</li>
          <li>
            В Web выберите «Восстановление». В Desktop подтвердите выдачу со второй реплики. Вернитесь в Web.
          </li>
          <li>После приёма файла измените один байт в Simulator. Повторите выдачу до конца срока.</li>
        </ol>
        <Notice>
          Сверьте две попытки. Вторая должна закончиться отказом из-за неверного корня. Первая копия останется
          в Desktop.
        </Notice>
        {s?.linked ? (
          <Btn kind="primary" href={route('storage')} onClick={close}>
            К файлам
          </Btn>
        ) : (
          <Btn kind="primary" onClick={pair}>
            Подключить Desktop
          </Btn>
        )}
      </div>
    </Modal>
  )
}

function Intro() {
  const { s, r, show } = useSession()
  return (
    <>
      <Head
        title={storagePages[r.page]}
        caption={'Хранение · ' + (s.linked ? 'Studio 01' : 'Открытый пример') + ' · Тестовые данные'}
      >
        <NewFile first />
      </Head>
      {s.public.admission && (
        <Notice tone="orange">
          Сейчас открыт Admission Lab. Для хранения нужен обычный запуск Simulator.
        </Notice>
      )}
      <div className="cw-intro">
        <div className="cw-description">
          <span className="cw-label">
            <ArchiveBoxIcon size={18} weight="duotone" />
            Заказ хранения
          </span>
          <h2>{s.linked ? 'Файлов пока нет' : 'Один файл, две реплики'}</h2>
          <p>Разместите файл у двух хранителей. Отключите одного из них и получите файл со второй реплики.</p>
          <div className="cw-facts">
            <span>256 МиБ</span>
            <span>2 хранителя</span>
            <span>30 частей в выборке</span>
          </div>
        </div>
        <CopyDiagram />
      </div>
      <div className="cw-steps">
        {[
          [
            DesktopIcon,
            'Выберите файл',
            'В Desktop выберите тестовый файл и подтвердите резерв. Папка и режим останутся в Desktop.',
          ],
          [
            FlaskIcon,
            'Удалите реплику',
            'В Simulator удалите первую реплику перед осмотром. Проверьте, сколько получит каждый хранитель.',
          ],
          [
            ShieldCheckIcon,
            'Верните оригинал',
            'При выдаче Desktop сверит весь файл. Повторите опыт после порчи одного байта.',
          ],
        ].map(([Icon, title, text], i) => (
          <div key={title}>
            <div className="cw-step-icon">
              <Icon size={22} weight="duotone" />
              <small>0{i + 1}</small>
            </div>
            <h3>{title}</h3>
            <p>{text}</p>
          </div>
        ))}
      </div>
      <div className="rw-between">
        <span className="rw-muted">В опыте только тестовые файлы. Ключи и реальные платежи не нужны.</span>
        <Btn onClick={() => show('help')}>Как пройти опыт</Btn>
      </div>
      {s.linked && <Related />}
    </>
  )
}

function Files({ vault }) {
  const { s, r, replaceRoute } = useSession()
  const orders = vault.orders.slice().reverse()
  const pick = r.file || orders[0].id
  const page = Math.floor(orders.findIndex((f) => f.id === pick) / 6) + 1
  const select = (id) => replaceRoute(route('storage', 0, { file: id }))
  const turn = (next) => select(orders[(next - 1) * 6].id)
  const list = orders.slice((page - 1) * 6, page * 6)
  const o = list.find((f) => f.id === pick) || list[0]
  const active = orders.filter((f) => !ended(f))
  const live = active.reduce((sum, f) => sum + availability(f), 0)
  return (
    <>
      <Head title="Файлы" caption="Хранение · Studio 01 · Тестовые данные">
        <NewFile />
      </Head>
      <Stats
        items={[
          ['Файлы', orders.length, active.length + ' на хранении', FolderOpenIcon],
          [
            'Реплики',
            live + ' / ' + 2 * active.length,
            'Доступны сейчас',
            HardDrivesIcon,
            'purple',
            route('replicas', o.id),
          ],
          [
            'Расходы',
            <Money n={vault.totals.paid} />,
            'Выплаты хранителям',
            CoinsIcon,
            'teal',
            route('storageBilling', o.id),
          ],
          ['Свободно', <Money n={s.data.account.available} />, 'Кошелёк Studio 01', WalletIcon, 'orange'],
        ]}
      />
      <div className="rw-split">
        <Block title="Мои файлы" extra={<Badge value={stage(o)} />} cls="rw-flush">
          <div className="sw-files">
            {list.map((f) => (
              <button
                key={f.id}
                aria-pressed={o.id === f.id}
                onClick={() => select(f.id)}
                type="button"
                className="sw-file-row"
              >
                <FileIcon file={f.file} />
                <span>
                  <strong>{fileLabel(f.file)}</strong>
                  <small>
                    {storageId(f.id)} · 256 МиБ · {cash(earned(f))}
                  </small>
                </span>
                <span>
                  <strong>
                    {ended(f)
                      ? 'Выдача закрыта'
                      : ['Нет целых реплик', 'Доступна 1 из 2', 'Доступны 2 из 2'][availability(f)]}
                  </strong>
                  <small>{deadline(f)}</small>
                </span>
              </button>
            ))}
          </div>
          {orders.length > 6 && (
            <Paginator page={page} limit={6} total={orders.length} setPage={turn} unit="файлов" />
          )}
          <CopyDiagram o={o} />
          <div className="rw-list-foot">
            <To page="replicas" order={o} />
            <Btn
              kind={availability(o) === 1 ? 'primary' : ''}
              href={route('recovery', o.id)}
              icon={DownloadSimpleIcon}
            >
              {ended(o) ? 'История выдачи' : 'Восстановить файл'}
            </Btn>
          </div>
        </Block>
        <div className="rw-stack">
          <Horizon o={o} />
          <Block title={'Заказ ' + storageId(o.id)}>
            <Pairs
              items={[
                ['Интервал', o.interval + ' из ' + o.intervals],
                ['В резерве', cash(o.held)],
                ['Хранителям', cash(earned(o))],
                ['Возврат', cash(o.returned)],
                ['Копия в Desktop', o.localCopy ? 'Попытка ' + o.localCopy : 'Пока нет'],
              ]}
            />
          </Block>
        </div>
      </div>
      <Related />
    </>
  )
}

export function StorageWorkspace() {
  const { s, panel, r, replaceRoute } = useSession()
  const vault = s.data?.storage
  const o = orderById(vault?.orders || [], r.file)
  // A shared Desktop request can belong to another tab. Redirect only
  // the tab that created this intent, even if its response was lost.
  const proposed = useRef(null)
  useEffect(() => {
    if (r.page !== 'storageNew' || !proposed.current || !vault || panel.uncertain) return
    const receipt = vault.receipts.find((rec) => rec.ticket === proposed.current)
    if (receipt) replaceRoute(route('replicas', receipt.order))
  }, [vault, r.page, panel.uncertain])
  const disabled = !!s.pending || panel.busy
  function propose(terms, epoch = vault.epoch) {
    if (disabled || !s.ticketPrefix) return
    const intent = crypto.randomUUID()
    if (terms.kind === 'place') proposed.current = s.ticketPrefix + '-storage-' + intent
    window.scrollTo(0, 0)
    return panel.send({ type: 'storagePropose', terms, epoch, intent })
  }
  const advance = (kind, fields = {}) =>
    panel.send({
      type: 'storageAdvance',
      epoch: vault.epoch,
      order: o.id,
      event: { kind, ...fields },
    })
  const Page = {
    storage: Files,
    storageNew: NewOrder,
    replicas: Replicas,
    recovery: Recovery,
    storageBilling: Billing,
  }[r.page]
  return (
    <div className="cw sw">
      {!s.storageVersion ? (
        <Notice tone="orange">Для хранения откройте сборку Simulator 0.5 с Web 0.4.</Notice>
      ) : !s.linked || s.public.admission ? (
        <Intro />
      ) : r.file && !o ? (
        <Empty title="Заказ хранения не найден" action={<Btn href={route('storage')}>К файлам</Btn>}>
          Проверьте номер и текущий запуск.
        </Empty>
      ) : !o && r.page !== 'storageNew' ? (
        <Intro />
      ) : (
        <Page
          {...{ vault, o, propose, advance, disabled }}
          ownRequest={s.pending?.ticket === proposed.current}
        />
      )}
    </div>
  )
}
