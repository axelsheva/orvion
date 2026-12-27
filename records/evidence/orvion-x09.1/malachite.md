# Malachite 64f6828 (v0.9.0) — заметки (пути от code/crates)
- LICENSE Apache-2.0; code/Cargo.toml: rust-version 1.88; rust-toolchain 1.99.1.
- README: alpha, not externally audited. SECURITY.md: HackerOne circle-bbp.
- signing: трейты SigningScheme (core-types/src/signing.rs), Signer/Verifier (signing/src/lib.rs); длины не зашиты.
- Порог: core-types/src/threshold.rs, строго lhs>rhs в u128.
- Запись: handle/vote.rs:131 WalAppend (и своего голоса) -> engine/src/consensus.rs:1491-1506 wal_flush(sync_all) перед PublishConsensusMsg; 1512 перед Liveness; 1602 перед Decide; 1191 StartRound. RepublishVote 1543 без flush. Подпись (1260) ДО записи. Ошибка append/flush -> hang (1851).
- WAL: wal/src/log.rs: [ver u32][seq=height u64] + [flag u8][len u64][crc32 u32][data]; CRC только data. open() молча обрезает неполный хвост (267-303). reset на новой высоте (engine/src/wal/thread.rs StartedHeight: sequence != height -> reset) => утрата/старая копия WAL не обнаруживается. Нет watermark/priv_validator_state в ядре; Signer может отказать.
- replay: sign_or_replay_* (handle/signature.rs:96-205); во время Recovering append/flush не делаются (consensus.rs:1142,1156).
- Находки: validator_proof codec MAX_MESSAGE_SIZE=1024 (network/src/validator_proof/codec.rs:34) — ML-DSA proof не влезет; PoV только peer scoring.
- WAL: fetch_entries усекает лог на битой записи и лишь потом hang (engine/src/wal/thread.rs) => после рестарта тихо; open() режет всё после битой длины.
- replay index очищается после replay (core-consensus/src/state.rs:153); в replay нет append (issues #1630-1632, open).
- polka certificate шлётся только при re-proposal и precommit при round>=10 (driver.rs:306,371; params.rs:6). Rebroadcast только votes+round cert.
- earlier-round polka не обновляет valid (state_machine.rs:206 this_round).
- PBTS нет. core-consensus без libp2p/ractor; tokio объявлен, в src не используется.
- GHSA пусто (gh api), v0.9.0 2026-12-02, аудита нет; crates reverse deps: app, engine, engine-byzantine, aves.

## Ответы 1-3, 5-8 (пути от code/crates, если не сказано иное; URL читаны 2026-12-26)
1а ДА. LICENSE, code/Cargo.toml [workspace.package] license=Apache-2.0.
1б ДА без форка ядра. core-types/src/signing.rs (SigningScheme, Vec<u8>, длины не заданы), core-types/src/context.rs, signing/src/lib.rs (async Signer/Verifier), codec/src/lib.rs (кодек свой), test/proto/consensus.proto Signature{bytes}. Агрегации нет: сертификат = набор подписей (signing/src/ext.rs:272-325). Исключение: PoV лимит 1024 (network/src/validator_proof/codec.rs:34); proof_bytes Option (network/src/lib.rs:166) — вывод: не слать PoV, теряется только peer scoring (validator_proof/README.md). Signature требует Ord.
1в ДА с оговорками. handle/vote.rs:131 append (свой голос тоже, через on_vote driver.rs:467), driver.rs:469 publish; engine/src/consensus.rs:1491-1506 flush=File::sync_all (wal/src/log.rs:574) до сети; 1512 liveness, 1602 Decide, 1191 StartRound. Пишется: signed vote/proposal, timeout, proposed value, polka cert, abstention (engine/src/wal/entry.rs). Подпись раньше записи. Оговорки: при replay append/flush отключены (consensus.rs:1142,1156), issue #1632; record_abstention без flush (signature.rs:75).
1г ДА. core-types/src/threshold.rs: ThresholdParam::is_met lhs>rhs u128; кворум 2/3, honest 1/3; вес u64.
1д ДА. core-types/src/height_params.rs: validator_set на каждый StartHeight (engine/src/consensus.rs:540-553).
1е Неустранимого не найдено. gh api security-advisories: []; SECURITY.md: HackerOne. Открытые: #1625 (replay -> ReplayDivergence, автор видел двойной precommit), #1630-1633, #1434, #1614, #1445 (github.com/circlefin/malachite/issues/N).
2 README.md: alpha, без внешнего аудита; команда Informal перешла в Circle, основа Arc. gh releases: 0.3.0 (2025-06) ... 0.8.0-0.9.0 (2026-08..12). Contributors: romac 537, ancazamfir 95. crates.io core-consensus: 36959 загрузок; reverse deps app, engine, engine-byzantine, aves. Issue #1629: форк 1Money. BREAKING_CHANGES.md: API часто ломается.
3 specs/consensus/README.md: arXiv 1807.04938; Quint specs/consensus/quint (номера версии спецификации не нашёл; README: Quint 0.22). Блокировка: state_machine.rs:461 set_locked+set_valid на L36; не снимается до новой высоты; prevote 337-414. Polka cert: при re-proposal (driver.rs:306) и precommit при round>=10 (driver.rs:371, params.rs:6). Round cert: при входе в round>0 (driver.rs:40) и rebroadcast. Смена: timeout precommit (state_machine.rs:227) или f+1 голосов (keeper.rs ~436); окно +10 раундов (params.rs:24). Отличия: эти сертификаты, окно, cap 2 proposal/round (full_proposal.rs:13), finalize/target_time, vote extensions.
5 Формат wal/src/log.rs: hdr ver(4)+height(8); запись flag(1)+len(8)+crc32(4)+data; CRC только data (:94,184). open(): неполный хвост/битая длина -> молча обрезает всё после (:267-303). Битая CRC: thread.rs fetch_entries truncate + Err -> safety hang (consensus.rs:963); после рестарта префикс replay без ошибки. Потеря/старая копия: sequence!=height -> reset (thread.rs StartedHeight) — не обнаруживается. Чистка: на каждой новой высоте. priv_validator_state/watermark: нет; Signer может вернуть Ok(None) (signing/src/lib.rs, пример remote watermark). Свой WAL: app-channel/src/builder.rs:550 with_custom_wal. Своя запись до подписи: внутри Signer. Чужой экземпляр ключа: не найдено (handle/vote.rs — свой адрес не особый; конфликт -> evidence на Finalize).
6 PBTS: grep по code/crates, specs, docs — нет; приложение решает Validity. Но Validity сохраняется и Valid->Invalid не меняется (full_proposal.rs:465-500) — риск, не проверено. Таймеры: core-types/src/timeouts.rs LinearTimeouts base+delta*round, cap 60s; свой тип Ctx::Timeouts. Повтор: только last prevote/precommit + round cert (rebroadcast_timeout.rs), не proposal, не polka, не запросы; интервал линейный по раунду, не удвоение.
7 core-consensus/driver: без libp2p и ractor (Cargo.toml); корутины-эффекты, свой транспорт и runtime (ARCHITECTURE.md "Low-level interface"). tokio объявлен в core-consensus/Cargo.toml, в src не найден. arc-malachitebft-engine: libp2p, ractor, tokio обязательны; сеть заменяется with_custom_network (builder.rs:605). MSRV 1.88. Прямые deps core-consensus: 12 обязательных (4 своих + 8) + metrics, borsh опц.; core-driver 6; votekeeper 4; state-machine 3 + time опц.
8 pubsub 4 MiB, rpc 10 MiB (config/src/lib.rs:170-171), WAL 1 GiB (wal/src/log.rs:15), PoV 1024 Б. Расчёт: polka/round/commit cert ~16x3.4K=54 КиБ, 100x3.4K=340 КиБ — проходит; PoV (1952+3309) не проходит.

## 4. Сверка с A08 (С=совпадает, О=отличается, Н=не найдено; Н-настройка, Р=расширение без форка, Я=ядро)
Таблица раунда:
1 кворум голосов, верный блок: С (mux.rs L49, любой раунд)
2 блок закрывает эпоху: С/Р (validator_set приложения)
3 кворум за неверный блок -> стоп+свидетельство: О (mux: нет decide; sync.rs:38-49 только error) Р
4 кворум, тела нет -> запрос тела: О (PrecommitAny; тело через sync/restream) Р
5,6 начальное предложение: С (state_machine.rs:337-369, 128); своевременность Р
7,8 повторное с кворумом vr: С (state_machine.rs:375-414)
9 повторное без кворума -> запрос предголосов: Н (mux.rs: None, ждёт propose timeout) Р (сеть)
10 таймер предложения: С
11 polka за верный блок: С по lock/precommit (:439-466); "разослать кворум" О (только round>=10) Р(своя сеть)/Я
12 polka, неверный/нет тела: таймер С; запрос Н Р
13,14 polka раннего раунда -> запомнить valid / запрос тела: О (state_machine.rs:206 только текущий раунд) Я
15 кворум nil-prevote: С (:179)
16 разное: С (:171)
17 таймер предголосов: С (:194)
18 кворум precommit разное/nil -> таймер: С (:221)
19 таймер precommit -> r+1: С (:227)
20 >1/3 более позднего раунда: частично (только голоса, не proposal; окно +10) Я
21 второе сообщение: evidence С; отправить составу Н (только приложению на Finalize) Р
22 чужой комитет/не ведущий: С проверка ведущего (proposal.rs:236-262); сеть/комитет/эпоха в подписи — Р
23 впервые, решённая высота: С (vote.rs:25)
24 повтор автором -> сертификат: О (вместо этого sync/status) Р
25 более поздняя высота -> история: частично (буфер + sync) Р
26 пауза повтора: О (см. п.6) Р/Я
Таблица перезапуска:
1-3 восстановление по записи предложения/предголоса/голоса: С по результату (replay, sign_or_replay_*), но см. #1625, #1630-1632
4 не Готов/не догнан -> Наблюдает: Н в ядре; Р (Signer Ok(None), задержка StartHeight)
5 перезапуск -> Наблюдает: О (сразу replay и голосование) Р (задержать StartHeight)
6 журнал утрачен/повреждён/из копии -> Остановлен: О (см. п.5) Р (свой WAL + внешний watermark)
7 своё сообщение не из журнала: Н Р (Verifier/сеть)
8 противоречие -> Остановлен: Н Р
9 новый ключ/восстановление: Н (адрес в Params при старте) Р (рестарт)
10 исправление программы -> Наблюдает; причина остановки сохраняется: О (hang в памяти, после рестарта забыт) Р
#forbidden:
два разных сообщения: частично (шаги автомата + replay index; после replay индекс очищен state.rs:153, нет watermark) Р: watermark в Signer
отправка без записи: С вживую; О при replay (#1632) Р
precommit без тела и кворума: кворум (голоса) в WAL С; тело при ProposalAndParts — приложение Р
precommit без кворума раунда: С
prevote за другой блок при блокировке позже vr: С
решение при <=2/3 или не тот вес: С (threshold.rs; веса от приложения Н)
два решения высоты: свойство протокола; детектора нет Р
голос D0 выше b / D1 до передачи: Р (validator_set по высоте)
Прочее: вес W<=1e12 — Р; ведущий по приоритету — Р (Context::select_proposer); сертификат один раунд — С; профиль B1 таймеры — Н; A07 пределы 1 МиБ/очереди — Н pubsub_max_size, очереди — своя сеть.
