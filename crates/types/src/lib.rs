//! Значения модели P0: docs/d2/records.md и docs/d3/a10-ledger.md#numbers.
//! Неверное значение создать нельзя: конструктор возвращает [`FormError`] и ничего не исправляет.

mod code;
mod request;
mod value;

pub use code::{Answer, Outcome, Reason, RecordKind};
pub use request::{
    Action, Intent, IntentFields, Kind, Method, Mode, Priority, Request, RequestKey,
};
pub use value::{
    Amount, AmountError, Expiry, FormError, Height, Label, List, MAX, Number, OpId, Profile, Tick,
    Version,
};
