export const unit = 1_000_000
export const cash = (n, currency = true) =>
  (n / unit).toLocaleString('ru-RU', { minimumFractionDigits: 2, maximumFractionDigits: 6 }) +
  (currency ? ' ORV' : '')
