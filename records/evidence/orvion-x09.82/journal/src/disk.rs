//! Обёртка над настоящим каталогом: остановка с рваной записью, пауза перед фиксацией и намеренно пропущенная фиксация.

use std::fs::{self, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::{env, process, time::Duration};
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
    /// SKIP=all, records, dir или spare: какие фиксации не делать. SKIP=wait: не ждать фиксацию заготовки.
    skip: String,
    /// Поток, который пишет заготовку неверно: SKIP=spare и SKIP=wait.
    unsynced: Option<JoinHandle<io::Result<()>>>,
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
            unsynced: None,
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

    fn prepare(&mut self, name: &str, size: usize) {
        let path = self.path.join(name);
        if self.is_torn() {
            fs::write(path, vec![0; size / 2]).expect("половина заготовки");
            process::abort();
        }
        match self.skip.as_str() {
            // Файл напишет `prepared`: порча каждого байта открывает журнал десятки тысяч раз.
            "all" => {}
            "spare" => {
                self.unsynced = Some(thread::spawn(move || fs::write(path, vec![0; size])));
            }
            "wait" => {
                self.unsynced = Some(thread::spawn(move || {
                    let mut file = fs::File::create(path)?;
                    file.write_all(&vec![0; size])?;
                    file.sync_all()
                }));
            }
            _ => self.dir.prepare(name, size),
        }
    }

    fn prepared(&mut self, name: &str, size: usize) -> io::Result<()> {
        match self.unsynced.take() {
            Some(_) if self.skip == "wait" => {
                let file = self.path.join(name);
                while fs::metadata(&file).map_or(0, |file| file.len()) < size as u64 {
                    thread::yield_now();
                }
                Ok(())
            }
            Some(thread) => thread.join().expect("поток заготовки"),
            None if self.skip == "all" => fs::write(self.path.join(name), vec![0; size]),
            None => self.dir.prepared(name, size),
        }
    }
}
