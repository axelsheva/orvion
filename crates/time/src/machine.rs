//! Часы этой машины и опрос источников клиентом `chronyd`.

use crate::{Answer, BLUR, Clock, LIMIT, NoTime, Reading};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(not(all(
    target_pointer_width = "64",
    any(target_os = "linux", target_os = "macos")
)))]
compile_error!("часы описаны только для 64-битных Linux и macOS");

/// `struct timespec` 64-битных Linux и macOS.
#[repr(C)]
struct Timespec {
    seconds: i64,
    nanoseconds: i64,
}

unsafe extern "C" {
    fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
}

/// Счётчик без поправок, затем пара для сна: со сном и без него. Номера — из time.h системы.
#[cfg(target_os = "linux")]
const CLOCKS: [i32; 3] = [4, 7, 1]; // MONOTONIC_RAW, BOOTTIME, MONOTONIC
#[cfg(target_os = "macos")]
const CLOCKS: [i32; 3] = [4, 4, 8]; // MONOTONIC_RAW, MONOTONIC_RAW, UPTIME_RAW

/// Расстояние до корня, дальше которого клиент не берёт источник. С [`BLUR`] это не больше [`LIMIT`].
const DISTANCE: &str = "maxdistance 0.09";

fn counter(clock: i32) -> Duration {
    let mut time = Timespec {
        seconds: 0,
        nanoseconds: 0,
    };
    // SAFETY: `time` — место под один `struct timespec`, функция пишет только его.
    let code = unsafe { clock_gettime(clock, &mut time) };
    assert_eq!(code, 0, "clock_gettime {clock}");
    Duration::new(time.seconds as u64, time.nanoseconds as u32)
}

/// Источник времени.
pub struct Source<'a> {
    /// Два адреса одного оператора — один источник.
    pub operator: &'a str,
    /// Адрес и параметры строки `server` из chrony.conf.
    pub server: &'a str,
}

/// Показания часов этой машины.
pub fn read() -> Reading {
    let [count, asleep, awake] = CLOCKS;
    // Наименьшее из трёх: перерыв между двумя чтениями не выдаст себя за сон.
    let slept = (0..3)
        .map(|_| {
            let before = counter(awake);
            counter(asleep).saturating_sub(before)
        })
        .min()
        .unwrap_or_default();
    // Счётчик и системные часы из самой тесной из трёх пар чтений: от разрыва между ними
    // зависят поправка источника и проверка сдвига часов.
    let (_, count, system) = (0..3)
        .map(|_| {
            let before = counter(count);
            let system = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            (counter(count).saturating_sub(before), before, system)
        })
        .min()
        .unwrap_or_default();
    Reading {
        count,
        slept,
        system,
    }
}

/// Опрашивает все источники и записывает проверку. `chronyd` — программа и её первые аргументы,
/// `extra` — ещё строки настроек клиента, например свои корневые сертификаты. Им и адресам доверяют:
/// это настройки оператора.
pub fn check(
    clock: &mut Clock,
    chronyd: &[&str],
    sources: &[Source],
    extra: &[&str],
) -> Result<(), NoTime> {
    let begun = read();
    let answers: Vec<_> = sources
        .iter()
        .map(|source| (source.operator, poll(chronyd, source.server, extra)))
        .collect();
    clock.check(begun, &answers)
}

/// Один опрос одного источника: `chronyd -Q` печатает поправку и выходит, часы не меняет.
/// Тайм-аут — 10 с самого клиента.
fn poll(chronyd: &[&str], server: &str, extra: &[&str]) -> Option<Answer> {
    let (program, first) = chronyd.split_first()?;
    let before = read();
    let output = Command::new(program)
        .args(first)
        .args(["-Q", "-t", "10"])
        // Чужие строки первыми: из двух одинаковых настроек chrony берёт последнюю.
        .args(extra)
        // Замеры судят по одному: по нескольким неровным chrony прибавляет к расстоянию возможный уход часов
        // и отвергает далёкий источник, хотя среди них есть годный.
        .arg(format!("server {server} iburst nts maxsamples 1"))
        .arg(DISTANCE)
        .output()
        .ok()?;
    let after = read();
    if !output.status.success() {
        return None;
    }
    let (behind, fix) = correction(&String::from_utf8_lossy(&output.stderr))?;
    answer(before, after, behind, fix)
}

/// Строка chrony 4.9 `System clock wrong by X seconds (ignored)`. X — поправка к системным часам:
/// положительная, когда они отстают (reference.c печатает смещение с обратным знаком).
fn correction(log: &str) -> Option<(bool, Duration)> {
    let (_, rest) = log.split_once("System clock wrong by ")?;
    let (number, _) = rest.split_once(" seconds (ignored)")?;
    let value: f64 = number.parse().ok()?;
    let fix = Duration::try_from_secs_f64(value.abs()).ok()?;
    Some((!value.is_sign_negative(), fix))
}

/// Ответ по поправке клиента и часам до и после опроса. `behind` — системные часы отстают.
pub(crate) fn answer(
    before: Reading,
    after: Reading,
    behind: bool,
    fix: Duration,
) -> Option<Answer> {
    // Поправка отсчитана от системных часов: за опрос они не должны сдвинуться против счётчика.
    let shift = (after.system + before.count).abs_diff(before.system + after.count);
    if shift > BLUR || after.slept > before.slept + BLUR {
        return None;
    }
    let utc = if behind {
        after.system.checked_add(fix)?
    } else {
        after.system.checked_sub(fix)?
    };
    Some(Answer {
        zero: utc.checked_sub(after.count)?,
        error: LIMIT,
    })
}
