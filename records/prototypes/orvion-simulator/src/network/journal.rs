use super::*;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::PathBuf,
};

/// Ordered user inputs are the durable state. Automatic events derive solely
/// from these inputs and the logical clock. A branch owns an independent prefix.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub time: u32,
    pub edit: Edit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub id: u64,
    pub parent: Option<u64>,
    pub plan: Plan,
    pub edits: Vec<Input>,
    pub time: u32,
}

impl Record {
    pub fn restore(&self) -> Checked<Experiment> {
        self.restore_with(None)
    }
    pub fn auction(&self, job: u32, frame: u32, attempt: u32) -> Checked<AuctionResult> {
        self.restore_with(Some((job, frame, attempt)))?
            .inspect_frame(job, frame, attempt)
    }
    fn restore_with(&self, watch: Option<(u32, u32, u32)>) -> Checked<Experiment> {
        if self.time > 10_000_000 || self.edits.len() > 4096 {
            return Err("Вход за пределами модели.");
        }
        let mut net = Experiment::start(self.plan.clone(), false, watch)?;
        for input in &self.edits {
            if input.time > self.time || input.time < net.time {
                return Err("Нарушен порядок команд в журнале.");
            }
            net.advance(input.time - net.time)?;
            if net.time != input.time {
                return Err("В журнале есть недостижимое время команды.");
            }
            net.edit(input.edit.clone())?;
        }
        net.advance(self.time - net.time)?;
        if net.time != self.time {
            return Err("Неверная длительность записи.");
        }
        net.audit()?;
        Ok(net)
    }

    pub fn prefix(&self, time: u32) -> Checked<Record> {
        if time > self.time {
            return Err("Это время ещё не наступило.");
        }
        let mut prefix = self.clone();
        prefix.time = time;
        prefix.edits.retain(|a| a.time <= time);
        Ok(prefix)
    }
}

pub(super) struct Storage {
    path: PathBuf,
    _guard: File,
}

impl Storage {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let mut name = path.as_os_str().to_owned();
        name.push(".lock");
        let guard = File::options()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(name)?;
        guard
            .try_lock()
            .map_err(|_| io::Error::other("Файл состояния использует другой процесс."))?;
        Ok(Self {
            path,
            _guard: guard,
        })
    }

    // The series file has its own lock. Commands replace it atomically, while
    // the sole worker appends complete ordinal batches between commands.
    pub fn reader(&self) -> io::Result<Option<io::BufReader<File>>> {
        match File::open(&self.path) {
            Ok(f) => Ok(Some(io::BufReader::new(f))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
    pub fn append_batch(&self, batch: &impl Serialize) -> io::Result<()> {
        if !fs::symlink_metadata(&self.path)?.is_file() {
            return Err(io::Error::other("Ожидался файл серии."));
        }
        let mut file = File::options().append(true).open(&self.path)?;
        let mut line = vec![b'\n'];
        serde_json::to_writer(&mut line, batch)?;
        line.push(b'\n');
        file.write_all(&line)?;
        file.sync_all()
    }
    pub fn load(&self) -> io::Result<Option<Journal>> {
        self.reader()?
            .map(serde_json::from_reader)
            .transpose()
            .map_err(io::Error::other)
    }

    /// A hard link preserves the pre-upgrade bytes even if the next atomic
    /// replacement is interrupted. Never overwrite an unrelated backup.
    pub fn keep_legacy(&self, format: u32) -> io::Result<()> {
        if !fs::symlink_metadata(&self.path)?.is_file() {
            return Err(io::Error::other("Ожидался обычный файл журнала."));
        }
        let mut name = self.path.as_os_str().to_owned();
        name.push(format!(".v{format}.bak"));
        match fs::hard_link(&self.path, &name) {
            Ok(()) => Ok(()),
            Err(e)
                if e.kind() == io::ErrorKind::AlreadyExists
                    && fs::symlink_metadata(&name)?.is_file()
                    && fs::read(&name)? == fs::read(&self.path)? =>
            {
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, journal: &impl Serialize) -> io::Result<()> {
        let mut name = self.path.as_os_str().to_owned();
        name.push(format!(".{}.tmp", std::process::id()));
        let file = File::options().create_new(true).write(true).open(&name)?;
        let replace = || -> io::Result<()> {
            let mut buffer = io::BufWriter::new(file);
            serde_json::to_writer(&mut buffer, journal)?;
            buffer.flush()?;
            buffer.get_ref().sync_all()?;
            drop(buffer);
            fs::rename(&name, &self.path)?;
            Ok(())
        };
        let result = replace();
        if result.is_err() {
            let _ = fs::remove_file(&name);
        }
        result
    }
}
