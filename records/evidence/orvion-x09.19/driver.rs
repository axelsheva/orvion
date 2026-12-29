//! Один опрос двух источников пакетом time. Аргументы: chronyd, строка настроек клиента, два адреса сервера.

use time::machine::{self, Source};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [chronyd, extra, first, second] = &args[..] else {
        panic!("нужно 4 аргумента: chronyd, строка настроек, два сервера");
    };
    let sources = [
        Source {
            operator: "a",
            server: first,
        },
        Source {
            operator: "b",
            server: second,
        },
    ];
    let mut clock = time::Clock::default();
    match machine::check(&mut clock, &[chronyd], &sources, &[extra]) {
        Ok(()) => println!("есть {:?}", clock.time(machine::read())),
        Err(reason) => println!("нет {reason:?}"),
    }
}
