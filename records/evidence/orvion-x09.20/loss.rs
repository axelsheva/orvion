//! Опыт R-3 orvion-x09.20: валидатор одного процесса теряет источник времени.
//! Аргументы: chronyd, строка настроек клиента, два адреса сервера. Ответ о времени даёт пакет time.
//! Программа печатает «ОСТАНОВИТЬ» и «ВЕРНУТЬ» и ждёт строку на входе: источником управляет сценарий.

#[allow(dead_code)]
mod core;
#[allow(dead_code)]
#[path = "../../../../crates/store/src/model.rs"]
mod model;
#[allow(dead_code)]
mod node;
#[allow(dead_code)]
mod tap;
#[allow(dead_code)]
mod world;

use format::block::VoteKind;
use format::votes::Message;
use node::Bug;
use store::{Disk, Error};
use time::NoTime;
use time::machine::{self, Source};
use world::{History, Scenario, World};

const BLOCK: usize = 4_096;
/// Столько высот узел решает в каждой части: при четырёх узлах он ведёт раунд 0 хотя бы одной.
const HEIGHTS: u64 = 12;
/// Порядков событий на историю с повторным предложением.
const SEEDS: u64 = 20;

/// Что узел подписал за часть. Голоса считают только за чужие предложения, на которые узел ответил в этой части
/// до своего голоса: пустой голос по таймеру, когда предложение не дошло, к времени не относится.
#[derive(Debug, Default, PartialEq)]
struct Part {
    decided: u64,
    /// Новые блоки, которые узел предложил сам.
    own_blocks: usize,
    /// Предголоса за новый блок и пустые.
    new_yes: usize,
    new_nil: usize,
    /// То же для повторных предложений с кворумом раунда `vr`.
    again_yes: usize,
    again_nil: usize,
}

/// `said` и `judged` — где часть началась в сообщениях мира и в ответах узла.
fn part(world: &mut World, me: u8, said: usize, judged: usize, decided: u64) -> Part {
    let answers = world.node(me).expect("узел работает").judged()[judged..].to_vec();
    let mine = |(by, _): &&(u8, Message)| *by == me;
    let mut part = Part {
        decided,
        own_blocks: (world.said[said..].iter().filter(mine))
            .filter(|(_, m)| matches!(m, Message::Proposal(p) if p.valid_round.is_none()))
            .count(),
        ..Part::default()
    };
    for (height, round, is_again) in answers {
        let vote = world.said.iter().filter(mine).find_map(|(_, m)| match m {
            Message::Vote(v)
                if v.kind == VoteKind::Prevote
                    && (v.place.height.get(), v.round.get()) == (height, round) =>
            {
                Some(v.target.is_some())
            }
            _ => None,
        });
        match (is_again, vote) {
            (false, Some(true)) => part.new_yes += 1,
            (false, Some(false)) => part.new_nil += 1,
            (true, Some(true)) => part.again_yes += 1,
            (true, Some(false)) => part.again_nil += 1,
            // Высоту решили раньше его голоса.
            (_, None) => {}
        }
    }
    part
}

fn scenario(history: History, victim: u8, bug: Bug) -> Scenario {
    Scenario {
        history,
        victim,
        three: false,
        all: false,
        size: 32 * BLOCK,
        seed: 1,
        bug,
    }
}

/// Прогнать части с ответами `answers`, высот в каждой не меньше [`HEIGHTS`].
fn walk(scenario: Scenario, answers: &[bool]) -> Vec<Part> {
    let me = scenario.victim;
    let mut world = World::new(scenario).prepare();
    world.walk(1);
    while world.node(me).is_none() {
        world.walk(1);
    }
    let mut parts = Vec::new();
    for has_time in answers {
        let node = world.node(me).expect("узел работает");
        node.set_time(*has_time);
        let judged = node.judged().len();
        let (said, start) = (world.said.len(), world.decided(me));
        let mut events = 0;
        while world.decided(me) < start + HEIGHTS && events < 20_000 {
            world.walk(1);
            events += 1;
        }
        assert!(
            world.halt(me).is_none(),
            "узел остановлен: {:?}",
            world.halt(me)
        );
        assert!(!world.has_double(), "два разных сообщения");
        let decided = world.decided(me) - start;
        parts.push(part(&mut world, me, said, judged, decided));
    }
    parts
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [chronyd, extra, first, second] = &args[..] else {
        panic!("нужно 4 аргумента: chronyd, строка настроек, два сервера");
    };
    let sources =
        [("a", first), ("b", second)].map(|(operator, server)| Source { operator, server });
    let mut clock = time::Clock::default();
    let mut answer = |command: &str| {
        if !command.is_empty() {
            println!("{command}");
            std::io::stdin()
                .read_line(&mut String::new())
                .expect("ответ сценария");
        }
        let checked = machine::check(&mut clock, &[chronyd.as_str()], &sources, &[extra.as_str()]);
        let time = clock.time(machine::read());
        println!("проверка источников: {checked:?}, точное время: {time:?}");
        time.map(|_| ())
    };
    let answers = [answer(""), answer("ОСТАНОВИТЬ"), answer("ВЕРНУТЬ")];
    let mut is_right = answers == [Ok(()), Err(NoTime::Missing), Ok(())];
    let answers = answers.map(|answer| answer.is_ok());

    for (bug, holds) in [(Bug::None, true), (Bug::NoTimeRule, false)] {
        println!(
            "{}",
            if holds {
                "узел проверяет время"
            } else {
                "контроль: правила времени нет"
            }
        );
        for me in 0..4 {
            let parts = walk(scenario(History::Simple, me, bug), &answers);
            for (name, part) in ["до", "без источника", "после"].iter().zip(&parts)
            {
                println!("  узел {me}, {name}: {part:?}");
            }
            let full = |p: &Part| {
                p.decided >= HEIGHTS && p.own_blocks > 0 && p.new_yes > 2 && p.new_nil == 0
            };
            let silent = |p: &Part| {
                p.decided >= HEIGHTS && p.own_blocks == 0 && p.new_yes == 0 && p.new_nil > 2
            };
            is_right &= full(&parts[0]) && full(&parts[2]);
            is_right &= if holds {
                silent(&parts[1])
            } else {
                full(&parts[1])
            };
        }
    }
    // Повторные предложения: блокировку в раунде 0 ставит один узел, и блок предлагают снова. Один случай мало говорит:
    // пока сеть истории держит кворум раунда 0, повтор получает пустой голос и у контроля.
    let again = |bug| {
        let mut sum = Part::default();
        for (owner, me, seed) in (0..3u8)
            .flat_map(|owner| (0..4u8).map(move |me| (owner, me)))
            .flat_map(|(owner, me)| (1..=SEEDS).map(move |seed| (owner, me, seed)))
        {
            let scenario = Scenario {
                seed,
                ..scenario(History::Locked(owner), me, bug)
            };
            let part = walk(scenario, &[answers[1]]).remove(0);
            sum.decided += part.decided;
            sum.own_blocks += part.own_blocks;
            sum.new_yes += part.new_yes;
            sum.new_nil += part.new_nil;
            sum.again_yes += part.again_yes;
            sum.again_nil += part.again_nil;
        }
        println!(
            "повторные предложения без источника, историй {}, {bug:?}: {sum:?}",
            12 * SEEDS
        );
        sum
    };
    let (lost, control) = (again(Bug::None), again(Bug::NoTimeRule));
    is_right &= lost.again_yes > 0 && lost.new_yes == 0 && lost.own_blocks == 0;
    is_right &=
        lost.again_nil <= control.again_nil && control.new_yes > 0 && control.own_blocks > 0;
    println!(
        "{}",
        if is_right {
            "ВСЁ СОВПАЛО"
        } else {
            "РАСХОЖДЕНИЕ"
        }
    );
    std::process::exit(i32::from(!is_right));
}
