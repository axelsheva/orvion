//! Сколько неотправленного держит ядро: docs/adr/0004-crypto-session.md#transport. В `std` этого вызова нет.

use std::io;
use std::net::TcpStream;
use std::os::fd::AsRawFd;

#[cfg(not(all(
    target_pointer_width = "64",
    any(target_os = "linux", target_os = "macos")
)))]
compile_error!("сокет описан только для 64-битных Linux и macOS");

/// Пока неотправленного столько или больше, ядро не называет сокет готовым к записи. Один байт: следующую
/// запись TLS отдают, когда ядро отправило прежние.
const LIMIT: i32 = 1;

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
    #[cfg(all(test, target_os = "linux"))]
    fn ioctl(socket: i32, request: std::ffi::c_ulong, ...) -> i32;
    #[cfg(all(test, target_os = "macos"))]
    fn getsockopt(socket: i32, level: i32, name: i32, value: *mut i32, size: *mut u32) -> i32;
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

/// Буфер отправки меньше куска: запись в сокет ждёт пира, хотя ядро назвало его готовым.
#[cfg(test)]
pub fn shrink(socket: &TcpStream) {
    // SOL_SOCKET и SO_SNDBUF из sys/socket.h.
    let (level, name) = if cfg!(target_os = "linux") {
        (1, 7)
    } else {
        (0xffff, 0x1001)
    };
    // SAFETY: ядро читает одно число `i32` по указателю на константу.
    let code = unsafe { setsockopt(socket.as_raw_fd(), level, name, &4_096, 4) };
    assert_eq!(code, 0);
}

/// Сколько байт стоит в буфере отправки.
#[cfg(test)]
pub fn held(socket: &TcpStream) -> i32 {
    let (socket, mut count) = (socket.as_raw_fd(), 0);
    #[cfg(target_os = "linux")]
    // SAFETY: TIOCOUTQ из asm-generic/ioctls.h кладёт одно число `i32` по указателю.
    let code = unsafe { ioctl(socket, 0x5411, &mut count) };
    #[cfg(target_os = "macos")]
    // SAFETY: SO_NWRITE из sys/socket.h кладёт одно число `i32`, место под него названо.
    let code = unsafe { getsockopt(socket, 0xffff, 0x1024, &mut count, &mut 4) };
    assert_eq!(code, 0);
    count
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
