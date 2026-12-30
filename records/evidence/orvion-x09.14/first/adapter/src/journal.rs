//! Задание «journal»: настоящие `store` и `votes` поверх каталога в памяти.

use crate::json::Json;
use crate::{Fail, field, get, node, number, take, unhex, wire};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{self, ErrorKind};
use std::rc::Rc;

/// Длина части: docs/d2/format.md#journal-files.
const PART: u64 = 16_777_216;

#[derive(Clone, Default)]
struct Mem(Rc<RefCell<BTreeMap<String, Vec<u8>>>>);

impl Mem {
    /// Отдельная копия: вторая попытка открытия видит те же файлы.
    fn copy(&self) -> Self {
        Self(Rc::new(RefCell::new(self.0.borrow().clone())))
    }
}

fn missing() -> io::Error {
    ErrorKind::NotFound.into()
}

impl store::Disk for Mem {
    fn list(&self) -> io::Result<Vec<String>> {
        Ok(self.0.borrow().keys().cloned().collect())
    }
    fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        self.0.borrow().get(name).cloned().ok_or_else(missing)
    }
    fn create(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.0.borrow_mut().insert(name.into(), bytes.to_vec());
        Ok(())
    }
    fn write(&mut self, name: &str, at: u64, bytes: &[u8]) -> io::Result<()> {
        let mut files = self.0.borrow_mut();
        let file = files.get_mut(name).ok_or_else(missing)?;
        let at = at as usize;
        file.resize(file.len().max(at + bytes.len()), 0);
        file[at..at + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }
    fn sync(&mut self, _: &str) -> io::Result<()> {
        Ok(())
    }
    fn sync_dir(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        let file = self.0.borrow_mut().remove(from).ok_or_else(missing)?;
        self.create(to, &file)
    }
    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.0
            .borrow_mut()
            .remove(name)
            .map(drop)
            .ok_or_else(missing)
    }
}

/// Номер последней принятой записи. `None` — журнал утрачен.
pub fn last(task: &Json) -> Result<Option<u64>, Fail> {
    let journal: [u8; 32] = take(task, "journal_id")?;
    let disk = Mem::default();
    for (name, field) in [("boundary-a", "boundary_a"), ("boundary-b", "boundary_b")] {
        match get(task, field) {
            None | Some(Json::Null) => {}
            Some(bytes) => {
                disk.0.borrow_mut().insert(name.into(), unhex(bytes)?);
            }
        }
    }
    let length = match get(task, "part_length") {
        None | Some(Json::Null) => PART,
        Some(length) => number(length)?,
    };
    // Длиннее части — та же утрата, что и на один байт длиннее: память зря не берут.
    let length = length.min(PART + 1) as usize;
    let Json::Map(parts) = field(task, "parts")? else {
        return Err(Fail::Error("parts: не объект".into()));
    };
    for (part, prefix) in parts {
        let part: u64 = part
            .parse()
            .map_err(|_| Fail::Error("номер части".into()))?;
        let mut bytes = unhex(prefix)?;
        bytes.resize(length, 0);
        disk.0
            .borrow_mut()
            .insert(format!("part-{part:012}"), bytes);
    }

    // Вида журнала в задании нет: сначала журнал комитета, затем журнал голосов со свёрткой.
    let files = disk.copy();
    let opened =
        store::Journal::<format::node::NodeData, _>::open(files.clone(), Some(journal), |_, _| {});
    let files = match opened {
        Ok(_) => files,
        Err(_) => {
            let (files, keys) = (disk.copy(), Mem::default());
            keys.0
                .borrow_mut()
                .insert("vote-journal".into(), journal.to_vec());
            if ::votes::VoteLog::open(files.clone(), keys).is_err() {
                return Ok(None);
            }
            files
        }
    };
    // После починки обе копии — принятая граница.
    let bytes = files
        .0
        .borrow()
        .get("boundary-a")
        .cloned()
        .unwrap_or_default();
    let boundary: node::Boundary = wire::read(&bytes)?;
    Ok(Some(boundary.last.get()))
}
