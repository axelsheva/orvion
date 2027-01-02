//! Сеть узла и проверка контрольной точки: docs/d3/a08-consensus.md#check-point.

use crate::independent;
use format::block::{Confirmation, Header, Source};
use format::moves::PlanRecord;
use format::net::CheckpointProof;
use format::proof::{self, PathFault, PointBytes, Trusted, block_id, check_path, quorum};
use format::record::{Content, Ground, Hash, Record};
use format::registry::{Committee, Genesis, genesis_id};
use format::{Refusal, Valid};

/// Сеть, которую подтвердил оператор.
#[derive(Clone, Debug)]
pub struct Network {
    trusted: Trusted,
    members: Committee,
    launch: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoNetwork {
    /// ID сверили меньше чем по двум источникам.
    FewSources,
    /// У файла genesis другой ID.
    OtherGenesis,
    /// В файле нет состава реестра.
    NoRegistry,
}

impl Network {
    /// `id` ввёл оператор, `sources` — по каким источникам он его сверил.
    pub fn new(id: Hash, sources: &[&str], genesis: &Valid<Genesis>) -> Result<Self, NoNetwork> {
        if !independent(sources.iter().copied()) {
            return Err(NoNetwork::FewSources);
        }
        if genesis_id(genesis) != id {
            return Err(NoNetwork::OtherGenesis);
        }
        let mut committees = genesis.committees.as_slice().iter();
        let registry = committees
            .find(|one| one.committee == genesis.registry)
            .ok_or(NoNetwork::NoRegistry)?;
        Ok(Self {
            trusted: Trusted {
                genesis_id: id,
                chain_id: genesis.chain_id.clone(),
                committee: genesis.registry.clone(),
            },
            members: registry.members.clone(),
            launch: genesis.time.get(),
        })
    }

    pub fn trusted(&self) -> &Trusted {
        &self.trusted
    }

    /// Genesis — точка 0.
    pub fn genesis(&self) -> Known<'_> {
        Known {
            number: 0,
            id: self.trusted.genesis_id,
            epoch: 0,
            height: 0,
            time: self.launch,
            members: &self.members,
        }
    }

    pub(crate) fn owns(&self, header: &Header) -> bool {
        let place = &header.place;
        place.genesis_id == self.trusted.genesis_id && place.chain_id == self.trusted.chain_id
    }
}

/// Точка, которой узел верит: своя или genesis.
#[derive(Clone, Copy, Debug)]
pub struct Known<'a> {
    pub number: u64,
    pub id: Hash,
    pub epoch: u64,
    pub height: u64,
    pub time: u64,
    pub members: &'a Committee,
}

/// Точка с ответом «верно». Создаёт её только [`check`] или свой журнал.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point {
    proof: Valid<CheckpointProof>,
    id: Hash,
}

impl Point {
    pub(crate) fn new(proof: Valid<CheckpointProof>) -> Self {
        let id = block_id(&proof.confirmation.source.header);
        Self { proof, id }
    }

    pub fn proof(&self) -> &Valid<CheckpointProof> {
        &self.proof
    }

    pub fn known(&self) -> Known<'_> {
        let header = &self.proof.confirmation.source.header;
        let (number, _, members) = content(&self.proof);
        Known {
            number,
            id: self.id,
            epoch: header.place.epoch.get(),
            height: header.place.height.get(),
            time: header.time.get(),
            members,
        }
    }

    /// ID прежней точки.
    pub fn before(&self) -> Hash {
        content(&self.proof).1
    }
}

/// Номер, ID прежней точки и состав.
pub(crate) fn content(proof: &CheckpointProof) -> (u64, Hash, &Committee) {
    let Content::Checkpoint(point) = &proof.confirmation.path.record.content else {
        unreachable!("вид записи держит правило CheckpointProof")
    };
    (point.number.get(), point.before, &point.members)
}

/// Один ответ проверки.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Без своей точки это только внутренняя согласованность.
    Valid(Box<Point>),
    /// Номер и ID блока по байтам как есть. Подписи не проверены.
    Newer { number: u64, id: Hash },
    /// Эти байты. Та же точка от другого пира может быть верна.
    Invalid(Fault),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Form(Refusal),
    /// Чужая версия стоит только вокруг заголовка и записи.
    Wrapper,
    Path(PathFault),
    /// Запись точки в блоке не последняя.
    NotLast,
    /// Прежняя у точки 1 — не genesis.
    First,
    Certificate,
    /// В цепочке от своей точки нет перехода или он неверен. Число — эпоха, из которой он ведёт.
    Transition(u64),
}

/// Переход состава реестра: запись плана и запись передачи по нему.
#[derive(Clone, Debug)]
pub struct Transition {
    pub plan: Confirmation,
    pub handover: Confirmation,
}

/// Путь записи точки верен, и она в блоке последняя.
pub(crate) fn bound(proof: &CheckpointProof, network: &Network) -> Result<(), Fault> {
    let (source, path) = (&proof.confirmation.source, &proof.confirmation.path);
    check_path(source, path, &network.trusted, |_| true).map_err(Fault::Path)?;
    last(proof)?;
    let (number, before, _) = content(proof);
    if number == 1 && before != network.trusted.genesis_id {
        return Err(Fault::First);
    }
    Ok(())
}

fn last(proof: &CheckpointProof) -> Result<(), Fault> {
    let confirmation = &proof.confirmation;
    if confirmation.path.place.get() + 1 == confirmation.source.header.records.get() {
        Ok(())
    } else {
        Err(Fault::NotLast)
    }
}

/// `own` — своя проверенная точка, `chain` — переходы от неё, если пир их дал.
pub fn check(
    bytes: &[u8],
    network: &Network,
    own: Option<&Known<'_>>,
    chain: Option<&[Transition]>,
) -> Answer {
    judge(bytes, network, own, chain).unwrap_or_else(Answer::Invalid)
}

fn judge(
    bytes: &[u8],
    network: &Network,
    own: Option<&Known<'_>>,
    chain: Option<&[Transition]>,
) -> Result<Answer, Fault> {
    let proof = match proof::read_point(bytes).map_err(Fault::Form)? {
        PointBytes::Wrapper => return Err(Fault::Wrapper),
        PointBytes::Newer(proof, id) => {
            let source = &proof.confirmation.source;
            if !network.owns(&source.header)
                || source.header.place.committee != network.trusted.committee
            {
                return Err(Fault::Path(PathFault::Network));
            }
            last(&proof)?;
            let number = content(&proof).0;
            return Ok(Answer::Newer { number, id });
        }
        PointBytes::Known(proof) => *proof,
    };
    bound(&proof, network)?;
    let point = Point::new(proof);
    let known = point.known();
    if !quorum(known.members, &point.proof.confirmation.source.certificate) {
        return Err(Fault::Certificate);
    }
    if let (Some(own), Some(chain)) = (own, chain)
        && own.epoch < known.epoch
    {
        follow(own, chain, &known, network)?;
    }
    Ok(Answer::Valid(Box::new(point)))
}

/// Пройти переходы по одной эпохе, без пропусков.
fn follow(
    own: &Known<'_>,
    chain: &[Transition],
    point: &Known<'_>,
    network: &Network,
) -> Result<(), Fault> {
    let (mut members, mut epoch, mut height) = (own.members, own.epoch, own.height);
    for step in chain {
        let fault = Fault::Transition(epoch);
        let confirmed = |confirmation, least| {
            confirmed(confirmation, members, epoch, network).filter(|(at, _)| *at > least)
        };
        // План эпохи записан позже её точки, передача — позже плана.
        let (planned, plan_record) = confirmed(&step.plan, height).ok_or(fault)?;
        let (handed, handover_record) = confirmed(&step.handover, planned).ok_or(fault)?;
        let (Content::Plan(plan), Content::Handover(handover)) =
            (&plan_record.content, &handover_record.content)
        else {
            return Err(fault);
        };
        let PlanRecord::Change(plan) = plan.as_ref() else {
            return Err(fault);
        };
        let registry = &network.trusted.committee;
        let refers = matches!(&handover.plan, Ground::Own(own) if own.seq == plan_record.seq);
        if !refers
            || plan.committee != *registry
            || plan.epoch.get() != epoch + 1
            || handover.committee != *registry
            || handover.height.get() != handed
        {
            return Err(fault);
        }
        (members, epoch, height) = (&plan.members, epoch + 1, handed);
    }
    if epoch == point.epoch && members == point.members && height < point.height {
        Ok(())
    } else {
        Err(Fault::Transition(epoch))
    }
}

fn confirmed<'a>(
    confirmation: &'a Confirmation,
    members: &Committee,
    epoch: u64,
    network: &Network,
) -> Option<(u64, &'a Record)> {
    let source: &Source = &confirmation.source;
    let place = &source.header.place;
    let holds = place.epoch.get() == epoch
        && check_path(
            &confirmation.source,
            &confirmation.path,
            &network.trusted,
            |_| true,
        )
        .is_ok()
        && quorum(members, &source.certificate);
    holds.then_some((place.height.get(), &confirmation.path.record))
}
