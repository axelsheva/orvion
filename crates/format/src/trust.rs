//! Журнал основания: docs/d2/format-trust.md. Одна запись несёт всё состояние.

use crate::block::{Source, Time};
use crate::net::{CheckpointProof, Data};
use crate::node::Frame;
use crate::record::{Hash, Number, Positive, Version};
use crate::wire::{List, Refusal, Rule, Valid, link, record, variant};
use types::Label;

record! {
    /// Два верных подтверждения разных блоков одной высоты.
    Heights {
        "свой" ours: Valid<Source>,
        "чужой" theirs: Valid<Source>,
    }
    /// Две точки с одним номером. Свою доказывает журнал реестра, чужую — точка с этим номером или следующая за ней.
    Points {
        "номер" number: Number,
        "своя" ours: Hash,
        "чужая" theirs: Hash,
        "свидетельства" proofs: List<Valid<CheckpointProof>, 1, 2>,
    }
    /// Байты точки неизвестной версии. Без них версию потребовала своя история.
    Newer { "точка" point: Option<Data>, }
    OfHeight {
        "комитет" committee: Label,
        "h" height: Positive,
    }
    OfPoint { "номер" number: Number, }
    /// Прежняя своя точка, с которой сверяют ряд.
    Target {
        "номер" number: Number,
        "h" height: Number,
        "блок" block: Hash,
    }
    /// Спор без свидетельств. `truth` — верный блок этого места, если он уже известен.
    Pair {
        "место" place: PairPlace,
        "первый" first: Hash,
        "второй" second: Hash,
        "верный" truth: Option<Hash>,
    }
    State {
        "версия" version: Version,
        "genesis_id" genesis_id: Hash,
        "точка" point: Option<Valid<CheckpointProof>>,
        "отсчёт" since: Time,
        "сверка" link: List<Target, 0, 16>,
        "остановка" halt: Option<Cause>,
        "открытые" open: List<Valid<Pair>, 0, 16>,
        "разобранные" closed: List<Valid<Pair>, 0, 256>,
    }
}

variant! {
    Cause {
        1 Heights(Box<Valid<Heights>>) "блоки высоты",
        2 Points(Box<Valid<Points>>) "точки",
        3 Version(Newer) "версия",
    }
    PairPlace { 1 Height(OfHeight) "высота", 2 Point(OfPoint) "точка", }
    /// Данные записи журнала основания.
    TrustData { 48 State(Box<State>) "основание", }
}

pub type TrustFrame = Frame<TrustData>;

impl Rule for Heights {
    fn check(&self) -> Result<(), Refusal> {
        let (ours, theirs) = (&self.ours.header, &self.theirs.header);
        link(ours.place == theirs.place && ours != theirs)
    }
}

impl Rule for Points {
    fn check(&self) -> Result<(), Refusal> {
        link(self.ours != self.theirs)
    }
}

impl Rule for Pair {
    fn check(&self) -> Result<(), Refusal> {
        link(self.first != self.second)
    }
}
