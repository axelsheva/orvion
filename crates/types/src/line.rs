//! Учебные строки K1, K3, K4 и K5: docs/d2/compatibility.md#sample. Вид строки называет вызывающий.

use crate::code::{Code, EvidenceClass, Outcome, Prepared, RecordKind};
use crate::request::{Intent, IntentFields};
use crate::value::{
    Amount, Expiry, FormError, Height, Label, List, Number, OpId, Profile, Seq, Version,
};

const LINE_MAX: usize = 256;

/// Запись журнала, K3: docs/d2/records.md#event. `prev` хранит [`Seq`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JournalLine {
    pub store_v: Version,
    pub owner: Label,
    pub seq: Seq,
    pub record_kind: RecordKind,
    pub payload_ref: Label,
    pub integrity_ref: Label,
}

/// Свидетельство: docs/d2/records.md#certificate.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Certificate<V> {
    pub cert_v: Version,
    pub chain_id: Label,
    pub op_id: OpId,
    pub epoch: Number,
    pub bound_map: Number,
    pub members: List<Label>,
    pub decider: Label,
    pub issuer: Label,
    pub verdict: V,
    pub expiry: Expiry,
    pub height: Height,
    pub basis_ref: Label,
    pub evidence_class: EvidenceClass,
    pub proof_ref: Label,
}

/// Свидетельство участника, K4.
pub type Evidence = Certificate<Prepared>;
/// Итог D, K5.
pub type Decision = Certificate<Outcome>;

impl Intent {
    /// K1. Профиль сумм и сеть в строке не доказаны, их называет вызывающий.
    pub fn read(line: &str, chain: &Label, profile: Profile) -> Result<Self, FormError> {
        let parse = |f: &mut Fields| {
            Self::new(IntentFields {
                chain_id: f.chain(chain)?,
                intent_v: f.version()?,
                kind: f.code()?,
                source: f.label()?,
                recipient: f.label()?,
                amount: Amount::new(profile, f.integer()?)?,
                expiry: f.expiry()?,
                replay_key: f.label()?,
                fee_limit: Amount::new(profile, f.integer()?)?,
                priority: f.code()?,
                mode: f.code()?,
                protection_v: f.version()?,
            })
        };
        read(line, parse, Self::to_line)
    }

    pub fn to_line(&self) -> String {
        let f = self.fields();
        [
            f.chain_id.as_str(),
            &f.intent_v.get().to_string(),
            f.kind.code(),
            f.source.as_str(),
            f.recipient.as_str(),
            &f.amount.units().to_string(),
            &f.expiry.height().0.get().to_string(),
            f.replay_key.as_str(),
            &f.fee_limit.units().to_string(),
            f.priority.code(),
            f.mode.code(),
            &f.protection_v.get().to_string(),
        ]
        .join("/")
    }
}

impl JournalLine {
    /// K3.
    pub fn read(line: &str) -> Result<Self, FormError> {
        let parse = |f: &mut Fields| {
            let (store_v, owner) = (f.version()?, f.label()?);
            let seq = Seq::new(f.number()?)?;
            if f.number()? != seq.prev() {
                return Err(FormError::Prev);
            }
            Ok(Self {
                store_v,
                owner,
                seq,
                record_kind: f.code()?,
                payload_ref: f.label()?,
                integrity_ref: f.label()?,
            })
        };
        read(line, parse, Self::to_line)
    }

    pub fn to_line(&self) -> String {
        [
            &self.store_v.get().to_string(),
            self.owner.as_str(),
            &self.seq.number().get().to_string(),
            &self.seq.prev().get().to_string(),
            self.record_kind.code(),
            self.payload_ref.as_str(),
            self.integrity_ref.as_str(),
        ]
        .join("/")
    }
}

impl<V: Code> Certificate<V> {
    /// K4 или K5: вид выбирает тип `V`.
    pub fn read(line: &str, chain: &Label) -> Result<Self, FormError> {
        let parse = |f: &mut Fields| {
            Ok(Self {
                cert_v: f.version()?,
                chain_id: f.chain(chain)?,
                op_id: OpId(f.label()?),
                epoch: f.number()?,
                bound_map: f.number()?,
                members: f.labels()?,
                decider: f.label()?,
                issuer: f.label()?,
                verdict: f.code()?,
                expiry: f.expiry()?,
                height: Height(f.number()?),
                basis_ref: f.label()?,
                evidence_class: f.code()?,
                proof_ref: f.label()?,
            })
        };
        read(line, parse, Self::to_line)
    }

    /// Верное свидетельство может быть длиннее 256 байт, тогда [`Self::read`] его строку отвергнет.
    pub fn to_line(&self) -> String {
        let members: Vec<_> = self.members.as_slice().iter().map(Label::as_str).collect();
        [
            &self.cert_v.get().to_string(),
            self.chain_id.as_str(),
            self.op_id.0.as_str(),
            &self.epoch.get().to_string(),
            &self.bound_map.get().to_string(),
            &members.len().to_string(),
            &members.join("/"),
            self.decider.as_str(),
            self.issuer.as_str(),
            self.verdict.code(),
            &self.expiry.height().0.get().to_string(),
            &self.height.0.get().to_string(),
            self.basis_ref.as_str(),
            self.evidence_class.code(),
            self.proof_ref.as_str(),
        ]
        .join("/")
    }
}

/// Сравнение с повторной записью ловит лишнее поле, знак и ведущий ноль, поэтому отдельных проверок на них нет.
fn read<T>(
    line: &str,
    parse: impl FnOnce(&mut Fields) -> Result<T, FormError>,
    write: impl FnOnce(&T) -> String,
) -> Result<T, FormError> {
    if line.len() > LINE_MAX {
        return Err(FormError::Line);
    }
    let value = parse(&mut Fields(line.split('/')))?;
    if write(&value) == line {
        Ok(value)
    } else {
        Err(FormError::Line)
    }
}

struct Fields<'a>(std::str::Split<'a, char>);

impl Fields<'_> {
    fn next(&mut self) -> Result<&str, FormError> {
        self.0.next().ok_or(FormError::Line)
    }

    fn integer(&mut self) -> Result<u64, FormError> {
        self.next()?.parse().map_err(|_| FormError::Number)
    }

    fn number(&mut self) -> Result<Number, FormError> {
        Number::new(self.integer()?)
    }

    fn version(&mut self) -> Result<Version, FormError> {
        Version::new(self.integer()?)
    }

    fn expiry(&mut self) -> Result<Expiry, FormError> {
        Expiry::new(Height(self.number()?))
    }

    fn label(&mut self) -> Result<Label, FormError> {
        Label::new(self.next()?)
    }

    fn chain(&mut self, expected: &Label) -> Result<Label, FormError> {
        let chain = self.label()?;
        if chain == *expected {
            Ok(chain)
        } else {
            Err(FormError::Chain)
        }
    }

    fn labels(&mut self) -> Result<List<Label>, FormError> {
        let count = self.integer()?;
        List::new((0..count).map(|_| self.label()).collect::<Result<_, _>>()?)
    }

    fn code<C: Code>(&mut self) -> Result<C, FormError> {
        C::from_code(self.next()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::{Kind, Mode, Priority};

    const K1: &str = "N/1/TRANSFER/A/B/25/50/K1/0/Standard/MODEL/1";
    const K3: &str = "1/A/1/0/PREPARE/PA/IA";
    const K4: &str = "1/N/X/2/5/2/A/B/D/A/PREPARED/50/17/PA/TEST/TA";
    const K5_COMMIT: &str = "1/N/X/2/5/2/A/B/D/D/COMMIT/50/40/BOTH/TEST/TC";
    const K5_ABORT: &str = "1/N/X/2/5/2/A/B/D/D/ABORT/50/51/LATE/TEST/TF";

    fn label(text: &str) -> Label {
        Label::new(text).unwrap()
    }

    fn number(value: u64) -> Number {
        Number::new(value).unwrap()
    }

    fn one() -> Version {
        Version::new(1).unwrap()
    }

    fn expiry(value: u64) -> Expiry {
        Expiry::new(Height(number(value))).unwrap()
    }

    fn k1(line: &str) -> Result<Intent, FormError> {
        Intent::read(line, &label("N"), Profile::M1)
    }

    fn k4(line: &str) -> Result<Evidence, FormError> {
        Evidence::read(line, &label("N"))
    }

    fn k5(line: &str) -> Result<Decision, FormError> {
        Decision::read(line, &label("N"))
    }

    type Check = fn(&str) -> Result<(), FormError>;

    /// Образец и чтение его вида.
    const SAMPLES: [(&str, Check); 5] = [
        (K1, |line| k1(line).map(drop)),
        (K3, |line| JournalLine::read(line).map(drop)),
        (K4, |line| k4(line).map(drop)),
        (K5_COMMIT, |line| k5(line).map(drop)),
        (K5_ABORT, |line| k5(line).map(drop)),
    ];

    /// Принятая строка, в которой заменено одно поле.
    fn with(line: &str, field: usize, value: &str) -> String {
        let mut fields: Vec<_> = line.split('/').collect();
        fields[field] = value;
        fields.join("/")
    }

    #[test]
    fn k1_gives_every_field() {
        let amount = |units| Amount::new(Profile::M1, units).unwrap();
        let expected = IntentFields {
            chain_id: label("N"),
            intent_v: one(),
            kind: Kind::Transfer,
            source: label("A"),
            recipient: label("B"),
            amount: amount(25),
            expiry: expiry(50),
            replay_key: label("K1"),
            fee_limit: amount(0),
            priority: Priority::Standard,
            mode: Mode::Model,
            protection_v: one(),
        };
        let intent = k1(K1).unwrap();
        assert_eq!(intent.fields(), &expected);
        assert_eq!(intent.to_line(), K1);
        let m3 = Intent::read(K1, &label("N"), Profile::M3).unwrap();
        assert_eq!(m3.fields().amount.profile(), Profile::M3);
    }

    #[test]
    fn k3_gives_every_field() {
        let expected = JournalLine {
            store_v: one(),
            owner: label("A"),
            seq: Seq::new(number(1)).unwrap(),
            record_kind: RecordKind::Prepare,
            payload_ref: label("PA"),
            integrity_ref: label("IA"),
        };
        assert_eq!(JournalLine::read(K3).unwrap(), expected);
        assert_eq!(expected.to_line(), K3);
        let later = JournalLine::read("1/A/8/7/APPLY/PA/IA").unwrap();
        assert_eq!(
            (later.seq.number(), later.seq.prev()),
            (number(8), number(7))
        );
    }

    #[test]
    fn k4_and_k5_give_every_field() {
        fn expected<V>(
            verdict: V,
            issuer: &str,
            height: u64,
            basis: &str,
            proof: &str,
        ) -> Certificate<V> {
            Certificate {
                cert_v: one(),
                chain_id: label("N"),
                op_id: OpId(label("X")),
                epoch: number(2),
                bound_map: number(5),
                members: List::new(vec![label("A"), label("B")]).unwrap(),
                decider: label("D"),
                issuer: label(issuer),
                verdict,
                expiry: expiry(50),
                height: Height(number(height)),
                basis_ref: label(basis),
                evidence_class: EvidenceClass::Test,
                proof_ref: label(proof),
            }
        }
        let prepared = expected(Prepared::Prepared, "A", 17, "PA", "TA");
        let commit = expected(Outcome::Commit, "D", 40, "BOTH", "TC");
        let abort = expected(Outcome::Abort, "D", 51, "LATE", "TF");
        assert_eq!((k4(K4), prepared.to_line()), (Ok(prepared), K4.to_owned()));
        assert_eq!(
            (k5(K5_COMMIT), commit.to_line()),
            (Ok(commit), K5_COMMIT.to_owned())
        );
        assert_eq!(
            (k5(K5_ABORT), abort.to_line()),
            (Ok(abort), K5_ABORT.to_owned())
        );
    }

    /// Вид называет вызывающий: чужой вид не читается, хотя полей столько же.
    #[test]
    fn a_line_of_another_kind_is_refused() {
        assert_eq!(k4(K5_COMMIT), Err(FormError::Code));
        assert_eq!(k4(K5_ABORT), Err(FormError::Code));
        assert_eq!(k5(K4), Err(FormError::Code));
    }

    /// Одна ошибка формы в каждом поле каждого образца, лишнее и пропущенное поле.
    #[test]
    fn one_error_in_any_field_is_refused() {
        for (sample, check) in SAMPLES {
            assert_eq!(check(sample), Ok(()));
            let fields: Vec<_> = sample.split('/').collect();
            for (i, field) in fields.iter().enumerate() {
                let swapped: String = field
                    .chars()
                    .map(|c| {
                        if c.is_uppercase() {
                            c.to_ascii_lowercase()
                        } else {
                            c.to_ascii_uppercase()
                        }
                    })
                    .collect();
                let mut bad = vec![
                    String::new(),
                    format!(" {field}"),
                    format!("{field} "),
                    format!("{field}\n"),
                    format!("{field}Б"),
                ];
                if field.parse::<u64>().is_ok() {
                    bad.extend([
                        format!("0{field}"),
                        format!("+{field}"),
                        format!("-{field}"),
                        format!("{field}.5"),
                        "1000000000000".to_owned(),
                    ]);
                } else {
                    bad.push(swapped);
                }
                for value in bad {
                    let line = with(sample, i, &value);
                    assert!(check(&line).is_err(), "принята {line:?}");
                }
                let missing: Vec<_> = fields
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, f)| *f)
                    .collect();
                assert!(
                    check(&missing.join("/")).is_err(),
                    "нет поля {i} в {sample}"
                );
            }
            for line in [
                format!("{sample}/"),
                format!("{sample}/A"),
                format!("/{sample}"),
            ] {
                assert!(check(&line).is_err(), "принята {line:?}");
            }
        }
    }

    /// Запрещённое значение поля, верное по символам: образец, поле, значение, причина.
    #[test]
    fn a_wrong_value_is_refused_for_its_reason() {
        use FormError::{Chain, Code, Prev, Version, Zero};
        let [intent, journal, evidence, commit, _] = SAMPLES;
        for ((sample, check), field, value, reason) in [
            (intent, 0, "N2", Chain),
            (intent, 1, "2", Version),
            (intent, 2, "CLOSE", Code),
            (intent, 5, "0", Zero),
            (intent, 6, "0", Zero),
            (intent, 9, "STANDARD", Code),
            (intent, 10, "TEST", Code),
            (intent, 11, "2", Version),
            (journal, 0, "2", Version),
            (journal, 2, "0", Zero),
            (journal, 2, "2", Prev),
            (journal, 3, "1", Prev),
            (journal, 4, "WINDOW", Code),
            (evidence, 0, "2", Version),
            (evidence, 1, "N2", Chain),
            (evidence, 5, "0", FormError::List),
            (evidence, 7, "A", FormError::List),
            (evidence, 10, "REFUSE", Code),
            (evidence, 11, "0", Zero),
            (evidence, 14, "REAL", Code),
            (commit, 0, "2", Version),
            (commit, 1, "N2", Chain),
            (commit, 7, "A", FormError::List),
            (commit, 10, "PENDING", Code),
            (commit, 11, "0", Zero),
            (commit, 13, "", FormError::Label),
            (commit, 14, "REAL", Code),
        ] {
            assert_eq!(check(sample), Ok(()));
            let line = with(sample, field, value);
            assert_eq!(check(&line), Err(reason), "{line}");
        }
    }

    #[test]
    fn length_limits() {
        let (l32, l33) = ("A".repeat(32), "A".repeat(33));
        for ((sample, check), field) in SAMPLES.into_iter().zip([7, 5, 13, 13, 13]) {
            assert_eq!(check(&with(sample, field, &l32)), Ok(()));
            assert_eq!(check(&with(sample, field, &l33)), Err(FormError::Label));
        }
        let members = |count: u8| {
            (0..count)
                .map(|i| ((b'A' + i) as char).to_string())
                .collect::<Vec<_>>()
                .join("/")
        };
        for ((sample, check), verdict) in [(SAMPLES[2], "PREPARED"), (SAMPLES[3], "COMMIT")] {
            assert!(sample.contains(verdict));
            let line = |count, map: &str, basis: &str, proof: &str| {
                format!(
                    "1/N/X/2/{map}/{count}/{}/{l32}/{l32}/{verdict}/50/17/{basis}/TEST/{proof}",
                    members(count)
                )
            };
            assert_eq!(check(&line(16, "5", "PA", "TA")), Ok(()));
            assert_eq!(check(&line(17, "5", "PA", "TA")), Err(FormError::List));
            // Каждое поле в своих пределах, длину набирает метка первого участника.
            let base = with(&line(16, "999999999999", &l32, &l32), 2, &l32);
            let long = |extra: usize| with(&base, 6, &"A".repeat(1 + extra));
            let extra = LINE_MAX - long(0).len();
            assert_eq!((long(extra).len(), check(&long(extra))), (256, Ok(())));
            assert!(1 + extra < 32);
            assert_eq!(
                (long(extra + 1).len(), check(&long(extra + 1))),
                (257, Err(FormError::Line))
            );
        }
    }

    /// Эти факты решают состояние, полномочие или приём, а не чтение.
    #[test]
    fn reading_leaves_facts_to_the_state() {
        let [intent, journal, evidence, commit, _] = SAMPLES;
        for ((sample, check), field, value) in [
            (intent, 4, "A"),
            (intent, 8, "999999999999"),
            (evidence, 9, "C"),
            (evidence, 12, "51"),
            (evidence, 13, "UNKNOWN"),
            (journal, 4, "BIND"),
            (commit, 9, "A"),
            (evidence, 3, "0"),
            (evidence, 4, "0"),
            (evidence, 12, "0"),
            (commit, 12, "0"),
        ] {
            assert_eq!(check(&with(sample, field, value)), Ok(()));
        }
        let reversed = with(&with(K4, 6, "B"), 7, "A");
        assert_eq!(
            k4(&reversed).unwrap().members.as_slice(),
            [label("B"), label("A")]
        );
    }
}
