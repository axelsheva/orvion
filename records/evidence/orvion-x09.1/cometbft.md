# CometBFT для Orvion P1: заметки (чтение 2026-12-26, код не собирался)

Пути без префикса ниже: тег v0.40.1 (commit 22a34944f, выпуск 2026-12-05), tar с codeload.github.com.
"v1:" = локальная копия v1.0.1 (d22299509).

## Версии
- v1.x и v2 отозваны: https://cosmos.network/blog/the-cosmos-stack-roadmap-2026 ("Retracting CometBFT v1 and v2"). Последний коммит origin/v1.x e069791d4, 2025-06-25.
- Поддержка: https://docs.cosmos.network/sdk/latest/release-family : 0.40.x supported, 0.38.x только security, 0.39.x не патчится. README main всё ещё называет только v0.38.x (устарел).
- Релизы: v0.40.1 и v0.38.27 (security, state breaking). origin/v0.40.x 797284b32 (2026-12-17) содержит ещё не выпущенный fix proposer priority (#6226).
- Сопровождает Cosmos Labs (README "Maintainers"), bug bounty HackerOne (SECURITY.md). Внешний аудит: не установлено (README, SECURITY.md, docs).
- Протокол: Tendermint; spec/consensus/consensus.md; BlockProtocol 11, протокол сети 8 (version/version.go:12,16); ABCI 2.x.

## Условия
a) LICENSE Apache-2.0: да. Лицензии зависимостей не проверял.
b) v0.40.1: ML-DSA-65 подпись валидатора без форка: да. crypto/mldsa65/key.go (circl), types/signable.go (MaxSignatureSize), crypto/encoding/codec.go:74,124,191; proto/tendermint/crypto/keys.proto:17 mldsa65=4; types/block.go:607 MaxCommitSigBytes. Включать: ConsensusParams.Validator.PubKeyTypes (по умолчанию ed25519, types/params.go:154); MaxBytes увеличить. gen_validator создаёт только ed25519 (cmd/cometbft/commands/gen_validator.go). Ключ узла и <каталог сети> только ed25519 (<каталог сети>/key.go:59, <каталог сети>/conn/secret_connection.go:183).
   v0.38.26+: по CHANGELOG только декодирование и проверка; в коде v0.38.27 есть и Sign.
   v1.0.1: нет (crypto/encoding/codec.go закрытый switch; types/signable.go:12 только ed25519/bls).
c) да. privval saveSigned (O_SYNC, libs/tempfile/tempfile.go:30, rename без fsync каталога) -> internalMsgQueue -> consensus/state.go:885 WriteSync -> handleMsg -> gossip. v1: internal/consensus/state.go:843.
d) да. types/vote_set.go:308 total*2/3+1. MaxTotalVotingPower = MaxInt64/8.
e) да, H+2: state/execution.go:756. Нет понятия "эпоха закрыта/наблюдает".
f) v0.40.1: открытых без патча не нашёл. https://github.com/cometbft/cometbft/security/advisories : GHSA-c32p-wcqj-j677 critical (BFT Time, патч 0.38.21), GHSA-xhmq-g59g-c4cv (halt <1/3, 0.38.27/0.40.1). v1.x патчей нет; v1:types/time/time.go:72 содержит баг xhmq (действует без PBTS). Страницу 2 списка advisories не читал.

## Расхождения (v0.40.1 и main)
- Нет PBTS: ни IsTimely, ни Pbts в types/params.go; время = взвешенная медиана голосов. A08 #time требует время ведущего + своевременность. v1.0.1 PBTS имеет (types/proposal.go:97).
- defaultDoPrevote consensus/state.go:1382-1390: заблокированный всегда голосует за свой блок, vr не смотрит. Разблокировка: nil-polka в precommit (state.go:1527-1532), более поздняя polka (state.go:2311-2321), неизвестный блок. A08: блокировку при пустом кворуме сохранить. v1.0.1 ближе к статье (LockedRound=-1 только в updateToState:741).
- Журнал: WAL + priv_validator_state.json (height, round, step, signature, signbytes); блокировка и valid block не хранятся, восстанавливаются replay WAL текущей высоты. Хвост: repairWalFile до первой ошибки (state.go:2693-), копия .CORRUPTED. fsync-ошибка голоса = panic. WAL ротация 10MB/1GB (libs/autofile/group.go:23-24).
- Потеря: нет state-файла при наличии ключа -> exit (privval/file.go:216-222); потеря WAL или откат из копии не распознаются. unsafe reset обнуляет state (privval/file.go:285).
- Чужой экземпляр: только лог "conflicting vote from ourselves" (state.go:2132-2140), не остановка. double_sign_check_height=0 по умолчанию (config/config.go:1293). v1.0.1: off-by-one (internal/consensus/state.go:2649 i<N).
- CanonicalVote: type,height,round,block_id,timestamp,chain_id (proto/tendermint/types/canonical.proto:33-43). Нет комитета/эпохи/версии алгоритма.
- Сертификат (Commit) несёт timestamp каждой подписи.
- Сеть гоняет все сообщения (gossip), A07 запрещает пересылать чужие кроме кворума предголосов. POL-предголоса пересылаются (consensus/reactor.go:954-995).
- Proposer: равенство по адресу (types/validator.go:76), новые валидаторы -1.125*P (validator_set.go).
- Одна нода = один chain_id (node/node.go:1120).

## Размеры
канал consensus 1 МиБ (consensus/reactor.go:32), блок частями по 64 КиБ, пакет сети 1024 байт, 5 МБ/с (config.go:716-718). Голос ML-DSA ~3.4 КиБ. Commit: 16 ~54 КиБ, 100 ~340 КиБ (расчёт по block.go:607-621, не измерено).

## Rust
tendermint-rs 0.41.0 (crates.io 2026-10-26): proto только v0_34/37/38, mldsa в репозитории не найден (GitHub code search: 0).
l<каталог сети> (экспериментальный, config.go:604): QUIC (l<каталог сети>/host.go:95), ключ только ed25519/secp256k1 (l<каталог сети>/utils.go).

## Другие
Malachite v0.9.0 2026-12-02 Apache-2.0 alpha без аудита; commonware-consensus 2026.12.0 (2026-12-23) MIT/Apache, simplex BETA; hotstuff_rs 0.4.0 (2024-12-29) Apache-2.0; asonnino/hotstuff v0.3.0 (2021) Apache-2.0; mysticeti archived (внутри sui); aptos-core лицензия не стандартная (NOASSERTION); HotShot archived MIT; narwhal archived; openraft 0.10.2 не BFT.
