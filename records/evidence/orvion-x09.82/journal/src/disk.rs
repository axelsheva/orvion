//! Обёртка над настоящим каталогом: остановка с рваной записью, пауза перед фиксацией и намеренно пропущенная фиксация.

use std::fs::{self, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::{env, process, thread, time::Duration};
use store::{Dir, Disk};

pub struct Faulty {
    dir: Dir,
    path: PathBuf,
    /// TORN=N: у N-й записи или создания файла дойдёт половина байт, затем процесс прервут.
    torn: Option<usize>,
    /// KILL=N и KILL_DIR=N: прервать процесс перед N-й фиксацией файла или каталога.
    kill: Option<usize>,
    kill_dir: Option<usize>,
    /// PAUSE=N: перед N-й фиксацией файла ждать, пока не появится файл /dev/shm/go.
    pause: Option<usize>,
    /// SKIP=all, records или dir: какие фиксации не делать.
    skip: String,
    writes: usize,
    syncs: usize,
    dir_syncs: usize,
}

fn number(name: &str) -> Option<usize> {
    env::var(name).ok().map(|text| text.parse().expect("число"))
}

impl Faulty {
    pub fn new(dir: Dir, path: &Path) -> Self {
        Self {
            dir,
            path: path.into(),
            torn: number("TORN"),
            kill: number("KILL"),
            kill_dir: number("KILL_DIR"),
            pause: number("PAUSE"),
            skip: env::var("SKIP").unwrap_or_default(),
            writes: 0,
            syncs: 0,
            dir_syncs: 0,
        }
    }

    fn is_torn(&mut self) -> bool {
        self.writes += 1;
        self.torn == Some(self.writes)
    }

    fn skips(&self, kind: &str) -> bool {
        self.skip == "all" || self.skip == kind
    }
}

impl Disk for Faulty {
    fn list(&self) -> io::Result<Vec<String>> {
        self.dir.list()
    }

    fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        self.dir.read(name)
    }

    fn create(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        if self.is_torn() {
            fs::write(self.path.join(name), &bytes[..bytes.len() / 2])?;
            process::abort();
        }
        if self.skip == "all" {
            return fs::write(self.path.join(name), bytes);
        }
        self.dir.create(name, bytes)
    }

    fn write(&mut self, name: &str, at: u64, bytes: &[u8]) -> io::Result<()> {
        if self.is_torn() {
            let mut file = OpenOptions::new().write(true).open(self.path.join(name))?;
            file.seek(SeekFrom::Start(at))?;
            file.write_all(&bytes[..bytes.len() / 2])?;
            process::abort();
        }
        self.dir.write(name, at, bytes)
    }

    fn sync(&mut self, name: &str) -> io::Result<()> {
        self.syncs += 1;
        if self.kill == Some(self.syncs) {
            process::abort();
        }
        if self.pause == Some(self.syncs) {
            println!("paused {name}");
            while !Path::new("/dev/shm/go").exists() {
                thread::sleep(Duration::from_millis(50));
            }
        }
        if self.skips("records") && (self.skip == "all" || name.starts_with("part-")) {
            return Ok(());
        }
        self.dir.sync(name)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.dir_syncs += 1;
        if self.kill_dir == Some(self.dir_syncs) {
            process::abort();
        }
        if self.skips("dir") {
            return Ok(());
        }
        self.dir.sync_dir()
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.dir.rename(from, to)
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.dir.remove(name)
    }
}
