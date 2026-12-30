import {
  PauseIcon,
  PlayIcon,
  StopIcon,
  ArrowRightIcon,
  ArrowClockwiseIcon,
  WifiSlashIcon,
  ShieldCheckIcon,
  LinkBreakIcon,
  ChecksIcon,
  ArrowsClockwiseIcon,
  CubeIcon,
  PlugsConnectedIcon,
} from '@phosphor-icons/react'
import { orv, due, integer, clock } from './model.js'
import { Button, Dialog, Notice, Pairs, useUI } from './ui.jsx'

// The browser only shows the outcome of the example desktop action.
export function definitions(n, meta, minute = 0) {
  return {
    restore: [
      'Восстановить связь',
      PlugsConnectedIcon,
      'Клиент заново запросит состояние узла. Для валидатора потребуется повторная синхронизация.',
    ],
    disconnect: [
      'Отключить связь',
      WifiSlashIcon,
      'Показания узла устареют. Сданные задания и подтверждённые начисления сохранятся.',
    ],
    pause: [
      'Пауза',
      PauseIcon,
      n.tasks.length
        ? 'Новых заявок не будет. Узел завершит текущие задания.' +
          (n.offer && n.offerUntil > minute
            ? ' До ' + clock(n.offerUntil) + ' UTC по действующей заявке ещё может поступить работа.'
            : '')
        : 'Исполнитель перестанет подавать заявки. Сданные работы останутся на проверке.',
    ],
    stop: [
      'Остановить сейчас',
      StopIcon,
      n.tasks.length
        ? 'Узел прервёт задания и освободит их. За эти попытки оплаты не будет. За каждую прерванную попытку появится срыв.'
        : 'Узел завершит поиск. Уже сданные работы останутся на проверке.',
    ],
    resume: [
      n.mode === 'off' ? 'Запустить' : 'Возобновить',
      PlayIcon,
      'Клиент проверит оборудование и начнёт искать подходящие задания. Заказов может не быть.',
    ],
    job: [
      'Получить малое задание',
      PlayIcon,
      'В демо появится спрос на один кадр. Его может выполнить новичок без ORV и залога.',
    ],
    submit: [
      'Завершить задания',
      ChecksIcon,
      'Время в демо перейдёт к сдаче кадров. Последняя заявка истечёт. Проверка и оплата пройдут отдельными этапами.',
    ],
    verify: [
      'Дождаться проверки',
      ChecksIcon,
      'Демо покажет положительный ответ проверяющих. После приёмки заказчик ещё может возразить.',
    ],
    pay: [
      'Дождаться оплаты',
      ArrowRightIcon,
      'Демо завершит срок возражения. По принятым кадрам поступит ' +
        orv(due(n)) +
        ' ORV. Начисление появится в истории один раз.',
    ],
    storageCheck: [
      meta?.id ? 'Проверить всю копию' : 'Проверить копии',
      ShieldCheckIcon,
      meta?.id
        ? 'Клиент дочитает зашифрованную копию ' + meta.id + ' и сравнит корень с записью заказа.'
        : 'Клиент проверит 30 частей каждой зашифрованной копии. Это выборочная проверка.',
    ],
    contract: [
      'Получить договор',
      CubeIcon,
      'В демо появится договор на хранение зашифрованной копии размером 32 ГиБ.',
    ],
    availability: [
      n.accept ? 'Приостановить предложения' : 'Возобновить предложения',
      n.accept ? PauseIcon : PlayIcon,
      n.accept
        ? 'Клиент остановит новые предложения. Действующие договоры нужно выполнить до конца.'
        : 'Клиент предложит свободные ресурсы в пределах заданных лимитов.',
    ],
    host: [
      'Получить аренду',
      CubeIcon,
      'Тестовый сервис займёт один слот. Клиент сверит образ и проверит готовность процесса.',
    ],
    health: [
      'Проверить реплики',
      ArrowsClockwiseIcon,
      'Клиент проверит каждый процесс после перезапуска. Готовность реплик не подтверждает доступность приложения целиком.',
    ],
    outage: [
      'Сбой реплики',
      LinkBreakIcon,
      'Модель отключит первую реплику. За окно без сигнала нет оплаты. Затем можно проверить готовность после перезапуска.',
    ],
    sync: [
      'Догнать реестр',
      ArrowClockwiseIcon,
      'Клиент проверит недостающие блоки до высоты 9 000. До сверки журнала валидатор не голосует.',
    ],
    journal: [
      'Сверить журнал',
      ShieldCheckIcon,
      'Тестовый клиент сверит историю подписанных голосов. В этом сценарии расхождений нет.',
    ],
    assign: [
      'Показать назначение',
      ShieldCheckIcon,
      'В тестовом составе у узла появятся комитет и условный залог 5 000 ORV. Кошелёк не участвует. Реальных списаний нет.',
    ],
  }
}
export function Action({ node, op, kind = '', label, meta, disabled = false }) {
  const { open } = useUI()
  const [text, icon] = definitions(node, meta)[op]
  return (
    <Button
      kind={kind}
      icon={icon}
      aria-label={meta?.id ? (label || text) + ' · ' + meta.id : undefined}
      onClick={() => open('command', node, { op, meta })}
      disabled={disabled}
    >
      {label || text}
    </Button>
  )
}
export function CommandDialog({ node: n, command }) {
  const { op, meta } = command
  const { close, act, state } = useUI()
  const [label, Icon, body] = definitions(n, meta, state.minute)[op]
  const risk = ['stop', 'disconnect', 'outage'].includes(op)
  const rows = [['Узел', n.name]]
  if (['pause', 'stop'].includes(op)) {
    rows.push(
      [op === 'stop' ? 'Прерванных попыток' : 'Заданий до паузы', n.tasks.length],
      [
        'Действующая заявка',
        n.offer && n.offerUntil > state.minute ? 'До ' + clock(n.offerUntil) + ' UTC' : 'Нет',
      ],
      ['Списание в демо', '0 ORV'],
    )
    if (op === 'stop' && n.offer) rows.push(['После остановки', 'Поздние назначения освободятся'])
  }
  if (op === 'sync') rows.push(['Отставание', integer(9000 - n.height) + ' высот'])
  if (op === 'availability')
    rows.push(['Действующие договоры', n.role === 'storage' ? n.copies.length : n.slots.length])
  if (op === 'job') rows.push(['Залог', '0 ORV'], ['Цена за принятый кадр', '0,10 ORV'])
  if (op === 'storageCheck' && meta?.id) rows.push(['Объём чтения', integer(meta.size) + ' ГиБ'])
  return (
    <Dialog
      title={label}
      subtitle="Клиент Orvion · Демо"
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Отмена</Button>
          <Button kind={risk ? 'danger' : 'primary'} icon={Icon} onClick={() => act(op, n, meta)}>
            Подтвердить в демо
          </Button>
        </>
      }
    >
      <Notice level={risk ? 'warn' : 'info'}>{body}</Notice>
      <Pairs items={rows} />
      {op === 'stop' && n.offer && n.offerUntil > state.minute && (
        <p className="hint">
          До истечения заявки ещё возможны назначения. Их освобождение тоже учтут как срывы. Демо завершит
          это окно без новых назначений.
        </p>
      )}
      <p className="hint">Это макет локального клиента. Он не отправит команду на реальное устройство.</p>
    </Dialog>
  )
}
