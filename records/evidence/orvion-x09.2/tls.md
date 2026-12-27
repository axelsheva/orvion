# TLS 1.3, транспорт, размеры (собрано 2026-12-26)

## Документы IETF
| документ | ред./дата | статус | точки |
|---|---|---|---|
| RFC 9846 TLS 1.3 (заменил RFC 8446) | 2026-07 | Proposed Standard | - |
| RFC 9954 Hybrid KX design | 2026-07 | Informational | - |
| RFC 10024 ECDHE-MLKEM (из draft-ietf-tls-ecdhe-mlkem-05) | 2026-08 | Proposed Standard | X25519MLKEM768 4588/0x11EC (Rec Y), SecP256r1MLKEM768 4587/0x11EB (N), SecP384r1MLKEM1024 4589/0x11ED (N) |
| draft-ietf-tls-mlkem-11 | 2026-09-17 | RFC Ed Queue, intended Informational | MLKEM512/768/1024 = 0x0200/0x0201/0x0202 (Rec N) |
| draft-ietf-tls-mldsa-06 | 2026-09-11 | RFC Ed Queue, Informational | mldsa44/65/87 = 0x0904/0x0905/0x0906 (Rec N); ctx ОБЯЗАН быть пустым (строка 158) |
| RFC 7250 raw public keys | 2014-06 | Proposed Standard | extensions client_certificate_type 19, server_certificate_type 20; тип RawPublicKey 2 |
| RFC 9881 ML-DSA в X.509 | 2025-10 | Proposed Standard | - |
Ссылки: https://www.rfc-editor.org/rfc/rfcNNNN ; https://datatracker.ietf.org/doc/<draft>/ ; IANA https://www.iana.org/assignments/tls-parameters/ (updated 2026-12-23), https://www.iana.org/assignments/tls-extensiontype-values/ (2026-11-30). IANA ссылается на mlkem-10, datatracker даёт -11.

## rustls 0.23.49 (пути rustls-0.23.49/src)
- ML-DSA проверка и подпись с провайдером aws-lc-rs, без unstable: crypto/aws_lc_rs/mod.rs:180-182, 235-237; sign.rs PqdsaSigningKey::from_pkcs8 (~:326), any_supported_type пробует ML-DSA (~:37). rustls-webpki-0.103.17/src/lib.rs:214-219 (cfg aws-lc-rs).
- Группы: msgs/enums.rs:254-257; DEFAULT_KX_GROUPS начинается с X25519MLKEM768 и содержит классические (mod.rs:256-261). Запрет прочих: задать CryptoProvider.kx_groups = только нужная (crypto/mod.rs:203). Версии: builder_with_protocol_versions(&[&TLS13]) (builder.rs:207), убрать feature tls12.
- Сырые ключи: AlwaysResolvesServerRawPublicKeys (server/handy.rs:187, экспорт lib.rs:642), AlwaysResolvesClientRawPublicKeys (client/handy.rs:235), trait requires_raw_public_keys (verify.rs:143, :272), verify_tls13_signature_with_raw_key (webpki/verify.rs:215, экспорт crypto/mod.rs:16).
- Свой проверяющий: ServerCertVerifier / ClientCertVerifier (verify.rs:69, :160); client .dangerous().with_custom_certificate_verifier (client/builder.rs:85,107); server with_client_cert_verifier (server/builder.rs:16); клиентская аутентификация обязательна по умолчанию (verify.rs:170). Ограничить схемы: supported_verify_schemes → [ML_DSA_65].
- Экспорт ключей: export_keying_material (conn.rs:492; quic.rs:131).
- 0-RTT: по умолчанию выключен (client/builder.rs:181 enable_early_data false; server/builder.rs:121 max_early_data_size 0). Билеты: по умолчанию send_tls13_tickets=2 (server/builder.rs:123) → 0; client resumption = Resumption::disabled() (client/client_conn.rs:648); session_storage = NoServerSessionStorage.
- 0.24.0-dev.4: pre-release, провайдер вынесен в rustls-aws-lc-rs; ML-DSA там же (verify.rs:76-78).
- rustls-graviola 0.4.6: ML-KEM-гибрид есть, ML-DSA нет. rustls-post-quantum 0.2.4 для этой задачи не нужен (ML-KEM уже в rustls).
- rcgen 0.14.12: PKCS_ML_DSA_65 (sign_algo.rs:244).

## Другие стеки
- OpenSSL 3.5: ML-KEM, ML-DSA, RPK в C; в crate openssl API для RPK не найдено. boring 4.23: гибрид и rpk, ML-DSA нет (upstream BoringSSL не проверялся).

## Транспорт
| | версия/дата | лицензия | TLS | ML-KEM / ML-DSA / RPK |
|---|---|---|---|---|
| quinn (+quinn-proto 0.11.19 2026-09-30) | 0.11.12 2026-09-14 | MIT/Apache | rustls; default feature rustls-ring → нужен rustls-aws-lc-rs (Cargo.toml) | наследует rustls 0.23; не проверено сборкой |
| s2n-quic | 1.94.0 2026-12-23 | Apache-2.0 | на unix по умолчанию s2n-tls (s2n-quic-tls-default lib.rs); feature provider-tls-rustls, From<rustls::ClientConfig> (client.rs:55), rustls ^0.23.47 | через rustls — как выше; s2n-tls: не установлено |
| quiche | 0.30.2 2026-12-18 | BSD-2 | boring >=4.19,<6 | гибрид (boring); ML-DSA нет в boring 4.23 |
- Потоки: TCP — одна очередь, потеря задерживает всё. QUIC — независимые потоки (RFC 9000 §2). Приоритеты: quinn SendStream::set_priority (send_stream.rs:220), quiche stream_priority (lib.rs:6350); в s2n-quic не найдено.
- Пределы quinn: max_concurrent_bidi_streams, stream_receive_window, receive_window, send_window (config/transport.rs:68-142); max_incoming 65536, incoming_buffer_size 10 МиБ, total 100 МиБ (config/mod.rs:251-253) — для узла с малым числом соседей уменьшить. Anti-amplification 3x: connection/paths.rs:159-160; MIN_INITIAL_SIZE 1200 (lib.rs:330). RFC 9000 §8.1.
- Атаки 2025–2026: quinn-proto RUSTSEC-2026-0037, 0185, 0338-0343, 0523, 0524 (все исправлены к 0.11.19); s2n-quic GHSA 2026-06/09/12 (RUSTSEC-2026-0676, >=1.93.0); quiche CVE-2025-4820/4821/7054, CVE-2026-11941/12523/12707/12708.
- Посредник: rustls не привязан к сокету (read_tls/write_tls, conn.rs:792, :54-64), TLS можно вести внутри любого байтового потока пересылки. QUIC требует пересылки датаграмм (свой ретранслятор UDP или MASQUE CONNECT-UDP, RFC 9298); поверх потокового ретранслятора теряет смысл.
- Первый пакет: ClientHello с X25519MLKEM768 ~1340 байт > один Initial 1200 → 2 датаграммы. Ответ сервера (~6.6 КБ с RPK ML-DSA-65) > 3×2400=7200? нет: ~6.6 КБ < 7200 — запас мал; при одной датаграмме бюджет 3600 и нужен лишний RTT; с X.509 ML-DSA (~10 КБ) превышает 7200 → лишний RTT. Расчёт, не измерение.

## Среда
tokio 1.55.0 (2026-12-20), MIT, LTS 1.51.x до 2027-03, 1.53.x до 2027-09 (README.md:228-229); owners carllerche, Darksonn, core team; с 2016. RUSTSEC-2025-0023, 2026-0384, 2026-0386 (исправлены в 1.55.0 по диапазонам). tokio-rustls 0.26.6. Потоки std: без зависимости, rustls Stream синхронный; дуплекс на одном Connection требует своей синхронизации; quinn требует async runtime (tokio/smol).

## Размеры (расчёт по форматам RFC 9846/7250/10024, FIPS 203/204; не измерено)
Константы: ML-DSA-65 pk 1952, подпись 3309; ML-KEM-768 ek 1184, ct 1088; X25519 32; SPKI ML-DSA-65 = 1974.
Минимальный набор расширений, без SNI и прочих, session_id 32, SHA-256 suite:
| сообщение | байт |
|---|---|
| ClientHello (key_share ext 1226) | 1340 |
| ServerHello (key_share ext 1128) | 1210 |
| EncryptedExtensions (оба *_certificate_type) | 16 |
| CertificateRequest | 15 |
| Certificate сервера (RPK) | 1987 |
| CertificateVerify | 3317 |
| Finished | 36 |
| Certificate клиента | 1987 |
| CertificateVerify | 3317 |
| Finished | 36 |
Сумма сообщений 13261; + заголовки записей (2×5 открытых, 8 зашифрованных×22) + 2×CCS 6 ≈ 13,45 КБ. Клиент→сервер ≈6,75 КБ, сервер→клиент ≈6,7 КБ. Чистый MLKEM768: −64. Suite AES-256-GCM-SHA384 (rustls может выбрать): +32. Реальный rustls добавит SNI и расширения (порядка сотни байт). Самоподписанный X.509 ML-DSA-65: сертификат ~5,4–5,5 КБ вместо SPKI → +~3,5 КБ на сторону, всего ~20,5 КБ.
