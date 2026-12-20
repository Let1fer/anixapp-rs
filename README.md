# AnixApp-RS

Кроссплатформенный клиент Anixart на **Tauri 2**: ядро на Rust, интерфейс на
[Leptos](https://leptos.dev) (Rust → WebAssembly), оформление — Material 3 Expressive.
Порт [AnixApp](https://github.com/Maks1mio/anixapp) с Electron. Неофициальный клиент:
с авторами Anixart не связан.

**Цели:** macOS (первый приоритет), Windows, Android.
iOS не поддерживается, Linux — best-effort. Почему — в [docs/DECISIONS.md](docs/DECISIONS.md).

## Что уже работает

- Каталог с вкладками: последние, онгоинги, популярное, анонсы, завершённые, фильмы
- Поиск по названию и случайный релиз
- Страница релиза: описание, оценка, кадры, выбор озвучки и источника, список серий
- **Плеер**: Kodik и AniLibria, выбор качества, пропуск опенинга и эндинга,
  автопереход к следующей серии, восстановление после обрыва потока,
  горячие клавиши, полный экран
- Возобновление просмотра с той секунды, где остановились, и экран «Продолжить»
- Списки профиля: смотрю, в планах, просмотрено, отложено, брошено
- Вход по логину и паролю или по QR-коду с телефона, где выполнен вход в Anixart;
  токен — в отдельном файле с правами `0600`, не в общем JSON и не в логах
- Четыре темы: авто, тёмная, светлая, AMOLED
- Ссылки `anixart://release?id=…` открывают релиз
- Значок в трее и сворачивание окна вместо закрытия
- **Загрузка серий** в MP4 без внешних программ: очередь с паузой и продолжением
  прерванного, сборка транспортного потока своими силами, библиотека
  скачанного с воспроизведением с диска

Сборка на macOS: `AnixApp.app` — 8.8 МБ, `.dmg` — 4.4 МБ.

## Запуск

```sh
cargo install trunk tauri-cli
rustup target add wasm32-unknown-unknown
cargo tauri dev
```

Нужны Rust 1.92+, `trunk`, `tauri-cli` 2; Node 22+ и pnpm 10+ — только для
самопроверки (`harness/`) и проверок CSS (`scripts/`).
Подробности и подводные камни — в [CLAUDE.md](CLAUDE.md).

## Устройство

```
crates/anix-api      REST-клиент Anixart API
crates/anix-resolve  резолверы прямых ссылок на видеохосты
crates/anix-proxy    локальный HTTP-прокси с подменой заголовков
crates/anix-config   настройки, аккаунты, токены, прогресс просмотра
src-tauri/           приложение Tauri: состояние и команды моста
ui/                  фронт на Leptos (CSR), своё рабочее пространство
harness/             самопроверка на TypeScript в настоящем окне
```

Ядро платформенно-нейтрально; всё платформенное живёт в `src-tauri`.
Фронт говорит с ядром только через `ui/src/bridge.rs` — это публичный контракт ядра
(ADR-002), а не деталь интерфейса.

## Документация

| | |
|---|---|
| [docs/PLAN.md](docs/PLAN.md) | фазы работ и критерии готовности |
| [docs/DECISIONS.md](docs/DECISIONS.md) | принятые решения и их обоснование |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | устройство ядра и шов между UI и Rust |
| [docs/API.md](docs/API.md) | что установлено реверсом Anixart API |
| [DESIGN.md](DESIGN.md) | дизайн-система: токены, компоненты, раскладка |

## Благодарности

- [AnixApp](https://github.com/Maks1mio/anixapp) — Maks1mio, фронт и вся десктопная логика
- [AnixApi](https://github.com/Maks1mio/anixapi) — Maks1mio, документация API
- [AnixartJS](https://github.com/theDesConnet/AnixartJS) — Roman U. (DesConnet), исходный реверс API

Проект создан в ознакомительных и исследовательских целях.

## Лицензия

[MIT](LICENSE). Код [AnixApi](https://github.com/Maks1mio/anixapi) (GPL-2.0) не
копировался: `crates/anix-api` написан заново по документации и разбору APK.
