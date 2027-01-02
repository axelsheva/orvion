//! TLS поверх TCP. Байты между ними идут через память: docs/adr/0004-crypto-session.md#transport.

use crate::{Closed, KeyRefusal};
use format::net::{Class, pieces};
use rustls::{Connection, Error, OtherError};
use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

pub struct Link {
    pub socket: TcpStream,
    pub tls: Connection,
    /// Открытый текст, который ещё не разобран.
    plain: Vec<u8>,
    is_ended: bool,
}

pub fn closed(error: io::Error) -> Closed {
    match error.kind() {
        ErrorKind::TimedOut
        | ErrorKind::ConnectionReset
        | ErrorKind::ConnectionAborted
        | ErrorKind::BrokenPipe
        | ErrorKind::NotConnected
        | ErrorKind::HostUnreachable
        | ErrorKind::NetworkUnreachable
        | ErrorKind::NetworkDown => Closed::Cut,
        other => Closed::Io(other),
    }
}

/// Соединения не дождались. Срок открытия и срок ядра здесь значат одно.
pub fn unconnected(error: io::Error) -> Closed {
    match error.kind() {
        ErrorKind::TimedOut => Closed::Late,
        _ => closed(error),
    }
}

/// Сокет не настроился. InvalidInput: так macOS отвечает, когда пир уже сбросил соединение.
pub fn unset(error: io::Error) -> Closed {
    match error.kind() {
        ErrorKind::InvalidInput => Closed::Cut,
        _ => closed(error),
    }
}

fn refused(error: Error) -> Closed {
    if let Error::Other(OtherError(why)) = &error
        && let Some(why) = why.downcast_ref::<KeyRefusal>()
    {
        return Closed::Key(*why);
    }
    Closed::Tls(error)
}

/// Сколько осталось до общего срока.
fn left(end: Option<Instant>) -> Result<Option<Duration>, Closed> {
    let Some(end) = end else { return Ok(None) };
    let left = end.saturating_duration_since(Instant::now());
    if left.is_zero() {
        Err(Closed::Late)
    } else {
        Ok(Some(left))
    }
}

/// Вызов прервал сигнал или вышло время ожидания: его повторяют, срок проверит [`left`].
pub fn again(result: io::Result<usize>) -> Result<Option<usize>, Closed> {
    match result {
        Ok(count) => Ok(Some(count)),
        Err(error) if [ErrorKind::Interrupted, ErrorKind::WouldBlock].contains(&error.kind()) => {
            Ok(None)
        }
        Err(error) => Err(closed(error)),
    }
}

/// Отдать TLS байты пира и дописать открытый текст в `plain`. `true` — пир попрощался.
pub fn absorb(tls: &mut Connection, mut bytes: &[u8], plain: &mut Vec<u8>) -> Result<bool, Closed> {
    while !bytes.is_empty() {
        tls.read_tls(&mut bytes).map_err(closed)?;
        let state = tls.process_new_packets().map_err(refused)?;
        // Текст забирают сразу: полный буфер остановил бы чтение.
        let at = plain.len();
        plain.resize(at + state.plaintext_bytes_to_read(), 0);
        tls.reader().read_exact(&mut plain[at..]).map_err(closed)?;
        if state.peer_has_closed() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Что TLS приготовил для сокета.
pub fn pending(tls: &mut Connection) -> Result<Vec<u8>, Closed> {
    let mut bytes = Vec::new();
    while tls.wants_write() {
        tls.write_tls(&mut bytes).map_err(closed)?;
    }
    Ok(bytes)
}

impl Link {
    pub fn new(socket: TcpStream, tls: Connection) -> Self {
        Self {
            socket,
            tls,
            plain: Vec::new(),
            is_ended: false,
        }
    }

    /// Для двух потоков: сокет, TLS, неразобранный текст и кончил ли пир.
    pub fn into_parts(self) -> (TcpStream, Connection, Vec<u8>, bool) {
        (self.socket, self.tls, self.plain, self.is_ended)
    }

    pub fn handshake(&mut self, end: Option<Instant>) -> Result<(), Closed> {
        loop {
            self.flush(end)?;
            if !self.tls.is_handshaking() {
                return Ok(());
            }
            self.fill(end)?;
        }
    }

    pub fn send(
        &mut self,
        class: Class,
        message: &[u8],
        end: Option<Instant>,
    ) -> Result<(), Closed> {
        for piece in pieces(class, message).map_err(Closed::Form)? {
            self.tls.writer().write_all(&piece).map_err(closed)?;
            self.flush(end)?;
        }
        Ok(())
    }

    /// Разобрать начало открытого текста. Что осталось, дождётся следующего раза.
    pub fn read<T>(&mut self, parse: impl FnOnce(&mut &[u8]) -> T) -> T {
        let mut stream = &self.plain[..];
        let result = parse(&mut stream);
        let used = self.plain.len() - stream.len();
        self.plain.drain(..used);
        result
    }

    fn flush(&mut self, end: Option<Instant>) -> Result<(), Closed> {
        let bytes = pending(&mut self.tls)?;
        let mut rest = &bytes[..];
        while !rest.is_empty() {
            self.socket.set_write_timeout(left(end)?).map_err(unset)?;
            match again(self.socket.write(rest))? {
                Some(0) => return Err(Closed::Cut),
                Some(count) => rest = &rest[count..],
                None => {}
            }
        }
        Ok(())
    }

    /// Дождаться байтов пира и отдать их TLS.
    pub fn fill(&mut self, end: Option<Instant>) -> Result<(), Closed> {
        let mut bytes = [0; 16_384];
        let count = loop {
            if self.is_ended {
                return Err(Closed::Cut);
            }
            self.socket.set_read_timeout(left(end)?).map_err(unset)?;
            if let Some(count) = again(self.socket.read(&mut bytes))? {
                break count;
            }
        };
        let is_goodbye =
            absorb(&mut self.tls, &bytes[..count], &mut self.plain).inspect_err(|_| {
                // TLS уже приготовил пиру своё предупреждение. Уйдёт ли оно, на отказ не влияет.
                let _ = self.flush(end);
            })?;
        self.is_ended = count == 0 || is_goodbye;
        // TLS мог приготовить ответ, например на смену ключей.
        if self.is_ended {
            Ok(())
        } else {
            self.flush(end)
        }
    }
}
