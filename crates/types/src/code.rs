//! Перечисления P0. Чего в них нет намеренно: docs/d4/a19-verification.md#p0-out.

use crate::value::FormError;

/// Значение, которое документ записывает кодом.
pub trait Code: Copy {
    fn code(self) -> &'static str;
    fn from_code(code: &str) -> Result<Self, FormError>;
}

/// Перечисление, у которого каждому варианту соответствует код из документа.
macro_rules! codes {
    ($(#[$about:meta])* $name:ident { $($variant:ident = $code:literal),+ $(,)? }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$variant),+];
        }

        impl Code for $name {
            fn code(self) -> &'static str {
                match self { $(Self::$variant => $code),+ }
            }

            fn from_code(code: &str) -> Result<Self, FormError> {
                match code { $($code => Ok(Self::$variant),)+ _ => Err(FormError::Code) }
            }
        }
    };
}

codes! {
    /// Вид записи журнала: docs/d2/records.md#kinds.
    RecordKind {
        Bind = "BIND",
        Link = "LINK",
        Deny = "DENY",
        Read = "READ",
        Prepare = "PREPARE",
        Refuse = "REFUSE",
        Evidence = "EVIDENCE",
        Height = "HEIGHT",
        Result = "RESULT",
        Apply = "APPLY",
    }
}

codes! {
    /// Причина отказа участника: docs/d2/records.md#reasons.
    Reason {
        Replay = "REPLAY",
        Conflict = "CONFLICT",
        Insufficient = "INSUFFICIENT",
        Recipient = "RECIPIENT",
        Limit = "LIMIT",
    }
}

codes! {
    /// Итог X.
    Outcome {
        Commit = "COMMIT",
        Abort = "ABORT",
    }
}

codes! {
    /// Утверждение участника в свидетельстве K4. Код отказа закрепят к P1.
    Prepared {
        Prepared = "PREPARED",
    }
}

codes! {
    /// Тип свидетельства. В P0 только условное.
    EvidenceClass {
        Test = "TEST",
    }
}

codes! {
    /// Вид действия. В P0 только перевод.
    Kind {
        Transfer = "TRANSFER",
    }
}

codes! {
    /// Режим перевода. В P0 только открытая модель.
    Mode {
        Model = "MODEL",
    }
}

codes! {
    /// Класс обслуживания: docs/d2/records.md#intent.
    Priority {
        Economy = "Economy",
        Standard = "Standard",
        Priority = "Priority",
    }
}

/// Ответ на запрос: docs/d2/records.md#answers. `NotApplied` — docs/d4/a19-verification.md, ответ A или B на вопрос K.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Answer {
    Accepted,
    StaleMap,
    IdempotencyConflict,
    Expired,
    FeeLimit,
    FormRefusal,
    AuthorizationRefusal,
    Pending,
    Final(Outcome),
    NotBound,
    Prepared,
    Refused(Reason),
    Applied(Outcome),
    NotApplied,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_kinds_of_p0() {
        let codes: Vec<_> = RecordKind::ALL.iter().map(|k| k.code()).collect();
        let expected = [
            "BIND", "LINK", "DENY", "READ", "PREPARE", "REFUSE", "EVIDENCE", "HEIGHT", "RESULT",
            "APPLY",
        ];
        assert_eq!(codes, expected);
    }

    #[test]
    fn reasons_and_outcomes_of_p0() {
        let reasons: Vec<_> = Reason::ALL.iter().map(|r| r.code()).collect();
        assert_eq!(
            reasons,
            ["REPLAY", "CONFLICT", "INSUFFICIENT", "RECIPIENT", "LIMIT"]
        );
        let outcomes: Vec<_> = Outcome::ALL.iter().map(|o| o.code()).collect();
        assert_eq!(outcomes, ["COMMIT", "ABORT"]);
    }

    /// Новый или удалённый ответ не соберётся, пока его не сверят со списком документа.
    #[test]
    fn answers_of_p0() {
        fn name(answer: Answer) -> &'static str {
            match answer {
                Answer::Accepted => "X принята",
                Answer::StaleMap => "STALE_MAP",
                Answer::IdempotencyConflict => "IDEMPOTENCY_CONFLICT",
                Answer::Expired => "EXPIRED",
                Answer::FeeLimit => "FEE_LIMIT",
                Answer::FormRefusal => "отказ формы",
                Answer::AuthorizationRefusal => "отказ разрешения",
                Answer::Pending => "PENDING",
                Answer::Final(outcome) => outcome.code(),
                Answer::NotBound => "X не привязана",
                Answer::Prepared => "PREPARED",
                Answer::Refused(reason) => reason.code(),
                Answer::Applied(Outcome::Commit) => "применён COMMIT",
                Answer::Applied(Outcome::Abort) => "применён ABORT",
                Answer::NotApplied => "не применён",
            }
        }
        assert_eq!(name(Answer::Final(Outcome::Abort)), "ABORT");
        assert_eq!(name(Answer::Refused(Reason::Limit)), "LIMIT");
        assert_ne!(
            Answer::Final(Outcome::Commit),
            Answer::Applied(Outcome::Commit)
        );
    }
}
