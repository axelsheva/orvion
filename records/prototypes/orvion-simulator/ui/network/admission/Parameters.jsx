import { Field } from '../parts.jsx'
import { MoneyField } from '../MarketInputs.jsx'
import { moneyFields } from './model.js'
export function Parameters({ fields, spec, set }) {
  return (
    <div className="al-fields">
      {Object.entries(fields).map(([key, [title, min, max, unit]]) => {
        const change = (v) => set({ ...spec, [key]: v })
        return moneyFields[key] ? (
          <MoneyField key={key} label={title} min={min} max={max} amount={spec[key]} change={change} />
        ) : (
          <Field key={key} title={title} min={min} max={max} value={spec[key]} set={change} unit={unit} />
        )
      })}
    </div>
  )
}
