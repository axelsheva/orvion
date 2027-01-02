//! Чтение и запись по порядку: docs/d2/format.md#rules.

use types::Label;

/// Вид отказа. Чтение называет первое нарушение и не меняет состояния: оно возвращает значение или отказ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Байты кончились раньше записи.
    Cut,
    /// После записи остались байты.
    Extra,
    /// Число, длина или размер вне предела.
    Limit,
    /// Кода нет в таблице.
    Code,
    Label,
    Version,
    /// Элементы списка стоят не по порядку или повторяются.
    Order,
    /// Поля одной записи противоречат друг другу.
    Link,
}

/// Непрочитанный остаток входа. Взять можно только то, что есть, поэтому длина из данных память не займёт.
pub struct Input<'a> {
    bytes: &'a [u8],
    /// Сколько байт оставалось после каждой чужой версии или алгоритма. `None` — чужое отвергают.
    foreign: Option<Vec<usize>>,
}

impl<'a> Input<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            foreign: None,
        }
    }

    pub(crate) fn rest(&self) -> &'a [u8] {
        self.bytes
    }

    /// Чужую версию не отвергать, а записать. Ноль — не версия.
    fn notes_foreign(&mut self, field: &[u8]) -> bool {
        match &mut self.foreign {
            Some(places) if field.iter().any(|byte| *byte != 0) => {
                places.push(self.bytes.len());
                true
            }
            _ => false,
        }
    }

    /// Поле, у которого сейчас одно верное значение.
    pub(crate) fn only(
        &mut self,
        known: &[u8],
        versioned: bool,
        refusal: Refusal,
    ) -> Result<(), Refusal> {
        let field = self.take(known.len())?;
        if field == known || versioned && self.notes_foreign(field) {
            Ok(())
        } else {
            Err(refusal)
        }
    }

    /// Следующий байт. Он остаётся во входе.
    pub(crate) fn first(&self) -> Option<u8> {
        self.bytes.first().copied()
    }

    pub(crate) fn take(&mut self, count: usize) -> Result<&'a [u8], Refusal> {
        let (taken, rest) = self.bytes.split_at_checked(count).ok_or(Refusal::Cut)?;
        self.bytes = rest;
        Ok(taken)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], Refusal> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }
}

/// Значение с одним видом в байтах. Неверное значение создать нельзя, поэтому запись не отказывает.
pub trait Wire: Sized {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal>;
    fn put(&self, out: &mut Vec<u8>);
    /// Поля с именами из описания: их сверяют с образцами.
    #[cfg(test)]
    fn show(&self) -> crate::json::Json;
}

/// Вариант, код которого стоит первым.
pub trait Coded: Wire {
    const CODES: &[u8];
}

/// Прочитать `bytes` до конца.
pub fn read<T: Wire>(bytes: &[u8]) -> Result<T, Refusal> {
    finish(Input::new(bytes)).map(|(value, _)| value)
}

/// То же, но чужие версии и алгоритмы подписи не отвергают. Второе — места, где они кончились.
/// Записать такое значение теми же байтами нельзя: вместо чужого встанет 1.
pub(crate) fn read_foreign<T: Wire>(bytes: &[u8]) -> Result<(T, Vec<usize>), Refusal> {
    let (value, rest) = finish(Input {
        bytes,
        foreign: Some(Vec::new()),
    })?;
    let places = rest.foreign.unwrap_or_default().into_iter();
    Ok((value, places.map(|left| bytes.len() - left).collect()))
}

fn finish<T: Wire>(mut input: Input<'_>) -> Result<(T, Input<'_>), Refusal> {
    let value = T::get(&mut input)?;
    if input.bytes.is_empty() {
        Ok((value, input))
    } else {
        Err(Refusal::Extra)
    }
}

pub fn write<T: Wire>(value: &T) -> Vec<u8> {
    let mut out = Vec::new();
    value.put(&mut out);
    out
}

/// Целое в `WIDTH` байтах, от `LOW` до `HIGH`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Num<const WIDTH: usize, const LOW: u64, const HIGH: u64>(u64);

impl<const WIDTH: usize, const LOW: u64, const HIGH: u64> Num<WIDTH, LOW, HIGH> {
    pub fn new(value: u64) -> Result<Self, Refusal> {
        const { assert!(WIDTH == 8 || WIDTH < 8 && HIGH < 1 << (8 * WIDTH)) };
        if (LOW..=HIGH).contains(&value) {
            Ok(Self(value))
        } else {
            Err(Refusal::Limit)
        }
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl<const WIDTH: usize, const HIGH: u64> From<Num<WIDTH, 1, HIGH>> for Num<WIDTH, 0, HIGH> {
    fn from(value: Num<WIDTH, 1, HIGH>) -> Self {
        Self(value.0)
    }
}

impl<const WIDTH: usize, const LOW: u64, const HIGH: u64> Wire for Num<WIDTH, LOW, HIGH> {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        let mut bytes = [0; 8];
        bytes[8 - WIDTH..].copy_from_slice(input.take(WIDTH)?);
        Self::new(u64::from_be_bytes(bytes))
    }

    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0.to_be_bytes()[8 - WIDTH..]);
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        crate::json::Json::Number(self.0)
    }
}

impl<const N: usize> Wire for [u8; N] {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        input.array()
    }

    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self);
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        crate::json::Json::bytes(self)
    }
}

impl Wire for Label {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        let [length] = input.array()?;
        if !(1..=32).contains(&length) {
            return Err(Refusal::Label);
        }
        let text = std::str::from_utf8(input.take(length.into())?).map_err(|_| Refusal::Label)?;
        Self::new(text).map_err(|_| Refusal::Label)
    }

    fn put(&self, out: &mut Vec<u8>) {
        // Метка не длиннее 32 символов, поэтому длина помещается в байт.
        out.push(self.as_str().len() as u8);
        out.extend_from_slice(self.as_str().as_bytes());
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        crate::json::Json::Text(self.as_str().into())
    }
}

impl<T: Wire> Wire for Box<T> {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        T::get(input).map(Self::new)
    }

    fn put(&self, out: &mut Vec<u8>) {
        self.as_ref().put(out);
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        self.as_ref().show()
    }
}

impl<T: Wire> Wire for Option<T> {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        match input.array()? {
            [0] => Ok(None),
            [1] => T::get(input).map(Some),
            _ => Err(Refusal::Code),
        }
    }

    fn put(&self, out: &mut Vec<u8>) {
        out.push(self.is_some().into());
        if let Some(value) = self {
            value.put(out);
        }
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        self.as_ref().map_or(crate::json::Json::Null, T::show)
    }
}

/// Список от `LOW` до `HIGH` элементов.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List<T, const LOW: u32, const HIGH: u32>(Vec<T>);

impl<T, const LOW: u32, const HIGH: u32> List<T, LOW, HIGH> {
    pub fn new(items: Vec<T>) -> Result<Self, Refusal> {
        match u32::try_from(items.len()) {
            Ok(count) if (LOW..=HIGH).contains(&count) => Ok(Self(items)),
            _ => Err(Refusal::Limit),
        }
    }

    pub fn as_slice(&self) -> &[T] {
        &self.0
    }
}

impl<T: Wire, const LOW: u32, const HIGH: u32> Wire for List<T, LOW, HIGH> {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        let count = u32::from_be_bytes(input.array()?);
        if !(LOW..=HIGH).contains(&count) {
            return Err(Refusal::Limit);
        }
        // Место заранее не берут: число элементов назвал отправитель.
        let mut items = Vec::new();
        for _ in 0..count {
            items.push(T::get(input)?);
        }
        Ok(Self(items))
    }

    fn put(&self, out: &mut Vec<u8>) {
        // Длина не больше `HIGH`, поэтому помещается в u32.
        out.extend_from_slice(&(self.0.len() as u32).to_be_bytes());
        for item in &self.0 {
            item.put(out);
        }
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        crate::json::Json::List(self.0.iter().map(T::show).collect())
    }
}

/// Правило, которое связывает поля одной записи или элементы одного списка.
pub trait Rule {
    fn check(&self) -> Result<(), Refusal>;
}

/// Поля согласованы.
pub fn link(holds: bool) -> Result<(), Refusal> {
    if holds { Ok(()) } else { Err(Refusal::Link) }
}

/// Элементы стоят по порядку и не повторяются.
pub fn order(holds: bool) -> Result<(), Refusal> {
    if holds { Ok(()) } else { Err(Refusal::Order) }
}

/// Значение, у которого правило выполнено. Изменить его нельзя, только собрать заново.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Valid<T>(T);

impl<T: Rule> Valid<T> {
    pub fn new(value: T) -> Result<Self, Refusal> {
        value.check()?;
        Ok(Self(value))
    }
}

impl<T> std::ops::Deref for Valid<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Wire + Rule> Wire for Valid<T> {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        Self::new(T::get(input)?)
    }

    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        self.0.show()
    }
}

/// Запись: поля подряд в порядке таблицы. Имя `""` — вложенные поля без своего имени.
macro_rules! record {
    ($($(#[$meta:meta])* $name:ident { $($label:literal $field:ident: $kind:ty,)* })*) => {$(
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name {
            $(pub $field: $kind,)*
        }

        impl $crate::wire::Wire for $name {
            // Поля читают в порядке записи этого выражения.
            fn get(_input: &mut $crate::wire::Input<'_>) -> Result<Self, $crate::wire::Refusal> {
                Ok(Self { $($field: <$kind as $crate::wire::Wire>::get(_input)?,)* })
            }

            fn put(&self, _out: &mut Vec<u8>) {
                $($crate::wire::Wire::put(&self.$field, _out);)*
            }

            #[cfg(test)]
            fn show(&self) -> $crate::json::Json {
                $crate::json::Json::record([$(($label, $crate::wire::Wire::show(&self.$field)),)*])
            }
        }
    )*};
}

/// Код: один байт, только значения из таблицы.
macro_rules! code {
    ($($(#[$meta:meta])* $name:ident { $($byte:literal $case:ident $label:literal,)* })*) => {$(
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($case = $byte,)*
        }

        impl $crate::wire::Wire for $name {
            fn get(input: &mut $crate::wire::Input<'_>) -> Result<Self, $crate::wire::Refusal> {
                match input.array()? {
                    $([$byte] => Ok(Self::$case),)*
                    _ => Err($crate::wire::Refusal::Code),
                }
            }

            fn put(&self, out: &mut Vec<u8>) {
                out.push(*self as u8);
            }

            #[cfg(test)]
            fn show(&self) -> $crate::json::Json {
                $crate::json::Json::Text(match self { $(Self::$case => $label,)* }.into())
            }
        }
    )*};
}

/// Вариант: код, затем поля этого кода.
macro_rules! variant {
    ($($(#[$meta:meta])* $name:ident { $($byte:literal $case:ident($kind:ty) $label:literal,)* })*) => {$(
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum $name {
            $($case($kind),)*
        }

        impl $crate::wire::Coded for $name {
            const CODES: &[u8] = &[$($byte),*];
        }

        impl $crate::wire::Wire for $name {
            fn get(input: &mut $crate::wire::Input<'_>) -> Result<Self, $crate::wire::Refusal> {
                match input.array()? {
                    $([$byte] => <$kind as $crate::wire::Wire>::get(input).map(Self::$case),)*
                    _ => Err($crate::wire::Refusal::Code),
                }
            }

            fn put(&self, out: &mut Vec<u8>) {
                match self {
                    $(Self::$case(fields) => {
                        out.push($byte);
                        $crate::wire::Wire::put(fields, out);
                    })*
                }
            }

            #[cfg(test)]
            fn show(&self) -> $crate::json::Json {
                match self {
                    $(Self::$case(fields) => $crate::json::Json::List(vec![
                        $crate::json::Json::Text($label.into()),
                        $crate::wire::Wire::show(fields),
                    ]),)*
                }
            }
        }
    )*};
}

/// Поле, у которого сейчас одно верное значение. Последнее — может ли оно расти в новой версии.
macro_rules! only {
    ($($(#[$meta:meta])* $name:ident = $bytes:literal, $refusal:ident, $versioned:literal;)*) => {$(
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name;

        impl $crate::wire::Wire for $name {
            fn get(input: &mut $crate::wire::Input<'_>) -> Result<Self, $crate::wire::Refusal> {
                input.only($bytes, $versioned, $crate::wire::Refusal::$refusal)?;
                Ok(Self)
            }

            fn put(&self, out: &mut Vec<u8>) {
                out.extend_from_slice($bytes);
            }

            #[cfg(test)]
            fn show(&self) -> $crate::json::Json {
                $crate::json::Json::Number(1)
            }
        }
    )*};
}

pub(crate) use {code, only, record, variant};
