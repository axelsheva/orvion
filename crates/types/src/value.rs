//! Пределы M1: docs/d2/records.md#profile. Профили: docs/d3/a10-ledger.md#numbers.

use std::cmp::Ordering;

/// Наибольший номер и наибольшая сумма в M1 и M3.
pub const MAX: u64 = 999_999_999_999;
const LABEL_MAX: usize = 32;
const LIST_MAX: usize = 16;

/// Вход не является значением модели. Ответ на него — «отказ формы».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormError {
    Label,
    Number,
    Version,
    List,
    /// Сумма перевода, срок или номер записи равны нулю.
    Zero,
    /// Лимит комиссии задан в другом профиле, чем сумма.
    Profile,
    /// Сеть не та, которую назвал вызывающий.
    Chain,
    /// Кода нет в перечислении.
    Code,
    /// `prev` не равен `seq` − 1.
    Prev,
    /// Строка длиннее предела, короче записи или не равна своей повторной записи.
    Line,
}

/// Метка: от 1 до 32 символов, первый — заглавная буква, дальше заглавные буквы, цифры и `_`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Label(String);

impl Label {
    pub fn new(text: &str) -> Result<Self, FormError> {
        let tail = |b: &u8| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_';
        match text.as_bytes() {
            [first, rest @ ..]
                if first.is_ascii_uppercase()
                    && rest.len() < LABEL_MAX
                    && rest.iter().all(tail) =>
            {
                Ok(Self(text.to_owned()))
            }
            _ => Err(FormError::Label),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Ссылка X на намерение. Соответствие ссылки и содержания проверяет `ledger`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OpId(pub Label);

/// Номер от 0 до [`MAX`]: карта, эпоха, позиция журнала.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Number(u64);

impl Number {
    pub fn new(value: u64) -> Result<Self, FormError> {
        if value <= MAX {
            Ok(Self(value))
        } else {
            Err(FormError::Number)
        }
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

/// Подтверждённая высота. С тактом не сравнивается.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Height(pub Number);

/// Срок X: высота больше нуля.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Expiry(Height);

impl Expiry {
    pub fn new(height: Height) -> Result<Self, FormError> {
        if height.0.get() == 0 {
            Err(FormError::Zero)
        } else {
            Ok(Self(height))
        }
    }

    pub fn height(self) -> Height {
        self.0
    }
}

/// Номер записи журнала: от 1 без пропусков.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Seq(Number);

impl Seq {
    pub fn new(number: Number) -> Result<Self, FormError> {
        if number.get() == 0 {
            Err(FormError::Zero)
        } else {
            Ok(Self(number))
        }
    }

    pub fn number(self) -> Number {
        self.0
    }

    /// Номер предыдущей записи, у первой 0.
    pub fn prev(self) -> Number {
        Number(self.0.get() - 1)
    }
}

/// Логический такт опыта.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tick(pub Number);

/// Версия протокола, формата или защиты. В P0 принята только версия 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Version(u64);

impl Version {
    pub fn new(value: u64) -> Result<Self, FormError> {
        if value == 1 {
            Ok(Self(value))
        } else {
            Err(FormError::Version)
        }
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

/// От 1 до 16 разных элементов в заданном порядке.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct List<T>(Vec<T>);

impl<T: PartialEq> List<T> {
    pub fn new(items: Vec<T>) -> Result<Self, FormError> {
        let repeated = items
            .iter()
            .enumerate()
            .any(|(i, item)| items[..i].contains(item));
        if items.is_empty() || items.len() > LIST_MAX || repeated {
            Err(FormError::List)
        } else {
            Ok(Self(items))
        }
    }

    pub fn as_slice(&self) -> &[T] {
        &self.0
    }
}

/// Набор чисел опыта. M2 в P0 нет: docs/d4/a19-verification.md#p0-out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Profile {
    M1,
    M3,
}

impl Profile {
    /// Минимальных единиц в одном ORV.
    pub fn scale(self) -> u64 {
        match self {
            Self::M1 => 1,
            Self::M3 => 100,
        }
    }
}

/// Сумма в минимальных единицах своего профиля.
/// `Ord` здесь нет намеренно: он молча сравнил бы суммы разных профилей.
///
/// ```compile_fail
/// let amount = types::Amount::new(types::Profile::M1, 1).unwrap();
/// let _ = amount < amount;
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Amount {
    profile: Profile,
    units: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmountError {
    /// Суммы разных профилей.
    Profile,
    /// Итог больше [`MAX`].
    Overflow,
    /// Итог меньше нуля.
    Negative,
}

impl Amount {
    pub fn new(profile: Profile, units: u64) -> Result<Self, FormError> {
        Number::new(units).map(|n| Self {
            profile,
            units: n.get(),
        })
    }

    pub fn profile(self) -> Profile {
        self.profile
    }

    pub fn units(self) -> u64 {
        self.units
    }

    pub fn checked_add(self, other: Self) -> Result<Self, AmountError> {
        self.same_profile(other)?;
        // Оба слагаемых не больше MAX, поэтому u64 здесь не переполняется.
        Self::new(self.profile, self.units + other.units).map_err(|_| AmountError::Overflow)
    }

    pub fn checked_sub(self, other: Self) -> Result<Self, AmountError> {
        self.same_profile(other)?;
        let units = self
            .units
            .checked_sub(other.units)
            .ok_or(AmountError::Negative)?;
        Ok(Self { units, ..self })
    }

    pub fn compare(self, other: Self) -> Result<Ordering, AmountError> {
        self.same_profile(other)?;
        Ok(self.units.cmp(&other.units))
    }

    fn same_profile(self, other: Self) -> Result<(), AmountError> {
        if self.profile == other.profile {
            Ok(())
        } else {
            Err(AmountError::Profile)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m1(units: u64) -> Amount {
        Amount::new(Profile::M1, units).unwrap()
    }

    #[test]
    fn label_borders() {
        for good in ["A", "K1", "A_9", &"A".repeat(32)] {
            assert_eq!(Label::new(good).unwrap().as_str(), good);
        }
        for bad in [
            "",
            &"A".repeat(33),
            "1A",
            "_A",
            "a",
            "Ab",
            "A B",
            "A/B",
            "A\n",
            "Б",
            "AБ",
        ] {
            assert_eq!(Label::new(bad), Err(FormError::Label), "{bad:?}");
        }
    }

    #[test]
    fn number_borders() {
        for good in [0, 1, MAX] {
            assert_eq!(Number::new(good).unwrap().get(), good);
            assert_eq!(Number::new(good).map(Height).unwrap().0.get(), good);
            assert_eq!(Number::new(good).map(Tick).unwrap().0.get(), good);
        }
        for bad in [MAX + 1, u64::MAX] {
            assert_eq!(Number::new(bad), Err(FormError::Number));
            assert_eq!(Number::new(bad).map(Height), Err(FormError::Number));
            assert_eq!(Number::new(bad).map(Tick), Err(FormError::Number));
        }
        assert_eq!(MAX, 999_999_999_999);
    }

    #[test]
    fn expiry_is_positive() {
        let height = |value| Height(Number::new(value).unwrap());
        assert_eq!(Expiry::new(height(0)), Err(FormError::Zero));
        for good in [1, MAX] {
            assert_eq!(Expiry::new(height(good)).unwrap().height(), height(good));
        }
    }

    #[test]
    fn version_is_one() {
        assert_eq!(Version::new(1).unwrap().get(), 1);
        for bad in [0, 2, MAX] {
            assert_eq!(Version::new(bad), Err(FormError::Version));
        }
    }

    #[test]
    fn list_borders() {
        for length in [1, 16] {
            let items: Vec<u64> = (0..length).rev().collect();
            assert_eq!(List::new(items.clone()).unwrap().as_slice(), items);
        }
        for bad in [vec![], (0..17).collect(), vec![1, 2, 1]] {
            assert_eq!(List::new(bad), Err(FormError::List));
        }
    }

    #[test]
    fn amount_borders() {
        for good in [0, 1, MAX] {
            assert_eq!(m1(good).units(), good);
        }
        for profile in [Profile::M1, Profile::M3] {
            assert_eq!(Amount::new(profile, MAX + 1), Err(FormError::Number));
        }
        assert_eq!((Profile::M1.scale(), Profile::M3.scale()), (1, 100));
    }

    #[test]
    fn amount_arithmetic_is_checked() {
        assert_eq!(m1(75).checked_add(m1(25)), Ok(m1(100)));
        assert_eq!(m1(MAX - 1).checked_add(m1(1)), Ok(m1(MAX)));
        assert_eq!(m1(MAX).checked_add(m1(1)), Err(AmountError::Overflow));
        assert_eq!(m1(MAX).checked_add(m1(MAX)), Err(AmountError::Overflow));
        assert_eq!(m1(100).checked_sub(m1(25)), Ok(m1(75)));
        assert_eq!(m1(1).checked_sub(m1(1)), Ok(m1(0)));
        assert_eq!(m1(0).checked_sub(m1(1)), Err(AmountError::Negative));
        assert_eq!(m1(1).compare(m1(2)), Ok(Ordering::Less));
        assert_eq!(m1(2).compare(m1(2)), Ok(Ordering::Equal));
    }

    #[test]
    fn profiles_do_not_mix() {
        let (one, other) = (m1(1), Amount::new(Profile::M3, 1).unwrap());
        assert_ne!(one, other);
        assert_eq!(one.checked_add(other), Err(AmountError::Profile));
        assert_eq!(one.checked_sub(other), Err(AmountError::Profile));
        assert_eq!(one.compare(other), Err(AmountError::Profile));
        assert_eq!(
            other.checked_add(other).map(Amount::profile),
            Ok(Profile::M3)
        );
    }
}
