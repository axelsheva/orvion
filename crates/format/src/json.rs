//! Чтение файлов образцов в тестах. Только то, что в них есть: без дробей, `true` и `false`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Json {
    Null,
    Number(u64),
    Text(String),
    List(Vec<Json>),
    /// Порядок полей сохранён: он часть сверки.
    Map(Vec<(String, Json)>),
}

impl Json {
    pub fn read(text: &str) -> Self {
        let mut rest = text;
        let value = value(&mut rest);
        assert_eq!(rest.trim(), "", "лишний текст");
        value
    }

    /// Поля по порядку. Запись с именем `""` раскрывают на месте.
    pub fn record<const N: usize>(fields: [(&str, Json); N]) -> Self {
        let mut out = Vec::new();
        for (name, value) in fields {
            match value {
                Self::Map(inner) if name.is_empty() => out.extend(inner),
                value => out.push((name.to_owned(), value)),
            }
        }
        Self::Map(out)
    }

    /// Те же поля по алфавиту: для образца, где они показаны не в порядке байтов.
    pub fn sorted(&self) -> Self {
        match self {
            Self::List(items) => Self::List(items.iter().map(Self::sorted).collect()),
            Self::Map(fields) => {
                let mut fields: Vec<_> = fields
                    .iter()
                    .map(|(name, value)| (name.clone(), value.sorted()))
                    .collect();
                fields.sort_by(|a, b| a.0.cmp(&b.0));
                Self::Map(fields)
            }
            other => other.clone(),
        }
    }

    /// Больше ста байт в образцах заменены длиной и SHA-256.
    pub fn bytes(bytes: &[u8]) -> Self {
        let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
        Self::Text(if bytes.len() > 100 {
            let digest = crate::hash(bytes[0], &bytes[1..]);
            format!("{} байт, SHA-256 {}", bytes.len(), hex(&digest))
        } else {
            hex(bytes)
        })
    }

    pub fn at(&self, name: &str) -> &Self {
        let Self::Map(fields) = self else {
            panic!("не запись")
        };
        &fields
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("нет поля {name}"))
            .1
    }

    pub fn map(&self) -> &[(String, Json)] {
        let Self::Map(fields) = self else {
            panic!("не запись")
        };
        fields
    }

    pub fn list(&self) -> &[Json] {
        let Self::List(items) = self else {
            panic!("не список")
        };
        items
    }

    pub fn text(&self) -> &str {
        let Self::Text(text) = self else {
            panic!("не текст")
        };
        text
    }

    pub fn number(&self) -> usize {
        let Self::Number(number) = self else {
            panic!("не число")
        };
        usize::try_from(*number).unwrap()
    }

    /// Длинные байты лежат списком кусков.
    pub fn hex(&self) -> Vec<u8> {
        if let Self::List(pieces) = self {
            return pieces.iter().flat_map(Self::hex).collect();
        }
        let digits = self.text().as_bytes();
        assert_eq!(digits.len() % 2, 0);
        let digit = |b: u8| char::from(b).to_digit(16).unwrap() as u8;
        digits
            .chunks(2)
            .map(|p| digit(p[0]) << 4 | digit(p[1]))
            .collect()
    }
}

fn eat(rest: &mut &str, mark: char) -> bool {
    *rest = rest.trim_start();
    match rest.strip_prefix(mark) {
        Some(after) => {
            *rest = after;
            true
        }
        None => false,
    }
}

fn text(rest: &mut &str) -> String {
    let (text, after) = rest.split_once('"').expect("строка не закрыта");
    assert!(!text.contains('\\'), "экранирования в образцах нет");
    *rest = after;
    text.to_owned()
}

fn value(rest: &mut &str) -> Json {
    if eat(rest, '"') {
        Json::Text(text(rest))
    } else if eat(rest, '[') {
        let mut items = Vec::new();
        while !eat(rest, ']') {
            assert!(items.is_empty() || eat(rest, ','));
            items.push(value(rest));
        }
        Json::List(items)
    } else if eat(rest, '{') {
        let mut fields = Vec::new();
        while !eat(rest, '}') {
            assert!((fields.is_empty() || eat(rest, ',')) && eat(rest, '"'));
            let name = text(rest);
            assert!(eat(rest, ':'));
            fields.push((name, value(rest)));
        }
        Json::Map(fields)
    } else if let Some(after) = rest.strip_prefix("null") {
        *rest = after;
        Json::Null
    } else {
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let (digits, after) = rest.split_at(end);
        *rest = after;
        Json::Number(digits.parse().expect("не число"))
    }
}
