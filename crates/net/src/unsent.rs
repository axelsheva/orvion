//! Сколько неотправленного держит ядро: docs/adr/0004-crypto-session.md#transport. В `std` этого вызова нет.

use std::io;
use std::net::TcpStream;
use std::os::fd::AsRawFd;

#[cfg(not(all(
    target_pointer_width = "64",
    any(target_os = "linux", target_os = "macos")
)))]
compile_error!("сокет описан только для 64-битных Linux и macOS");

/// Пока неотправленного столько или больше, ядро не называет сокет готовым к записи. Одна запись TLS.
const LIMIT: i32 = 16_384;

const TCP: i32 = 6; // IPPROTO_TCP
// Номер — из netinet/tcp.h системы, тип — из poll.h.
#[cfg(target_os = "linux")]
const NOTSENT_LOWAT: i32 = 25;
#[cfg(target_os = "macos")]
const NOTSENT_LOWAT: i32 = 0x201;
#[cfg(target_os = "linux")]
type Count = u64;
#[cfg(target_os = "macos")]
type Count = u32;
const OUT: i16 = 4; // POLLOUT

/// `struct pollfd`.
#[repr(C)]
struct Poll {
    socket: i32,
    asked: i16,
    found: i16,
}

unsafe extern "C" {
    fn setsockopt(socket: i32, level: i32, name: i32, value: *const i32, size: u32) -> i32;
    fn poll(sockets: *mut Poll, count: Count, milliseconds: i32) -> i32;
}

/// Остальное ждёт в очередях классов, где голос его обгонит.
pub fn limit(socket: &TcpStream) -> io::Result<()> {
    // SAFETY: ядро читает одно число `i32` по указателю на константу.
    let code = unsafe { setsockopt(socket.as_raw_fd(), TCP, NOTSENT_LOWAT, &LIMIT, 4) };
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Ждать, пока неотправленного станет мало или соединение кончится. Сама запись в macOS предела не соблюдает.
pub fn wait(socket: &TcpStream) -> io::Result<usize> {
    let mut one = Poll {
        socket: socket.as_raw_fd(),
        asked: OUT,
        found: 0,
    };
    // SAFETY: `one` — одна запись `struct pollfd`, и числом записей названа единица. Срока у вызова нет.
    let count = unsafe { poll(&mut one, 1, -1) };
    usize::try_from(count).map_err(|_| io::Error::last_os_error())
}
