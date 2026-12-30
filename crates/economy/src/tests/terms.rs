//! Закрытие суток, залог и закрытие права: docs/d3/a14-t07-format.md#days, #bond, #close-right.
//! Буквы K05, K07 и K08 и клетки двух таблиц A14 — docs/d3/a14-economy.md#day-table и #stake.
//! Ожидаемые числа взяты из документов или посчитаны вручную, а не этой программой.

use super::{FORMAT, last, only, run, whole};

/// Конец суток d.
const fn end(day: u64) -> u64 {
    86400 * day
}

/// Сеть из комитетов X и Y, сутки 4 закрыты: строки 12–15. События — с строки 16.
const NET: &str = "state 100000000000000 0 100000000000000 0 0 0 0 0 0
calendar 100 345600 100000000000000 5 600
committee X 0 4 4 0
committee Y 0 4 4 0
";

fn net(events: &str) -> String {
    run(&format!("{NET}{events}"))
}

/// Ответы блоков, комитетов и роспуска по порядку.
fn verdicts(out: &str) -> Vec<&str> {
    out.lines()
        .filter(|line| {
            ["block ", "closed ", "report ", "seal ", "boundary "]
                .iter()
                .any(|word| line.starts_with(word))
        })
        .collect()
}

/// Последняя такая строка.
fn verdict(events: &str) -> String {
    let out = net(events);
    verdicts(&out)
        .last()
        .map_or_else(|| out.clone(), |line| line.to_string())
}

/// Блок в конце суток 5 и итоги обоих комитетов за них.
fn reported() -> String {
    format!("block 101 {}\nreport X 5 5 0\nreport Y 5 5 0\n", end(5))
}

/// Реестр уже записал итоги обоих комитетов за сутки 6.
fn six_reported() -> String {
    NET.replace(" 0 4 4 0", " 0 6 6 0")
}

/// Сутки 5 закрыты.
fn closed() -> String {
    format!("{}block 102 {}\nclosing 5\n", reported(), end(5) + 1)
}

#[test]
fn examples_from_the_document() {
    let blocks: Vec<_> = FORMAT
        .split("```txt\n")
        .skip(1)
        .filter_map(|part| part.split("```").next())
        .collect();
    assert_eq!(blocks.len(), 6);
    for pair in blocks.chunks(2) {
        assert_eq!(whole(pair[0]), pair[1]);
    }
}

/// Все клетки таблицы суток: строки — события, столбцы — сутки 5 идут, ждут, закрыты.
#[test]
fn every_cell_of_the_day_table() {
    let running = format!("block 101 {}\n", end(4) + 1000);
    let waiting = format!("block 101 {}\n", end(5));
    let columns = [running.as_str(), &waiting, &closed()];
    // Следующие по номеру после каждого столбца блоки, их высоты и номера итогов.
    let height = [102, 102, 103];
    let number = [5, 5, 6];
    let block = |column: usize, time: u64, records: &str| {
        format!(
            "{}block {} {time}\n{records}",
            columns[column], height[column]
        )
    };
    let later = [end(4) + 2000, end(5) + 10, end(5) + 10];
    let check = |row: &str, column: usize, events: String, expected: &str| {
        assert_eq!(verdict(&events), expected, "{row}, столбец {column}");
    };

    for column in 0..3 {
        let ok = |next: u64, ended: u64| format!("block {} ok {next} {ended}", height[column]);
        let next = [5, 5, 6][column];
        let ended = [4, 5, 5][column];
        // 1. Время реестра дошло до конца суток.
        let row = [ok(5, 5), ok(5, 5), ok(6, 5)];
        check("1", column, block(column, end(5) + 20, ""), &row[column]);
        // 2. Следующий по номеру итог: записан, сутки те же.
        let report = format!("report X {} 5 0\n", number[column]);
        let out = net(&block(column, later[column], &report));
        let taken = format!("report X {} taken", number[column]);
        assert_eq!(
            verdicts(&out)[verdicts(&out).len() - 2..],
            [taken.as_str(), &ok(next, ended)],
            "2, столбец {column}"
        );
        // 3. Уже записанный итог.
        let out = net(&block(column, later[column], "report X 4 4 0\n"));
        assert!(
            verdicts(&out).contains(&"report X 4 recorded"),
            "3, {column}"
        );
        assert_eq!(
            *verdicts(&out).last().unwrap(),
            ok(next, ended),
            "3, {column}"
        );
        // 4. Пропуск номера: не записывать.
        let out = net(&block(column, later[column], "report X 9 5 0\n"));
        let need = format!("report X 9 need {}", number[column]);
        assert!(verdicts(&out).contains(&need.as_str()), "4, {column}");
        assert_eq!(
            *verdicts(&out).last().unwrap(),
            ok(next, ended),
            "4, {column}"
        );
        // 8. Суммы закрытия не равны расчёту: вместе с 5 — блок неверен.
        let wrong = "closing 5\nseat v1 1\nclaim validator v1 1 0\n";
        let row = ["DAYS", "SUM", "DAYS"];
        let events = if column == 1 {
            format!("{}block 102 {}\n{wrong}", reported(), end(5) + 1)
        } else {
            block(column, later[column], wrong)
        };
        let at = if column == 2 { 103 } else { 102 };
        check(
            "8",
            column,
            events,
            &format!("block {at} invalid {}", row[column]),
        );
    }

    // 5. Предложено закрытие, сутки готовы и входят в него.
    check(
        "5",
        0,
        block(0, later[0], "closing 5\n"),
        "block 102 invalid DAYS",
    );
    check(
        "5",
        1,
        format!("{}block 102 {}\nclosing 5\n", reported(), end(5) + 1),
        "block 102 ok 6 5",
    );
    check(
        "5",
        2,
        block(2, later[2], "closing 5\n"),
        "block 103 invalid DAYS",
    );
    // 6. Сутки не готовы.
    for (column, height) in [(0, 102), (1, 102), (2, 103)] {
        check(
            "6",
            column,
            block(column, later[column], "closing 6\n"),
            &format!("block {height} invalid DAYS"),
        );
    }
    check(
        "6, не все готовые",
        1,
        format!("{}block 102 {}\nclosing 4\n", reported(), end(5) + 1),
        "block 102 invalid DAYS",
    );
    // 7. Закрытия нет, реестр не заморожен.
    check("7", 0, block(0, later[0], ""), "block 102 ok 5 4");
    check(
        "7",
        1,
        format!("{}block 102 {}\n", reported(), end(5) + 1),
        "block 102 invalid CLOSE",
    );
    check("7", 2, block(2, later[2], ""), "block 103 ok 6 5");
    // 9. Реестр заморожен: сутки идут и ждут без закрытия, после передачи — закрытие.
    let frozen = |column: usize, records: &str| block(column, later[column], records) + "freeze\n";
    check(
        "9",
        0,
        frozen(0, "") + &format!("block 103 {}\n", end(4) + 3000),
        "block 103 ok 5 4",
    );
    let waits = format!("{}freeze\nblock 102 {}\n", reported(), end(5) + 1);
    check("9", 1, waits.clone(), "block 102 ok 5 5");
    let after = waits + &format!("handover\nblock 103 {}\n", end(5) + 2);
    check("9", 1, after, "block 103 invalid CLOSE");
    check(
        "9",
        2,
        frozen(2, "") + &format!("block 104 {}\n", end(5) + 20),
        "block 104 ok 6 5",
    );
}

#[test]
fn k05_close_of_days() {
    let full = format!("{}block 102 {}\nclosing 5\n", reported(), end(5) + 1);
    let paid = "closed 5 5 13698630137 0";
    // а
    assert!(net(&full).contains(paid));
    // б и в: нет итога Y.
    let only_x = format!("block 101 {}\nreport X 5 5 0\n", end(5));
    let at = |time: u64, records: &str| format!("{only_x}block 102 {time}\n{records}");
    assert_eq!(
        verdict(&at(end(5) + 36000, "closing 5\n")),
        "block 102 invalid DAYS"
    );
    assert_eq!(verdict(&at(end(5) + 36000, "")), "block 102 ok 5 5");
    assert_eq!(
        verdict(&at(end(6) - 1, "closing 5\n")),
        "block 102 invalid DAYS"
    );
    assert!(net(&at(end(6), "closing 5\n")).contains(paid));
    assert_eq!(verdict(&at(end(6), "")), "block 102 invalid CLOSE");
    // г: итог Y с сжиганием 40 после «в» входит в следующее закрытие.
    let burn = format!("charge Y 80 0\n{only_x}block 102 {}\nclosing 5\n", end(6));
    let next = format!(
        "{burn}report Y 5 5 40\nblock 103 {}\nreport X 6 6 0\nblock 104 {}\nclosing 6\n",
        end(6) + 1,
        end(7)
    );
    let out = net(&next);
    assert_eq!(
        only(&out, "closed"),
        ["closed 5 5 13698630137 0", "closed 6 6 13698630137 40"]
    );
    // д: итог Y второй раз не учитывают.
    let twice = format!(
        "charge Y 80 0\nblock 101 {}\nreport Y 5 5 20\nreport Y 5 5 20\nreport X 5 5 0\nblock 102 {}\nclosing 5\n",
        end(5),
        end(5) + 1
    );
    let out = net(&twice);
    assert_eq!(
        only(&out, "report")[..2],
        ["report Y 5 taken", "report Y 5 recorded"]
    );
    assert_eq!(only(&out, "closed"), ["closed 5 5 13698630137 20"]);
    // е
    let nine = NET.replace("committee Y 0 4 4 0", "committee Y 0 9 4 0");
    let out = run(&format!("{nine}block 101 {}\nreport Y 11 5 0\n", end(5)));
    assert_eq!(only(&out, "report"), ["report Y 11 need 10"]);
    // ж: сутки 5 и 6 вместе.
    let out = run(&format!(
        "{}block 101 {}\nclosing 6\n",
        six_reported(),
        end(6) + 1
    ));
    assert_eq!(only(&out, "closed"), ["closed 5 6 27397260274 0"]);
    // з: заявлено на 1 больше расчёта.
    let seats = "seat v1 2\nseat v2 1\n";
    let claim = |v1: u64| format!("{full}{seats}claim validator v1 {v1} 0\n");
    assert_eq!(verdict(&claim(6392694063)), "block 102 ok 6 5");
    assert_eq!(verdict(&claim(6392694064)), "block 102 invalid SUM");
}

/// и, л, р, т: блоки комитетов и роспуск.
#[test]
fn k05_committee_blocks() {
    // и: сжигание 40 и комиссия у Y. Роспуск — только после итога, сбора и записи реестра.
    let y = "charge Y 80 0\n";
    let boundary = "boundary Y X\n";
    let seal = format!("seal Y {} 5 5 40\n", end(5));
    let report = format!("block 101 {}\nreport Y 5 5 40\n", end(5) + 1);
    let collected = "collected Y\n";
    let refused = |events: String| verdict(&events) == "boundary Y X invalid";
    assert!(refused(format!("{y}{boundary}")));
    assert!(refused(format!("{y}{seal}{boundary}")));
    assert!(refused(format!("{y}{seal}{report}{boundary}")));
    assert!(refused(format!("{y}{seal}{collected}{boundary}")));
    let done = format!("{y}{seal}{collected}{report}{boundary}");
    assert_eq!(verdict(&done), "boundary Y X ok");
    // X прибавляет 40 к накопленному, но в свой итог не включает.
    let x = |burned: u64| format!("{done}seal X {} 5 5 {burned}\n", end(5) + 2);
    assert_eq!(verdict(&x(40)), "seal X invalid");
    assert_eq!(verdict(&x(0)), "seal X ok");
    // Роспуск комитета, который уже ушёл, и самому себе неверен.
    assert_eq!(
        verdict(&format!("{done}{boundary}")),
        "boundary Y X invalid"
    );
    assert_eq!(verdict("boundary X X\n"), "boundary X X invalid");
    // л: один итог, последние закончившиеся сутки в нём — 6.
    let first = |report: &str| verdict(&format!("seal X {} {report}\n", end(6) + 100));
    assert_eq!(first("5 6 0"), "seal X ok");
    assert_eq!(first("5 5 0"), "seal X invalid");
    // р: без итога блок неверен.
    let silent = |time: u64| verdict(&format!("seal X {time}\n"));
    assert_eq!(silent(end(5) - 1), "seal X ok");
    assert_eq!(silent(end(5)), "seal X invalid");
    // Итог верен только с номером, сутками и сжиганием комитета.
    let x = |time: u64, report: &str| verdict(&format!("charge X 80 0\nseal X {time} {report}\n"));
    assert_eq!(x(end(5), "5 5 40"), "seal X ok");
    assert_eq!(x(end(5), "6 5 40"), "seal X invalid");
    assert_eq!(x(end(5), "4 5 40"), "seal X invalid");
    assert_eq!(x(end(5), "5 5 39"), "seal X invalid");
    assert_eq!(x(end(5) - 1, "5 4 40"), "seal X ok", "внеочередной");
    assert_eq!(x(end(5) - 1, "5 5 40"), "seal X invalid");
    // Второй блок того же дня итога не несёт.
    let out = net(&format!(
        "charge X 80 0\nseal X {} 5 5 40\nseal X {}\n",
        end(5),
        end(5) + 1
    ));
    assert_eq!(only(&out, "seal"), ["seal X ok", "seal X ok"]);
    // Блок комитета открывает сбор начисленного: деньги в связанном.
    let out = net(&format!(
        "charge X 11 3\nseal X {} 5 5 5\ncollected X\n",
        end(5)
    ));
    assert_eq!(
        only(&out, "state")[2],
        "state 100000000000000 5 99999999999986 9 0 0 0 0 0 0"
    );
    // т: комитет создан в сутки 7.
    let created = format!("{}committee M {} 0 0 0\n", six_reported(), end(6) + 100);
    let out = run(&format!(
        "{created}seal M {}\nblock 101 {}\nclosing 6\n",
        end(6) + 200,
        end(6) + 300
    ));
    assert_eq!(only(&out, "seal"), ["seal M ok"]);
    assert_eq!(only(&out, "closed"), ["closed 5 6 27397260274 0"]);
    // Начат ровно в конце суток — за них не отчитывается; секундой раньше — отчитывается.
    for (start, expected) in [(end(5), "seal M ok"), (end(5) - 1, "seal M invalid")] {
        let net = NET.replace(
            "committee Y 0 4 4 0\n",
            &format!("committee Y 0 4 4 0\ncommittee M {start} 0 0 0\n"),
        );
        let out = run(&format!("{net}seal M {}\n", end(5) + 10));
        assert_eq!(only(&out, "seal"), [expected]);
    }
}

#[test]
fn k05_downtime_and_years() {
    // к: реестр стоял двое суток, готовые сутки закрывает первая запись.
    let long = format!(
        "block 101 {}\nreport X 5 5 0\nreport Y 5 5 0\nblock 102 {}\nclosing 7\nseat v1 1\n",
        end(5),
        end(7) + 86400
    );
    let out = net(&long);
    assert_eq!(only(&out, "closed"), ["closed 5 7 41095890411 0"]);
    // Списков нет: часть I не выпущена, V весь у валидаторов.
    assert_eq!(
        only(&out, "issued"),
        ["issued 28767123287 12328767124 28767123287"]
    );
    // м: сутки 366 — другой год.
    let year = "state 100000000000000 0 100000000000000 0 0 0 0 0 0
calendar 100 31363200 100000000000000 364 600
committee X 0 5 366 0
";
    for closing in [364, 366] {
        let out = run(&format!(
            "{year}block 101 {}\nclosing {closing}\n",
            end(366) + 1
        ));
        assert_eq!(only(&out, "block"), ["block 101 invalid DAYS"]);
    }
    let out = run(&format!(
        "{year}block 101 {}\nclosing 365\nseat v1 1\nblock 102 {}\nclosing 366\nseat v1 1\n",
        end(366) + 1,
        end(366) + 2
    ));
    let closed = only(&out, "closed");
    assert_eq!(closed[0], "closed 364 365 27397260274 0");
    // S после года 1 — 100000000000000 + выплата 19178082191; ставка года 2 — 17/400.
    // issue = ⌊100019178082191 × 17 / 400⌋ = 4250815068493, квота суток 366 — ⌊issue / 365⌋.
    assert_eq!(closed[1], "closed 366 366 11646068680 0");
    // н: готовы сутки 5 и 6, ведущий закрывает только 5.
    let two = |closing: u64| {
        let out = run(&format!(
            "{}block 101 {}\nclosing {closing}\n",
            six_reported(),
            end(6) + 1
        ));
        only(&out, "block")[0].to_string()
    };
    assert_eq!(two(5), "block 101 invalid DAYS");
    assert_eq!(two(7), "block 101 invalid DAYS");
    assert_eq!(two(6), "block 101 ok 7 6");
    // о
    let none = format!("{}block 102 {}\n", reported(), end(5) + 1);
    assert_eq!(verdict(&none), "block 102 invalid CLOSE");
    // п: итог из этого блока сделает сутки готовыми только для следующего.
    let now = |records: &str| {
        format!(
            "block 101 {}\nreport X 5 5 0\nblock 102 {}\n{records}",
            end(5),
            end(5) + 1
        )
    };
    assert_eq!(verdict(&now("report Y 5 5 0\n")), "block 102 ok 5 5");
    assert_eq!(
        verdict(&now("closing 5\nreport Y 5 5 0\n")),
        "block 102 invalid DAYS"
    );
    assert_eq!(
        verdict(&(now("report Y 5 5 0\n") + &format!("block 103 {}\n", end(5) + 2))),
        "block 103 invalid CLOSE"
    );
}

#[test]
fn k05_freeze_and_recovery() {
    // с: заморозка для смены состава. Блок с ней закрытие ещё нёс бы.
    let freeze = format!(
        "block 101 {}\nreport X 5 5 0\nreport Y 5 5 0\nfreeze\n",
        end(5)
    );
    let frozen = |time: u64, records: &str| format!("{freeze}block 102 {time}\n{records}");
    assert_eq!(
        verdict(&frozen(end(5) + 1, "closing 5\n")),
        "block 102 invalid FROZEN"
    );
    assert_eq!(verdict(&frozen(end(5) + 1, "")), "block 102 ok 5 5");
    let after = |records: &str| {
        frozen(end(5) + 1, "handover\n") + &format!("block 103 {}\n{records}", end(5) + 2)
    };
    assert_eq!(verdict(&after("")), "block 103 invalid CLOSE");
    assert_eq!(verdict(&after("closing 5\n")), "block 103 ok 6 5");
    let canceled =
        frozen(end(5) + 1, "cancel\n") + &format!("block 103 {}\nclosing 5\n", end(5) + 2);
    assert_eq!(verdict(&canceled), "block 103 ok 6 5");
    // Блок с передачей сам закрытия не несёт.
    assert_eq!(
        verdict(&frozen(end(5) + 1, "closing 5\nhandover\n")),
        "block 102 invalid FROZEN"
    );
    // Заморозка в блоке с готовыми сутками: этот блок закрытие несёт.
    let same = format!(
        "{}block 102 {}\nclosing 5\nfreeze\n",
        reported(),
        end(5) + 1
    );
    assert_eq!(verdict(&same), "block 102 ok 6 5");
    // у: восстановление кончает заморозку в своём блоке, доля — новому составу.
    let restored = |records: &str| frozen(end(5) + 1, records);
    assert_eq!(verdict(&restored("restored\n")), "block 102 invalid CLOSE");
    let out = net(&restored("closing 5\nseat new 1\nrestored\n"));
    assert_eq!(only(&out, "paid"), ["paid validator new 9589041095 0"]);
    assert_eq!(verdicts(&out).last(), Some(&"block 102 ok 6 5"));
}

/// Края готовности, накопленное сжигание и условия роспуска.
#[test]
fn k05_edges() {
    // Секунда до конца суток 6: их ещё не закрывают, даже с итогами.
    let at = |time: u64, closing: u64| {
        let out = run(&format!(
            "{}block 101 {time}\nclosing {closing}\n",
            six_reported()
        ));
        only(&out, "block")[0].to_string()
    };
    assert_eq!(at(end(6) - 1, 6), "block 101 invalid DAYS");
    assert_eq!(at(end(6) - 1, 5), "block 101 ok 6 5");
    assert_eq!(at(end(6), 6), "block 101 ok 7 6");
    // Комитет, начатый ровно в конце суток 5, за них не ждут, начатый секундой раньше — ждут.
    for (start, expected) in [
        (end(5), "block 102 ok 6 5"),
        (end(5) - 1, "block 102 invalid DAYS"),
    ] {
        let created = format!("committee Y 0 4 4 0\ncommittee M {start} 0 0 0\n");
        let head = NET.replace("committee Y 0 4 4 0\n", &created);
        let out = run(&format!(
            "{head}{}block 102 {}\nclosing 5\n",
            reported(),
            end(5) + 1
        ));
        assert_eq!(only(&out, "block")[1], expected);
    }
    // Ушедший из карты комитет закрытие не ждёт.
    let gone = format!(
        "boundary Y X\nblock 101 {}\nreport X 5 5 0\nblock 102 {}\nclosing 5\n",
        end(5),
        end(5) + 1
    );
    assert_eq!(verdict(&gone), "block 102 ok 6 5");
    // Сжигание итога и самого реестра входят в одно закрытие и второй раз не идут.
    let burns = format!(
        "charge Y 80 0\ncharge registry 20 0\nblock 101 {}\nreport X 5 5 0\nreport Y 5 5 40\nblock 102 {}\nclosing 5\nblock 103 {}\nclosing 6\n",
        end(5),
        end(5) + 1,
        end(7)
    );
    assert_eq!(
        only(&net(&burns), "closed"),
        ["closed 5 5 13698630137 50", "closed 6 6 13698630137 0"]
    );
    // Роспуск: мешает и одно только неотчитанное сжигание, и одно только начисленное.
    let refused = "boundary Y X invalid";
    assert_eq!(
        verdict("charge Y 80 0\ncollect Y\ncollected Y\nboundary Y X\n"),
        refused
    );
    assert_eq!(verdict("charge Y 0 5\nboundary Y X\n"), refused);
}

/// ф и х: список внутренней работы. e1 и e2 — по работе на 1 балл.
#[test]
fn k05_work_lists() {
    let head = NET
        .replace("calendar 100 345600", "calendar 4999 345600")
        .replace(
            "committee Y 0 4 4 0\n",
            &format!(
                "committee Y 0 4 4 0\nlist L {}\nwork w1 e1 1\nwork w2 e2 1\n",
                end(5)
            ),
        );
    let block = |height: u64, time: u64, records: &str| format!("block {height} {time}\n{records}");
    // Первый блок реестра со временем не меньше срока — 5000: список ждёт до 5600.
    let first = block(5000, end(6), "closing 5\n");
    let go = |events: String| run(&format!("{head}{events}"));
    let at = |height: u64| {
        go(first.clone()
            + &block(5100, end(6) + 10, "accepted L w1\n")
            + &block(height, end(8), "closing 7\n"))
    };
    assert!(only(&at(5599), "paid").is_empty());
    assert_eq!(only(&at(5600), "paid").len(), 1);
    // ф: «снимок принят» на высоте 5100, следующее закрытие на 90000.
    let out = at(90000);
    assert_eq!(
        only(&out, "closed"),
        ["closed 5 5 13698630137 0", "closed 6 7 27397260274 0"]
    );
    // I = 27397260274 − 19178082191 = 8219178083, доля e1 — половина.
    assert_eq!(only(&out, "paid"), ["paid worker e1 4109589041 0"]);
    assert_eq!(
        only(&out, "issued")[1],
        "issued 19178082191 8219178083 4109589041"
    );
    // х: приёмка после закрытия не засчитана — ни в нём, ни в следующем.
    let out = go(first.clone()
        + &block(90000, end(8), "closing 7\n")
        + &block(90001, end(8) + 10, "accepted L w1\n")
        + &block(90002, end(10), "closing 9\n"));
    assert!(only(&out, "paid").is_empty());
    assert_eq!(only(&out, "issued")[1], "issued 19178082191 8219178083 0");
    // Кошелёк работы: доля несделанной остаётся в нём.
    let purse = head.replace(
        "state 100000000000000 0 100000000000000 0 0 0 0 0 0",
        "state 100000000000050 0 100000000000000 0 0 0 0 0 50",
    );
    let events = first.clone()
        + &block(5100, end(6) + 10, "accepted L w1\n")
        + &block(90000, end(8), "closing 7\n");
    let out = run(&format!("{purse}{events}"));
    assert_eq!(only(&out, "paid"), ["paid worker e1 4109589041 25"]);
    assert!(last(&out).ends_with(" 0 25"));
}

/// Залог 2500 ORV.
const S: &str = "2500000000";

fn bond(kind: &str, events: &str) -> String {
    run(&format!("bond {kind} 1814400\nblocks 1 60\n{events}"))
}

fn validator(events: &str) -> String {
    bond("validator", events)
}

/// Последняя строка залога без слова `bond`.
fn answer(events: &str) -> String {
    last(&validator(events))
        .trim_start_matches("bond ")
        .to_string()
}

/// Внесение 2500 ORV и следующий блок.
const IN: &str = "prepare 2500000000\ncommit 2500000000\nblocks 1 60\n";

/// Клетки таблицы залога: до события, событие, после. Столбцы: нет залога, кандидат, назначен, уходит, ожидает, изъят.
struct Row {
    name: &'static str,
    /// Записи в блоке кандидата, до перехода в столбец.
    before: &'static str,
    event: &'static str,
    expected: [&'static str; 6],
}

fn column(which: usize, before: &str) -> String {
    let next = "blocks 1 60\n";
    let base = format!("{IN}{before}");
    match which {
        0 => before.to_string() + next,
        1 => base + next,
        2 => base + &format!("assign X\n{next}"),
        3 => base + &format!("assign X\n{next}request 1\n{next}"),
        4 => base + &format!("request 1\n{next}"),
        _ => base + &format!("violation\n{next}"),
    }
}

#[test]
fn every_cell_of_the_stake_table() {
    let rows = [
        Row {
            name: "внесение пришло на подготовку",
            before: "",
            event: "prepare 1000000000",
            expected: [
                "none 0 0 0 0 prepared",
                "candidate S 0 0 0 prepared",
                "assigned S 0 0 0 prepared",
                "leaving S 0 0 0 RECIPIENT",
                "waiting S 0 0 0 RECIPIENT",
                "seized 0 0 S 0 RECIPIENT",
            ],
        },
        Row {
            name: "COMMIT внесения",
            before: "prepare 1000000000\n",
            event: "commit 1000000000",
            expected: [
                "candidate 1000000000 0 0 0 committed",
                "candidate 3500000000 0 0 0 committed",
                "assigned 3500000000 0 0 0 committed",
                "leaving 3500000000 0 0 0 committed",
                "waiting 3500000000 0 0 0 committed",
                "seized 0 1000000000 S 0 free",
            ],
        },
        Row {
            name: "план назвал неназначенного",
            before: "",
            event: "assign Y",
            expected: [
                "none 0 0 0 0 invalid",
                "assigned S 0 0 0 planned 2",
                // Назначен: это уже изменение назначений.
                "assigned S 0 0 0 planned 2",
                "leaving S 0 0 0 invalid",
                "waiting S 0 0 0 invalid",
                "seized 0 0 S 0 invalid",
            ],
        },
        Row {
            name: "назначения изменились, осталось одно",
            before: "assign Y\n",
            event: "unassign Y",
            expected: [
                "none 0 0 0 0 impossible",
                "",
                "assigned S 0 0 0 ok",
                "leaving S 0 0 0 ok",
                "",
                "seized 0 0 S 0 ok",
            ],
        },
        Row {
            name: "кончилось последнее назначение",
            before: "",
            event: "unassign X\nblocks 2 100",
            expected: [
                "none 0 0 0 0 ok",
                "candidate S 0 0 0 ok",
                "candidate S 0 0 120 ok",
                "waiting S 0 0 120 ok",
                "waiting S 0 0 0 ok",
                "seized 0 0 S 0 ok",
            ],
        },
        Row {
            name: "запрос вывода, номер не записан",
            before: "",
            event: "request 1",
            expected: [
                "none 0 0 0 0 refused",
                "waiting S 0 0 0 recorded",
                "leaving S 0 0 0 recorded",
                "",
                "",
                "seized 0 0 S 0 refused",
            ],
        },
        Row {
            name: "COMMIT вывода",
            before: "",
            event: "exit 2499999900 100\ndone 11",
            expected: [
                "none 0 0 0 0 impossible",
                "candidate S 0 0 0 impossible",
                "assigned S 0 0 0 impossible",
                "leaving S 0 0 0 impossible",
                "none 0 89 0 0 paid",
                "seized 0 0 S 0 impossible",
            ],
        },
        Row {
            name: "ABORT вывода",
            before: "",
            event: "exit 2499999900 100\nabort 11",
            expected: [
                "none 0 0 0 0 impossible",
                "candidate S 0 0 0 impossible",
                "assigned S 0 0 0 impossible",
                "leaving S 0 0 0 impossible",
                "waiting 2499999989 0 0 0 aborted",
                "seized 0 0 S 0 impossible",
            ],
        },
        Row {
            name: "нарушение, часы не прошли",
            before: "",
            event: "violation",
            expected: [
                "none 0 0 0 0 impossible",
                "seized 0 0 S 0 seized -",
                "seized 0 0 S 0 seized X",
                "seized 0 0 S 0 seized X",
                "seized 0 0 S 0 seized -",
                "seized 0 0 S 0 repeat -",
            ],
        },
        Row {
            name: "обвинение, часы не прошли",
            before: "",
            event: "accusation",
            expected: [
                "none 0 0 0 0 impossible",
                "candidate S 0 0 0 recorded",
                "assigned S 0 0 0 recorded",
                "leaving S 0 0 0 recorded",
                "waiting S 0 0 0 recorded",
                "seized 0 0 S 0 refused",
            ],
        },
        Row {
            name: "обвинение закрыто верным ответом",
            before: "accusation\n",
            event: "answered",
            expected: [
                "none 0 0 0 0 impossible",
                "candidate S 0 0 0 answered",
                "assigned S 0 0 0 answered",
                "leaving S 0 0 0 answered",
                "waiting S 0 0 0 answered",
                "seized 0 0 S 0 answered",
            ],
        },
        Row {
            name: "срок ответа кончился",
            before: "accusation\n",
            event: "expired",
            expected: [
                "none 0 0 0 0 impossible",
                "seized 0 0 S 0 seized -",
                "seized 0 0 S 0 seized X",
                "seized 0 0 S 0 seized X",
                "seized 0 0 S 0 seized -",
                "seized 0 0 S 0 repeat -",
            ],
        },
        Row {
            name: "валидатор не отвечает",
            before: "",
            event: "silent",
            expected: [
                "none 0 0 0 0 ok",
                "candidate S 0 0 0 ok",
                "assigned S 0 0 0 ok",
                "leaving S 0 0 0 ok",
                "waiting S 0 0 0 ok",
                "seized 0 0 S 0 ok",
            ],
        },
        Row {
            name: "реестр заморожен",
            before: "",
            event: "frozen 100 100",
            expected: [
                "none 0 0 0 0 ok",
                "candidate S 0 0 0 ok",
                "assigned S 0 0 0 ok",
                "leaving S 0 0 0 ok",
                "waiting S 0 0 0 ok",
                "seized 0 0 S 0 ok",
            ],
        },
    ];
    for row in &rows {
        for (which, expected) in row.expected.iter().enumerate() {
            // Пустые клетки — строки таблицы, где два назначения невозможно получить: ниже.
            if expected.is_empty() {
                continue;
            }
            let events = column(which, row.before) + row.event + "\n";
            assert_eq!(
                answer(&events),
                expected.replace('S', S),
                "{}, столбец {which}",
                row.name
            );
        }
    }
    // «Изменились, осталось одно» у кандидата и ожидающего: назначений нет, снимать нечего.
    assert_eq!(
        answer(&(column(1, "") + "unassign Y\n")),
        format!("candidate {S} 0 0 0 impossible")
    );
    assert_eq!(
        answer(&(column(4, "") + "unassign Y\n")),
        format!("waiting {S} 0 0 0 impossible")
    );
    // Изъятый, снятый с комитета: то же.
    let out = answer(&format!("{IN}assign X\nviolation\nunassign X\n"));
    assert_eq!(out, format!("seized 0 0 {S} 0 ok"));
    // Следующий номер при открытом запросе — EXIT_OPEN, не следующий без запроса — отказ.
    for (which, state) in [(3, "leaving"), (4, "waiting")] {
        for number in [2, 3] {
            let out = answer(&(column(which, "") + &format!("request {number}\n")));
            assert_eq!(out, format!("{state} {S} 0 0 0 EXIT_OPEN"));
        }
    }
    for which in [1, 2] {
        let out = answer(&(column(which, "") + "request 2\n"));
        assert!(out.ends_with(" refused"), "{out}");
    }
}

/// Строка таблицы «запрос вывода с уже записанным номером»: во всех состояниях прежний ответ.
#[test]
fn a_recorded_request_number_gets_the_old_answer() {
    let cycle = format!("{IN}request 1\nblocks 1 60\nexit 2499999900 100\ndone 0\nblocks 1 60\n");
    let columns = [
        cycle.clone(),
        format!("{cycle}{IN}"),
        format!("{cycle}{IN}assign X\nblocks 1 60\n"),
        format!("{cycle}{IN}assign X\nrequest 2\nblocks 1 60\n"),
        format!("{cycle}{IN}request 2\nblocks 1 60\n"),
        format!("{cycle}{IN}violation\nblocks 1 60\n"),
    ];
    let states = [
        "none 0 100",
        "candidate S 100",
        "assigned S 100",
        "leaving S 100",
        "waiting S 100",
        "seized 0 100",
    ];
    for (events, state) in columns.iter().zip(states) {
        let out = answer(&(events.clone() + "request 1\n"));
        assert!(
            out.starts_with(&state.replace('S', S)) && out.ends_with(" previous"),
            "{out}"
        );
    }
}

/// «Доказательство пришло, когда часы прошли»: часы 21 сутки.
#[test]
fn late_proofs() {
    let term = "blocks 30240 60\n";
    let was_assigned = format!("{IN}assign X\nblocks 1 60\nunassign X\n{term}");
    // Нет залога: вывели после срока.
    let none =
        format!("{was_assigned}request 1\nblocks 1 60\nexit 2499999900 100\ndone 0\nviolation\n");
    assert!(answer(&none).ends_with(" late"));
    assert!(answer(&none).starts_with("none "));
    let candidate = format!("{was_assigned}violation\n");
    assert_eq!(
        answer(&candidate),
        format!("candidate {S} 0 0 1814400 late")
    );
    let waiting = format!("{IN}assign X\nblocks 1 60\nrequest 1\nunassign X\n{term}violation\n");
    assert_eq!(answer(&waiting), format!("waiting {S} 0 0 1814400 late"));
    // Назначенному и уходящему часы не пущены, сколько блоков ни прошло: таблица зовёт это невозможным.
    for (request, state) in [("", "assigned"), ("request 1\n", "leaving")] {
        let events = format!("{IN}assign X\n{request}{term}silent\n");
        assert_eq!(answer(&events), format!("{state} {S} 0 0 0 ok"));
    }
    // Изъят: залог ушёл по сроку ответа уже после часов, дальше «то же».
    let seized = format!("{was_assigned}expired\n");
    assert!(
        answer(&seized).ends_with(" impossible"),
        "обвинение надо записать раньше"
    );
    let seized = format!("{IN}assign X\nblocks 1 60\nunassign X\naccusation\n{term}expired\n");
    assert_eq!(answer(&seized), format!("seized 0 0 {S} 1814400 seized -"));
    assert_eq!(
        answer(&(seized + "violation\n")),
        format!("seized 0 0 {S} 1814400 late")
    );
    // Край срока: секундой раньше доказательство ещё изымает.
    let almost =
        format!("{IN}assign X\nblocks 1 60\nunassign X\nblocks 30239 60\nblocks 1 59\nviolation\n");
    assert_eq!(answer(&almost), format!("seized 0 0 {S} 1814399 seized -"));
    assert!(answer(&format!("{almost}accusation\n")).ends_with(" refused"));
    let late = format!("{was_assigned}accusation\n");
    assert!(answer(&late).ends_with(" late"));
}

#[test]
fn k07_stake() {
    let start = format!("{IN}assign X\n");
    let waiting = format!("{IN}request 1\nblocks 1 60\n");
    // а, б
    assert!(answer(&start).ends_with(" planned 2"));
    let small = "prepare 999000000\ncommit 999000000\nblocks 1 60\nassign X\n";
    assert!(answer(small).ends_with(" invalid"));
    let edge = "prepare 1000000000\ncommit 1000000000\nblocks 1 60\nassign X\n";
    assert!(answer(edge).ends_with(" planned 1"));
    let under = "prepare 999999999\ncommit 999999999\nblocks 1 60\nassign X\n";
    assert!(answer(under).ends_with(" invalid"));
    // в: вес растёт при следующем плане.
    let grown = format!("{start}prepare 1000000000\ncommit 1000000000\nblocks 1 60\nassign X\n");
    assert!(answer(&grown).ends_with(" planned 3"));
    // г
    let leaving = format!("{start}blocks 1 60\nrequest 1\n");
    assert!(answer(&leaving).starts_with("leaving "));
    // д: вывести можно, когда часы наберут 21 сутки.
    let free = format!("{leaving}unassign X\n");
    let exit = "exit 2499999900 100\n";
    assert!(answer(&format!("{free}{exit}")).starts_with("waiting "));
    for (blocks, ready) in [
        ("blocks 30239 60\nblocks 1 59\n", "NOT_READY"),
        ("blocks 30240 60\n", "prepared"),
    ] {
        assert!(
            answer(&format!("{free}{blocks}{exit}")).ends_with(ready),
            "{blocks}"
        );
    }
    // е, ж: 20 и 22 суток.
    let proof = |days: u32| {
        format!(
            "{start}blocks 1 60\nunassign X\nblocks {} 60\nviolation\n",
            days * 1440
        )
    };
    assert!(answer(&proof(20)).starts_with("seized 0 0 2500000000 "));
    assert_eq!(
        answer(&proof(22)),
        format!("candidate {S} 0 0 1900800 late")
    );
    // з: молчит неделю.
    let week = format!("{start}blocks 10080 60\nsilent\n");
    assert_eq!(answer(&week), format!("assigned {S} 0 0 0 ok"));
    // и: назначений не было.
    let never = format!("{IN}request 1\n");
    assert!(answer(&format!("{never}{exit}")).ends_with(" NOT_READY"));
    assert!(answer(&format!("{never}blocks 1 1\n{exit}")).ends_with(" prepared"));
    // к
    let aborted = format!("{waiting}{exit}abort 11\n");
    assert_eq!(answer(&aborted), "waiting 2499999989 0 0 0 aborted");
    // л: изъятое входит в S.
    let out =
        run("state 100000000000000 0 99995000000000 0 5000000000 0 0 0 0\nseize 5000000000\n");
    assert_eq!(
        last(&out),
        "state 100000000000000 0 99995000000000 0 0 0 5000000000 0 0 0"
    );
    // м: из изъятого никому не платят, ни одна запись его не трогает.
    let seized = format!("{IN}violation\n");
    let after = format!("{seized}prepare 1\nrequest 1\n{exit}");
    assert!(answer(&after).starts_with("seized 0 0 2500000000 "));
    // н
    let refused = format!("{waiting}prepare 500000000\n");
    assert!(answer(&refused).ends_with(" RECIPIENT"));
    // о: простой десять суток прибавляет 60 с.
    let gap = format!("{free}blocks 1 864000\n");
    assert_eq!(answer(&gap), format!("waiting {S} 0 0 60 ok"));
    assert_eq!(
        answer(&format!("{free}blocks 1 59\n")),
        format!("waiting {S} 0 0 59 ok")
    );
    // Реестр заморожен: пущенные часы стоят.
    let still = format!("{free}frozen 100 100\n");
    assert_eq!(answer(&still), format!("waiting {S} 0 0 0 ok"));
    // п: названа только незавершённым планом.
    assert!(answer(&leaving).ends_with(" recorded"));
    // р: новое назначение сбросило часы.
    let renamed = format!("{start}blocks 1 60\nunassign X\nblocks 21600 60\nassign Y\n");
    assert_eq!(answer(&renamed), format!("assigned {S} 0 0 0 planned 2"));
    assert_eq!(
        answer(&format!("{renamed}blocks 100 60\n")),
        format!("assigned {S} 0 0 0 ok")
    );
    // с
    let prepared = format!("{IN}prepare 1000000000\nviolation\ncommit 1000000000\n");
    assert_eq!(answer(&prepared), format!("seized 0 1000000000 {S} 0 free"));
    // т: нарушителя исключил X, в Y голос остаётся.
    let two = format!("{IN}assign X\nassign Y\nblocks 1 60\n");
    assert_eq!(
        answer(&format!("{two}violation X\n")),
        format!("seized 0 0 {S} 0 seized Y")
    );
    assert!(answer(&format!("{two}violation\n")).ends_with(" seized X,Y"));
    assert!(answer(&format!("{two}violation\nviolation Y\n")).ends_with(" repeat X"));
    // у, ф
    let paid = format!("{waiting}{exit}done 11\n");
    assert_eq!(answer(&paid), "none 0 89 0 0 paid");
    let all = format!("{waiting}{exit}done 100\n");
    assert_eq!(answer(&all), "none 0 0 0 0 paid");
    let over = format!("{waiting}{exit}done 101\n");
    assert!(answer(&over).ends_with(" impossible"));
    assert!(answer(&format!("{waiting}{exit}abort 101\n")).ends_with(" impossible"));
    assert!(answer(&format!("{waiting}{exit}abort 100\n")).starts_with("waiting 2499999900 "));
    for (m, limit) in [(2499999000u64, 100), (2499999899, 100), (2499999901, 100)] {
        let wrong = format!("{waiting}exit {m} {limit}\n");
        assert_eq!(
            answer(&wrong),
            format!("waiting {S} 0 0 0 NOT_READY"),
            "{m}"
        );
    }
    // х: часы после назначения 20 суток.
    let early = format!("{free}blocks 28800 60\n{exit}");
    assert_eq!(answer(&early), format!("waiting {S} 0 0 1728000 NOT_READY"));
    // Подготовленное внесение и открытое обвинение держат вывод.
    let pending = format!("{IN}prepare 1\nrequest 1\nblocks 1 60\nexit 2499999900 100\n");
    assert!(answer(&pending).ends_with(" NOT_READY"));
    let accused = format!("{waiting}accusation\n{exit}");
    assert!(answer(&accused).ends_with(" NOT_READY"));
    assert!(answer(&format!("{accused}answered\n{exit}")).ends_with(" prepared"));
    // Вывод уже подготовлен — второй не готовят.
    assert!(answer(&format!("{waiting}{exit}{exit}")).ends_with(" NOT_READY"));
    // Изъятие убирает подготовленный вывод.
    let seized = format!("{waiting}{exit}violation\ndone 0\n");
    assert_eq!(answer(&seized), format!("seized 0 0 {S} 0 impossible"));
    // ц: прежний подписанный запрос не трогает новый залог.
    let again = format!("{paid}blocks 1 60\n{IN}request 1\n");
    assert_eq!(answer(&again), format!("candidate {S} 89 0 0 previous"));
    // ч: за запрос ничего не списывают.
    assert_eq!(
        answer(&format!("{IN}request 1\n")),
        format!("waiting {S} 0 0 0 recorded")
    );
    // ш, щ: план из следующего блока и из того же.
    let requested = format!("{IN}request 1\nblocks 1 60\n");
    assert!(answer(&format!("{requested}assign X\n")).ends_with(" invalid"));
    let same = format!("{IN}request 1\nassign X\n");
    assert_eq!(answer(&same), format!("leaving {S} 0 0 0 planned 2"));
    // Изъят в этом же блоке: план берёт состояние до блока.
    let seized = format!("{IN}violation\nassign X\n");
    assert_eq!(answer(&seized), format!("seized 0 0 {S} 0 planned 2"));
    // э: внесение того же блока плану не видно.
    let added = format!("{IN}prepare 1000000000\ncommit 1000000000\nassign X\n");
    assert_eq!(answer(&added), "assigned 3500000000 0 0 0 planned 2");
}

/// ю и я: проверяющий.
#[test]
fn k07_verifier() {
    let go = |events: &str| {
        last(&bond("verifier", events))
            .trim_start_matches("bond ")
            .to_string()
    };
    let exit = "exit 2499999900 100\n";
    let asked = format!("{IN}request 1\n");
    assert_eq!(go(&asked), format!("leaving {S} 0 0 0 recorded"));
    let released = format!("{asked}blocks 1 60\nreleased\n");
    assert_eq!(go(&released), format!("waiting {S} 0 0 0 released"));
    // Планы его не называют, а срока всё равно ждёт.
    assert!(go(&format!("{released}blocks 1 60\n{exit}")).ends_with(" NOT_READY"));
    assert!(go(&format!("{released}blocks 30239 60\nblocks 1 59\n{exit}")).ends_with(" NOT_READY"));
    assert!(go(&format!("{released}blocks 30240 60\n{exit}")).ends_with(" prepared"));
    assert!(go("assign X\n").ends_with(" impossible"));
    assert!(go(&format!("{IN}assign X\n")).ends_with(" impossible"));
    assert!(go(&format!("{IN}released\n")).ends_with(" impossible"));
    // я: ⌊залог / 10⌋.
    let small = "prepare 99999989\ncommit 99999989\nverdict\n";
    assert_eq!(go(small), "candidate 89999991 0 9999998 0 seized");
    assert!(go("verdict\n").ends_with(" impossible"));
    assert!(validator("released\n").trim_end().ends_with(" impossible"));
    assert!(
        validator(&format!("{IN}verdict\n"))
            .trim_end()
            .ends_with(" impossible")
    );
    // Вывод готовят только после часов, поэтому вердикт его уже не трогает.
    let prepared = format!("{released}blocks 30240 60\n{exit}verdict\n");
    assert!(go(&prepared).ends_with(" late"));
    assert!(go(&format!("{prepared}done 0\n")).ends_with(" paid"));
}

fn right(kind: &str, balances: &str, events: &str) -> String {
    run(&format!("right {kind} {balances}\n{events}"))
}

#[test]
fn k08_close_of_a_right() {
    let shut = |balances: &str, events: &str| {
        last(&right(
            "user",
            balances,
            &format!("{events}shut 10 standard\n"),
        ))
        .to_string()
    };
    // а, б, д
    assert_eq!(shut("1 0 0", ""), "right closed 0 charged 1");
    assert_eq!(shut("0 0 0", ""), "right closed 0 charged 0");
    assert_eq!(shut("1000 0 0", ""), "right open 1000 NOT_READY");
    assert_eq!(shut("10 0 0", ""), "right closed 0 charged 10");
    assert_eq!(shut("11 0 0", ""), "right open 11 NOT_READY");
    assert_eq!(shut("1 1 0", ""), "right open 1 NOT_READY");
    assert_eq!(shut("1 0 1", ""), "right open 1 NOT_READY");
    // Открытая X: есть запись, нет записи применения.
    assert_eq!(shut("1 0 0", "pending a\n"), "right open 1 NOT_READY");
    assert_eq!(
        shut("1 0 0", "pending a\npending b\napplied a\n"),
        "right open 1 NOT_READY"
    );
    assert_eq!(
        shut("1 0 0", "pending a\napplied a\n"),
        "right closed 0 charged 1"
    );
    // в, г
    let done = "shut 10 standard\n";
    let after = |events: &str| {
        last(&right("user", "1 0 0", &format!("used k1\n{done}{events}"))).to_string()
    };
    assert_eq!(after("receive 5\n"), "right closed 0 RECIPIENT");
    assert_eq!(after("pay 0\n"), "right closed 0 INSUFFICIENT");
    assert_eq!(after("shut 10 standard\n"), "right closed 0 INSUFFICIENT");
    assert_eq!(after("ask k1\n"), "right closed 0 closed");
    assert_eq!(after("ask k9\n"), "right closed 0 closed");
    assert_eq!(after("used k2\n"), "right closed 0 INSUFFICIENT");
    assert_eq!(after("pending a\n"), "right closed 0 RECIPIENT");
    assert_eq!(after("applied a\n"), "right closed 0 impossible");
    // До закрытия ключ виден как есть.
    let out = right(
        "user",
        "5 0 0",
        "ask k1\nused k1\nask k1\npay 5\npay 1\nreceive 2\napplied z\n",
    );
    let answers: Vec<_> = only(&out, "right")
        .iter()
        .map(|line| line.rsplit(' ').next().unwrap())
        .collect();
    assert_eq!(
        answers[1..],
        [
            "free",
            "ok",
            "spent",
            "ok",
            "INSUFFICIENT",
            "ok",
            "impossible"
        ]
    );
    // Класс Priority — отказ формы, Economy нет.
    let by = |class: &str| last(&right("user", "1 0 0", &format!("shut 10 {class}\n"))).to_string();
    assert_eq!(by("priority"), "right open 1 FORM");
    assert_eq!(by("economy"), "right closed 0 charged 1");
    // е: служебное право не закрывают и на него не платят.
    let service = |event: &str| last(&right("service", "1 0 0", event)).to_string();
    assert_eq!(service("shut 10 standard\n"), "right open 1 REFUSED");
    assert_eq!(service("receive 1\n"), "right open 2 ok");
}

#[test]
fn several_terms_in_one_input() {
    let out = run("right user 1 0 0\nshut 1 standard\nbond validator 1\nright user 2 0 0\n");
    assert_eq!(
        out,
        "right open 1 ok\nright closed 0 charged 1\nbond none 0 0 0 0 ok\nright open 2 ok\n"
    );
}

#[test]
fn refusals_of_the_terms() {
    let state = "state 0 0 0 0 0 0 0 0 0\n";
    let calendar = "calendar 1 0 0 1 600\n";
    let cases = [
        // Строка 12 — первая после профиля.
        ("calendar 1 0 0 1 600\n", "refused 12 ORDER calendar"),
        (
            "state 0 0 0 0 0 0 0 0 0\ncommittee X 0 0 0 0\n",
            "refused 13 ORDER committee",
        ),
        (
            "state 0 0 0 0 0 0 0 0 0\nblock 1 1\n",
            "refused 13 REFERENCE block",
        ),
        (
            "state 0 0 0 0 0 0 0 0 0\nboundary a b\n",
            "refused 13 REFERENCE boundary",
        ),
        (
            "state 0 0 0 0 0 0 0 0 0\nseal a 1\n",
            "refused 13 REFERENCE seal",
        ),
        (
            "bond validator 1\nstate 0 0 0 0 0 0 0 0 0\n",
            "refused 13 ORDER state",
        ),
        ("bond validator 1\nyears 1 0\n", "refused 13 ORDER years"),
        ("bond validator 0\n", "refused 12 RANGE bond"),
        ("bond miner 1\n", "refused 12 FORM bond"),
        ("bond validator 1\nblocks 0 1\n", "refused 13 RANGE blocks"),
        (
            "bond validator 1\nshut 1 standard\n",
            "refused 13 ORDER shut",
        ),
        ("right user 0 0 0\nsilent\n", "refused 13 ORDER silent"),
        ("right other 0 0 0\n", "refused 12 FORM right"),
        ("right user 0 0 0\nshut 1 urgent\n", "refused 13 FORM shut"),
        ("silent\n", "refused 12 ORDER silent"),
    ];
    for (body, expected) in cases {
        assert_eq!(run(body), format!("{expected}\n"), "{body}");
    }
    let with_calendar = [
        ("calendar 1 0 0 0 600\n", "refused 13 RANGE calendar"),
        ("calendar 1 0 0 7301 600\n", "refused 13 RANGE calendar"),
        (
            "calendar 1 0 0 1 600\ncalendar 1 0 0 1 600\n",
            "refused 14 ORDER calendar",
        ),
        (
            "calendar 1 0 0 1 600\ncommittee registry 0 0 0 0\n",
            "refused 14 REFERENCE committee",
        ),
        (
            "calendar 1 0 0 1 600\ncommittee X 0 0 0 0\ncommittee X 0 0 0 0\n",
            "refused 15 REPEAT committee",
        ),
        (
            "calendar 1 0 0 1 600\nwork w e 1\n",
            "refused 14 ORDER work",
        ),
        (
            "calendar 1 0 0 1 600\nlist L 1\nlist L 1\n",
            "refused 15 REPEAT list",
        ),
        (
            "calendar 1 0 0 1 600\nlist L 1\nwork w e 0\n",
            "refused 15 RANGE work",
        ),
        (
            "calendar 1 0 0 1 600\nlist L 1\nwork w e 1\nwork w f 1\n",
            "refused 16 REPEAT work",
        ),
        ("calendar 1 0 0 1 600\nseat v 1\n", "refused 14 ORDER seat"),
        (
            "calendar 1 0 0 1 600\nblock 2 1\nfreeze\nclosing 1\n",
            "refused 16 ORDER closing",
        ),
        (
            "calendar 1 0 0 1 600\nblock 2 1\nseat v 1\n",
            "refused 15 ORDER seat",
        ),
        (
            "calendar 1 0 0 1 600\nblock 2 1\nclosing 0\n",
            "refused 15 RANGE closing",
        ),
        (
            "calendar 1 0 0 1 600\nblock 2 1\nclosing 1\nseat v 0\n",
            "refused 16 RANGE seat",
        ),
        (
            "calendar 1 0 0 1 600\nblock 2 1\nclosing 1\nseat v 1\nseat v 2\n",
            "refused 17 REPEAT seat",
        ),
        (
            "calendar 1 0 0 1 600\nblock 2 1\nclosing 1\nclaim miner v 1 1\n",
            "refused 16 FORM claim",
        ),
        (
            "calendar 1 0 0 1 600\nblock 2 1\nreport X 1 1 0\n",
            "refused 15 REFERENCE report",
        ),
        (
            "calendar 1 0 0 1 600\nblock 2 1\naccepted L w\n",
            "refused 15 REFERENCE accepted",
        ),
        (
            "calendar 1 0 0 1 600\nreport X 1 1 0\n",
            "refused 14 ORDER report",
        ),
        ("calendar 1 0 0 1 600\nfreeze\n", "refused 14 ORDER freeze"),
        (
            "calendar 1 0 0 1 600\nblock 1 1\n",
            "refused 14 STATE block",
        ),
        (
            "calendar 1 5 0 1 600\nblock 2 5\n",
            "refused 14 STATE block",
        ),
        (
            "calendar 1 0 0 1 600\nblock 2 1\nblock 3 1\n",
            "refused 15 STATE block",
        ),
    ];
    for (body, expected) in with_calendar {
        assert_eq!(
            run(&format!("{state}{body}")),
            format!("{expected}\n"),
            "{body}"
        );
    }
    // 7300 — последние сутки.
    let out = run(&format!(
        "{state}calendar 1 0 0 7300 600\nblock 2 {}\n",
        end(7301)
    ));
    assert_eq!(only(&out, "block"), ["block 2 invalid CLOSE"]);
    // Приёмка работы, которой в списке нет.
    let listed = format!("{state}{calendar}list L 1\nwork w e 1\nblock 2 1\naccepted L v\n");
    assert_eq!(run(&listed), "refused 17 REFERENCE accepted\n");
}

/// Срок сдачи прошёл уже к блоку `calendar`: первый такой блок — он, высота 4999.
#[test]
fn list_due_before_the_calendar_block() {
    let head = NET
        .replace("calendar 100 345600", "calendar 4999 345600")
        .replace(
            "committee Y 0 4 4 0\n",
            "committee Y 0 4 4 0\nlist L 345600\nwork w e1 1\n",
        );
    let paid_first = |height: u64| {
        let out = run(&format!(
            "{head}block 5000 {}\nclosing 5\naccepted L w\nblock {height} {}\nclosing 6\n",
            end(6),
            end(7)
        ));
        only(&out, "paid").len()
    };
    assert_eq!(paid_first(5598), 0);
    assert_eq!(paid_first(5599), 1);
}

/// Открытое обвинение: вывод ждёт, и на следующий залог оно не переходит.
#[test]
fn an_accused_exit_waits() {
    let ready = format!("{IN}request 1\nblocks 1 60\nexit 2499999900 100\naccusation\n");
    assert_eq!(
        answer(&format!("{ready}done 11\n")),
        format!("waiting {S} 0 0 0 impossible")
    );
    assert_eq!(
        answer(&format!("{ready}answered\ndone 11\n")),
        "none 0 89 0 0 paid"
    );
}

#[test]
fn a_late_verdict_is_not_recorded() {
    let released = format!("bond verifier 120\nblocks 1 60\n{IN}request 1\nreleased\n");
    let at = |blocks: &str| last(&run(&format!("{released}{blocks}verdict\n"))).to_string();
    assert_eq!(
        at("blocks 2 60\n"),
        format!("bond waiting {S} 0 0 120 late")
    );
    assert_eq!(
        at("blocks 1 60\nblocks 1 59\n"),
        "bond waiting 2250000000 0 250000000 119 seized"
    );
}

/// Отказ `STATE` стоит в таблице раньше `OVERFLOW`.
#[test]
fn points_of_the_lists_over_the_limit() {
    let max = "999999999999999999";
    let head = NET.replace(
        "committee Y 0 4 4 0\n",
        &format!("committee Y 0 4 4 0\nlist L 1\nwork a e1 {max}\nwork b e2 {max}\n"),
    );
    // Высота 100 календаря — первый блок списка, ждать 600 высот.
    let go = |report: &str| {
        run(&format!(
            "{head}block 101 {}\n{report}block 700 {}\nclosing 5\n",
            end(5),
            end(6)
        ))
    };
    let honest = "report X 5 5 0\nreport Y 5 5 0\n";
    let lied = "report X 5 5 0\nreport Y 5 5 40\n";
    assert!(go(honest).starts_with("refused "), "{}", go(honest));
    assert!(go(honest).ends_with(" OVERFLOW block\n"), "{}", go(honest));
    assert!(go(lied).ends_with(" STATE block\n"), "{}", go(lied));
}

/// Блок комитета со старым временем сутки последнего итога не уменьшает.
#[test]
fn a_report_of_earlier_days_is_invalid() {
    let out = net(&format!(
        "seal X {} 5 5 0\nseal X {} 6 4 0\n",
        end(5),
        end(4)
    ));
    assert_eq!(only(&out, "seal"), ["seal X ok", "seal X invalid"]);
}

#[test]
fn seized_over_the_limit() {
    let cycle = |amount: u64| format!("prepare {amount}\ncommit {amount}\nverdict\n");
    let max = 999999999999999999u64;
    // Первый залог — MAX, дальше довносят изъятую десятую часть.
    let body = cycle(max) + &cycle(max / 10).repeat(10);
    let out = bond("verifier", &body);
    assert!(
        out.starts_with("refused ") && out.ends_with(" OVERFLOW verdict\n"),
        "{out}"
    );
}

#[test]
fn a_purse_takes_only_collections() {
    let by = |kind: &str, event: &str| last(&right(kind, "1 0 0", event)).to_string();
    assert_eq!(by("purse", "receive 1\n"), "right open 1 RECIPIENT");
    assert_eq!(by("purse", "shut 10 standard\n"), "right open 1 REFUSED");
    assert_eq!(by("service", "receive 1\n"), "right open 2 ok");
    assert_eq!(by("service", "shut 10 standard\n"), "right open 1 REFUSED");
}
