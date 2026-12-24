/// Вид строки. Его называет вызывающий.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    K1,
    K3,
    K4,
    K5,
}

/// Что известно до чтения строки.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub chain_id: &'a str,
    pub profile: &'a str,
}

/// Отказ: причина словами, только для человека.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal(pub String);

/// Поля строки в её порядке: имя поля из документа и текст значения.
pub type Fields = Vec<(&'static str, String)>;

#[derive(Clone, Copy)]
enum Rule<'a> {
    Is(&'a str),
    In(&'static [&'static str]),
    Label,
    Number,
    Positive,
    /// Идёт сразу после `seq` и на единицу меньше.
    Prev,
    /// Длина списка и ровно столько разных меток.
    Members,
}

pub fn read(kind: Kind, context: Context<'_>, line: &str) -> Result<Fields, Refusal> {
    use Rule::{In, Is, Label, Members, Number, Positive, Prev};
    // Пробелы, управляющие и не-ASCII байты отдельно не ищем: их не пропустит ни одно правило поля.
    if line.len() > 256 {
        return Err(Refusal("строка длиннее 256 байт".into()));
    }
    let chain = Is(context.chain_id);
    let certificate = |verdicts| {
        vec![
            ("cert_v", Is("1")),
            ("chain_id", chain),
            ("op_id", Label),
            ("epoch", Number),
            ("bound_map", Number),
            ("members", Members),
            ("decider", Label),
            ("issuer", Label),
            ("verdict", In(verdicts)),
            ("expiry", Positive),
            ("height", Number),
            ("basis_ref", Label),
            ("evidence_class", Is("TEST")),
            ("proof_ref", Label),
        ]
    };
    let schema = match kind {
        Kind::K1 => vec![
            ("chain_id", chain),
            ("intent_v", Is("1")),
            ("kind", Is("TRANSFER")),
            ("source", Label),
            ("recipient", Label),
            ("amount", Positive),
            ("expiry", Positive),
            ("replay_key", Label),
            ("fee_limit", Number),
            ("priority", In(&["Economy", "Standard", "Priority"])),
            ("mode", Is("MODEL")),
            ("protection_v", Is("1")),
        ],
        Kind::K3 => vec![
            ("store_v", Is("1")),
            ("owner", Label),
            ("seq", Positive),
            ("prev", Prev),
            (
                "record_kind",
                In(&[
                    "BIND", "LINK", "DENY", "READ", "PREPARE", "REFUSE", "EVIDENCE", "HEIGHT",
                    "RESULT", "APPLY",
                ]),
            ),
            ("payload_ref", Label),
            ("integrity_ref", Label),
        ],
        Kind::K4 => certificate(&["PREPARED"]),
        Kind::K5 => certificate(&["COMMIT", "ABORT"]),
    };

    let mut parts = line.split('/');
    let mut fields = Fields::new();
    for (name, rule) in schema {
        let refuse = || Refusal(format!("поле {name}: нет или неверно"));
        let text = parts.next().ok_or_else(refuse)?;
        let ok = match rule {
            Is(expected) => text == expected,
            In(allowed) => allowed.contains(&text),
            Label => is_label(text),
            Number => number(text).is_some(),
            Positive => number(text).is_some_and(|n| n > 0),
            Prev => number(text)
                .is_some_and(|prev| fields.last().and_then(|f| number(&f.1)) == Some(prev + 1)),
            Members => {
                let count = number(text)
                    .filter(|n| (1..=16).contains(n))
                    .ok_or_else(refuse)?;
                let mut members = Vec::new();
                for _ in 0..count {
                    let member = parts
                        .next()
                        .filter(|m| is_label(m) && !members.contains(m))
                        .ok_or_else(refuse)?;
                    members.push(member);
                }
                fields.push((name, members.join(",")));
                continue;
            }
        };
        if !ok {
            return Err(refuse());
        }
        fields.push((name, text.to_string()));
    }
    if parts.next().is_some() {
        return Err(Refusal("лишнее поле".into()));
    }
    Ok(fields)
}

fn is_label(text: &str) -> bool {
    text.len() <= 32
        && text.starts_with(|c: char| c.is_ascii_uppercase())
        && text
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// Номер M1: до 12 цифр без знака и ведущих нулей.
fn number(text: &str) -> Option<u64> {
    let canonical = text.len() <= 12
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    // Пустую строку отклоняет parse.
    canonical.then(|| text.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    const K1: &str = "N/1/TRANSFER/A/B/25/50/K1/0/Standard/MODEL/1";
    const K3: &str = "1/A/1/0/PREPARE/PA/IA";
    const K4: &str = "1/N/X/2/5/2/A/B/D/A/PREPARED/50/17/PA/TEST/TA";
    const K5C: &str = "1/N/X/2/5/2/A/B/D/D/COMMIT/50/40/BOTH/TEST/TC";
    const K5A: &str = "1/N/X/2/5/2/A/B/D/D/ABORT/50/51/LATE/TEST/TF";
    const SAMPLES: [(Kind, &str); 5] = [
        (Kind::K1, K1),
        (Kind::K3, K3),
        (Kind::K4, K4),
        (Kind::K5, K5C),
        (Kind::K5, K5A),
    ];
    const CONTEXT: Context<'static> = Context {
        chain_id: "N",
        profile: "M1",
    };

    fn run(kind: Kind, line: &str) -> Result<Fields, Refusal> {
        read(kind, CONTEXT, line)
    }

    fn accepted(kind: Kind, line: &str) {
        let result = run(kind, line);
        assert!(result.is_ok(), "{kind:?} {line:?}: {result:?}");
    }

    fn refused(kind: Kind, line: &str) {
        assert!(run(kind, line).is_err(), "{kind:?} принял {line:?}");
    }

    /// Образец с заменой одного элемента.
    fn with(line: &str, index: usize, value: &str) -> String {
        let mut parts: Vec<&str> = line.split('/').collect();
        parts[index] = value;
        parts.join("/")
    }

    fn pairs(fields: &[(&'static str, &str)]) -> Fields {
        fields.iter().map(|&(n, v)| (n, v.to_string())).collect()
    }

    fn certificate(tail: [&'static str; 5]) -> Fields {
        let [issuer, verdict, height, basis, proof] = tail;
        pairs(&[
            ("cert_v", "1"),
            ("chain_id", "N"),
            ("op_id", "X"),
            ("epoch", "2"),
            ("bound_map", "5"),
            ("members", "A,B"),
            ("decider", "D"),
            ("issuer", issuer),
            ("verdict", verdict),
            ("expiry", "50"),
            ("height", height),
            ("basis_ref", basis),
            ("evidence_class", "TEST"),
            ("proof_ref", proof),
        ])
    }

    #[test]
    fn samples() {
        assert_eq!(
            SAMPLES.map(|(_, line)| line.len()),
            [44, 21, 45, 45, 44],
            "длины из документа"
        );
        let k1 = pairs(&[
            ("chain_id", "N"),
            ("intent_v", "1"),
            ("kind", "TRANSFER"),
            ("source", "A"),
            ("recipient", "B"),
            ("amount", "25"),
            ("expiry", "50"),
            ("replay_key", "K1"),
            ("fee_limit", "0"),
            ("priority", "Standard"),
            ("mode", "MODEL"),
            ("protection_v", "1"),
        ]);
        let k3 = pairs(&[
            ("store_v", "1"),
            ("owner", "A"),
            ("seq", "1"),
            ("prev", "0"),
            ("record_kind", "PREPARE"),
            ("payload_ref", "PA"),
            ("integrity_ref", "IA"),
        ]);
        assert_eq!(run(Kind::K1, K1), Ok(k1));
        assert_eq!(run(Kind::K3, K3), Ok(k3));
        assert_eq!(
            run(Kind::K4, K4),
            Ok(certificate(["A", "PREPARED", "17", "PA", "TA"]))
        );
        assert_eq!(
            run(Kind::K5, K5C),
            Ok(certificate(["D", "COMMIT", "40", "BOTH", "TC"]))
        );
        assert_eq!(
            run(Kind::K5, K5A),
            Ok(certificate(["D", "ABORT", "51", "LATE", "TF"]))
        );
    }

    #[test]
    fn every_element_is_checked() {
        for (kind, line) in SAMPLES {
            for index in 0..line.split('/').count() {
                // Строчная буква и пустое значение неверны в любом месте.
                refused(kind, &with(line, index, "a"));
                refused(kind, &with(line, index, ""));
            }
        }
    }

    #[test]
    fn every_element_has_its_own_error() {
        let k1 = [
            "M", "2", "PAY", "1A", "B-", "025", "0", "K.1", "00", "STANDARD", "NET", "0",
        ];
        let k3 = ["2", "_A", "01", "1", "WINDOW", "1PA", "I-A"];
        let k4 = [
            "2", "M", "1X", "02", "+5", "02", "1A", "B+", "d", "_A", "COMMIT", "0", "-1", "P-A",
            "NET", "T.A",
        ];
        let k5 = [
            "0", "NN", "_X", "-2", "05", "0", "a", "1B", "1D", "D-", "PREPARED", "050", "4.0",
            "1BOTH", "Test", "tc",
        ];
        let tables: [(Kind, &str, &[&str]); 5] = [
            (Kind::K1, K1, &k1),
            (Kind::K3, K3, &k3),
            (Kind::K4, K4, &k4),
            (Kind::K5, K5C, &k5),
            (Kind::K5, K5A, &k5),
        ];
        for (kind, line, bad) in tables {
            assert_eq!(line.split('/').count(), bad.len());
            for (index, value) in bad.iter().enumerate() {
                refused(kind, &with(line, index, value));
            }
        }
    }

    #[test]
    fn shape() {
        for (kind, line) in SAMPLES {
            let (head, _) = line.rsplit_once('/').unwrap();
            let (_, tail) = line.split_once('/').unwrap();
            for bad in [
                format!("{line}/A"),
                format!("{line}/"),
                format!("/{line}"),
                head.to_string(),
                tail.to_string(),
                format!(" {line}"),
                format!("{line} "),
                format!("{line}\n"),
                format!("{line}\r\n"),
                format!("{line}\0"),
                format!("{line}\u{7f}"),
                format!("{line}Я"),
                line.replacen('/', "//", 1),
                line.replacen('/', "\\", 1),
                String::new(),
                "/".to_string(),
            ] {
                refused(kind, &bad);
            }
        }
    }

    #[test]
    fn document_deviations() {
        refused(Kind::K1, "N/1/TRANSFER/A/B/025/50/K1/0/Standard/MODEL/1");
        refused(Kind::K1, &with(K1, 0, "M")); // другая сеть
        refused(Kind::K1, &with(K1, 1, "2")); // версия 2
        refused(Kind::K1, "N/1/TRANSFER/A/B/25/50/K1/0/Standard/MODEL");
        for amount in ["0", "-25", "2.5", "2,5", "1000000000000"] {
            refused(Kind::K1, &with(K1, 5, amount));
        }
        refused(Kind::K3, "1/A/1/1/PREPARE/PA/IA");
        refused(Kind::K3, "1/A/1/0/PREPARE/PA"); // оборвана после PA
        refused(Kind::K3, "1/A/1/0/PREPARE/PA/");
        refused(Kind::K4, "1/N/X/2/5/2/A/A/D/A/PREPARED/50/17/PA/TEST/TA");
        refused(Kind::K5, "1/N/X/2/5/2/A/A/D/D/COMMIT/50/40/BOTH/TEST/TC");
        refused(Kind::K5, "1/N/X/2/5/2/A/B/D/D/ABORT/50/51//TEST/TF");
        refused(Kind::K5, "1/N/X/2/5/2/A/B/D/D/ABORT/50/51/TEST/TF");
    }

    #[test]
    fn list_count() {
        for (kind, line) in [(Kind::K4, K4), (Kind::K5, K5C)] {
            for count in ["0", "1", "3", "02", "17", "999999999999"] {
                refused(kind, &with(line, 5, count));
            }
            // Список из 1, 16 и 17 коротких меток: строка остаётся короче 256 байт.
            let list = |n: usize| {
                let names: Vec<String> = (0..n).map(|i| format!("M{i}")).collect();
                with(line, 5, &n.to_string()).replacen("A/B", &names.join("/"), 1)
            };
            accepted(kind, &list(1));
            accepted(kind, &list(16));
            assert!(list(17).len() <= 256);
            refused(kind, &list(17));
            refused(kind, &with(line, 5, "0").replacen("A/B/", "", 1));
        }
    }

    #[test]
    fn label_length() {
        let places: [(Kind, &str, &[usize]); 4] = [
            (Kind::K1, K1, &[3, 4, 7]),
            (Kind::K3, K3, &[1, 5, 6]),
            (Kind::K4, K4, &[2, 6, 7, 8, 9, 13, 15]),
            (Kind::K5, K5C, &[2, 6, 7, 8, 9, 13, 15]),
        ];
        let fits = format!("A{}", "_".repeat(31));
        let long = format!("A{}", "9".repeat(32));
        for (kind, line, indexes) in places {
            for &index in indexes {
                accepted(kind, &with(line, index, &fits));
                refused(kind, &with(line, index, &long));
            }
        }
        // Сеть сравнивается с сетью вызывающего, в том числе на пределе метки.
        let context = Context {
            chain_id: &fits,
            profile: "M1",
        };
        assert!(read(Kind::K1, context, &with(K1, 0, &fits)).is_ok());
        assert!(read(Kind::K1, context, K1).is_err());
    }

    #[test]
    fn line_length() {
        for (kind, line) in [(Kind::K4, K4), (Kind::K5, K5C)] {
            let names: Vec<String> = (0..6).map(|i| format!("M{i:0>31}")).collect();
            let wide = with(line, 5, "6").replacen("A/B", &names.join("/"), 1);
            let (head, _) = wide.rsplit_once('/').unwrap();
            let sized = |total: usize| format!("{head}/{}", "P".repeat(total - head.len() - 1));
            assert_eq!(sized(256).len(), 256);
            accepted(kind, &sized(256));
            assert_eq!(sized(257).len(), 257);
            refused(kind, &sized(257));
        }
    }

    #[test]
    fn number_limits() {
        const MAX: &str = "999999999999";
        const OVER: &str = "1000000000000";
        for (kind, line, indexes) in [
            (Kind::K1, K1, &[5, 6, 8][..]),
            (Kind::K4, K4, &[3, 4, 11, 12][..]),
            (Kind::K5, K5C, &[3, 4, 11, 12][..]),
        ] {
            for &index in indexes {
                accepted(kind, &with(line, index, MAX));
                refused(kind, &with(line, index, OVER));
            }
        }
        accepted(Kind::K3, "1/A/999999999999/999999999998/PREPARE/PA/IA");
        refused(Kind::K3, "1/A/1000000000000/999999999999/PREPARE/PA/IA");
    }

    #[test]
    fn left_to_state_and_authority() {
        for line in [
            with(K1, 5, "26"),
            with(K1, 5, "101"),
            with(K1, 4, "A"),
            with(&with(K1, 5, "999999999999"), 8, "999999999999"),
            with(K1, 9, "Economy"),
            with(K1, 9, "Priority"),
        ] {
            accepted(Kind::K1, &line);
        }
        for code in [
            "BIND", "LINK", "DENY", "READ", "PREPARE", "REFUSE", "EVIDENCE", "HEIGHT", "RESULT",
            "APPLY",
        ] {
            // Любой владелец пишет любой вид: право проверяет не чтение.
            accepted(Kind::K3, &format!("1/Z/7/6/{code}/PA/IA"));
        }
        for (kind, line) in [(Kind::K4, K4), (Kind::K5, K5C), (Kind::K5, K5A)] {
            for index in [3, 4, 12] {
                accepted(kind, &with(line, index, "0"));
            }
            accepted(kind, &with(line, 9, "Z")); // чужой issuer
            accepted(kind, &with(line, 11, "49")); // другой срок
            accepted(kind, &with(line, 12, "99")); // высота позже срока
            accepted(kind, &with(line, 13, "OTHER")); // цель ссылки не ищут
            let swapped = line.replacen("A/B", "B/A", 1);
            assert_eq!(run(kind, &swapped).unwrap()[5].1, "B,A");
        }
        // Повтор той же TA: чтение не хранит состояние.
        assert_eq!(run(Kind::K4, K4), run(Kind::K4, K4));
        // K3 не зависит от сети вызывающего.
        let other = Context {
            chain_id: "OTHER",
            profile: "M1",
        };
        assert!(read(Kind::K3, other, K3).is_ok());
    }
}
