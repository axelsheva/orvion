//! Значения модели P0: docs/d2/records.md и docs/d3/a10-ledger.md#numbers.
//! Неверное значение создать нельзя: конструктор возвращает [`FormError`] и ничего не исправляет.

mod code;
mod ids;
mod line;
mod request;
mod value;

pub use code::{
    Answer, Code, EvidenceClass, Kind, Mode, Outcome, Prepared, Priority, Reason, RecordKind,
};
pub use ids::{Ids, Marks};
pub use line::{Certificate, Decision, Evidence, JournalLine};
pub use request::{Action, Intent, IntentFields, Method, Request, RequestKey};
pub use value::{
    Amount, AmountError, Expiry, FormError, Height, Label, List, MAX, Number, OpId, Profile, Seq,
    Tick, Version,
};
