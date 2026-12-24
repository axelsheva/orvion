//! Намерение: docs/d2/records.md#intent. Запрос и нормализованное действие: docs/d2/records.md#normal.

use crate::value::{Amount, Expiry, FormError, Label, Number, OpId, Version};

/// Вид действия. В P0 только перевод.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Transfer,
}

/// Режим перевода. В P0 только открытая модель.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Model,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Priority {
    Economy,
    Standard,
    Priority,
}

/// Двенадцать полей намерения в порядке документа, до проверки.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IntentFields {
    pub chain_id: Label,
    pub intent_v: Version,
    pub kind: Kind,
    pub source: Label,
    pub recipient: Label,
    pub amount: Amount,
    pub expiry: Expiry,
    pub replay_key: Label,
    pub fee_limit: Amount,
    pub priority: Priority,
    pub mode: Mode,
    pub protection_v: Version,
}

/// Проверенное намерение. Два намерения равны, когда равны все двенадцать полей и профиль сумм.
///
/// Равные `source` и `recipient` и предел m + `fee_limit` проверяет приём в `ledger`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Intent(IntentFields);

impl Intent {
    pub fn new(fields: IntentFields) -> Result<Self, FormError> {
        if fields.amount.units() == 0 {
            return Err(FormError::Zero);
        }
        if fields.amount.profile() != fields.fee_limit.profile() {
            return Err(FormError::Profile);
        }
        Ok(Self(fields))
    }

    pub fn fields(&self) -> &IntentFields {
        &self.0
    }
}

/// Нормализованное действие: только его сравнивают при повторе ключа запроса.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Submit(Intent),
    Status { op_id: OpId, expiry: Expiry },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    Submit,
    Status,
}

/// Идентичность запроса: docs/d3/a10-ledger.md#ids.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RequestKey {
    pub chain_id: Label,
    pub authority: Label,
    pub method: Method,
    pub request_id: Label,
}

/// Запрос клиента к D. Сравнения целиком нет: сравнивают `key` и `action`.
#[derive(Clone, Debug)]
pub struct Request {
    key: RequestKey,
    op_id: OpId,
    action: Action,
    authorization: Option<Label>,
    route_map: Number,
}

impl Request {
    /// Подача X. `authorization` отсутствует, когда разрешения нет: это отказ разрешения, а не формы.
    pub fn submit(
        chain_id: Label,
        authority: Label,
        request_id: Label,
        op_id: OpId,
        intent: Intent,
        authorization: Option<Label>,
        route_map: Number,
    ) -> Result<Self, FormError> {
        if intent.fields().chain_id != chain_id {
            return Err(FormError::Chain);
        }
        let key = RequestKey {
            chain_id,
            authority,
            method: Method::Submit,
            request_id,
        };
        Ok(Self {
            key,
            op_id,
            action: Action::Submit(intent),
            authorization,
            route_map,
        })
    }

    /// Вопрос о статусе X. Срок нужен D, чтобы узнать старую X.
    pub fn status(
        chain_id: Label,
        authority: Label,
        request_id: Label,
        op_id: OpId,
        expiry: Expiry,
        authorization: Option<Label>,
        route_map: Number,
    ) -> Self {
        let key = RequestKey {
            chain_id,
            authority,
            method: Method::Status,
            request_id,
        };
        let action = Action::Status {
            op_id: op_id.clone(),
            expiry,
        };
        Self {
            key,
            op_id,
            action,
            authorization,
            route_map,
        }
    }

    pub fn key(&self) -> &RequestKey {
        &self.key
    }

    pub fn op_id(&self) -> &OpId {
        &self.op_id
    }

    pub fn action(&self) -> &Action {
        &self.action
    }

    pub fn authorization(&self) -> Option<&Label> {
        self.authorization.as_ref()
    }

    pub fn route_map(&self) -> Number {
        self.route_map
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{Height, Profile};

    fn label(text: &str) -> Label {
        Label::new(text).unwrap()
    }

    fn number(value: u64) -> Number {
        Number::new(value).unwrap()
    }

    fn expiry(value: u64) -> Expiry {
        Expiry::new(Height(number(value))).unwrap()
    }

    fn amount(profile: Profile, units: u64) -> Amount {
        Amount::new(profile, units).unwrap()
    }

    /// Образец K1: docs/d2/compatibility.md#sample.
    fn k1() -> IntentFields {
        IntentFields {
            chain_id: label("N"),
            intent_v: Version::new(1).unwrap(),
            kind: Kind::Transfer,
            source: label("A"),
            recipient: label("B"),
            amount: amount(Profile::M1, 25),
            expiry: expiry(50),
            replay_key: label("K1"),
            fee_limit: amount(Profile::M1, 0),
            priority: Priority::Standard,
            mode: Mode::Model,
            protection_v: Version::new(1).unwrap(),
        }
    }

    fn submit(op_id: &str, authorization: Option<&str>, route_map: u64) -> Request {
        let intent = Intent::new(k1()).unwrap();
        let permission = authorization.map(label);
        Request::submit(
            label("N"),
            label("W"),
            label("R"),
            OpId(label(op_id)),
            intent,
            permission,
            number(route_map),
        )
        .unwrap()
    }

    #[test]
    fn intent_refuses_wrong_fields() {
        assert_eq!(Intent::new(k1()).unwrap().fields(), &k1());
        let zero = IntentFields {
            amount: amount(Profile::M1, 0),
            ..k1()
        };
        assert_eq!(Intent::new(zero), Err(FormError::Zero));
        let mixed = IntentFields {
            fee_limit: amount(Profile::M3, 0),
            ..k1()
        };
        assert_eq!(Intent::new(mixed), Err(FormError::Profile));
    }

    /// У `kind`, `mode` и двух версий в P0 одно значение: другого содержания с ними не создать.
    #[test]
    fn every_field_changes_the_content() {
        let base = Intent::new(k1()).unwrap();
        let changed = [
            IntentFields {
                chain_id: label("N2"),
                ..k1()
            },
            IntentFields {
                source: label("C"),
                ..k1()
            },
            IntentFields {
                recipient: label("C"),
                ..k1()
            },
            IntentFields {
                amount: amount(Profile::M1, 26),
                ..k1()
            },
            IntentFields {
                expiry: expiry(51),
                ..k1()
            },
            IntentFields {
                replay_key: label("K2"),
                ..k1()
            },
            IntentFields {
                fee_limit: amount(Profile::M1, 1),
                ..k1()
            },
            IntentFields {
                priority: Priority::Economy,
                ..k1()
            },
            IntentFields {
                amount: amount(Profile::M3, 25),
                fee_limit: amount(Profile::M3, 0),
                ..k1()
            },
        ];
        for fields in changed {
            assert_ne!(Intent::new(fields.clone()).unwrap(), base, "{fields:?}");
        }
        assert_eq!(Intent::new(k1()).unwrap(), base);
    }

    #[test]
    fn route_permission_and_reference_stay_outside_the_action() {
        let first = submit("X", Some("U1"), 4);
        for same in [
            submit("X", Some("U1"), 5),
            submit("X", Some("U2"), 4),
            submit("X", None, 4),
            submit("X2", None, 5),
        ] {
            assert_eq!(first.key(), same.key());
            assert_eq!(first.action(), same.action());
        }
        assert_eq!(submit("X2", None, 5).op_id(), &OpId(label("X2")));
        assert_eq!(submit("X2", None, 5).authorization(), None);
        assert_eq!(first.route_map(), number(4));
    }

    #[test]
    fn method_and_status_content_are_compared() {
        let status = |op_id: &str, height| {
            let id = OpId(label(op_id));
            Request::status(
                label("N"),
                label("W"),
                label("R"),
                id,
                expiry(height),
                None,
                number(5),
            )
        };
        let first = status("X", 50);
        assert_ne!(first.key(), submit("X", None, 5).key());
        assert_eq!(first.action(), status("X", 50).action());
        assert_ne!(first.action(), status("X", 51).action());
        assert_ne!(first.action(), status("X2", 50).action());
        let other_route = Request::status(
            label("N"),
            label("W"),
            label("R"),
            OpId(label("X")),
            expiry(50),
            Some(label("U1")),
            number(4),
        );
        assert_eq!(first.action(), other_route.action());
    }

    #[test]
    fn request_refuses_an_intent_of_another_chain() {
        let intent = Intent::new(k1()).unwrap();
        let request = Request::submit(
            label("N2"),
            label("W"),
            label("R"),
            OpId(label("X")),
            intent,
            None,
            number(5),
        );
        assert_eq!(request.unwrap_err(), FormError::Chain);
    }
}
