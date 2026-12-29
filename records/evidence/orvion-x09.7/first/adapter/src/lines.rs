//! JSON задания и ответа. Значения — тот же `Json`, что у образцов. В договоре нет дробей и `true`.

use crate::json::Json;

pub fn show(value: &Json) -> String {
    let list = |items: &mut dyn Iterator<Item = String>| items.collect::<Vec<_>>().join(",");
    match value {
        Json::Null => "null".into(),
        Json::Number(number) => number.to_string(),
        Json::Text(text) => {
            let mut out = String::from('"');
            for c in text.chars() {
                match c {
                    '"' | '\\' => out.extend(['\\', c]),
                    c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        Json::List(items) => format!("[{}]", list(&mut items.iter().map(show))),
        Json::Map(fields) => {
            let field =
                |(n, v): &(String, Json)| format!("{}:{}", show(&Json::Text(n.clone())), show(v));
            format!("{{{}}}", list(&mut fields.iter().map(field)))
        }
    }
}

pub fn parse(input: &str) -> Option<Json> {
    let mut rest = input;
    let value = value(&mut rest, 0)?;
    rest.trim().is_empty().then_some(value)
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

fn unit(chars: &mut std::str::Chars<'_>) -> Option<u32> {
    (0..4).try_fold(0, |n, _| Some(n * 16 + chars.next()?.to_digit(16)?))
}

/// Текст после открывающей кавычки.
fn text(rest: &mut &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = rest.chars();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => out.push(match chars.next()? {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'b' => '\u{8}',
                'f' => '\u{c}',
                'u' => {
                    let mut code = unit(&mut chars)?;
                    if (0xd800..0xdc00).contains(&code) {
                        (chars.next()? == '\\' && chars.next()? == 'u').then_some(())?;
                        let low = unit(&mut chars)?.checked_sub(0xdc00)?;
                        code = 0x10000 + ((code - 0xd800) << 10) + low;
                    }
                    char::from_u32(code)?
                }
                other => other,
            }),
            c => out.push(c),
        }
    }
    *rest = chars.as_str();
    Some(out)
}

fn value(rest: &mut &str, depth: u8) -> Option<Json> {
    if depth > 16 {
        return None;
    }
    if eat(rest, '"') {
        text(rest).map(Json::Text)
    } else if eat(rest, '[') {
        let mut items = Vec::new();
        while !eat(rest, ']') {
            (items.is_empty() || eat(rest, ',')).then_some(())?;
            items.push(value(rest, depth + 1)?);
        }
        Some(Json::List(items))
    } else if eat(rest, '{') {
        let mut fields = Vec::new();
        while !eat(rest, '}') {
            ((fields.is_empty() || eat(rest, ',')) && eat(rest, '"')).then_some(())?;
            let name = text(rest)?;
            eat(rest, ':').then_some(())?;
            fields.push((name, value(rest, depth + 1)?));
        }
        Some(Json::Map(fields))
    } else if let Some(after) = rest.strip_prefix("null") {
        *rest = after;
        Some(Json::Null)
    } else {
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let (digits, after) = rest.split_at(end);
        *rest = after;
        digits.parse().ok().map(Json::Number)
    }
}
