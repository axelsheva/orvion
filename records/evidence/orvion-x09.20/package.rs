//! Один опрос двух источников пакетом time. Аргументы: chronyd и два адреса сервера.
//! Печатает поправку к системным часам, мс: время пакета и системные часы взяты из одного показания.

use time::machine::{self, Source};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [chronyd, first, second] = &args[..] else {
        panic!("нужно 3 аргумента: chronyd и два сервера");
    };
    let sources =
        [("a", first), ("b", second)].map(|(operator, server)| Source { operator, server });
    let mut clock = time::Clock::default();
    if let Err(reason) = machine::check(&mut clock, &[chronyd], &sources, &[]) {
        println!("нет {reason:?}");
        std::process::exit(1);
    }
    let now = machine::read();
    let time = clock.time(now).expect("проверка только что прошла");
    println!(
        "{} {:?}",
        i128::from(time.unix_ms) - now.system.as_millis() as i128,
        time.error
    );
}
