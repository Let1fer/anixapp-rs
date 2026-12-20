# ТЗ: привести код в соответствие с DESIGN.md

Документ для Claude Code. `DESIGN.md` в корне уже обновлён и он — источник
истины: значения, правила, компоненты. Здесь — что именно поменять в коде,
в каком порядке и как проверить. Дизайн-система «AnixApp-RS» в Claude —
наглядная копия того же с превью компонентов; если она расходится с
`DESIGN.md`, прав `DESIGN.md`.

## Как работать

- Прочитай `CLAUDE.md`, `DESIGN.md` целиком и `docs/DECISIONS.md` перед
  первым коммитом. Решения из `DECISIONS.md` не пересматривай: если пункт
  ниже им противоречит — остановись и спроси.
- **Этапы — в указанном порядке, один этап — один или несколько
  коммитов,** сообщения в принятом стиле (`fix(ui): …`, `feat(ui): …`,
  `refactor(ui): …`, `test(harness): …`), по-русски. Коммить только после
  зелёных проверок этапа.
- Правки `app.css` — в своей зоне (`/* ── зона … ── */`); новое — новой
  зоной `/* ── зона DS: дизайн-система, <этап> ── */` в конце файла, если
  правило не принадлежит существующей зоне. Перед новым именем класса —
  `grep` по `ui/styles/app.css` (правило про голые имена в `CLAUDE.md`).
- `ui/src/bridge.rs` — единственное место, знающее про `invoke`; логики,
  которой нет в ядре, во фронт не добавлять.
- Комментарии и документация — по-русски, идентификаторы — по-английски.
  Новые правила записываются **в комментарии рядом с кодом со ссылкой на
  раздел `DESIGN.md`**, как это уже принято.
- Не трогать `anixart_v10-0.apk`, `anixapi/`, `anixapp/` (ADR-007).

### Проверки после каждого этапа

```sh
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd ui && trunk build --release && cd ..
pnpm dlx @google/design.md lint DESIGN.md      # 0 ошибок; 7 WCAG-предупреждений ожидаемы (см. шапку DESIGN.md)
impeccable detect ui/styles/app.css            # статическая проверка CSS (.claude/skills/README.md)
scripts/smoke.sh                               # самопроверка: 0 FAIL
```

Самопроверку прогоняй на маке на трёх ширинах, которые она обходит сама
(380, 436, 1100+), в тёмной и светлой темах. Если этап меняет то, что меряет
существующая проверка, — сначала обнови проверку (этап 10 описывает новые),
потом код, и убедись, что проверка падала бы на старом коде.

---

## Этап 0. Ошибки, не зависящие от решений

Сделать первым, отдельным коммитом.

1. **`app.css`, строки ~384–404: незакрытый комментарий.** Блок
   «Интерактивные элементы с наведением обязаны иметь и видимый фокус…»
   не закрыт до `/* ── каркас ── */`, и 13 правил `:focus-visible`
   (`.btn--primary/secondary/ghost/danger`, `.nav-item`, `.search-box`,
   `.tab`, `.menu-item`, `.chip--button`, `.action-sheet-item`,
   `.collection-unfold`, `.back-btn`, `.back-float`) не действуют. Закрыть
   комментарий после его текста. Кольцо в правилах — `var(--focus-ring)`.
   **Приёмка:** у каждого из 13 селекторов при фокусе с клавиатуры
   `getComputedStyle(el).outlineStyle === 'solid'`.
2. **`body`:** над `overflow: hidden` стоит комментарий «Не
   `overflow: hidden`». Выяснить по `git log -S` намерение; оставить одно —
   правило или комментарий — и записать почему.
3. **Плеер в светлой теме.** `.player` переопределяет часть токенов
   собственной копией, а `--accent-surface(-hover)` и остальные роли берёт
   из светлой темы: выбранный пункт меню плеера — `#ff9592` на `#feebec`.
   Объявить тёмный набор ролей **одним блоком на два селектора** —
   `:root, .player { …все тёмные роли… }` — перед
   `:root[data-theme="light"]`. Раз `.player` сам объявляет каждую роль,
   светлые значения с `:root` до него не доходят: наследуется только то,
   что не объявлено. Частичную копию ролей в `.player` и его свою серую
   шкалу (`#2a2a2a` / `#333` / `#3a3a3a`) удалить; `--player-scrim` и
   `--player-target` остаются.
   **Приёмка:** в светлой теме внутри `.player` все `--*` роли совпадают
   с тёмной темой (проверка `checkPlayerTheme`, этап 10).
4. **`Failure::human` для `decode`** (`ui/src/bridge.rs`) показывает
   человеку сырой текст («Downloads: Error: missing field `status`»).
   Для `kind == "decode"` — общая фраза «Что-то пошло не так — попробуйте
   ещё раз», исходный текст — в `bridge::log("error", …)`.

## Этап 1. Цвет

`ui/styles/app.css`, `:root`, `:root[data-theme="light"]`,
`:root[data-theme="amoled"]`. Значения — ровно из `DESIGN.md` (YAML и
таблица светлой темы).

| Роль | Тёмная: было → стало | Светлая: было → стало |
|---|---|---|
| `--text-secondary` | `#b4b4b4` → `#c8c8c8` | `#646464` → `#5a5a5a` |
| `--text-muted` | `#7b7b7b` → `#9e9e9e` | без изменений `#838383` |
| `--border` | `#6e6e6e` → `#808080` | без изменений `#8d8d8d` |
| `--separator` | `#3a3a3a` → `#5a5a5a` | `#d9d9d9` → `#c8c8c8` |
| `--accent-on-solid` | `#111111` → `#ffffff` | → `#ffffff` |
| `--accent-text` | `#ff9592` → `#ffaaa7` | без изменений `#ce2c31` |
| `--focus-ring` | `#e5484d` → `var(--accent-text)` | → `var(--accent-text)` |
| `--success-text` | `#71d083` → `#84dc94` | `#257436` → `#1f6630` |
| `--warning-text` | без изменений | `#985700` → `#7d4800` |

Новые роли (в обеих темах, если в таблице `DESIGN.md` нет светлого
значения — то же, что в тёмной):

- `--accent-text-strong`: `#ffd1d9` / `#641723` (это прежний
  `--danger-text-strong`);
- `--danger-text: var(--accent-text)`, `--danger-text-strong:
  var(--accent-text-strong)`, `--danger-border: var(--accent-border)` —
  ссылками, не копиями значений;
- `--overlay-edge`: `rgba(255 255 255 / 10%)` / `rgba(0 0 0 / 8%)`;
- `--selection: var(--accent-surface-active)` и правило
  `::selection { background: var(--selection); color: var(--text); }`;
- `--video-track: rgb(255 255 255 / 24%)`, `--video-buffer:
  rgb(255 255 255 / 40%)`;
- `--list-watching-on: #111111`, `--list-planned-on: #ffffff`,
  `--list-completed-on: #ffffff`, `--list-on-hold-on: #111111`,
  `--list-dropped-on: #ffffff`.

Удалить: `--list-fill`, `--list-on-fill`, `--z-overlay` (этап 4).

**Применение новых ролей:**

- Бейдж (`.badge`), микро-бейдж «Вы здесь» и любой красный текст мельче
  13 px — `color: var(--accent-text-strong)` вместо `--accent-text`.
- Полоса списка `.card-status--*`: `background: var(--list-*)`
  (непрозрачно, без `color-mix`), `color: var(--list-*-on)`;
  `letter-spacing` убрать; скругление — от постера (`overflow: hidden`),
  своё `border-radius` убрать.
- Литералы плеера `rgb(255 255 255 / 22…40%)`, `rgb(0 0 0 / 70–80%)` на
  шкале, подложках и кнопках — свести к `--video-track`, `--video-buffer`,
  `--image-veil`, `--image-scrim`, `--overlay-edge`. Фолбэк
  `var(--on-image, rgb(255 255 255 / 92%))` — убрать фолбэк (токен есть
  всегда), значение — 90 %.
- `--scrim` светлой темы `rgb(0 0 0 / 50%)` уже есть — оставить.

**Приёмка:** в `app.css` вне блоков объявления ролей нет hex и `rgb()`
цветов, кроме `#000` в `mask-image` и чёрного фона видео `.player video`;
`checkTextContrast` (переведённая на APCA, этап 10) — 0 FAIL в обеих темах; линтер
`DESIGN.md` — 0 ошибок.

## Этап 2. Типографика

- `--text-xs`: `0.6875rem` → `0.75rem` (12 px) везде; телефонное и
  `pointer: coarse`-переопределение `--text-xs` удалить как лишнее.
- `.collection-name` (обложка коллекции): `font-weight: 700` → 600,
  ступень `section` (`--text-lg`), трекинг `-0.01em` убрать.
- `.microbadge`: `font-weight: 600` → 500; `line-height: 16px` →
  `var(--text-xs-lh)` при `height: 16px`.
- `.card-status`: `font-weight: 600` остаётся (`label`), кегль
  `--text-sm`.
- Кнопка под пальцем: подпись `label-phone` — 14/600 (сейчас у
  `.btn` при `pointer: coarse` проверить вес: 600).
- `field-label` как отдельная ступень упразднён: подпись поля — `meta`
  (`--text-sm`, 400) цветом `--text-secondary`.
- Поле ввода `.input` и поле комментария: кегль `--text-base` (14), не
  `--text-sm`.

**Приёмка:** нет `font-size` мельче 12 px в вычисленных стилях видимого
текста (`checkMinFontSize`, этап 10); `font-weight: 700` только у `.release-title`
и `.collection-title`.

## Этап 3. Линии, кромки, подложки

- Всплывающее — `border: 1px solid var(--overlay-edge)` вместо
  `--separator`: меню (`[popover]` меню), диалог, шторка действий, тост,
  тултип, окна плеера, панель фильтра, «Пропустить заставку».
- Разделители содержимого — `--separator` (строки групп, таблица, линия под
  шапкой, трек прогресса) — уже так, проверить.
- Линия под шапкой — только когда под шапкой прокрутилось содержимое
  (`scrollTop > 0` экрана → атрибут на шапке, линия по атрибуту).
- **Подложка на шаг выше контейнера:**
  - secondary-кнопка внутри `surface-card` (пустое состояние, плитка,
    плашка) — `background: var(--surface-card-inner)`;
  - чип внутри поднятой поверхности (панель фильтра, шторка, меню) —
    `background: var(--hover)`, наведение — `--active`.
- Плашка ошибки (`.state--error`, `.error-state` — найти по классам):
  убрать `border-left`, добавить значок `warning` 24 и заголовок
  `--accent-text-strong`, текст `--text`; кнопка «Повторить» — primary.
- Поле ввода — радиус `--radius-md` везде: `.input`, поле статуса и соцсетей
  в настройках, поле комментария (сейчас пилюли).
- Новый токен `--radius-xl: 20px` — только верхние углы шторки действий и
  шторки фильтра на телефоне.

**Приёмка:** у всплывающих `border-color` вычисляется в `--overlay-edge`;
у пустого состояния secondary-кнопка отличается от подложки в светлой теме
(ΔL в OKLab ≥ 2).

## Этап 4. Слои, размеры, брейкпоинты

- `--z-modal` переименовать в `--z-toast` (значение 30), все использования
  — тоже; `--z-overlay` удалить. Обновить `checkZIndexTokens`.
- `--icon-sm`: оставить 16 (в Radix-эпоху обсуждалось 15 — не делать).
- Брейкпоинты 520, 1200, 1280 из CSS описаны в `DESIGN.md` → «Layout»;
  новых не заводить. В CSS рядом с каждым `@media` с этими числами —
  комментарий со ссылкой на `DESIGN.md`.

## Этап 5. Иконки: Radix → Phosphor

**Источник.** `@phosphor-icons/core@2.1.1` (MIT). CSP запрещает внешние
ресурсы, поэтому пути вшиваются в код, как сейчас в `icon.rs`.

1. **Генератор.** `scripts/gen-icons.mjs` (Node, без сети в рантайме):
   читает SVG из `node_modules/@phosphor-icons/core/assets/{regular,light,fill}/`
   (пакет — `devDependency` в `harness/package.json` или отдельный
   `scripts/package.json`; версия закреплена точно) для списка имён в
   `scripts/icons.txt` и пишет `ui/src/icon_paths.rs`:
   `pub fn path(name: &str, weight: Weight) -> &'static str` с
   `match` по имени и начертанию. Сгенерированный файл коммитится и
   начинается строкой «сгенерировано scripts/gen-icons.mjs — не править
   руками». Лицензия — `ui/public/vendor/phosphor.LICENSE` (рядом с
   `hls-1.7.4.LICENSE`).
2. **Компонент `Icon`** (`ui/src/icon.rs`): `viewBox="0 0 256 256"`;
   пропы `name`, `size: IconSize` (`Xs=12`, `Sm=16`, `Md=20`, `Lg=24`;
   числовой `size` убрать — это и есть «размер только токеном»),
   `filled: bool` (по умолчанию `false`). Начертание: `filled` → Fill;
   иначе `Xs`/`Sm` → Regular, `Md`/`Lg` → Light. `data-icon` оставить
   (на нём стоят проверки), добавить `data-weight`.
3. **Замена имён** во всём `ui/src` по таблице приложения Б. Пары
   `*-filled` (`star-filled`, `bookmark-filled`, `heart-filled`,
   `dot-filled`) → то же имя с `filled=true`. Числовые размеры → токены:
   11–13 → `Xs`, 14–17 → `Sm`, 18–21 → `Md`, 22–24 → `Lg`.
4. **Где Fill обязателен:** текущий пункт нижней и боковой панелей;
   избранное; своя оценка (заполненные звёзды); свой голос в комментарии;
   «пауза/воспроизведение» в плеере; «▶» текущей серии и «Продолжить».
   Больше нигде.

**Приёмка:** в `ui/src` не осталось Radix-путей и имён из левой колонки
таблицы Б; все `svg[data-icon]` имеют `width ∈ {12,16,20,24}` и
`viewBox="0 0 256 256"`; `checkNavIcons` (обновлённая) — OK; визуально:
десятки значков не «мылятся» на 16 px (снимок `checkShotsMobile`).

## Этап 6. Нижняя и боковая панели

**Нижняя панель** (`ui/src/shell.rs`, зоны `.tabbar*` в `app.css`):

- Убрать пилюлю-индикатор: `.tabbar-glyph::before` и подложку `--active`
  у текущего пункта; `.tabbar-glyph` остаётся контейнером значка 24.
- Фон панели — `--bg`; верхний край —
  `box-shadow: inset 0 1px 0 var(--overlay-edge)` вместо `border-top`.
- Неактивный пункт — значок Light, цвет `--text-secondary`; текущий
  (`aria-current="page"`) — тот же значок `filled=true`, цвет `--text`.
  Подпись `caption`, вес 500 у всех.
- Нажатие — `.tabbar-item:active svg { transform: scale(0.9) }` за
  `--dur-fast`; без заливки ячейки.
- Повторное нажатие на текущий пункт — прокрутка показанного экрана к
  началу (`scrollTo({ top: 0, behavior })`, `behavior: 'auto'` при
  `prefers-reduced-motion`).

**Боковая панель:** текущий пункт — `background: var(--active)` (сейчас
`--hover`), значок `filled=true`; счётчик очереди загрузок — `caption`
`--text-secondary` справа, пока не ноль.

**Приёмка:** `checkTabbarCurrent` — OK; новая проверка: у текущего пункта
`svg[data-weight="fill"]`, у остальных — `light`; у `.tabbar-glyph` нет
фона в вычисленных стилях.

## Этап 7. Компоненты и экранные правила

Каждый пункт — с правилом из `DESIGN.md` → «Components». Найденное при
прогоне интерфейса (приложение Г) отмечено «прогон».

1. **Карточка релиза** (`components::ReleaseCard`, зона A) — прогон:
   строка метаданных не влезает, число серий режется до «1…», на телефоне
   цифра заезжает в соседнюю карточку; на строке микро-бейдж категории и
   две одинаковые звезды.
   - Убрать `<Micro label=cat …>` из `.card-meta`.
   - Строка: `card-episodes` · `grade` (число + звезда 12 Fill); `.card-dot`
     — «·», `text-muted`, `aria-hidden`.
   - `.card-meta { white-space: nowrap; overflow: hidden }`; при нехватке
     места второй факт скрывается целиком (не многоточие посреди числа):
     например, контейнерный запрос по ширине карточки или
     `flex-wrap: wrap` с `height` одной строки и `overflow: hidden`.
   - Избранное — `.card-fav` из строки метаданных переезжает на постер:
     кружок 24 `--image-veil`, значок `heart` 12 Fill `--on-image`, правый
     верхний угол, отступ `--space-2`; `<span class="sr-only">В избранном</span>`
     сохраняется.
   - Прогресс недосмотренного при полосе списка — по верхней кромке полосы.
   - Обновить `checkCardMeta`: нет `.microbadge` в `.card-meta`;
     `scrollWidth <= clientWidth` у каждой `.card-meta`; звезда только у
     `.grade`, у избранного — `svg[data-icon="heart"]`.
2. **Ряд управления «Списков» и каталога** (`lists.rs`, `catalog.rs`) —
   прогон: на 390 px «Случайный» уезжает на вторую строку.
   - Направление сортировки — внутри кнопки сортировки: значок
     `sort-ascending`/`sort-descending` слева от подписи, `aria-label`
     «Сортировка: по добавлению, по убыванию»; отдельная кнопка-стрелка
     уходит.
   - На телефоне «Случайный» — кнопка-значок `shuffle` 24 с `aria-label`.
   - Ряд — `flex-wrap: nowrap; overflow-x: auto` со скрытой полосой и
     затуханием края маской `--space-5` только со стороны прокрутки.
   - Активный фильтр — счётчик условий внутри кнопки «Фильтр»
     (`counter`: `--accent-surface` + `--accent-text-strong`, `caption`).
   - Обновить `checkCatalogToolbar`/`checkListsControls`: высота ряда
     равна высоте одной кнопки на 360 и 390.
3. **Загрузки** (`downloads.rs`) — прогон: ошибка показывается вместе с
   «Очередь пуста». Ошибка заменяет пустое состояние: при `failure` не
   рендерить `EmptyState`. То же правило — проверить в каждом экране с
   `ErrorState` (`grep -n "ErrorState\|EmptyState" ui/src`).
4. **Связанные релизы** (`release_blocks::Related`) — прогон: бейдж «Вы
   здесь» почти не виден, у каждой строки три строки описания. Бейдж —
   `microbadge-here` (`--accent-surface` + `--accent-text-strong`);
   описание из строки убрать; текущая строка — `--surface-card-inner`,
   точка линии — `--accent-solid`.
5. **Комментарии** (`release_blocks.rs` ~830, `comments.rs`) — прогон:
   «Изменить» и «Удалить» в ряду с «Ответить». Оставить на виду голос,
   «Ответить», «N ответов»; «Изменить» и «Удалить» — в `MenuButton` «⋯»
   (значок `dots-three`, `aria-label="Ещё"`). Подтверждение удаления на
   месте (`comment-confirm`) остаётся. Голос — `arrow-fat-up/down` 16, свой
   — `filled=true` и `--success-text` / `--danger-text`.
6. **Коллекции на странице релиза** (`release_blocks::ReleaseCollections`,
   ~1129) — прогон: две пилюли столбиком («Показать в коллекциях 120»,
   «Добавить к себе в коллекцию»). Одна строка секции: заголовок «В
   коллекциях» со счётчиком и действие «Добавить» (secondary, меню выбора
   своей коллекции).
7. **Серии** (строки серий релиза) — прогон, десктоп: значок «Скачать» на
   каждой строке в покое. Показывать по `:hover` и `:focus-within` строки
   (`opacity` за `--dur-fast`, под `@media (hover: hover)`); на телефоне —
   пункт в «⋯» строки. Текущая серия — `--surface-card-inner`, «▶» Fill,
   «осталось N мин» `caption`, полоса 2 px `--accent-solid` по нижнему
   краю; черты слева нет.
8. **Настройки** (`account.rs`, `settings.rs`) — прогон: у каждого поля
   своя «Сохранить». Статус и ссылки на соцсети — сохранение по `blur`
   (и `Enter`) с тостом «Сохранено» и откатом поля при ошибке; их кнопки
   «Сохранить статус» / «Сохранить ссылки» убрать. Смена ника и пароля —
   как сейчас, своими кнопками в своих группах. Флажки настроек —
   переключатель `role="switch"` (этап 8).
9. **Баннер «Интересное»** (`overview.rs`) — прогон: пояснение стоит
   строкой под карточкой. Заголовок (`section`, Manrope) и пояснение
   (`meta`) — внутри кадра на градиенте `--image-scrim`, цвет `--on-image`;
   радиус `--radius-lg`.
10. **Шапка.** Подсказка клавиши «⌘K»/«Ctrl K» в пилюле — на
    `--surface-card-inner`. Идущая загрузка на телефоне — точка 8 px
    `--accent-solid` на значке «Загрузки», не число.
11. **Шторка действий** (`action_sheet.rs`, зона H): радиус `--radius-xl`
    сверху, ручка 36×4 `--separator`, строка 44 со значком 24 Light
    `--text-secondary`, текущее значение справа `meta`; вход снизу за
    `--dur-size`.
12. **Панель фильтра** (`filters.rs`): от 1200 — колонка 340
    `--surface-raised`, кромка `--overlay-edge`, `--radius-lg`, применяется
    сразу; ниже — шторка с подвалом «Сбросить» (ghost) / «Показать»
    (primary). Чипы в панели — по правилу «подложка на шаг выше».
13. **Плашка «нет связи»** (`ConnectionBar`): `--surface-card-inner`,
    значок `wifi-slash` 20 `--warning-text`, текст «Нет связи с сервером —
    показываем сохранённое», «Повторить» secondary; экран под ней — кэш,
    не ошибка.
14. **Подсказка** (`components::Hint`): `--surface-card`, значок `info` 20
    `--text-muted`, текст `meta` `--text-secondary`, «✕» кнопкой-значком.
15. **Своя оценка** (звёзды на релизе): цель 44, пустая — Light
    `--text-muted`, заполненная — Fill `--warning-text`, рядом «Ваша
    оценка · N».

**Приёмка этапа:** обновлённые проверки зелёные; снимки `checkShotsMobile`
и десктопные снимки сверены с превью дизайн-системы по каждому пункту.

## Этап 8. Новые формы контролов

- **Переключатель** вместо голого `checkbox` (`settings.rs:721`, `:814`):
  `<input type="checkbox" role="switch">` внутри `<label>` строки группы;
  `appearance: none`, дорожка 36×20 (`pointer: coarse` — 44×24),
  выключено `--text-muted`, включено `--accent-solid`, бегунок 16
  `--accent-on-solid` с `--shadow-1`, сдвиг за `--dur-fast`.
- **Пароль:** кнопка-значок `eye`/`eye-slash` внутри поля
  (`components::PasswordField`) — проверить, что значок 16 и цель 28/44.

## Этап 9. Движение

- Нажатие: `.btn:active { transform: scale(0.97) }`, постер и обложка —
  уже `scale(0.97)`; значок нижней панели — `scale(0.9)` (этап 6). Всё за
  `--dur-fast`.
- Индикатор `TabStrip` (подчёркивание) и бегунок `Segmented` переезжают к
  выбранному: отдельный элемент-индикатор с `transform: translateX()` и
  `width` по выбранной вкладке, переход за `--dur-in` по `--ease`.
- Скелетон: `@media (prefers-reduced-motion: no-preference)` —
  `animation: pulse var(--dur-pulse) var(--ease) infinite alternate`
  (непрозрачность 1 → 0.55). Новый токен `--dur-pulse: 1400ms`.
- Тост: вход снизу на 8 px с прозрачностью за `--dur-in`; ухода нет.
- «Подробнее» (`CollapsibleText`): 4 строки, последняя затухает маской;
  раскрытие высотой за `--dur-size`.
- **Приёмка:** `checkScreenMotion` и общее правило
  `prefers-reduced-motion` — OK; новых анимаций экрана в экран нет.

## Этап 10. Самопроверка (`harness/src/diagnose.ts`)

1. **`checkTextContrast` → APCA.** Заменить `luminance`/`contrast` на APCA
   (приложение В). Порог по вычисленному стилю: `size < 13` → 70;
   `size ≥ 24` или (`size ≥ 18` и вес ≥ 600) → 45; `14 ≤ size ≤ 16` и вес
   ≤ 400 внутри `p`, `.description`, `.comment-body` → 75; иначе 60.
   Исключение `.card-status` снять — полоса теперь проходит. Текст на
   обложке по-прежнему не меряется. В отчёте — Lc, а не «4.5:1».
2. **`checkNonTextContrast`** (новая): значки `svg[data-icon]` — Lc ≥ 45
   к фону (по `color`); граница `.input` — ≥ 30; `--separator` к `--bg`,
   `--surface`, `--surface-raised` — ≥ 15; кольцо фокуса — ≥ 45 к фону под
   ним.
3. **`checkMinFontSize`** (новая): нет видимого текста мельче 12 px.
4. **`checkIconTokens`** (новая): каждый `svg[data-icon]` — `width ∈
   {12,16,20,24}`, `viewBox="0 0 256 256"`, `data-weight` соответствует
   правилу (≤ 16 → regular|fill, ≥ 20 → light|fill).
5. **`checkNoLiteralColors`** (новая, по CSSOM): в правилах вне
   `:root`/`[data-theme]`/блока ролей `.player` нет литералов цвета в
   `color`, `background*`, `border*`, `box-shadow`, `fill`, `stroke`
   (исключения: `#000` в `mask-image`, фон `<video>`).
6. **`checkPlayerTheme`** (новая): в светлой теме значения всех ролей внутри
   `.player` равны значениям тёмной темы.
7. **`checkOverlayEdges`** (новая): у меню, диалога, шторки, тоста, тултипа,
   окон плеера, панели фильтра `border-color` = `--overlay-edge`.
8. **`checkErrorNotEmpty`** (новая): при поднятой ошибке на экране нет
   `EmptyState`; текст ошибки не содержит `Error:`, `missing field`,
   обратных кавычек.
9. Обновить: `checkCardMeta`, `checkNavIcons`, `checkTabbarCurrent`,
   `checkZIndexTokens`, `checkCatalogToolbar`, `checkListsControls`,
   `checkLabelCase` (поле-подпись теперь `meta`), `checkPhoneTypeScale`
   (`xs` = 12 на всех ширинах).

**Приёмка:** `scripts/smoke.sh` — 0 FAIL в обеих темах на 380, 436 и 1100+;
новые проверки падают, если временно откатить соответствующую правку
(проверено и записано в сообщении коммита).

## Этап 11. Документация

- `docs/UX-REVIEW-2026-10-28.md` не править (это снимок), но в
  `docs/UX.md` и `docs/PLAN.md` заменить упоминания WCAG-порогов и Radix
  Icons ссылкой на `DESIGN.md`.
- В `CLAUDE.md` строку «Как всё выглядит — `DESIGN.md`…» дополнить:
  «контраст — APCA, значки — Phosphor; что ещё не сделано —
  `docs/DESIGN-MIGRATION.md`».
- По завершении всех этапов этот файл переносится в
  `docs/archive/` или удаляется отдельным коммитом.

---

## Приложение А. Светлая тема — итоговые значения

Таблица светлой темы — в `DESIGN.md` → «Colors» → «Темы». AMOLED —
`--bg: #000000`, `--surface: #0a0a0a`, остальное наследуется.

## Приложение Б. Значки: Radix → Phosphor

| Было (Radix, `icon.rs`) | Стало (Phosphor) |
|---|---|
| `arrow-down` | `arrow-down` |
| `arrow-left` | `arrow-left` |
| `arrow-up` | `arrow-up` |
| `bookmark` | `bookmark-simple` |
| `bookmark-filled` | `bookmark-simple` |
| `calendar` | `calendar-blank` |
| `chat-bubble` | `chat-circle` |
| `check` | `check` |
| `chevron-down` | `caret-down` |
| `chevron-left` | `caret-left` |
| `chevron-right` | `caret-right` |
| `clock` | `clock` |
| `copy` | `copy` |
| `cross-2` | `x` |
| `dashboard` | `squares-four` |
| `dot-filled` | `dot-outline` |
| `dots-horizontal` | `dots-three` |
| `download` | `download-simple` |
| `enter-full-screen` | `corners-out` |
| `exclamation-triangle` | `warning` |
| `exit-full-screen` | `corners-in` |
| `external-link` | `arrow-square-out` |
| `eye-closed` | `eye-slash` |
| `eye-open` | `eye` |
| `gear` | `gear-six` |
| `globe` | `globe-simple` |
| `group` | `users` |
| `heart` | `heart` |
| `heart-filled` | `heart` |
| `home` | `house` |
| `info-circled` | `info` |
| `layers` | `stack-simple` |
| `lightning-bolt` | `lightning` |
| `lock-closed` | `lock-simple` |
| `magnifying-glass` | `magnifying-glass` |
| `mixer-horizontal` | `sliders-horizontal` |
| `open-in-new-window` | `app-window` |
| `pause` | `pause` |
| `pencil-1` | `pencil-simple` |
| `person` | `user` |
| `picture-in-picture` | `picture-in-picture` |
| `play` | `play` |
| `plus` | `plus` |
| `reader` | `article` |
| `reload` | `arrow-clockwise` |
| `rows` | `rows` |
| `shuffle` | `shuffle` |
| `speaker-loud` | `speaker-high` |
| `speaker-off` | `speaker-slash` |
| `stack` | `stack` |
| `star` | `star` |
| `star-filled` | `star` |
| `sun` | `sun` |
| `track-next` | `skip-forward` |
| `track-previous` | `skip-back` |
| `trash` | `trash` |
| `video` | `film-strip` |

Добавить в `scripts/icons.txt` сверх таблицы: `sort-ascending`,
`sort-descending`, `share-network`, `arrow-fat-up`, `arrow-fat-down`,
`wifi-slash`, `heart` (избранное на карточке).

## Приложение В. APCA для самопроверки

Эталон — APCA-W3 0.1.9 (SA98G). Сверка: `#888` на `#fff` → 63.1,
`#fff` на `#888` → −68.5, `#000` на `#fff` → 106.0, `#fff` на `#000` →
−107.9.

```ts
/** APCA-W3 0.1.9: Lc текста на непрозрачном фоне. Знак — полярность. */
function apcaY([r, g, b]: Rgba): number {
  const c = (v: number) => (v / 255) ** 2.4;
  return 0.2126729 * c(r) + 0.7151522 * c(g) + 0.072175 * c(b);
}

export function apca(text: Rgba, back: Rgba): number {
  // Полупрозрачный текст смешивается с фоном в гамма-пространстве (`over`).
  const fg = text[3] < 1 ? over(text, back) : text;
  const clamp = (y: number) => (y > 0.022 ? y : y + (0.022 - y) ** 1.414);
  const yt = clamp(apcaY(fg));
  const yb = clamp(apcaY(back));
  if (Math.abs(yb - yt) < 0.0005) return 0;
  if (yb > yt) {
    const s = (yb ** 0.56 - yt ** 0.57) * 1.14;
    return s < 0.1 ? 0 : (s - 0.027) * 100;
  }
  const s = (yb ** 0.65 - yt ** 0.62) * 1.14;
  return s > -0.1 ? 0 : (s + 0.027) * 100;
}

/** Порог по вычисленному стилю — DESIGN.md, «Проверенный контраст». */
export function apcaFloor(el: Element, size: number, weight: number): number {
  if (size < 13) return 70;
  if (size >= 24 || (size >= 18 && weight >= 600)) return 45;
  if (size >= 14 && size <= 16 && weight <= 400 && el.closest('p, .description, .comment-body')) return 75;
  return 60;
}
```

Сравнивать `Math.abs(apca(color, back)) >= apcaFloor(...)`.

## Приложение Г. Найдено при прогоне интерфейса

Прогон собранного `ui/dist` в браузере с подменённым мостом (данные —
заглушки), телефон 390×844 и десктоп 1440×900, обе темы. Плеер не
открывался (нет видео) — его пункты сверены по коду и `docs/PLAYER.md`.

| # | Где | Что | Этап |
|---|---|---|---|
| 1 | карточка, все сетки и полки | метаданные не влезают, «1…», цифра в соседней карточке; категория и две звезды | 7.1 |
| 2 | «Списки», телефон | «Случайный» на второй строке ряда | 7.2 |
| 3 | релиз → «Связанные» | «Вы здесь» почти не виден; по три строки описания | 7.4 |
| 4 | «Загрузки» | сырой текст ошибки декодирования и «Очередь пуста» одновременно | 0.4, 7.3 |
| 5 | настройки | своя «Сохранить» у статуса и соцсетей; поля — пилюли | 3, 7.8 |
| 6 | комментарии | «Изменить»/«Удалить» в ряду с «Ответить» | 7.5 |
| 7 | релиз, телефон | две пилюли коллекций столбиком | 7.6 |
| 8 | релиз, десктоп | «Скачать» на каждой строке серий в покое | 7.7 |
| 9 | поле комментария, настройки | поле ввода — пилюля, в системе — `radius-md` | 3 |
| 10 | «Интересное» | пояснение баннера под карточкой | 7.9 |
| 11 | нижняя панель | громоздкая: пилюля-индикатор, толстые значки Radix | 5, 6 |

---

## Состояние на 2026-11-09

Этапы 0–11 выполнены, включая прогресс на карточке (7.1, снимок `shell::Watching` из `continue_watching`; проверка `checkCardProgress`) и приёмку этапа 10 откатами (перечень — в сообщении коммита `856a15f`) в ветке `feat/filters-episodes` (коммиты от
`f4cee8c` до текущего). Решения владельца по ходу работы: панель условий
и «Скачать» на телефоне — как в `DESIGN.md`, обе правки записаны в
`docs/DECISIONS.md` к ADR-018 («Правка 2026-11-09»).

Приёмка: полный прогон `scripts/smoke.sh` при разблокированном экране —
589 OK, 0 FAIL (2026-11-09, 7 мин 5 с). Ночные FAIL плеера были средой:
при заблокированном экране (`CGSSessionScreenIsLocked`) родное видео
WebKit не стартует, тот же набор на коде до этапа 7 падал так же.
`impeccable detect` — одно ложное замечание `border-accent-on-rounded` у
вкладки под пальцем (у неё `border-radius: 0`). Линтер `DESIGN.md` — 0
ошибок, 7 ожидаемых WCAG-предупреждений.

Миграция завершена; файл перенесён в `docs/archive/`.
