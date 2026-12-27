# Библиотеки PQC для Rust (собрано 2026-12-26)

Ничего не собиралось и не запускалось. Пути `имя-версия/…:строка` = исходник из .crate со static.crates.io (сумма сверена с index.crates.io), распакован в ../src/crates.

## Версии, даты, cksum (https://index.crates.io, https://crates.io/api/v1/crates/<имя>)
| crate | версия | дата | лицензия | MSRV | cksum (sha256) |
|---|---|---|---|---|---|
| aws-lc-rs | 1.20.0 | 2026-12-12 | ISC AND (Apache-2.0 OR ISC) | 1.71.0 | 2dbbdc8722ddc7f6da71858a981715a41419aec33c97fee383567cece1b67ba8 |
| aws-lc-sys (AWS-LC 5.16.0) | 0.48.0 | 2026-12-12 | ISC, Apache-2.0, MIT, BSD-3 (составная) | 1.71.0 | 82ec955e13eec806cd038e664fd67b891ed5df90d973b525ce6b61464f0e2563 |
| aws-lc-fips-sys (AWS-LC-FIPS 4.3.0) | 0.14.6 | 2026-12-17 | ISC AND (Apache-2.0 OR ISC) AND OpenSSL | 1.71.0 | 708c33c9f830c40f2960065e1aaf8ffb6876b9a1fbf1d16fbbeb6be6aa9dcbfd |
| rustls | 0.23.49 | 2026-12-11 | Apache-2.0 OR ISC OR MIT | 1.71 | 4f50569e424c72a5b49c9f321ca3ecde65f8eb362d4e4c97d651575eb6bec11f |
| rustls (pre) | 0.24.0-dev.4 | 2026-12-18 | то же | 1.85 | b5e41a73567ecf5fdd2e731b9de03a3b0fafe6dd0890a210f044cb60b3e72fcb |
| rustls-webpki | 0.103.17 | 2026-11-12 | ISC | 1.71 | e3a0760a887c14823fca5a1c970b01d47c328c696c0c64829d1df50e8f853fd5 |
| rustls-post-quantum | 0.2.4 | 2025-09-23 | Apache/ISC/MIT | 1.79 | 0da3cd9229bac4fae1f589c8f875b3c891a058ddaa26eb3bde16b5e43dc174ce |
| ml-dsa (RustCrypto) | 0.1.3 | 2026-12-09 | Apache-2.0 OR MIT | 1.87 | 38e28827319205698f363692c269e81a627ed8a4817b0e2e94e26a062c39614f |
| ml-kem | 0.3.8 | 2026-12-12 | Apache-2.0 OR MIT | 1.89 | 9925a4d0a6f32ee14147ecbc92a268e7caf4d763225c7c71241d2bae0ac61d4c |
| libcrux-ml-dsa | 0.0.13 | 2026-12-09 | Apache-2.0 | 1.88 | 2b00332309ea847bf528a0676c6115b506711fa755a9546949d72291d849b1c5 |
| libcrux-ml-kem | 0.0.13 | 2026-12-09 | Apache-2.0 | 1.88 | 39c44bacc9330cc97492ab535ac35edcb65085509e6643a9d17366eaf91f2949 |
| openssl | 0.10.83 | 2026-12-19 | Apache-2.0 | 1.80 | 5afbb421262f92493420c49d81f59a59357241666f42859ed77403785685df51 |
| openssl-sys | 0.9.119 | 2026-12-19 | MIT | 1.80 | 22848cd05d6e4ca75458b03a9723dfec6c9d8827032e53a0d1dc32f2a6e06608 |
| boring | 4.23.0 | 2026-12-23 | Apache-2.0 | 1.80 | 8ce53a93c857e75b768b5a109dddb2823f2f34b63dab0bd70f1fa3f4f1c3a121 |
| boring-sys | 4.23.0 | 2026-12-23 | MIT | 1.77 | d1d221ab78f85a23cc863178400b346d6c8f63d7f0398923eb32fdd1d54554c7 |
| oqs | 0.11.0 | 2025-05-01 | MIT OR Apache-2.0 | - | 48caac02cf42ba00b865a747e332828a75341d97ae35ad1ae9785e56de212e78 |
| oqs-sys (liboqs 0.13.0 внутри) | 0.11.0 | 2025-05-01 | MIT OR Apache-2.0 | - | ac6d66ee528a895ce5cc08851698d109c5d7ee5d7a0b3b40d61550eda91e414f |
| pqcrypto-mldsa | 0.1.2 | 2025-08-05 | MIT OR Apache-2.0 | - | f9f812cd126a2582599478a434fea75937b4b05d234c64a49e0cea129e130528 |
| pqcrypto-mlkem | 0.1.1 | 2025-08-05 | MIT OR Apache-2.0 | - | eb14d207f3749e8a59a026c22ceaa72d70fff931cfbf4c8d9b08f3fc56dc6e60 |
| graviola | 0.4.6 | 2026-12-04 | Apache/ISC/MIT-0 | 1.89 | a6544c0fd153728df3d9b4e9ff0137db211bd2922dc42fa818b86b19960ef12f |
| rcgen | 0.14.12 | 2026-12-07 | MIT OR Apache-2.0 | 1.88 | 583c44c2a24fa99b42f798a62fb22a13ec819d1d381d58a424453ebfda8e724e |
| sha2 | 0.11.3 | 2026-11-30 | MIT OR Apache-2.0 | 1.88 | 820083d430c52864bf834423fc988cbcf61685d6f9d22a765a64e3f6cfe3521c |

Сопровождение (crates.io owners, дата первой публикации): aws-lc-rs — AWS, с 2023-04; rustls — ctz, djc, команда rustls, с 2016; ml-dsa/ml-kem — RustCrypto, с 2023-08; libcrux-ml-dsa — Cryspen/CE Labs (repo celabshq/libcrux), crate с 2025-09; openssl — sfackler, alex, с 2014; boring — Cloudflare, с 2020; oqs — Open Quantum Safe, с 2017; pqcrypto — thomwiggers, deprecated; graviola — один владелец ctz, с 2024-09.

## API: ML-DSA-65, ctx, ML-KEM
- aws-lc-rs: стабильно `PqdsaKeyPair::sign` (pqdsa/key_pair.rs:276, пустой ctx), `ML_DSA_65` / `ML_DSA_65_SIGNING` (signature.rs:1198, 1211), `kem::ML_KEM_768` (kem.rs:85). ctx ТОЛЬКО за feature `unstable`: `sign_with_context` (key_pair.rs:326-327), `PqdsaVerifier::verify_with_context` (pqdsa/signature.rs:284, impl под cfg unstable :221), предел 255 (signature.rs:417-418). FIPS-модуль в комплекте отвергает непустой ctx (signature.rs:269-283). unstable не покрыт semver (src/unstable.rs:8-12, сказано о модуле unstable).
- ml-dsa: `ExpandedSigningKey::sign_deterministic(M, ctx)` (signing.rs:440), `sign_randomized` (:386, cfg rand_core), `verify_with_context` (verifying.rs:136). ctx>255 — ошибка (:402, :457). Без feature, но вся crate 0.x. ML-KEM: ml-kem encapsulation_key.rs:72, decapsulation_key.rs:184.
- libcrux: `ml_dsa_65::sign(sk, msg, context, randomness)` (ml_dsa_65.rs:221), `verify(…, context, …)` (:279). README: pre-release, все версии <0.1.
- openssl: `PkeyCtxRef::set_context_string` (pkey_ctx.rs:982, cfg ossl350, OpenSSL>=3.5) вместе с `MdCtx::digest_sign_init` (пример :1415-1446); `KeyType::ML_DSA_65` / `ML_KEM_768` (pkey.rs:145,148). Без unstable. В openssl::ssl API для RFC 7250 не найдено.
- boring: ML-DSA в Rust API и во встроенных заголовках BoringSSL не найдено. `SslCurve::X25519_MLKEM768` (ssl/mod.rs:797), `set_rpk_certificate` (:1020, feature rpk). ML-KEM как KEM-примитив в Rust API не найден.
- oqs: `sign_with_ctx_str` (sig.rs:427), `verify_with_ctx_str` (:496), MlDsa65 (:194), MlKem768 (kem.rs:168).
- pqcrypto-mldsa: `detached_sign_ctx` (mldsa65.rs:436).
- graviola: ML-KEM-768 (lib.rs:161), ML-DSA нет.

## Сборка
- aws-lc-rs: C/C++ компилятор нужен; CMake, Go, bindgen не нужны без FIPS; FIPS — CMake, Go (README.md:22-29).
- openssl: C-библиотека OpenSSL (системная или feature vendored → openssl-src 400.1.0+4.1.0, нужен C и perl — perl по общему знанию, не проверялся). boring: cmake, bindgen (boring-sys Cargo.toml:98-105). oqs: vendored liboqs, C (README oqs-sys); cmake не проверялся по build.rs. ml-dsa, ml-kem, libcrux, graviola: чистый Rust (graviola README: без C-компилятора; x86_64 требует avx2, adx, bmi2; aarch64 — aes, sha2, pmull). pqcrypto: C из PQClean.

## FIPS 140-3 / формальная проверка
- AWS-LC: https://github.com/aws/aws-lc/blob/main/crypto/fipsmodule/FIPS.md — сертификаты #4631…#5596. #5596 (AWS-LC 4 static, Active, sunset 2031-11-18) и #5595 (dynamic) ; на странице #5596 есть ML-DSA и ML-KEM CAVP. https://csrc.nist.gov/projects/cryptographic-module-validation-program/certificate/5596 . Модули AWS-LC 5 — In Process. Сертификат действует для конкретной сборки/платформы по security policy — не проверялось.
- ML-KEM/ML-DSA в AWS-LC 5.16 — импорт mlkem-native/mldsa-native (каталоги crypto/fipsmodule/ml_kem/mlkem, ml_dsa/mldsa). Объём их формального доказательства здесь не проверялся. s2n-bignum — доказательства HOL Light (README aws-lc v5.19.0).
- OpenSSL: https://openssl-library.org/source/ — FIPS-provider 3.5.9 validated; https://csrc.nist.gov/projects/cryptographic-module-validation-program/certificate/5586 Active, sunset 2031-11-12, ML-DSA SigGen/SigVer и ML-KEM в списке (initial 2026-11-13). Прежний результат поиска про "3.5 в процессе" устарел.
- libcrux: hax/F*; README ML-DSA: проверены арифметика, NTT, сериализация (portable, AVX2); ML-KEM — ещё и верхний уровень; NEON не заявлен; side-channel бинарника не проверен (Readme.md workspace).
- ml-dsa, ml-kem: README «never been independently audited».
- liboqs 0.17.0 README:93: не рекомендуется для production.
- graviola: s2n-bignum формально доказан; README «very new, exercise due caution».
- Независимый аудит PQC-кода aws-lc / libcrux / graviola: не установлено (один поиск, первичного отчёта нет). Сторонние заявления о дефектах libcrux (не проверены по первоисточнику): https://eprint.iacr.org/2026/192

## Уязвимости 2025–2026 (RustSec advisory-db, ветка main на 2026-12-26; GHSA API)
- aws-lc-sys: RUSTSEC-2026-0044..0048 (X.509 name constraints, AES-CCM timing, PKCS7, CRL) — исправлено >=0.39.0. GHSA-h63c-583w-4qfw (CBC/ECB OOB, AWS-LC <5.7.0). Для ML-* записей нет.
- rustls: 2026-0285 (>=0.23.45), 2026-0346..0349 (>=0.23.46); 0349 — неаутентифицированный ServerHello переводит следующие соединения на классический обмен.
- rustls-webpki: 2026-0049, 0098, 0099, 0104, 0382 (>=0.103.16).
- ml-dsa: RUSTSEC-2025-0144 timing в decompose (>=0.1.0-rc.3).
- libcrux-ml-dsa: 2026-0076, 0077 (>=0.0.8), 0125, 0126 (>=0.0.9). libcrux-sha3: 0074, 0207, 0208. libcrux-intrinsics: 2025-0133.
- openssl crate: 2025-0004, 0022, 2026-0463, 0473..0479 (>=0.10.80).
- OpenSSL C: CVE-2026-14457 (RPK NULL deref, <3.5.8), CVE-2026-2673 (выбор группы с DEFAULT, <3.5.6), CVE-2024-12797 (RPK, 2025-02), последняя линия 3.5.10 (2026-12-01). https://openssl-library.org/news/vulnerabilities/
- liboqs: GHSA 2025–2026 по HQC, XMSS, LMS, CROSS, SLH-DSA, NTRU, FrodoKEM; по ML-* не найдено. oqs 0.11.0 несёт старый liboqs 0.13.0 (текущий 0.17.0).
- pqcrypto*: unmaintained (RUSTSEC-2026-0164/0161/0166); mldsa AVX2 принимает неверные подписи (0586), ctx>255 даёт неинициализированную память (0657), mlkem без входных проверок FIPS 203 (0585). Исправлений нет.
- boring, graviola: записей 2025–2026 в RustSec нет (это не доказательство отсутствия дефектов).

## Постоянное время, очистка секретов
- aws-lc: OPENSSL_free/cleanse очищают (aws-lc-rs ptr.rs:222; ml_dsa/mldsa_native_config.h:82-83); buffer.rs:27,39 zeroize.
- ml-dsa / ml-kem: zeroize — feature НЕ по умолчанию (Cargo.toml); ct: ctutils; после 2025-0144 отдельного аудита нет.
- libcrux-ml-kem: очистка есть (README «Zeroization»; копии компилятора и возвращённый shared secret — на вызывающем). libcrux-ml-dsa: по grep 'zeroize' в src и Cargo.toml ничего не найдено.
- openssl/boring/oqs/graviola: детальная проверка постоянного времени и очистки не делалась — не установлено.

## Образцы ACVP / Wycheproof
- aws-lc-rs tests/data: MLDSA_65_ACVP_keyGen, sigVer, sigVer_context (GitHub v1.20.0); AWS-LC third_party/wycheproof_testvectors.
- OpenSSL 3.5.10 test/recipes/30-test_evp_data: ML-DSA wycheproof + keygen/siggen/sigver, ML-KEM.
- liboqs 0.17.0 tests: test_acvp_vectors.py, test_wycheproof_vectors.py.
- ml-dsa: tests/wycheproof.rs, ACVP (tests/README.md); ml-kem: tests/wycheproof.rs. libcrux-ml-dsa: tests/acvp.rs, wycheproof_*.rs.
- graviola: CAVP и Wycheproof как git submodules (README); покрытие ML-KEM не проверено. boring: не проверено.
