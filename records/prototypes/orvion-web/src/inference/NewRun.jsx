import { useState } from 'react'
import {
  CheckCircleIcon,
  ClockIcon,
  CpuIcon,
  DesktopIcon,
  ListBulletsIcon,
  WalletIcon,
} from '@phosphor-icons/react'
import { Btn, Notice, Pairs, useSession } from '../ui.jsx'
import { Block, Head, Money } from '../render/parts.jsx'
import { route } from '../render/domain.js'
import { durations, models, passRows, rateRows } from '../../../orvion-simulator/ui/network/inference.js'
import { cash } from '../../../orvion-simulator/ui/network/model.js'
import { Profile, useInferenceRead } from './parts.jsx'

export function NewRun({ v, disabled, propose, own }) {
  const { s, panel } = useSession()
  const [selected, select] = useState('lyra')
  const [draft, edit] = useState('42')
  const model = own ? s.pending.edit.run.terms.model : selected
  const seed = own ? String(s.pending.edit.run.terms.seed) : draft
  const valid = /^[1-9]\d{0,5}$/.test(seed)
  const terms = { kind: 'launch', model, seed: +seed }
  const closed = v.series?.closed
  const { result, error, retry } = useInferenceRead(
    valid && !closed && !s.pending ? { type: 'inferenceQuote', terms } : null,
  )
  const quote = own ? s.pending.edit.run : result?.epoch === v.epoch ? result : null
  const amount = quote?.amount
  const balance = s.data.account.available
  const short = amount > balance
  return (
    <>
      <Head title="Новый запуск" caption={'Инференс · ' + s.data.account.name + ' · Тестовые данные'}>
        <Btn icon={ListBulletsIcon} href={route('inference')}>
          К запускам
        </Btn>
      </Head>
      <Profile v={v} />
      <div className="rw-split">
        <div className="rw-stack">
          <Block
            title="Тестовая модель"
            extra={
              <small>
                {v.count} запросов · по {v.tokens} токенов
              </small>
            }
          >
            <div className="rw-stack">
              <div role="group" aria-label="Модель" className="rw-fields iw-models">
                {Object.entries(models).map(([key, m]) => (
                  <button
                    type="button"
                    key={key}
                    aria-pressed={key === model}
                    disabled={!!s.pending || panel.busy || closed}
                    onClick={() => select(key)}
                  >
                    <CpuIcon size={25} weight="duotone" />
                    <span>
                      <strong>{m.name}</strong>
                      <small>
                        {m.size} · {m.tokenizer}
                      </small>
                    </span>
                    {key === model && <CheckCircleIcon size={19} weight="fill" />}
                  </button>
                ))}
              </div>
              <div className="iw-seed">
                <label className="rw-label">
                  Seed
                  <input
                    className="rw-input"
                    aria-invalid={!valid}
                    inputMode="numeric"
                    autoComplete="off"
                    value={seed}
                    onChange={(e) => edit(e.target.value)}
                    disabled={!!s.pending || panel.busy || closed}
                    aria-describedby="iw-seed-info"
                  />
                </label>
                <p id="iw-seed-info" className="rw-muted">
                  {valid
                    ? 'Это число задаёт повторяемый результат. Второй узел получит тот же seed.'
                    : 'Введите целое число от 1 до 999999 без начального нуля.'}
                </p>
              </div>
              <Notice>
                В Desktop выберите тестовый вход и режим доступа. Проведите бесплатную пробу до резерва.
              </Notice>
            </div>
          </Block>
          <Block title="Паспорт запроса" extra={<small>Одинаков для двух узлов</small>}>
            <Pairs items={passRows({ model, seed: valid ? seed : '—' })} />
          </Block>
        </div>
        <div className="rw-stack">
          <Block title="Резерв" extra={<WalletIcon size={21} weight="duotone" className="rw-blue" />}>
            <div className="rw-stack">
              <div className="iw-price" aria-live="polite">
                <b>{quote ? <Money n={amount} /> : '—'}</b>
                <small>В кошельке {cash(balance)}</small>
              </div>
              {quote ? (
                <Pairs items={rateRows(quote, v.count).slice(0, -1)} />
              ) : error || closed ? null : (
                <span className="rw-muted" role="status">
                  {s.pending
                    ? 'Сначала завершите текущий запрос в Desktop.'
                    : valid
                      ? 'Получаем расчёт…'
                      : 'Для расчёта укажите seed.'}
                </span>
              )}
              {short && (
                <Notice tone="orange">
                  Не хватает {cash(amount - balance)}. Проверьте открытые резервы студии.
                </Notice>
              )}
              {error && (
                <Notice tone="red" action={<Btn onClick={retry}>Пересчитать</Btn>}>
                  {error}
                </Notice>
              )}
              {quote && (
                <p className="rw-muted">
                  За совпадение всех ответов вы заплатите {cash(amount - quote.price.dispute * v.count)}.
                  Остаток вернётся в кошелёк. Дополнительные проверки расходуют резерв.
                </p>
              )}
              <Btn
                kind={!disabled ? 'primary' : ''}
                icon={DesktopIcon}
                disabled={disabled || !quote || short || closed}
                onClick={() => propose(quote)}
              >
                {own ? 'Черновик в Desktop' : s.pending ? 'Ждём решения в Desktop' : 'Передать в Desktop'}
              </Btn>
              <small>Отправка черновика бесплатна. Резерв появится после вашего подтверждения.</small>
            </div>
          </Block>
          <Block title="Сроки" extra={<ClockIcon size={20} />}>
            <p className="rw-muted">
              Сроки указаны в шагах Simulator. Высота показывает, сколько шагов прошло.
            </p>
            <Pairs items={durations(v.times)} />
          </Block>
        </div>
      </div>
    </>
  )
}
