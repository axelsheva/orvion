//! Каталог узла: журнал основания и журнал каждого комитета. docs/adr/0003-node-journal-root.md#first-start.

use crate::Error;
use chain::State;
use format::record::Hash;
use node::{Network, Trust};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::Path;
use store::Dir;
use types::Label;

const TRUST: &str = "trust";

pub(crate) struct Files {
    pub trust: Trust<Dir>,
    pub chains: BTreeMap<Label, chain::Node<Dir>>,
}

fn name(committee: &Label) -> String {
    format!("chain-{}", committee.as_str())
}

/// Открыть каталог, а при первом запуске создать. `starts` — начала комитетов, за которыми следят.
pub(crate) fn open(
    folder: &Path,
    network: Network,
    starts: Vec<State>,
    random: &mut dyn FnMut() -> Hash,
) -> Result<Files, Error> {
    if !folder.try_exists()? {
        create(folder, &network, &starts, random)?;
    }
    let dir = |name: &str| match Dir::open(&folder.join(name)) {
        Err(error) if error.kind() == ErrorKind::NotFound => Err(Error::NoJournal(name.into())),
        other => Ok(other?),
    };
    // Все каталоги открывают до первой починки: без одного из них не трогают и остальные.
    let trust = dir(TRUST)?;
    let mut chains = Vec::new();
    for state in starts {
        chains.push((dir(&name(state.committee()))?, state));
    }
    let chains = chains.into_iter().map(|(dir, state)| {
        let committee = state.committee().clone();
        Ok((committee, chain::Node::open(dir, None, state)?))
    });
    Ok(Files {
        chains: chains.collect::<Result<_, Error>>()?,
        trust: Trust::open(trust, None, network)?,
    })
}

/// Журналы появляются все сразу: их создают рядом и переименовывают каталог.
fn create(
    folder: &Path,
    network: &Network,
    starts: &[State],
    random: &mut dyn FnMut() -> Hash,
) -> Result<(), Error> {
    let (Some(parent), Some(own)) = (folder.parent(), folder.file_name()) else {
        return Err(Error::Setup("у каталога узла нет имени"));
    };
    let mut temporary = own.to_owned();
    temporary.push(".new");
    let temporary = folder.with_file_name(temporary);
    // Остаток запуска, убитого раньше переименования: принятого в нём нет.
    if temporary.try_exists()? {
        fs::remove_dir_all(&temporary)?;
    }
    fs::create_dir(&temporary)?;
    Trust::create(
        Dir::create(&temporary.join(TRUST))?,
        random(),
        network.clone(),
    )?;
    for state in starts {
        let dir = Dir::create(&temporary.join(name(state.committee())))?;
        chain::Node::create(dir, random(), state.clone())?;
    }
    fs::rename(&temporary, folder)?;
    let parent = Some(parent).filter(|parent| *parent != Path::new(""));
    Ok(File::open(parent.unwrap_or(Path::new(".")))?.sync_all()?)
}
