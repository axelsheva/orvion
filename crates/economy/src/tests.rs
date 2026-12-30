//! Буквы K01, K04, K06, K13 и K14 — docs/d3/a14-examples.md#inputs, шаги T07 — docs/d4/a19-catalog.md#t07.
//! Ожидаемые числа взяты из документов или посчитаны вручную, а не этой программой.

mod terms;

use crate::answer;

const FORMAT: &str = include_str!("../../../docs/d3/a14-t07-format.md");
const T07: &str = include_str!("../../../docs/d3/a14-t07.txt");

/// Заголовок и G1 — строки 1–11, поэтому тело начинается со строки 12.
const G1: &str = "orvion-economy 1
profile unit 1000000
profile max 999999999999999999
profile pool 100000000000000
profile batch 100
profile sample 2
profile alpha 7/10
profile beta 1/2
profile weight 1000
profile minimum 1000
profile price 170
";

fn whole(input: &str) -> String {
    answer(input.as_bytes()).unwrap_or_else(|refusal| format!("{refusal}\n"))
}

fn run(body: &str) -> String {
    whole(&format!("{G1}{body}"))
}

/// G1 с другими строками.
fn with(changes: &[(&str, &str)], body: &str) -> String {
    let mut head = G1.to_string();
    for (from, to) in changes {
        assert!(head.contains(from), "{from}");
        head = head.replace(from, to);
    }
    whole(&format!("{head}{body}"))
}

/// Строки ответа, которые начинаются с этого слова.
fn only<'a>(out: &'a str, word: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|line| line.split(' ').next() == Some(word))
        .collect()
}

fn last(out: &str) -> &str {
    out.lines().last().unwrap_or_default()
}

/// Журнал K01: у P1 три партии, у P2 три, у P3 одна. Вторая партия P2 — с этими неверными единицами.
fn k01(wrong: &str) -> String {
    let mut body = String::from("launch\nclass cpu 1\n");
    for (key, batches) in [("P1", 3), ("P2", 3), ("P3", 1)] {
        for number in 1..=batches {
            let wrong = if (key, number) == ("P2", 2) {
                wrong
            } else {
                "-"
            };
            body += &format!("receipt {key} cpu {number} 3,57 {wrong}\n");
        }
    }
    body
}

#[test]
fn example_from_the_document() {
    let blocks: Vec<_> = FORMAT
        .split("```text\n")
        .skip(1)
        .filter_map(|part| part.split("```").next())
        .collect();
    let [input, expected] = blocks[..] else {
        panic!("в документе не два блока")
    };
    assert_eq!(whole(input), expected);
}

#[test]
fn t07_gives_the_catalog_numbers() {
    let out = whole(T07);
    assert_eq!(
        only(&out, "payout"),
        [
            "payout P1 23076923076923",
            "payout P2 23076923076923",
            "payout P3 7692307692307",
            "payout P4 23076923076923",
            "payout P5 23076923076923",
            "payout P6 0",
        ]
    );
    assert_eq!(only(&out, "supply"), ["supply 99999999999999 rest 1"]);
    let members = ["P1 O1", "P2 O2", "P3 O3", "P4 O4", "P5 O5"].map(|m| format!("member {m} 1000"));
    assert_eq!(only(&out, "member"), members);
    assert_eq!(only(&out, "members"), ["members 5 5000"]);
    assert_eq!(only(&out, "price"), ["price 170"]);
    assert_eq!(only(&out, "capture"), ["capture skipped"]);
    let years = only(&out, "year");
    assert_eq!(years.len(), 40);
    assert_eq!(years[0], "year 1 1/20 4999999999999 104999999999998");
    assert!(years[19].ends_with(" 143761562963665"));
    assert!(years[39].ends_with(" 121243042132354"));
    assert_eq!(
        only(&out, "charged"),
        ["charged 14 5 6 3", "charged 15 7 8 0"]
    );
}

#[test]
fn k01_distribution() {
    let shares = [
        "payout P1 42857142857142",
        "payout P2 42857142857142",
        "payout P3 14285714285714",
    ];
    let out = run(&k01("-"));
    assert_eq!(only(&out, "payout"), shares);
    assert_eq!(only(&out, "supply"), ["supply 99999999999998 rest 2"]);
    // г: журнал пуст или все баллы сняты.
    assert_eq!(run("launch\n"), "launch none\n");
    assert_eq!(
        run("launch\nclass cpu 1\nreceipt P1 cpu 1 3,57 3\n"),
        "points P1 0\nlaunch none\n"
    );
    // д
    let out = run(&k01("57"));
    assert_eq!(
        only(&out, "payout"),
        [
            "payout P1 75000000000000",
            "payout P2 0",
            "payout P3 25000000000000"
        ]
    );
    // е: второго начисления формат не допускает.
    assert_eq!(run(&(k01("-") + "launch\n")), "refused 21 ORDER launch\n");
    // ж
    let split = k01("-")
        .replace("P1 cpu 2", "P1b cpu 1")
        .replace("P1 cpu 3", "P1c cpu 1");
    let each = ["P1", "P1b", "P1c"].map(|key| format!("payout {key} 14285714285714"));
    assert_eq!(only(&run(&split), "payout")[..3], each);
}

/// Из двух квитанций одной партии действует первая: порядок меняет ответ.
#[test]
fn first_receipt_of_a_batch_wins() {
    let pair = |first: &str, second: &str| {
        let head = "launch\nclass cpu 1\nreceipt Z cpu 1 1,2 -\n";
        let out = run(&format!(
            "{head}receipt A cpu 1 3,57 {first}\nreceipt A cpu 1 3,57 {second}\n"
        ));
        only(&out, "points").join(" ")
    };
    assert_eq!(pair("-", "3"), "points A 100 points Z 100");
    assert_eq!(pair("3", "-"), "points A 0 points Z 100");
}

#[test]
fn objections() {
    // У A три партии, вторая из них — другого класса и на 200 баллов. У B одна, единица 50 неверна.
    let head = "launch\nclass cpu 1\nclass gpu 2\nreceipt A cpu 1 3,57 -\nreceipt A cpu 2 3,57 -\n\
                receipt B cpu 1 3,57 50\nreceipt A gpu 1 3,57 -\nreceipt C cpu 1 3,57 3\n";
    let points = |objections: &str| only(&run(&format!("{head}{objections}")), "points").join(", ");
    assert_eq!(points(""), "points A 400, points B 100, points C 0");
    assert_eq!(
        points("objection A B cpu 1 50\n"),
        "points A 400, points B 0, points C 0"
    );
    // Ошибка стоит последней партии по журналу, какого бы класса она ни была.
    let wrong = "objection A B cpu 1 49\n";
    assert_eq!(points(wrong), "points A 200, points B 100, points C 0");
    assert_eq!(
        points(&wrong.repeat(2)),
        "points A 100, points B 100, points C 0"
    );
    // Возражений не больше, чем партий: четвёртое, верное, не действует.
    assert_eq!(
        points(&(wrong.repeat(3) + "objection A B cpu 1 50\n")),
        "points A 0, points B 100, points C 0"
    );
    // Возражать может только ключ с баллами после выборки.
    assert_eq!(
        points("objection C B cpu 1 50\nobjection D B cpu 1 50\n"),
        points("")
    );
    // Снятые возражением баллы права возразить не отнимают: порядок не важен.
    let both = ["objection A B cpu 1 50\n", "objection B A cpu 1 7\n"];
    assert_eq!(
        points(&both.concat()),
        "points A 400, points B 0, points C 0"
    );
    assert_eq!(points(&[both[1], both[0]].concat()), points(&both.concat()));
    // Ошибочное возражение ключу без баллов стоит партии, верное ничего не меняет.
    assert_eq!(
        points("objection A C cpu 1 4\n"),
        "points A 200, points B 100, points C 0"
    );
    assert_eq!(points("objection A C cpu 1 3\n"), points(""));
}

/// Пять ключей с равной выплатой 20 000 000 ORV, заявки по 1000 ORV от пяти операторов.
fn five(stakes: &str, synced: &str) -> String {
    let mut body = String::from("launch\nclass cpu 1\n");
    for key in 1..=5 {
        body += &format!("receipt P{key} cpu 1 3,57 -\n");
    }
    for part in stakes.split_terminator(", ") {
        body += &format!("stake {part}\n");
    }
    for key in synced.split_terminator(' ') {
        body += &format!("synced {key}\n");
    }
    body
}

const STAKES: &str =
    "P1 1000000000 O1, P2 1000000000 O2, P3 1000000000 O3, P4 1000000000 O4, P5 1000000000 O5";
const ALL: &str = "P1 P2 P3 P4 P5";

#[test]
fn first_members() {
    let members = |stakes: &str, synced: &str| {
        let out = run(&five(stakes, synced));
        only(&out, "members").join("")
    };
    assert_eq!(members(STAKES, ALL), "members 5 5");
    assert_eq!(members("", ALL), "members none");
    // Без синхронизации кандидатов четыре, и у каждого больше 1/5.
    assert_eq!(members(STAKES, "P1 P2 P3 P4"), "members none");
    let four = STAKES.replace(", P5 1000000000 O5", "");
    assert_eq!(members(&four, ALL), "members none");
    // Пятая часть считается по оператору, а не по ключу.
    assert_eq!(members(&STAKES.replace("O5", "O4"), ALL), "members none");
    let more = STAKES.replace("P5 1000000000", "P5 2000000000");
    assert_eq!(members(&more, ALL), "members none");
    // Меньше минимума и больше выплаты — не кандидат. Равно им — кандидат.
    assert_eq!(
        members(&STAKES.replace("P5 1000000000", "P5 999999999"), ALL),
        "members none"
    );
    let rich = STAKES.replace("1000000000", "20000000000000");
    assert_eq!(members(&rich, ALL), "members 5 100000");
    assert_eq!(
        members(&rich.replace("P5 20000000000000", "P5 20000000000001"), ALL),
        "members none"
    );
    // Действует первая заявка ключа, даже негодная.
    assert_eq!(
        members(&format!("{STAKES}, P5 2000000000 O5"), ALL),
        "members 5 5"
    );
    assert_eq!(members(&format!("P5 1 O5, {STAKES}"), ALL), "members none");
    // Вес — целая часть.
    let out = run(&five(&STAKES.replace("1000000000", "2999999999"), ALL));
    assert_eq!(only(&out, "member")[4], "member P5 O5 2");
}

/// Минимум сверяют с заявкой, а не с весом: до 1999,999999 ORV при минимуме 2000 — не кандидат.
#[test]
fn minimum_is_not_the_weight() {
    let change = [("minimum 1000", "minimum 2000")];
    let members = |amount: &str| {
        let out = with(&change, &five(&STAKES.replace("1000000000", amount), ALL));
        only(&out, "members").join("")
    };
    assert_eq!(members("1999999999"), "members none");
    assert_eq!(members("2000000000"), "members 5 10");
}

/// Имена ключей и порядок строк разных ключей на суммы не влияют.
#[test]
fn order_of_keys_does_not_matter() {
    let straight = run(&five(STAKES, ALL));
    let mut stakes: Vec<_> = STAKES.split(", ").collect();
    stakes.reverse();
    let mut lines: Vec<String> = five(&stakes.join(", "), "P3 P1 P5 P2 P4")
        .lines()
        .map(String::from)
        .collect();
    lines[2..7].reverse();
    assert_eq!(run(&(lines.join("\n") + "\n")), straight);
}

#[test]
fn k04_years_and_days() {
    let out = run("years 100000000000000 0\nyears 100000000000000 1000000000000\n");
    let years = only(&out, "year");
    assert!(years[0].starts_with("year 1 1/20 5000000000000 "));
    assert!(years[1].starts_with("year 2 17/400 4462500000000 "));
    // е: 5 % × 0,85^9 и ровно 1 %.
    assert!(years[9].starts_with("year 10 118587876497/10240000000000 "));
    assert!(years[10].starts_with("year 11 1/100 "));
    assert!(years[19].ends_with(" 143761562963670"));
    assert!(years[39].ends_with(" 121243042132358"));

    let quota = |days: &str| run(&format!("quota 100000000000000 {days}\n"));
    assert_eq!(quota("1 1"), "quota 1 1 1 13698630136\n");
    assert_eq!(quota("5 6"), "quota 1 5 6 27397260274\n");
    let days: u128 = (1..=365)
        .map(|day| {
            quota(&format!("{day} {day}"))
                .trim_end()
                .rsplit(' ')
                .next()
                .unwrap()
                .parse::<u128>()
                .unwrap()
        })
        .sum();
    assert_eq!(days, 5_000_000_000_000);
    assert_eq!(quota("1 365"), "quota 1 1 365 5000000000000\n");
    // Сутки 366 — год 2, номер 1: ⌊4462500000000 / 365⌋.
    assert_eq!(quota("366 366"), "quota 2 1 1 12226027397\n");
    assert_eq!(quota("6936 7300"), "quota 20 1 365 1423381811521\n");
}

/// K06. S здесь 1150: свободно 1000 и два кошелька. Баллы — e1 и e2 по одному.
fn k06(accrued: &str, works: u32, validators: &str) -> String {
    let supply = if accrued.is_empty() { 1150 } else { 1159 };
    let workers = if works == 0 {
        ""
    } else {
        "worker e1 1\nworker e2 1\n"
    };
    run(&format!(
        "state {supply} 0 1000 0 0 0 0 100 50\n{accrued}close 1001 0 {works}\n{validators}{workers}"
    ))
}

const PAIR: &str = "validator v1 2\nvalidator v2 1\n";

#[test]
fn k06_day_rewards() {
    // а–г
    let out = k06("", 2, PAIR);
    let paid = [
        "paid validator v1 466 66",
        "paid validator v2 233 33",
        "paid worker e1 150 25",
        "paid worker e2 150 25",
    ];
    assert_eq!(only(&out, "paid"), paid);
    assert_eq!(only(&out, "issued"), ["issued 700 301 999"]);
    assert_eq!(last(&out), "state 2149 0 2148 0 0 0 0 0 1 0");
    // д
    let out = k06("", 0, PAIR);
    assert_eq!(only(&out, "issued"), ["issued 700 301 699"]);
    assert!(last(&out).ends_with(" 1 50"));
    // е
    assert_eq!(
        only(&k06("", 2, "validator v1 2\n"), "paid")[0],
        "paid validator v1 700 100"
    );
    // з
    let out = run("state 159 0 0 0 0 0 0 100 50\naccrued c1 6 3\ncollect c1\ncollected c1\n");
    assert_eq!(last(&out), "state 159 0 0 0 0 0 0 0 106 53");
    // и
    let out = k06("accrued registry 6 3\n", 2, PAIR);
    assert_eq!(
        only(&out, "paid")[..2],
        ["paid validator v1 466 70", "paid validator v2 233 35"]
    );
    // Кошелёк работы вырос на 3, до 53: по 26 исполнителям, остаток 1.
    assert!(last(&out).ends_with(" 0 1 1"));
    // к
    let out = k06("", 4, PAIR);
    assert_eq!(
        only(&out, "paid")[2..],
        ["paid worker e1 75 12", "paid worker e2 75 12"]
    );
    assert!(last(&out).ends_with(" 1 26"));
    // Без валидаторов их часть не выпускают, кошелёк ждёт.
    let out = k06("", 2, "");
    assert_eq!(only(&out, "issued"), ["issued 700 301 300"]);
    assert!(last(&out).ends_with(" 100 0"));
}

#[test]
fn k13_and_k14() {
    assert_eq!(run("share 300 600 100\n"), "share 3/10\n");
    assert_eq!(run("share 0 0 0\n"), "share none\n");
    // K13 в: у владельца без залога строки paid нет, и свободное вырастает ровно на выплаты.
    assert_eq!(only(&k06("", 0, PAIR), "paid").len(), 2);

    // K14, ORV × 10^6. Члены: 700, 50, 150, 20, 10 и 30.
    assert_eq!(run("burned 1000000000 960000000\n"), "burned 40000000\n");
    let state = "state 1000000000 40000000 700000000 50000000 150000000 0 20000000 30000000 0\naccrued c1 10000000 0\n";
    let out = run(&format!(
        "{state}close 0 40000000 0\ncollect c1\ncollected c1\n"
    ));
    let supplies: Vec<_> = only(&out, "state")
        .iter()
        .map(|line| line.split(' ').nth(1).unwrap())
        .collect();
    assert_eq!(
        supplies,
        ["1000000000", "960000000", "960000000", "960000000"]
    );
    assert_eq!(
        last(&out),
        "state 960000000 0 700000000 50000000 150000000 0 20000000 0 35000000 5000000"
    );
}

/// Ни один член равенства не ноль, и каждое событие оставляет равенство верным.
#[test]
fn every_term_of_the_sum() {
    let state = [1000, 10, 100, 110, 120, 130, 140, 150, 160];
    let line = |s: [u32; 9]| {
        format!(
            "state {}\naccrued c1 50 20\naccrued registry 7 3\n",
            s.map(|n| n.to_string()).join(" ")
        )
    };
    let events = "charge c1 11 3\ncollect c1\ncharge c1 4 0\nreturned c1\nseize 20\ncollect c1\ncollected c1\nclose 100 17 0\n";
    let out = run(&(line(state) + events));
    let states = only(&out, "state");
    assert_eq!(states[0], "state 1000 10 100 110 120 130 140 80 150 160");
    assert_eq!(states[1], "state 1000 15 86 110 120 130 140 89 150 160");
    assert_eq!(states[2], "state 1000 15 86 189 120 130 140 10 150 160");
    assert_eq!(states[3], "state 1000 17 82 189 120 130 140 12 150 160");
    assert_eq!(states[4], "state 1000 17 82 110 120 130 140 91 150 160");
    assert_eq!(states[5], "state 1000 17 82 110 100 130 160 91 150 160");
    // Комиссия c1: 56 + 2 = 58 и 23. Валидаторам 29 + 23, работе 29.
    assert_eq!(states[7], "state 1000 17 82 110 100 130 160 10 202 189");
    // Своя комиссия реестра: 3 + 3 и 4.
    assert_eq!(states[8], "state 983 0 82 110 100 130 160 0 208 193");
    // На единицу больше или меньше в любом члене — отказ.
    for place in 0..9 {
        for value in [state[place] - 1, state[place] + 1] {
            let mut other = state;
            other[place] = value;
            assert_eq!(run(&line(other)), "refused 12 SUM state\n", "{other:?}");
        }
    }
    for other in ["accrued c1 51 20", "accrued c1 50 19"] {
        assert_eq!(
            run(&line(state).replace("accrued c1 50 20", other)),
            "refused 12 SUM state\n"
        );
    }
}

/// Закрытие берёт только названное сжигание. S ровно MAX верен.
#[test]
fn close_takes_the_named_burn() {
    let out = run("state 100 20 80 0 0 0 0 0 0\nclose 0 5 0\n");
    assert_eq!(last(&out), "state 95 15 80 0 0 0 0 0 0 0");
    let full = "999999999999999999 0 999999999999999999 0 0 0 0 0 0";
    let out = run(&format!("state {full}\nclose 0 0 0\n"));
    assert_eq!(last(&out), format!("state {full} 0"));
}

#[test]
fn state_from_the_launch() {
    let out = run(&(five(STAKES, ALL) + "state launch\n"));
    assert_eq!(
        last(&out),
        "state 100000000000000 0 99995000000000 0 5000000000 0 0 0 0 0"
    );
    assert_eq!(
        run(&(five("", ALL) + "state launch\n")),
        "refused 24 STATE state\n"
    );
}

/// Входы у самого края: каждый верен, хотя похож на отказ.
#[test]
fn accepted_at_the_edge() {
    // Раздача есть, а состава нет: годам этого достаточно.
    let out = run(&(five("", ALL) + "years launch 0\nquota launch 366 367\n"));
    assert_eq!(only(&out, "year").len(), 20);
    assert_eq!(only(&out, "quota"), ["quota 2 1 2 24452054794"]);
    // `accrued` идёт и за `state launch`.
    let launch = five(STAKES, ALL);
    assert!(run(&format!("{launch}state launch\naccrued c1 0 0\n")).ends_with(" 0 0 0 0\n"));
    assert_eq!(
        run(&format!("{launch}state launch\naccrued c1 1 0\n")),
        "refused 29 SUM state\n"
    );
    // Один ключ — и валидатор, и исполнитель. Порядок ответа — по именам.
    let close = "close 1000 0 2\nvalidator b 1\nvalidator a 1\nworker b 1\nworker a 1\n";
    let out = run(&format!("state 0 0 0 0 0 0 0 0 0\n{close}"));
    let paid = [
        "validator a 350 0",
        "validator b 350 0",
        "worker a 150 0",
        "worker b 150 0",
    ];
    assert_eq!(only(&out, "paid"), paid.map(|line| format!("paid {line}")));
    // Реестр начисляет и сам себе.
    let out = run("state 100 0 100 0 0 0 0 0 0\ncharge registry 11 3\n");
    assert_eq!(last(&out), "state 100 5 86 0 0 0 0 9 0 0");
    assert_eq!(run("share 0 5 0\n"), "share 0/1\n");
    assert_eq!(run("burned 7 7\n"), "burned 0\n");
    // По emission.py: от 101 при сжигании 6 к концу года 20 остаётся ровно 0, а от 100 уже не хватает.
    assert_eq!(last(&run("years 101 6\n")), "year 20 1/100 0 0");
    assert_eq!(run("years 100 6\n"), "refused 12 STATE years\n");
    // S с выпуском 1050 больше MAX 1000, но после сжигания — ровно 1000.
    let out = with(&SMALL, "years 1000 50\n");
    assert_eq!(out.lines().next(), Some("year 1 1/20 50 1000"));
    // Баллы снятого ключа в сумму не входят.
    let caught = "launch\nclass cpu 999999999999999999\nreceipt A cpu 1 3,57 3\n";
    assert_eq!(run(caught), "points A 0\nlaunch none\n");
    // Нулевой пул и нулевая заявка верны.
    assert_eq!(
        only(&with(&SMALL[1..], &launch), "supply"),
        ["supply 0 rest 0"]
    );
    let zero = STAKES.replace("P5 1000000000", "P5 0");
    assert_eq!(only(&run(&five(&zero, ALL)), "members"), ["members none"]);
}

/// То же для журнала: повторы, пределы и первая заявка.
#[test]
fn accepted_in_the_journal() {
    // Повтор записи о синхронизации её не отменяет.
    assert_eq!(
        only(&run(&five(STAKES, "P1 P1 P2 P3 P4 P5")), "members"),
        ["members 5 5"]
    );
    // Оператора называет первая заявка.
    let out = run(&five(&format!("{STAKES}, P5 1000000000 O4"), ALL));
    assert_eq!(only(&out, "member")[4], "member P5 O5 1");
    // Верное возражение тоже занимает место: у A одна партия, второе не действует.
    let journal = "launch\nclass cpu 1\nreceipt A cpu 1 3,57 -\nreceipt B cpu 1 3,57 9\nreceipt C cpu 1 3,57 9\n\
                   objection A B cpu 1 9\nobjection A C cpu 1 9\n";
    assert_eq!(
        only(&run(journal), "points"),
        ["points A 100", "points B 0", "points C 100"]
    );
    // Выборка — вся партия.
    let out = with(
        &[("batch 100", "batch 2")],
        "launch\nclass cpu 1\nreceipt A cpu 1 1,2 -\n",
    );
    assert_eq!(only(&out, "points"), ["points A 2"]);
    let long = "a".repeat(32);
    let out = run(&format!(
        "launch\nclass {long} 1\nreceipt {long} {long} 1 3,57 -\n"
    ));
    assert_eq!(only(&out, "points"), [format!("points {long} 100")]);
}

/// То же для событий: ноль, весь остаток и заметка внутри закрытия.
#[test]
fn accepted_events() {
    let books = "state 100 0 60 0 40 0 0 0 0\n";
    let after = |events: &str| last(&run(&format!("{books}{events}"))).to_string();
    assert_eq!(after("charge c1 0 0\n"), "state 100 0 60 0 40 0 0 0 0 0");
    assert_eq!(
        after("charge c1 0 3\ncollect c1\n"),
        "state 100 0 57 3 40 0 0 0 0 0"
    );
    assert_eq!(after("charge c1 60 0\n"), "state 100 30 0 0 40 0 0 30 0 0");
    assert_eq!(after("seize 40\n"), "state 100 0 60 0 0 0 40 0 0 0");
    assert_eq!(
        after("close 10 0 0\n\n# note\nvalidator v1 1\n"),
        "state 107 0 67 0 40 0 0 0 0 0"
    );
}

/// MAX = 1000. Пул тогда тоже мал.
const SMALL: [(&str, &str); 2] = [
    ("max 999999999999999999", "max 1000"),
    ("pool 100000000000000", "pool 0"),
];

/// Каждый вид отказа: тело после профиля и ответ. Первая строка тела — двенадцатая.
#[test]
fn refusals() {
    let journal = "launch\nclass cpu 1\nreceipt A cpu 1 3,57 -\n";
    let books = "state 100 0 100 0 0 0 0 0 0\n";
    for (body, expected) in [
        ("launch", "12 FORM launch"),
        ("launch \n", "12 FORM launch"),
        (" launch\n", "12 FORM ?"),
        ("launch\r\n", "12 FORM ?"),
        ("start\n", "12 FORM ?"),
        ("end\n", "12 FORM end"),
        ("years 1\n", "12 FORM years"),
        ("years 01 0\n", "12 FORM years"),
        ("years +1 0\n", "12 FORM years"),
        ("years  0\n", "12 FORM years"),
        ("years 1000000000000000000 0\n", "12 FORM years"),
        ("state 1 2 3\n", "12 FORM state"),
        ("# заметка\n", "12 FORM ?"),
        ("\n# note\nlaunch\nclass a+b 1\n", "15 FORM class"),
        (
            "launch\nclass aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1\n",
            "13 FORM class",
        ),
        (
            "launch\nclass cpu 1\nreceipt A cpu 1 57,3 -\n",
            "14 FORM receipt",
        ),
        (
            "launch\nclass cpu 1\nreceipt A cpu 1 3,3 -\n",
            "14 FORM receipt",
        ),
        ("profile price 170\n", "12 ORDER profile"),
        ("orvion-economy 1\n", "12 ORDER orvion-economy"),
        ("class cpu 1\n", "12 ORDER class"),
        ("years 1 0\nlaunch\n", "13 ORDER launch"),
        ("charge c1 1 0\n", "12 ORDER charge"),
        ("launch\nsynced A\nstake A 1 O\n", "14 ORDER stake"),
        ("launch\nclass cpu 0\n", "13 RANGE class"),
        (
            "launch\nclass cpu 1\nreceipt A cpu 1 3,57 -\nclass gpu 1\n",
            "15 ORDER class",
        ),
        ("launch\nsynced a+b\n", "13 FORM synced"),
        ("points P1 1\n", "12 FORM ?"),
        (
            "launch\nclass cpu 1\nreceipt A cpu 0 3,57 -\n",
            "14 RANGE receipt",
        ),
        (
            "launch\nclass cpu 1\nreceipt A cpu 1 3 -\n",
            "14 RANGE receipt",
        ),
        (
            "launch\nclass cpu 1\nreceipt A cpu 1 3,101 -\n",
            "14 RANGE receipt",
        ),
        (
            "launch\nclass cpu 1\nreceipt A cpu 1 3,57 0\n",
            "14 RANGE receipt",
        ),
        ("quota 1 0 1\n", "12 RANGE quota"),
        ("quota 1 2 1\n", "12 RANGE quota"),
        ("quota 1 365 366\n", "12 RANGE quota"),
        ("quota 1 7301 7301\n", "12 RANGE quota"),
        ("burned 1 2\n", "12 RANGE burned"),
        ("launch\nclass cpu 1\nclass cpu 2\n", "14 REPEAT class"),
        ("launch\nclass cpu 1\nclass cpu 0\n", "14 RANGE class"),
        (
            "launch\nclass cpu 1\nreceipt A gpu 1 3,57 -\n",
            "14 REFERENCE receipt",
        ),
        ("years launch 0\n", "12 REFERENCE years"),
        ("quota launch 1 1\n", "12 REFERENCE quota"),
        ("state launch\n", "12 REFERENCE state"),
        ("launch\nyears launch 0\n", "13 STATE years"),
        ("launch\nquota launch 1 1\n", "13 STATE quota"),
        ("launch\nstate launch\n", "13 STATE state"),
        ("years 100 106\n", "12 STATE years"),
        ("years 999999999999999999 0\n", "12 OVERFLOW years"),
        ("quota 999999999999999999 366 366\n", "12 OVERFLOW quota"),
        // Ошибка чтения в конце важнее ошибки расчёта в начале.
        ("years 100 106\nstart\n", "13 FORM ?"),
    ] {
        assert_eq!(run(body), format!("refused {expected}\n"), "{body}");
    }
    for (body, expected) in [
        ("receipt A cpu 1 3,58 -\n", "15 REPEAT receipt"),
        ("objection B A cpu 1 101\n", "15 RANGE objection"),
        ("objection B A cpu 0 1\n", "15 RANGE objection"),
        ("objection A A cpu 1 1\n", "15 REFERENCE objection"),
        ("objection A A cpu 1 101\n", "15 RANGE objection"),
        ("objection B A cpu 2 1\n", "15 REFERENCE objection"),
    ] {
        assert_eq!(
            run(&format!("{journal}{body}")),
            format!("refused {expected}\n"),
            "{body}"
        );
    }
    for (body, expected) in [
        ("accrued c1 0 0\naccrued c1 0 0\n", "14 REPEAT accrued"),
        ("seize 0\naccrued c1 0 0\n", "14 ORDER accrued"),
        ("years 1 0\n", "13 ORDER years"),
        ("state 0 0 0 0 0 0 0 0 0\n", "13 ORDER state"),
        ("validator v1 1\n", "13 ORDER validator"),
        ("close 0 0 0\nvalidator v1 0\n", "14 RANGE validator"),
        (
            "close 0 0 9\nvalidator v1 1\nvalidator v1 2\n",
            "15 REPEAT validator",
        ),
        (
            "close 0 0 9\nworker e1 1\nworker e1 1\n",
            "15 REPEAT worker",
        ),
        ("close 0 0 1\nworker e1 1\nworker e2 1\n", "15 RANGE worker"),
        (
            "close 0 0 1\nworker e1 1\nvalidator v1 1\n",
            "15 ORDER validator",
        ),
        ("close 0 0 9\nworker e1 0\n", "14 RANGE worker"),
        ("collect registry\n", "13 REFERENCE collect"),
        ("collected registry\n", "13 REFERENCE collected"),
        ("returned registry\n", "13 REFERENCE returned"),
        ("collect c1\n", "13 STATE collect"),
        ("collected c1\n", "13 STATE collected"),
        ("returned c1\n", "13 STATE returned"),
        (
            "charge c1 2 0\ncollect c1\ncharge c1 2 0\ncollect c1\n",
            "16 STATE collect",
        ),
        ("charge c1 90 11\n", "13 STATE charge"),
        ("seize 1\n", "13 STATE seize"),
        ("close 0 1 0\n", "13 STATE close"),
        (
            "close 999999999999999999 0 0\nvalidator v1 1\n",
            "13 OVERFLOW close",
        ),
        (
            "close 0 0 0\nvalidator v1 999999999999999999\nvalidator v2 1\n",
            "13 OVERFLOW close",
        ),
    ] {
        // У OVERFLOW часть V — вся квота: так сумма переходит MAX.
        let out = with(&[("alpha 7/10", "alpha 1/1")], &format!("{books}{body}"));
        assert_eq!(out, format!("refused {expected}\n"), "{body}");
    }
}

#[test]
fn refusals_of_the_head() {
    assert_eq!(whole(""), "refused 1 ORDER end\n");
    assert_eq!(whole("launch\n"), "refused 1 ORDER launch\n");
    assert_eq!(
        whole("orvion-economy 2\n"),
        "refused 1 FORM orvion-economy\n"
    );
    let short = G1.replace("profile price 170\n", "");
    assert_eq!(whole(&short), "refused 11 ORDER end\n");
    assert_eq!(whole(&(short + "launch\n")), "refused 11 ORDER launch\n");
    for (from, to, expected) in [
        ("profile pool", "profile pond", "4 FORM"),
        ("pool 100000000000000", "price 170", "4 ORDER"),
        ("alpha 7/10", "alpha 7", "7 FORM"),
        ("alpha 7/10", "alpha 11/10", "7 RANGE"),
        ("alpha 7/10", "alpha 0/0", "7 RANGE"),
        ("beta 1/2", "beta 3/2", "8 RANGE"),
        ("unit 1000000", "unit 0", "2 RANGE"),
        ("max 999999999999999999", "max 0", "3 RANGE"),
        ("max 999999999999999999", "max 99999999999999", "4 RANGE"),
        ("batch 100", "batch 0", "5 RANGE"),
        ("sample 2", "sample 0", "6 RANGE"),
        ("sample 2", "sample 101", "6 RANGE"),
        ("weight 1000", "weight 0", "9 RANGE"),
        ("minimum 1000", "minimum 999", "10 RANGE"),
    ] {
        assert_eq!(
            with(&[(from, to)], ""),
            format!("refused {expected} profile\n"),
            "{to}"
        );
    }
    assert_eq!(with(&[("price 170", "price 0")], ""), "");
    // Числа дроби тоже не больше MAX. Чужое место важнее большого числа.
    let fraction = [SMALL[0], SMALL[1], ("alpha 7/10", "alpha 7/1001")];
    assert_eq!(with(&fraction, ""), "refused 7 RANGE profile\n");
    assert_eq!(
        with(&SMALL, "charge c1 1001 0\n"),
        "refused 12 ORDER charge\n"
    );
    // Сумма остатков больше MAX — это нарушенное равенство, а не переполнение.
    assert_eq!(
        with(&SMALL, "state 1000 0 1000 1 0 0 0 0 0\n"),
        "refused 12 SUM state\n"
    );
}

/// MAX действует на баллы, но не на промежуточное произведение E × b.
#[test]
fn points_over_the_limit() {
    let one = |points: &str| {
        format!("launch\nclass cpu {points}\nreceipt A cpu 1 3,57 -\nreceipt B cpu 1 3,57 -\n")
    };
    let out = run(&one("4999999999999999"));
    assert_eq!(
        only(&out, "payout"),
        ["payout A 50000000000000", "payout B 50000000000000"]
    );
    assert_eq!(
        run(&one("5000000000000000")),
        "refused 12 OVERFLOW launch\n"
    );
    assert_eq!(
        run(&one("999999999999999999")),
        "refused 12 OVERFLOW launch\n"
    );
}

/// Числа профиля меняют ответ без правки кода.
#[test]
fn profile_comes_from_the_input() {
    let launch = five(STAKES, ALL);
    let find = |change: (&str, &str), body: &str, word: &str| {
        let out = with(&[change], body);
        only(&out, word).join(", ")
    };
    assert_eq!(
        find(
            ("pool 100000000000000", "pool 6000000000"),
            &launch,
            "supply"
        ),
        "supply 6000000000 rest 0"
    );
    assert_eq!(
        find(("unit 1000000", "unit 500000"), &launch, "members"),
        "members 5 10"
    );
    assert_eq!(
        find(("weight 1000", "weight 100"), &launch, "members"),
        "members 5 50"
    );
    assert_eq!(
        find(("minimum 1000", "minimum 1001"), &launch, "members"),
        "members none"
    );
    assert_eq!(find(("price 170", "price 9"), &launch, "price"), "price 9");
    let points = "points P1 57, points P2 57, points P3 57, points P4 57, points P5 57";
    assert_eq!(find(("batch 100", "batch 57"), &launch, "points"), points);
    assert_eq!(
        find(
            ("sample 2", "sample 3"),
            &launch.replace("3,57", "1,2,3"),
            "members"
        ),
        "members 5 5"
    );

    let close =
        format!("state 159 0 0 0 0 0 0 100 50\naccrued registry 6 3\nclose 1001 0 1\n{PAIR}");
    assert_eq!(
        find(("alpha 7/10", "alpha 1/2"), &close, "issued"),
        "issued 500 501 499"
    );
    // База 6 вся идёт валидаторам: кошелёк 109, розданы 72 и 36. Из выпуска — 699.
    let state = "state 159 0 0 0 0 0 0 9 100 50, state 858 0 807 0 0 0 0 0 1 50";
    assert_eq!(find(("beta 1/2", "beta 1/1"), &close, "state"), state);
}
