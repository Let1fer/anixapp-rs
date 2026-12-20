# Самопроверка

Проходит путь пользователя без человека и пишет вердикты в лог процесса.
Смотреть глазами на окно ненадёжно: оно перекрывается, а на спящем дисплее
снимок вовсе чёрный.

**Почему на TypeScript, а не на Rust.** Она работает через DOM и команды
моста, поэтому переживает смену фронта: сегодня проверяет Leptos ровно тем же
кодом, каким вчера проверяла Svelte. Вкомпилированная во фронт, она потеряла
бы это свойство. После того как фронт устоится, её перенос в Rust отдельным
крейтом — свой шаг, а не заодно (см. `docs/ARCHITECTURE.md`).

## Как запустить

```sh
cd src-tauri
cargo tauri dev --config '{"build":{"devUrl":"http://localhost:1420/?smoke=1"}}' > /tmp/smoke.log 2>&1
grep '\[ui\]' /tmp/smoke.log
```

Редирект обязателен: конвейер через `tail` буферизует вывод, и лог остаётся
пустым. Без `?smoke=1` файл загружается, но спит — обычный запуск приложения
не должен писать прогресс просмотра и ставить загрузки в очередь.

Обычно же — `scripts/smoke.sh`: он запускает прогон **тихо** (`&quiet=1` и
`ANIX_QUIET=1`). Окно прозрачно, без фокуса и звука, а самопроверка
отклоняет `requestFullscreen`, и плеер проверяется в «театре». Увидеть окно
и настоящий полный экран — `scripts/smoke.sh --show`.

## Как устроено

- `src/bridge.ts` — только те команды, которые нужны проверке; обращается к
  `window.__TAURI__` (включён `withGlobalTauri`), пакетов `@tauri-apps/api`
  здесь нет.
- `src/smoke.ts` — путь пользователя: каталог, поиск, релиз, размотка,
  воспроизведение, прогресс, очередь загрузок.
- `src/diagnose.ts` — вёрстка и навигация: обход ширин, переполнение,
  догрузка, возврат, вкладки, клавиши, полный экран.
- `src/player.ts` — плеер (`docs/PLAYER.md`): оба движка, восстановление
  после протухшей ссылки, отказ без шанса, прогресс, жизненный цикл; набор
  `--only=player`. Идёт на фикстуре видео (ниже), в `--live` — ещё и kodik.
- `src/player-panel.ts` — своя панель (этап 2): автоскрытие, клавиши,
  театр, два стека, пропуск, следующая серия, гонка, панели, качество,
  буферизация, «нет сети»; этап 4 — «Авто» и смена качества уровнем,
  автопропуск с «Отменой», покадрово, справка «?», масштаб, старт
  следующей серии (медиана пяти ≤ 1 с), Media Session вебвью.
- `src/player.ts`, `checkPlayerDownloaded` — офлайн (этап 4a): фикстура,
  скачанная настоящим загрузчиком, играет без API и CDN — со страницы
  релиза и из «Скачано».
- `src/player-android.ts` — Android (этап 3): полный экран, иммерсивный
  режим, двойное касание, свайп, «назад»; этап 4b — PiP своей кнопкой,
  минута игры в окне PiP и возврат (замер A5). Касания настоящие: проверка
  пишет в лог `adb: input …`, а `scripts/android-player.sh` выполняет это
  через `adb shell` (разрешены только `input`, `dumpsys window` и запуск
  своей активити).
- `src/manual.ts` — ручные стенды: `--manual=player` (замеры полного экрана
  контейнера и PiP) и `--manual=panel` (проход по своей панели для списка
  паритета, `docs/PLAYER-MANUAL.md`).

## Фикстура видео

На кассете видео тоже не ходит в сеть: прогон командой `player_fixture`
включает подмену размотки, и любая серия отдаёт 60 секунд HLS из
`harness/fixtures/hls/` — с подставного «CDN» на `127.0.0.1`, **через
обычный прокси** (подменяется источник, а не мост; правка ADR-016).
Команда есть только в отладочной сборке под `ANIX_SMOKE=1`.

Фикстура ломается по заказу — поля `player_fixture { order }`:

| Поле | Что делает |
|---|---|
| `on` | подмена размотки включена |
| `failSegment: [N, код, раз]` | отказ на сегменте `segNN.ts` |
| `manifestStatus`, `allStatus` | код ответа на манифест или на всё |
| `segmentDelayMs`, `prepareDelayMs` | задержка сегментов и размотки |
| `expire` | все выданные ссылки отвечают 410, свежая размотка работает — как протухшая подпись kodik (замер K2) |
| `download: {embedUrl, releaseId, sourceId, voiceoverId, position, title}` | «скачать» фикстуру как эту серию — загрузчиком `anix-download` во временный каталог, **мимо очереди пользователя**; ядро будет играть её с диска (этап 4a) |
| `forgetDownload` | забыть скачанную фикстуру и удалить файл |

Ответы фикстуры не кэшируются (`no-store`): 404 и 410 кэшируются
эвристически, и вебвью запомнил бы поломку после её отмены.

Собирается esbuild сразу в `ui/public/probe.js`, откуда Trunk кладёт его
в корень раздачи (`copy-file`). Промежуточной копии нет намеренно: ручной шаг
«не забыть скопировать» один раз уже стоил прогона по старому файлу
командой сборки фронта. Страница подключает её только при `?smoke=1` в
адресе (`ui/index.html`): при обычном запуске ~1 МБ скрипта не грузится.

## Зацепки в разметке

Проверка ищет в DOM то, что фронт обязан отдавать независимо от фреймворка:

| Зацепка | Зачем |
|---|---|
| `.screen[data-active="true"]` | активный экран: прокрутка и переполнение меряются по нему |
| `[data-anchor]` | карточки: счёт, якорь позиции при возврате |
| `.sidebar .nav-item[data-tab]` с `.nav-glyph` | рейка навигации десктопа: текущий раздел (`aria-current`) и пилюля под его значком |
| `.tabbar-item` с `.tabbar-glyph` и `.tabbar-label` | нижняя панель телефона |
| `.header .search-box`, `.header-downloads`, `.header-settings`, `.header [data-signin]`, `.header [data-back="bar"]`, `.header h1` | верхняя строка: пилюля поиска, значки телефона, «Войти», «назад» и заголовок |
| `.catalog[data-sort]` | код порядка выдачи: на экране он не написан, пока фильтр закрыт |
| `.catalog-tabrow` с `[data-filter="catalog"]` и `[role="tablist"]` | ряд вкладок каталога со значком фильтра в начале |
| `.filter-row[data-page="sort"]`, `[data-sort-measures]`, `[data-sort-directions]` | порядок выдачи в фильтре: строка и страница с полями и направлениями |
| `[data-keep-scroll]` | вложенные области прокрутки |
| кнопка с подписью «← Назад» | возврат |
| `.card-meta`, `.card-episodes`, `.grade` | ряд метаданных карточки: число серий и оценка |
| `.state` с `.state-title` и кнопкой | пустое состояние: объяснение и выход из тупика |
| `[data-sign-in-invite]` с `.state-title` | приглашение войти в личном разделе: «Войти» (`data-empty-action`) и «Создать аккаунт» |
| `[data-franchise]` | полка франшизы запроса над выдачей поиска |
| `[data-random="overview"]` | чип «Случайный» в «Обзоре» — бросок для «Ещё случайный» |
| `.section-action` | переход «Показать все» в шапке блока: кнопка-значок «›», слова — скрытым текстом внутри; `.section-action--text` — действие словами (раскрытие на месте) |
| `.hint-card[data-hint="…"]` и `.hint-close` | подсказка и её крестик |
| `.section-head` с `.section-title` | шапка блока: по заголовку ищется нужный переход |
| полка после шапки «Обсуждают»: `.rail-card` > `.card`, в `.card-meta` — `.card-discussed` | «Обсуждают» обычной полкой постеров; строка сведений — значок комментария и «N за день» |
| `.week-collection` и `.week-collection-name` | коллекции недели |
| `.comment-bubble`, `.comment-release`, `.comment-date`, `.comment-spoiler` | комментарии недели и плашка спойлера |
| `.overview-tiles` и `.overview-tile` | быстрые ссылки «Обзора» — чипы в одну прокручиваемую строку (имена остались от плиток 2×2) |
| `.release-content`, `.release-body > .release-episodes` | панели релиза на десктопе: основная и «Серии» (от 1360) |
| `.release-hero > .poster--large`, `.release-heading`, `.release-stats` с `.release-stat` | обложка релиза, название со сведениями (на телефоне — поверх обложки), строка показателей |
| `.release-action` с `.btn--primary` или `.release-unavailable .state-title` | главная кнопка релиза или причина, по которой смотреть нечего |
| `.release-panel` с тремя `.release-tile`; `[data-menu="release-list"]` с `.menu-item`; `.release-tile--favorite`; `.in-lists-favorites-count` | плитки действий: «В список» (меню статуса, на телефоне — шторка), «В избранное» словами (`.release-chip--on` — включена), отзывы с `.release-chip-count`; число избранного — строкой в «В списках у людей» |
| `.release-rows` с `.release-all-episodes` и `.release-voice` (`.release-voice-text`); `.release-last` | плашки «Серии» и «Озвучка» под действиями (телефон); подпись о последней вышедшей серии |
| `.release-series-button` (`.release-series-label`) | вход в серии рядом с главной кнопкой при одной панели от 720 |
| `.release-facts-toggle` (`aria-expanded`), `.release-facts` с `.release-fact` | стрелка раздела «Об аниме» и сведения, которые она раскрывает |
| `.shelf` | экран полки целиком за «Показать все» |
| `.release-episodes` (`--page` — страница серий), `.episodes-head--page`, `.episodes-settings .pick-row[data-pick]` с `.pick-kind` и `.btn-label` | список серий: страница (одна колонка) или панель; липкая верхняя панель страницы; плашки «Озвучка» и «Источник» |
| `.episode[data-anchor]` с `.episode-title` > `.episode-number`, `.episode-name`, `.episode-mark .episode-left`, `.episode-seen`; `.episode--current`, `.episode--resume`, `.episode--watched` | строка серии: номер, своё название, остаток («осталось N мин»), «просмотрена»; текущая, та, где остановились, досмотренная |
| `.episode-local[data-local="done\|running\|queued\|failed"]`, `.episode-download`, `.episode-more` | состояние загрузки серии, «Скачать» (под мышью — по наведению, под пальцем — в строке) и «⋯» |
| `.pick-options[data-pick-page]` с `.pick-option[role="radio"]`, `.pick-episodes` | страница выбора озвучки или источника; выбранная — `aria-checked="true"` |
| `.in-collections-head` с `.in-collections-title`, `.in-collections-toggle` и `[data-signin="release-collections"]` | плашка «В коллекциях» на релизе и «Добавить» без входа |
| `.comments-block` (на релизе), `.comments` (экран) с `.comments-head`, `.comments-compose`; `.comment` с `.comment-foot`, `.comment-vote-button`, `.comment-votes`, `.comment-more` (`.comment-thread` — «Показать N ответов»), `.comment-actions`, `.comment-sign-in` | комментарии: порядок чипом-меню, поле (на телефоне закреплено у низа), ряд голоса, ответы, «⋯» своих, приглашение войти |
| `.search-field` (на телефоне — в `.search .search-bar`, на десктопе — в `.header .search-box--screen`), `.search-field-clear`, `.search-filter`, `.search-shown` | поле поиска каталога и его крестик, значок фильтра, «сколько нашлось»; проверки берут показанное поле (`searchField()` в `diagnose.ts`) |
| `.catalog-body` > `.catalog-main` (вкладки и выдача) и `.filters` (панель от 1200); `dialog.filters-dialog`; `.filters-head`, `.filters-body`, `.filters-foot` с `.filters-reset`, `.filters-apply`, `.filters-done`; `.filters-save button`; `.filter-chips .filter-chip`, `.filter-row[data-page]` с `.filter-row-value`, `.filter-option` | каталог с фильтром: панель или шторка, подвал, «Сохранить как мою вкладку», чипы, строки условий и значения |
| `.schedule-week` с `.schedule-day[aria-current="date"]`; `.schedule-feed-title` | расписание: семь колонок с сегодняшнего дня (от 1200) или лента с липким заголовком дня |
| `.collections-head` с `.collections-head-actions` и `.collections-count`; `.collection-card` с `.cover .collection-name`, `.collection-chip--star` | раздел коллекций: порядок слева, счётчик справа; карточка без язычка |
| `.collection-head .cover--hero`, `.collection-title`, `.collection-dates`, `.collection-pill` (`[data-favorite]`, `[data-comments]`), `[data-random="collection"]`, `[data-author="collection"]`, `.collection-stats .section-title` | страница коллекции: обложка 16:9, плитки действий, автор, число релизов |
| `.lists-head` с `.lists-head-actions`, `.lists-count`, `[data-random="lists"]`, `.view-toggle` или `.lists-view-switch`; `.lists-rows` с `.lists-row-wrap` > `.lists-row[data-anchor]` и `.lists-row-more`; `.lists-row-poster`, `.lists-row-title`, `.lists-row-facts`, `.lists-row-marks`, `.lists-row-about` (описание или жанры, от 720); `.bulk-bar` | «Списки»: ряд управления, счётчик, вид «строки» карточками-строками по одной в ряд с «⋮», действия с выделенным. Без входа строк нет — каскад проверяется на подставной разметке (`mountListRowsMock`, `[data-smoke-mock]`) |
| `.profile-layout` > `.profile-banner` (`.profile-head`, `.profile-login`), `.profile-aside`, `.profile-main`; `.stat-tiles` с `.stat-tile`; `.profile-card`, `.friends-head`, `.rated-list`, `.friend-list`, `.profile-comments .profile-thread`; `.profile-edit` | профиль: шапка, действия, содержимое (от 1100 — две панели), плитки показателей и «Списки» (`.profile-lists`; от 1100 — в `.profile-aside`, уже — в `.profile-overview`, экземпляр один), разделы сводки, друзья плашкой, оценки и друзья плашками, комментарии карточками, редактор |
| `.downloads-head`, `.downloads-groups` > `.downloads-group` с `.downloads-group-head` и `.downloads-rows` > `.downloads-row.downloads-episode[data-status]`, `.downloads-row-title`, `.downloads-row-action` | «Загрузки»: итог и ряд управления, группа по релизу, плитки серий и их действия |
| `.settings-rows` с `.settings-row[data-part]` (телефон), `nav.settings-nav` с `.settings-nav-item[data-part]` (от 720), `.settings-back[data-back-step]`, `.settings-part-title`; `[data-setting="…"]`, `.switch-input[role="switch"]`, `.settings-choice`, `.theme-picker[role="radiogroup"]`, `.password-toggle` | настройки: разделы, раздел, поля и переключатели по `data-setting` |
| `.qr-sign-in[data-qr-state]` (`loading`, `code`, `expired`, `failed`), в нём `.qr-card`, `svg.qr-code`, `.qr-digit`, `.qr-status-text`, `.qr-status-left`, `.qr-refresh`; `[data-sign-in-reveal]` — кнопка «Открыть форму»; створки `[data-sign-in-way="qr"]` и `[data-sign-in-way="password"]` (спрятанная — `inert`), `[data-sign-in-qr]` — «Войти по QR-коду» над формой; команда `qr_sign_in_state` (`polling`) | вход по QR в «Аккаунте» (десктоп): код, цифры, остановка опроса, форма на месте кода и возврат к нему; проверки формы входа сперва ставят её на место кода (`revealSignInForm`), показанная форма — `shownSignInForm` |
| `.invite[data-sign-in-invite]` с `.invite-badge`; `.state--empty` с `.state-badge`; `.state--error` с `.state-head`; `.toast-host .toast`; `dialog.dialog` | приглашение войти, пустота, ошибка, тост, диалог |
| `.player[data-player]` | контейнер плеера; `data-player-state` — idle, resolving, loading, playing, paused, buffering, recovering, ended, error |
| `data-player-engine`, `data-player-quality`, `data-player-recoveries` | движок (`hls`/`native`), качество, сколько шагов восстановления сделано |
| `.player-error[role="alert"]` с кнопкой «Повторить» | плеер сдался |
| `.episode-open`, `.episode-mark [aria-label]` | запуск серии и её отметка «Просмотрено N %» |
| `window.__anixPlayerEngines()` | сколько экземпляров hls.js живы — плеер обязан отпускать их |
| `data-player-native` | родные контролы вместо своей панели (решает ядро по платформе) |
| `.player-chrome[data-player-chrome]` | своя панель: `visible` / `hidden` (автоскрытие) |
| `[data-player-control="play\|previous\|next\|mute\|time\|skip-forward\|voiceover\|episodes\|settings\|pip\|fullscreen"]` | кнопки панели |
| `[data-player-timeline][role="slider"]` | шкала с `aria-valuetext` |
| `data-player-fullscreen` | `element` или `theatre`; театр ставит ещё `data-player-theatre` на `<html>` |
| `[data-player-menu]`, `[data-quality]` | меню скорости и качества |
| `[data-player-pane="episodes\|voiceover"]` | панели серий и озвучки внутри плеера |
| `[data-next-card="countdown\|still"]` | карточка следующей серии: с отсчётом или без (другая озвучка, «Вы ещё смотрите?») |
| `[data-player-resume]`, `[data-player-ended]`, `[data-player-buffering]`, `[data-player-slow]`, `[data-player-offline]` | подсказка «С начала», конец серии, крутилка, медленная загрузка, «нет сети» |
| `data-player-local` | играет скачанный файл с диска (этап 4a) |
| `data-player-level`, `data-player-auto`, `[data-quality="auto"]` | уровень мастер-плейлиста, который играет на деле, и «Авто» (этап 4c) |
| `[data-autoskip="opening\|ending"]`, `[data-autoskip-cancel]`, `[data-menu-autoskip]` | плашка автопропуска, её «Отмена», переключатель в меню |
| `data-player-fit`, `[data-fit]`, `[data-player-pane="help"]`, `[data-menu-help]` | масштаб кадра, справка по клавишам |
| `data-player-pip` на плеере, `data-pip` на `<html>` | плеер в окне PiP хозяина (Android, этап 4b) |
| `[data-downloads-play]`, `[data-downloads-close]` | «Смотреть» в «Скачано» и закрытие плеера там |

## Что проверка подставляет сама

Часть норм на маке и в анонимном прогоне иначе не проверить — проверка
готовит условия и убирает их за собой:

- **Выступы безопасной области** (`emulateSafeArea`): `--safe-top/-right/-left`
  ставятся инлайном на `<html>` на время замера круглых кнопок поверх
  обложки (`checkDetailHeader`, `checkReroll`). На маке они равны нулю, и
  «не под строкой состояния» было бы истинно при любом каскаде. Настоящие
  выступы (Android) не трогаются.
- **Строки «Списков»** (`mountListRowsMock`): без входа списков нет, и
  каскад вида «строки» меряется на подставной разметке той же формы, что
  `ListRow`. Со входом те же замеры (`measureListRows`) идут по настоящим
  строкам в `checkListsView`, и там же форма подстановки сверяется с
  компонентом (`listRowShapeDrift`). Без входа проверяется только память
  вида в ядре (`set_lists_state` / `lists_settings`); сам `ViewToggle`,
  открытие релиза по строке, меню «⋮», выделение и заготовка
  `SkeletonListRows` без входа не исполняются.
- **Придержанный ответ ядра** (`holdCalls` / `releaseHeld`):
  `checkSkeletonShape` сама вызывает заготовку («Коллекции» — сменой
  порядка, «Поиск» — новым запросом) и сравнивает её ячейку с настоящей.
- **Прогресс просмотра**: `checkPlayerContinueShelf` готовит его всегда и
  снимает за собой — это проверка полки; связку «плеер записал → запись
  в `continue_watching`» держит `checkPlayerProgress`.

Контраст: порог 60 вместо 75 у абзаца вторичным цветом выдаётся **роли** —
классу подписи из `CAPTION_TEXT` в `diagnose.ts`, — а не цвету; описание и
комментарий (`READING_TEXT`) держат 75 и обязаны быть набраны `--text`.
Новый абзац-пояснение надо дописать в список, иначе он меряется как чтение.
Линии `--separator` меряются по нарисованному (`drawnSeparators`): каждая —
к своему фактическому фону.

Меняя разметку, эти зацепки надо сохранять — иначе проверка замолчит, а
молчание неотличимо от успеха.
