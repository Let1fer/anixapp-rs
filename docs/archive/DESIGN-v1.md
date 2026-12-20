---
# Токены оформления AnixApp-RS.
#
# Формат — DESIGN.md (Google Labs, Apache-2.0), проверяется
# `pnpm dlx @google/design.md lint DESIGN.md`. Значения собраны из
# Radix Colors 3.0; где шаг Radix не проходит проверку контраста, у роли
# своё значение, и это записано в «Colors».
#
# Контраст считается по APCA (APCA-W3 0.1.9), а не по WCAG 2. Линтер формата
# меряет пары компонентов по WCAG 2 и предупреждает о белой подписи на
# `accent-solid` и о подписях полос списка — это ожидаемо: по APCA эти пары
# проходят, а предложенные WCAG 2 замены — нет (раздел «Colors»).
#
# Здесь тёмная тема — она по умолчанию. Светлая и AMOLED — переопределения
# тех же ролей, их таблицы в разделе «Colors»: у формата нет слота под
# несколько тем. Движение, значки, слои и брейкпоинты описаны текстом и
# живут в `:root` `ui/styles/app.css` — ключей под них в формате нет.
version: alpha
name: AnixApp-RS
description: 'Клиент каталога аниме для macOS, Windows и Android: тёмная витрина, один красный акцент, плотность под мышь и цели под палец.'

colors:
  # Ключевые палитры.
  primary: '#e5484d'           # red-9
  neutral: '#111111'           # gray-1
  secondary: '#c8c8c8'         # свой шаг между gray-11 и gray-12 (APCA)
  tertiary: '#46a758'          # grass-9

  # Поверхности: шаги 1-5 шкалы gray.
  bg: '{colors.neutral}'
  surface: '#191919'           # gray-2: каркас — шапка, панели, поле ввода
  surface-raised: '#222222'    # gray-3: всплывающее и нажимаемое
  hover: '#2a2a2a'             # gray-4: наведение, только состояние
  active: '#313131'            # gray-5: нажатие, «где я»
  surface-card: '{colors.surface}'               # плитка на фоне; в светлой — шаг 3
  surface-card-inner: '{colors.surface-raised}'  # подложка внутри неё; в светлой — шаг 4

  # Линии трёх видов.
  separator: '#5a5a5a'         # разделитель содержимого, APCA ≥ 15
  border: '#808080'            # граница поля ввода, APCA ≥ 30
  border-focus: '{colors.text}'  # граница поля в фокусе: нейтральная, Lc ≥ 94
  overlay-edge: 'rgba(255, 255, 255, 0.1)'  # кромка всплывающего, декоративная

  # Текст.
  text: '#eeeeee'              # gray-12, Lc 96 на bg
  text-secondary: '{colors.secondary}'  # Lc 72 на bg; годится для caption 12 px
  text-muted: '#9e9e9e'        # только значки и глифы, Lc ≥ 46; не текст

  # Акцент: шкала red.
  accent-solid: '{colors.primary}'
  accent-solid-hover: '#ec5d5e'   # red-10
  accent-on-solid: '#ffffff'      # Lc 71 на заливке; почти чёрный давал 38
  accent-text: '#ffaaa7'          # свой шаг светлее red-11: Lc ≥ 65 на bg и accent-surface
  accent-text-strong: '#ffd1d9'   # red-12: красный текст мельче 13 px и на шагах 4-5
  accent-surface: '#3b1219'       # red-3
  accent-surface-hover: '#500f1c' # red-4
  accent-surface-active: '#611623' # red-5
  accent-border: '#b54548'        # red-8, декоративный контур
  focus-ring: '{colors.accent-text}'  # Lc ≥ 60 на любой поверхности; red-9 давал 36
  selection: '{colors.accent-surface-active}'

  # Состояния.
  success-text: '#84dc94'      # свой шаг светлее grass-11: Lc ≥ 70
  success-solid: '{colors.tertiary}'
  warning-text: '#ffca16'      # amber-11, Lc ≥ 75
  danger-text: '{colors.accent-text}'          # опасность отличается формой
  danger-text-strong: '{colors.accent-text-strong}'
  danger-border: '{colors.accent-text}'  # граница поля с ошибкой, Lc ≥ 68; accent-border давал 25
  scrim: 'rgba(0, 0, 0, 0.6)'  # в светлой 0.5

  # Поверх кадра: по темам не меняются.
  image-scrim: 'rgba(0, 0, 0, 0.85)'
  image-scrim-soft: 'rgba(0, 0, 0, 0.65)'  # под крупной подписью на обложке 16:9 (баннер)
  image-veil: 'rgba(0, 0, 0, 0.55)'
  player-dim: 'rgba(0, 0, 0, 0.4)'  # затемнение кадра под панелью плеера на телефоне; значок на нём — Lc 53
  on-image: 'rgba(255, 255, 255, 0.9)'
  on-image-warning: '#ffca16'
  video-track: 'rgba(255, 255, 255, 0.24)'
  video-buffer: 'rgba(255, 255, 255, 0.4)'

  # Списки профиля: тон из оригинала и своя подпись на нём (APCA ≥ 60).
  list-watching: '#73c978'
  list-watching-on: '#111111'
  list-planned: '#c373c9'
  list-planned-on: '#ffffff'
  list-completed: '#6979ce'
  list-completed-on: '#ffffff'
  list-on-hold: '#ffd468'
  list-on-hold-on: '#111111'
  list-dropped: '#ff605b'
  list-dropped-on: '#ffffff'

typography:
  # Заголовки — Manrope. Единственная ступень с весом 700 — display.
  display:  { fontFamily: 'Manrope, -apple-system, SF Pro Display, Segoe UI Variable, system-ui, sans-serif', fontSize: 28px, lineHeight: 1.1, fontWeight: 700, letterSpacing: -0.02em }
  title:    { fontFamily: 'Manrope, -apple-system, SF Pro Text, Segoe UI Variable, system-ui, sans-serif', fontSize: 22px, lineHeight: 1.25, fontWeight: 600 }
  section:  { fontFamily: 'Manrope, -apple-system, SF Pro Text, Segoe UI Variable, system-ui, sans-serif', fontSize: 18px, lineHeight: 1.3, fontWeight: 600 }
  # Текст — системный шрифт.
  item:     { fontFamily: '-apple-system, SF Pro Text, Segoe UI Variable, Roboto, system-ui, sans-serif', fontSize: 15px, lineHeight: 1.4, fontWeight: 500 }
  body:     { fontFamily: '-apple-system, SF Pro Text, Segoe UI Variable, Roboto, system-ui, sans-serif', fontSize: 14px, lineHeight: 1.5, fontWeight: 400 }
  meta:     { fontFamily: '-apple-system, SF Pro Text, Segoe UI Variable, Roboto, system-ui, sans-serif', fontSize: 13px, lineHeight: 1.4, fontWeight: 400 }
  label:    { fontFamily: '-apple-system, SF Pro Text, Segoe UI Variable, Roboto, system-ui, sans-serif', fontSize: 13px, lineHeight: 1, fontWeight: 600 }
  numeric:  { fontFamily: '-apple-system, SF Pro Text, Segoe UI Variable, Roboto, system-ui, sans-serif', fontSize: 13px, lineHeight: 1.4, fontWeight: 400, fontFeature: 'tnum' }
  # 12 px — пол шкалы на всех экранах (было 11 на десктопе).
  caption:  { fontFamily: '-apple-system, SF Pro Text, Segoe UI Variable, Roboto, system-ui, sans-serif', fontSize: 12px, lineHeight: 1.35, fontWeight: 500 }
  # Число-картинка вне шкалы: одно место — средняя оценка релиза.
  hero-number: { fontFamily: '-apple-system, SF Pro Display, Segoe UI Variable, system-ui, sans-serif', fontSize: 44px, lineHeight: 1.05, fontWeight: 600, fontFeature: 'tnum' }
  # Телефонная шкала (≤ 719 px).
  item-phone:  { fontFamily: '-apple-system, SF Pro Text, Segoe UI Variable, Roboto, system-ui, sans-serif', fontSize: 16px, lineHeight: 1.5, fontWeight: 500 }
  body-phone:  { fontFamily: '-apple-system, SF Pro Text, Segoe UI Variable, Roboto, system-ui, sans-serif', fontSize: 15px, lineHeight: 1.5, fontWeight: 400 }
  meta-phone:  { fontFamily: '-apple-system, SF Pro Text, Segoe UI Variable, Roboto, system-ui, sans-serif', fontSize: 14px, lineHeight: 1.4, fontWeight: 400 }
  label-phone: { fontFamily: '-apple-system, SF Pro Text, Segoe UI Variable, Roboto, system-ui, sans-serif', fontSize: 14px, lineHeight: 1.2, fontWeight: 600 }

spacing:
  # Шаг 4px; имена совпадают с `--space-N` в app.css.
  space-1: 4px
  space-2: 8px
  space-3: 12px
  space-4: 16px
  space-5: 24px
  space-6: 32px
  space-7: 48px
  space-8: 64px

rounded:
  sm: 6px      # микро-бейдж, тултип
  md: 10px     # карточка, группа строк, меню, тост, поле ввода
  lg: 14px     # диалог, баннер, панель фильтра
  xl: 20px     # только верхние углы шторки снизу
  pill: 999px  # всё, что нажимают, и чипы
  # Постерная шкала: 15.4 % ширины постера с потолком (см. «Shapes»).
  poster-xs: 7px
  poster-sm: 11px
  poster-md: 14px
  poster-lg: 18px

components:
  button-primary:
    backgroundColor: '{colors.accent-solid}'
    textColor: '{colors.accent-on-solid}'
    typography: '{typography.label}'
    rounded: '{rounded.pill}'
    padding: 0 16px
    height: 28px
  button-primary-hover:
    backgroundColor: '{colors.accent-solid-hover}'
    textColor: '{colors.accent-on-solid}'
    rounded: '{rounded.pill}'
  button-secondary:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text}'
    typography: '{typography.label}'
    rounded: '{rounded.pill}'
    padding: 0 16px
    height: 28px
  button-secondary-on-card:
    backgroundColor: '{colors.surface-card-inner}'
    textColor: '{colors.text}'
    typography: '{typography.label}'
    rounded: '{rounded.pill}'
  button-ghost:
    textColor: '{colors.text-secondary}'
    typography: '{typography.label}'
    rounded: '{rounded.pill}'
    padding: 0 12px
    height: 28px
  button-danger:
    backgroundColor: '{colors.accent-surface}'
    textColor: '{colors.danger-text}'
    typography: '{typography.label}'
    rounded: '{rounded.pill}'
    padding: 0 16px
    height: 28px
  button-danger-hover:
    backgroundColor: '{colors.accent-surface-hover}'
    textColor: '{colors.danger-text-strong}'
    rounded: '{rounded.pill}'
  button-danger-active:
    backgroundColor: '{colors.accent-surface-active}'
    textColor: '{colors.danger-text-strong}'
    rounded: '{rounded.pill}'
  button-touch:
    backgroundColor: '{colors.accent-solid}'
    textColor: '{colors.accent-on-solid}'
    typography: '{typography.label-phone}'
    rounded: '{rounded.pill}'
    padding: 0 24px
    height: 44px
  icon-button:
    textColor: '{colors.text-secondary}'
    rounded: '{rounded.pill}'
    height: 28px
    width: 28px
  icon-button-hover:
    backgroundColor: '{colors.hover}'
    textColor: '{colors.text}'
    rounded: '{rounded.pill}'
  icon-button-touch:
    textColor: '{colors.text}'
    rounded: '{rounded.pill}'
    height: 44px
    width: 44px
    size: 24px
  focus-ring:
    backgroundColor: '{colors.focus-ring}'
    width: 2px
  search-pill:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text-secondary}'
    typography: '{typography.item-phone}'
    rounded: '{rounded.pill}'
    padding: 0 12px
    height: 44px
  input:
    backgroundColor: '{colors.surface}'
    textColor: '{colors.text}'
    typography: '{typography.body}'
    rounded: '{rounded.md}'
    padding: 0 12px
    height: 28px
  input-border:
    backgroundColor: '{colors.border}'
    height: 1px
  input-border-focus:
    backgroundColor: '{colors.border-focus}'
    height: 2px
  input-border-error:
    backgroundColor: '{colors.danger-border}'
    height: 1px
  field-label:
    textColor: '{colors.text-secondary}'
    typography: '{typography.meta}'
  tab:
    textColor: '{colors.text-secondary}'
    typography: '{typography.label}'
    rounded: '{rounded.pill}'
    padding: 0 16px
    height: 28px
  tab-active:
    backgroundColor: '{colors.active}'
    textColor: '{colors.text}'
    typography: '{typography.label}'
    rounded: '{rounded.pill}'
  tab-strip:
    textColor: '{colors.text-secondary}'
    typography: '{typography.body-phone}'
    height: 44px
  tab-strip-active:
    textColor: '{colors.text}'
    typography: '{typography.body-phone}'
    height: 44px
  tab-strip-indicator:
    backgroundColor: '{colors.accent-solid}'
    height: 3px
  chip:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text-secondary}'
    typography: '{typography.meta}'
    rounded: '{rounded.sm}'
    padding: 0 8px
    height: 24px
  chip-on-raised:
    backgroundColor: '{colors.hover}'
    textColor: '{colors.text-secondary}'
    typography: '{typography.meta}'
    rounded: '{rounded.sm}'
  chip-selected:
    backgroundColor: '{colors.accent-surface}'
    textColor: '{colors.accent-text}'
    typography: '{typography.meta}'
    rounded: '{rounded.sm}'
  microbadge:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text-secondary}'
    typography: '{typography.caption}'
    rounded: '{rounded.sm}'
    padding: 0 4px
    height: 16px
  microbadge-here:
    backgroundColor: '{colors.accent-surface}'
    textColor: '{colors.accent-text-strong}'
    typography: '{typography.caption}'
    rounded: '{rounded.sm}'
  badge:
    backgroundColor: '{colors.accent-surface}'
    textColor: '{colors.accent-text-strong}'
    typography: '{typography.caption}'
    rounded: '{rounded.pill}'
    padding: 0 8px
    height: 20px
  badge-success:
    backgroundColor: '{colors.surface-card-inner}'
    textColor: '{colors.success-text}'
    typography: '{typography.caption}'
    rounded: '{rounded.pill}'
  counter:
    backgroundColor: '{colors.accent-surface}'
    textColor: '{colors.accent-text-strong}'
    typography: '{typography.caption}'
    rounded: '{rounded.pill}'
    height: 18px
  card:
    textColor: '{colors.text}'
    typography: '{typography.item}'
  card-poster:
    backgroundColor: '{colors.surface-card-inner}'
    rounded: '{rounded.poster-md}'
  card-meta:
    textColor: '{colors.text-secondary}'
    typography: '{typography.caption}'
  card-grade:
    textColor: '{colors.text}'
    typography: '{typography.caption}'
  card-favorite:
    backgroundColor: '{colors.image-veil}'
    textColor: '{colors.on-image}'
    rounded: '{rounded.pill}'
    size: 24px
  card-dot:
    textColor: '{colors.text-muted}'
    typography: '{typography.caption}'
  card-progress:
    backgroundColor: '{colors.accent-solid}'
    height: 2px
  list-stripe-watching:
    backgroundColor: '{colors.list-watching}'
    textColor: '{colors.list-watching-on}'
    typography: '{typography.label}'
    height: 26px
  list-stripe-planned:
    backgroundColor: '{colors.list-planned}'
    textColor: '{colors.list-planned-on}'
    typography: '{typography.label}'
    height: 26px
  list-stripe-completed:
    backgroundColor: '{colors.list-completed}'
    textColor: '{colors.list-completed-on}'
    typography: '{typography.label}'
    height: 26px
  list-stripe-on-hold:
    backgroundColor: '{colors.list-on-hold}'
    textColor: '{colors.list-on-hold-on}'
    typography: '{typography.label}'
    height: 26px
  list-stripe-dropped:
    backgroundColor: '{colors.list-dropped}'
    textColor: '{colors.list-dropped-on}'
    typography: '{typography.label}'
    height: 26px
  collection-name:
    textColor: '{colors.on-image}'
    typography: '{typography.section}'
  collection-chip:
    backgroundColor: '{colors.image-veil}'
    textColor: '{colors.on-image}'
    typography: '{typography.caption}'
    rounded: '{rounded.pill}'
  collection-star:
    textColor: '{colors.on-image-warning}'
    size: 12px
  player-frame-dim:
    backgroundColor: '{colors.player-dim}'
  banner-scrim:
    backgroundColor: '{colors.image-scrim-soft}'
    rounded: '{rounded.lg}'
  cover-scrim:
    backgroundColor: '{colors.image-scrim}'
    rounded: '{rounded.poster-lg}'
  continue-card:
    backgroundColor: '{colors.surface-card}'
    textColor: '{colors.text}'
    typography: '{typography.item}'
    rounded: '{rounded.md}'
    padding: 8px
  list-row:
    backgroundColor: '{colors.surface-card}'
    textColor: '{colors.text}'
    typography: '{typography.body}'
    rounded: '{rounded.md}'
    padding: 8px 12px 8px 16px
    height: 36px
  list-row-hover:
    backgroundColor: '{colors.hover}'
  list-row-current:
    backgroundColor: '{colors.surface-card-inner}'
  list-row-touch:
    backgroundColor: '{colors.surface-card}'
    textColor: '{colors.text}'
    typography: '{typography.body-phone}'
    height: 44px
  separator-line:
    backgroundColor: '{colors.separator}'
    height: 1px
  table-row:
    textColor: '{colors.text}'
    typography: '{typography.numeric}'
    padding: 0 12px
    height: 36px
  stat-tile:
    backgroundColor: '{colors.surface-card}'
    textColor: '{colors.text}'
    typography: '{typography.title}'
    rounded: '{rounded.md}'
    padding: 12px
  rail-arrow:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text}'
    rounded: '{rounded.pill}'
    height: 32px
    width: 32px
  sidebar-item:
    textColor: '{colors.text-secondary}'
    typography: '{typography.body}'
    rounded: '{rounded.md}'
    padding: 0 12px
    height: 32px
  sidebar-item-active:
    backgroundColor: '{colors.active}'
    textColor: '{colors.text}'
    typography: '{typography.body}'
    rounded: '{rounded.md}'
  nav-bottom:
    backgroundColor: '{colors.bg}'
    height: 56px
  nav-bottom-edge:
    backgroundColor: '{colors.overlay-edge}'
    height: 1px
  nav-bottom-item:
    textColor: '{colors.text-secondary}'
    typography: '{typography.caption}'
    size: 24px
  nav-bottom-item-active:
    textColor: '{colors.text}'
    typography: '{typography.caption}'
    size: 24px
  app-header:
    backgroundColor: '{colors.bg}'
    textColor: '{colors.text}'
    typography: '{typography.title}'
    height: 48px
  menu:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text}'
    typography: '{typography.body}'
    rounded: '{rounded.md}'
    padding: 4px
  overlay-edge:
    backgroundColor: '{colors.overlay-edge}'
    width: 1px
  dialog:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text}'
    typography: '{typography.body}'
    rounded: '{rounded.lg}'
    padding: 24px
  dialog-scrim:
    backgroundColor: '{colors.scrim}'
  action-sheet:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text}'
    typography: '{typography.body-phone}'
    rounded: '{rounded.xl}'
    padding: 8px 12px 12px
  action-sheet-handle:
    backgroundColor: '{colors.separator}'
    rounded: '{rounded.pill}'
    width: 36px
    height: 4px
  filter-panel:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text}'
    rounded: '{rounded.lg}'
    width: 340px
  toast:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text}'
    typography: '{typography.body}'
    rounded: '{rounded.md}'
    padding: 8px 8px 8px 16px
  tooltip:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text-secondary}'
    typography: '{typography.meta}'
    rounded: '{rounded.sm}'
    padding: 4px 8px
  switch-off:
    backgroundColor: '{colors.text-muted}'
    rounded: '{rounded.pill}'
    width: 36px
    height: 20px
  switch-on:
    backgroundColor: '{colors.accent-solid}'
    textColor: '{colors.accent-on-solid}'
    rounded: '{rounded.pill}'
    width: 36px
    height: 20px
  rating-star:
    textColor: '{colors.text-muted}'
    size: 24px
  rating-star-on:
    textColor: '{colors.warning-text}'
    size: 24px
  vote-up:
    textColor: '{colors.success-text}'
  vote-down:
    textColor: '{colors.danger-text}'
  spoiler:
    backgroundColor: '{colors.surface-card-inner}'
    textColor: '{colors.text-secondary}'
    typography: '{typography.meta}'
    rounded: '{rounded.md}'
  avatar:
    backgroundColor: '{colors.surface-card-inner}'
    textColor: '{colors.text-secondary}'
    typography: '{typography.label}'
    rounded: '{rounded.pill}'
    size: 28px
  presence-dot:
    backgroundColor: '{colors.success-solid}'
    rounded: '{rounded.pill}'
    size: 12px
  skeleton:
    backgroundColor: '{colors.hover}'
    rounded: '{rounded.md}'
  empty-state:
    backgroundColor: '{colors.surface-card}'
    textColor: '{colors.text-secondary}'
    typography: '{typography.meta}'
    rounded: '{rounded.md}'
    padding: 24px 16px
  error-state:
    backgroundColor: '{colors.accent-surface}'
    textColor: '{colors.text}'
    typography: '{typography.meta}'
    rounded: '{rounded.md}'
    padding: 24px 16px
  error-state-title:
    textColor: '{colors.accent-text-strong}'
    typography: '{typography.item}'
  status-banner:
    backgroundColor: '{colors.surface-card-inner}'
    textColor: '{colors.text}'
    typography: '{typography.meta}'
    rounded: '{rounded.md}'
  status-banner-icon:
    textColor: '{colors.warning-text}'
    size: 20px
  hint:
    backgroundColor: '{colors.surface-card}'
    textColor: '{colors.text-secondary}'
    typography: '{typography.meta}'
    rounded: '{rounded.md}'
    padding: 12px
  accent-outline:
    backgroundColor: '{colors.accent-surface}'
    textColor: '{colors.accent-text}'
    typography: '{typography.body}'
    rounded: '{rounded.md}'
    padding: 12px
  accent-outline-border:
    backgroundColor: '{colors.accent-border}'
    width: 1px
  progress-track:
    backgroundColor: '{colors.separator}'
    rounded: '{rounded.pill}'
    height: 4px
  progress-fill:
    backgroundColor: '{colors.success-solid}'
    rounded: '{rounded.pill}'
    height: 4px
  rating-bar-fill:
    backgroundColor: '{colors.accent-solid}'
    rounded: '{rounded.pill}'
    height: 6px
  success-note:
    textColor: '{colors.success-text}'
    typography: '{typography.meta}'
  warning-note:
    textColor: '{colors.warning-text}'
    typography: '{typography.meta}'
  player-seek-track:
    backgroundColor: '{colors.video-track}'
    rounded: '{rounded.pill}'
    height: 4px
  player-seek-buffer:
    backgroundColor: '{colors.video-buffer}'
    rounded: '{rounded.pill}'
    height: 4px
  player-seek-played:
    backgroundColor: '{colors.accent-solid}'
    rounded: '{rounded.pill}'
    height: 4px
  player-control:
    textColor: '{colors.on-image}'
    size: 24px
  player-skip:
    backgroundColor: '{colors.image-veil}'
    textColor: '{colors.on-image}'
    typography: '{typography.label}'
    rounded: '{rounded.pill}'
    height: 40px
  text-selection:
    backgroundColor: '{colors.selection}'
    textColor: '{colors.text}'
  screen-title:
    textColor: '{colors.text}'
    typography: '{typography.title}'
  section-header:
    textColor: '{colors.text}'
    typography: '{typography.section}'
  section-more:
    textColor: '{colors.accent-text}'
    typography: '{typography.label}'
  release-title:
    textColor: '{colors.text}'
    typography: '{typography.display}'
  rating-grade:
    textColor: '{colors.text}'
    typography: '{typography.hero-number}'
  back-button-float:
    backgroundColor: '{colors.surface-raised}'
    textColor: '{colors.text}'
    rounded: '{rounded.pill}'
    height: 44px
    width: 44px
    size: 24px
  collapsed-bar:
    backgroundColor: '{colors.bg}'
    textColor: '{colors.text}'
    typography: '{typography.item}'
    height: 44px
  screen-padding:
    padding: '{spacing.space-5}'
  grid-gap:
    padding: '{spacing.space-3}'
  section-gap:
    padding: '{spacing.space-6}'
  page-gap:
    padding: '{spacing.space-7}'
  hero-gap:
    padding: '{spacing.space-8}'
---

# Оформление AnixApp-RS

Клиент каталога аниме на Tauri 2: ядро на Rust, интерфейс на Leptos
(ADR-012). Цели три и равноправные — macOS, Windows и Android (ADR-004):
одна разметка, две раскладки — настольная под мышь и телефонная под палец.
Какая из них, решает ширина окна, а не платформа.

Этот файл — источник истины для кода. Его наглядная версия с живыми
превью компонентов в обеих темах — дизайн-система «AnixApp-RS» в Claude;
при расхождении прав этот файл. Код приведён к нему 2026-11-09; как —
`docs/archive/DESIGN-MIGRATION.md`. Второй проход закрыт 2026-11-11; как —
`docs/archive/UX-PASS-2.md`. Правки плеера (панель телефона,
перемотка опенинга, десктоп) закрыты 2026-11-12; как —
`docs/archive/PLAYER-UX.md`.

## Overview

**Что это за интерфейс.** Тёмная плотная витрина: почти чёрный фон, на нём
постеры и один красный акцент. На десктопе — плотность указателя (цели
28 px, боковая панель), на телефоне — цели 44 px, нижняя панель и своя
шкала текста. Смысл несут обложки, а не оформление, поэтому интерфейс
намеренно тихий — ни одной декоративной поверхности, ни одного цвета,
который не означает состояние.

**Откуда взят вид.** Оригинальное приложение Anixart — источник идей, а не
образец для копирования. Из него взяты пропорции постера и радиус как доля
его ширины, пять тонов списков, размеры пилюли поиска, шторка действий с
мини-шапкой, три колонки сетки на телефоне. Акцент свой: `red-9` Radix
`#e5484d`. У оригинала v10 акцент светлой темы `#f04e5c` (0.029 по OKLab от
нашего), а в тёмной теме акцент вовсе нейтральный `#e0e0e0` — один красный
на обе темы у нас решение, а не наследство.

**Три правила, из которых выводится остальное.**

1. **Цвет кодирует состояние, а не важность.** Красный — действие,
   опасность или применённое условие; зелёный — успех; жёлтый — своя
   оценка (звёзды «Ваша оценка») и предупреждение; пять тонов — списки профиля. Других цветов нет.
2. **Роль, а не шаг.** Компонент обращается к `hover`, а не к `gray-4`.
   Шкалы Radix — исходный материал, роли — интерфейс. Где шаг Radix не
   проходит проверку, у роли своё значение, и это записано ниже.
3. **Проверяемость важнее вкуса.** Каждая пара «текст на фоне» посчитана
   по APCA. Там, где расчёт спорит с красотой, побеждает расчёт — и это
   записано.

**Отступление от спецификации DESIGN.md:** восемь канонических разделов идут
в предписанном порядке, а наши добавления — «Выбор и состояние», «Движение»,
«Иконки», «Прикосновение», «Тексты интерфейса» и «Данные и пустота» — стоят
после «Do's and Don'ts». Токенов под слои, движение, размеры значков и
брейкпоинты в формате нет: их значения записаны текстом и в `:root`
`ui/styles/app.css`.

## Colors

Radix даёт двенадцать ступеней с закреплённым смыслом. Мы пользуемся ими
как исходным материалом и обращаемся к ним только через роли.

| Шаги | Назначение | Наши роли |
|---|---|---|
| 1–2 | фон приложения и каркаса | `bg`, `surface` |
| 3–5 | подложки: обычная, наведение, нажатие | `surface-raised`, `hover`, `active` |
| 6–9 | линии | `separator`, `border` — свои значения, см. ниже |
| 9–10 | сплошная заливка и её наведение | `accent-solid`, `accent-solid-hover` |
| 11–12 | текст | `text`, `text-secondary`, `accent-text`, `accent-text-strong` |

### Как читать роли

**Поверхности.** `bg` — фон окна. `surface` — каркас (шапка, боковая и
нижняя панели, поле ввода); его отделяет линия `separator`, а не шаг
заливки. `surface-raised` — всплывающее и нажимаемое. Поверхность, лежащая
на фоне экрана (плитка, пузырь, строка списка, блок), — всегда
`surface-card`, подложка внутри неё — `surface-card-inner`. В светлой теме
`surface-card` берёт шаг 3: шаг 2 против шага 1 там не виден (ΔL 0.9 в
OKLab против 3.6 у тёмной).

**Подложка — на шаг выше контейнера.** На `bg` и `surface` нажимаемое лежит
на `surface-raised`; на `surface-card` — на `surface-card-inner`; на
`surface-raised` (меню, шторка, панель фильтра) — на `hover`. Иначе в
светлой теме кнопка или чип сливаются с тем, на чём лежат: `surface-raised`
и `surface-card` там один и тот же `#f0f0f0`.

**Состояния заливки.** Наведение — `hover`, нажатие и «где я» — `active`.
`hover` в покое не лежит нигде.

**Линии трёх видов, и они не взаимозаменяемы.**

- `border` — граница поля ввода: приглашение печатать, Lc ≥ 30. В фокусе её
  сменяет `border-focus` (нейтральный `text`), при ошибке — `danger-border`
  (красный текстовый шаг). **Красная рамка у поля значит только ошибку.**
- `separator` — разделитель содержимого: между строками группы, в таблице,
  под шапкой, когда под ней прокрутилось содержимое; трек прогресса. Lc ≥ 15.
- `overlay-edge` — полупрозрачная кромка всплывающего (меню, диалог,
  шторка, тост, тултип, окна плеера, панель фильтра) и верхний край нижней
  панели. Декоративная: слой отделяют тень и смена поверхности, кромка
  лишь собирает край. Поэтому тише разделителя.

**Текст.** `text` — основной на любой поверхности. `text-secondary` —
метаданные, подписи полей, неактивная навигация; проходит и для `caption`
12 px на `bg`, `surface`, `surface-card`. `text-muted` — только значки и
глифы («⋯», «▸», «•», крестик чипа, пустая звезда, дорожка выключенного
переключателя), **никогда не текст**.

**Акцент.** `accent-solid` — заливка главного действия, подпись на ней —
`accent-on-solid` (белый). `accent-text` — красный текст от 13 px; мельче
13 px и на шагах 4–5 — `accent-text-strong`. `accent-surface` —
приглушённая красная подложка: опасная кнопка, бейдж, выбранный чип, плашка
ошибки, выбранное в окне плеера.

**Фокус.** Кольцо `focus-ring` 2 px с отступом 2 px, только по
`:focus-visible`. Это `accent-text`, а не `accent-solid`: красный 9-го шага
на тёмном фоне давал Lc 36 и терялся. Внутри полос с `overflow` (вкладки,
меню, строки) кольцо рисуется внутрь (`outline-offset: -2px`).

**Текстовое поле — исключение.** Фокус в него приходит от каждого клика и
касания, а не только с клавиатуры, и красное кольцо на каждом тапе в поиск
читалось как ошибка. У поля в фокусе — граница `border-focus` 2 px, кольца
нет; у раскрытой пилюли поиска — то же по её контуру.

**Поверх кадра.** Подпись на постере или обложке читается против картинки,
поэтому пара задана явно и по темам не меняется: градиент `image-scrim` →
прозрачный под названием, `on-image` — подпись, `image-veil` — подложка
чипа, кружка избранного и кнопок на постере, `on-image-warning` — звезда в
чипе; `video-track` и `video-buffer` — шкала плеера. `image-scrim-soft`
(65 %) — под крупной подписью на обложке 16:9 (баннер): текст там от
13 px, а полный тон закрывал две трети кадра.

**Списки профиля.** Пять тонов из оригинала: `list-watching`,
`list-planned`, `list-completed`, `list-on-hold`, `list-dropped`. Полоса по
нижнему краю постера — **непрозрачная** заливка тоном, подпись — его пара
`list-*-on`: тёмная на зелёном и жёлтом, белая на синем, фиолетовом и
красном. Прежняя полоса (тон под 85 % и белый 80 %) давала Lc 15–33 на
«Отложено» и 29–45 на «Смотрю»; одной подписи на пять тонов нет. Цвет
дублируется словом — в «В списках у людей» и в меню статуса. Тона по темам
не переопределяются: они ложатся на постер и на собственную полосу.

**Опасность и акцент — один красный, разница в форме.** Главное действие —
сплошная заливка `accent-solid`; опасное — приглушённая `accent-surface` с
подписью `danger-text`; ошибка — та же `accent-surface` со значком
`warning`, без черты слева. «Смотреть» и «Удалить скачанное» различимы и в
чёрно-белом фильтре: это разница яркостей, а не оттенков.

### Темы

Четыре: `auto`, `dark`, `light`, `amoled`. Тёмная — по умолчанию.
Выбранная тема известна до первого кадра: окно не рисуется сначала в
системной, чтобы тут же перекраситься.
**Плеер всегда в тёмной теме**: его контейнер получает тот же набор ролей,
что `:root` тёмной темы, целиком, а не свою копию части значений.

Светлая тема переопределяет роли так:

| Роль | Тёмная | Светлая |
|---|---|---|
| `bg` | `#111111` | `#fcfcfc` |
| `surface` | `#191919` | `#f9f9f9` |
| `surface-raised` | `#222222` | `#f0f0f0` |
| `hover` | `#2a2a2a` | `#e8e8e8` |
| `active` | `#313131` | `#e0e0e0` |
| `surface-card` | `{surface}` | `{surface-raised}` |
| `surface-card-inner` | `{surface-raised}` | `{hover}` |
| `separator` | `#5a5a5a` | `#c8c8c8` |
| `border` | `#808080` | `#8d8d8d` |
| `text` | `#eeeeee` | `#202020` |
| `text-secondary` | `#c8c8c8` | `#5a5a5a` |
| `text-muted` | `#9e9e9e` | `#838383` |
| `accent-solid-hover` | `#ec5d5e` | `#dc3e42` |
| `accent-text` | `#ffaaa7` | `#ce2c31` |
| `accent-text-strong` | `#ffd1d9` | `#641723` |
| `accent-surface` | `#3b1219` | `#feebec` |
| `accent-surface-hover` | `#500f1c` | `#ffdbdc` |
| `accent-surface-active` | `#611623` | `#ffcdce` |
| `accent-border` | `#b54548` | `#eb8e90` |
| `success-text` | `#84dc94` | `#1f6630` |
| `warning-text` | `#ffca16` | `#7d4800` |
| `scrim` | `rgba(0, 0, 0, 0.6)` | `rgba(0, 0, 0, 0.5)` |
| `overlay-edge` | `rgba(255, 255, 255, 0.1)` | `rgba(0, 0, 0, 0.08)` |

AMOLED переопределяет два шага — `bg: #000000`, `surface: #0a0a0a` — и
наследует остальное; `surface-card` следует за `surface`.

### Проверенный контраст

Контраст — **APCA-W3 0.1.9** (константы SA98G), значение Lc по модулю: знак
говорит только о полярности. Полупрозрачный цвет сначала смешивается с
фоном в гамма-пространстве, как в эталонной реализации. Пороги — уровень
Bronze с нашей поправкой на кегль:

| Что | Lc не ниже |
|---|---|
| основной текст 14–16 px (`body`, `item`) | 75 |
| текст 12 px (`caption`): бейдж, мета карточки, оценка | 70 |
| прочий текст от 13 px (`meta`, `label`, кнопки, вкладки) | 60 |
| значок, кольцо фокуса | 45 |
| граница поля ввода, прогресс | 30 |
| разделитель | 15 |

Поверхность против поверхности APCA не меряет — шаги заливок сравниваются
по ΔL в OKLab.

| Знак | Фон | Порог | Тёмная | Светлая | AMOLED |
|---|---|---|---|---|---|
| `text` | `bg` | 75 | 96 | 102 | 97 |
| `text` | `surface-card` | 75 | 96 | 94 | 97 |
| `text` | `surface-raised` | 75 | 94 | 94 | 94 |
| `text` | `hover` | 75 | 93 | 90 | 93 |
| `text` | `active` | 75 | 91 | 85 | 91 |
| `text-secondary` | `bg` | 70 | 73 | 82 | 73 |
| `text-secondary` | `surface` | 70 | 72 | 80 | 73 |
| `text-secondary` | `surface-card` | 70 | 72 | 75 | 73 |
| `text-secondary` | `surface-raised` | 70 | 71 | 75 | 71 |
| `text-secondary` | `surface-card-inner` | 60 | 71 | 70 | 71 |
| `text-secondary` | `hover` | 60 | 70 | 70 | 70 |
| `text-secondary` | `active` | 60 | 68 | 66 | 68 |
| `text-muted` | `bg` | 45 | 49 | 64 | 50 |
| `text-muted` | `surface-card` | 45 | 49 | 56 | 50 |
| `text-muted` | `surface-raised` | 45 | 47 | 56 | 47 |
| `text-muted` | `hover` | 45 | 46 | 52 | 46 |
| `accent-on-solid` | `accent-solid` | 60 | 71 | 71 | 71 |
| `accent-on-solid` | `accent-solid-hover` | 60 | 65 | 74 | 65 |
| `accent-text` | `bg` | 60 | 68 | 72 | 69 |
| `accent-text` | `surface-card` | 60 | 68 | 65 | 69 |
| `accent-text` | `surface-raised` | 60 | 66 | 65 | 66 |
| `accent-text` | `accent-surface` | 60 | 66 | 65 | 66 |
| `accent-text-strong` | `accent-surface` | 70 | 83 | 88 | 83 |
| `accent-text-strong` | `accent-surface-hover` | 60 | 82 | 81 | 82 |
| `accent-text-strong` | `accent-surface-active` | 60 | 79 | 75 | 79 |
| `success-text` | `bg` | 70 | 73 | 82 | 74 |
| `success-text` | `surface-card` | 70 | 73 | 75 | 74 |
| `success-text` | `surface-card-inner` | 60 | 72 | 70 | 72 |
| `warning-text` | `bg` | 70 | 78 | 84 | 79 |
| `warning-text` | `surface-card` | 70 | 78 | 77 | 79 |
| `warning-text` | `hover` | 70 | 75 | 72 | 75 |
| `border` | `bg` | 30 | 34 | 59 | 35 |
| `border` | `surface` | 30 | 34 | 57 | 35 |
| `border-focus` | `surface` | 45 | 96 | 100 | 97 |
| `danger-border` | `surface` | 30 | 68 | 71 | 69 |
| `separator` | `bg` | 15 | 18 | 28 | 18 |
| `separator` | `surface` | 15 | 17 | 26 | 18 |
| `separator` | `surface-card` | 15 | 17 | 21 | 18 |
| `separator` | `surface-raised` | 15 | 16 | 21 | 16 |
| `success-solid` | `separator` | 15 | 26 | 25 | 26 |
| `accent-solid` | `bg` | 30 | 36 | 64 | 36 |
| `list-watching-on` | `list-watching` | 60 | 64 | 64 | 64 |
| `list-planned-on` | `list-planned` | 60 | 64 | 64 | 64 |
| `list-completed-on` | `list-completed` | 60 | 73 | 73 | 73 |
| `list-on-hold-on` | `list-on-hold` | 60 | 83 | 83 | 83 |
| `list-dropped-on` | `list-dropped` | 60 | 61 | 61 | 61 |

Все пары проходят свой порог во всех трёх темах. Таблицу пересчитывает `checkTextContrast` на живых экранах, а не по токенам.

Поверх кадра: `on-image` над `image-scrim` — Lc 91 при белом кадре, над
`image-scrim-soft` — 78, над `player-dim` — 53 (значок; подписи плеера
лежат ещё и на градиенте — не ниже 72);
`on-image` на `image-veil` — 69; `on-image-warning` на `image-veil` — 49
(значок). Декоративные `overlay-edge`, `video-track`, `video-buffer`,
`selection` порога не имеют.

### Решения, которые APCA перевернул

- **Подпись на красной кнопке — белая.** `#111` на `accent-solid` по WCAG 2
  давал 4.82 и выглядел победителем; по APCA это Lc 38 — ниже порога даже
  для крупного текста. Белый — 71 (светлая тема на наведении — 74).
  Линтер DESIGN.md меряет по WCAG 2 и об этой паре предупреждает: это
  ожидаемо.
- **Тёмная тема была слабее, чем считалось.** WCAG 2 переоценивает светлое
  на тёмном: `text-secondary` «AAA 9.11» давал Lc 61 и падал ниже 60 на
  `surface-raised` и `hover`; `border` «3.70, проходит 1.4.11» — Lc 26;
  `separator` — практически ноль. Тёмные значения подняты: `#c8c8c8`,
  `#808080`, `#5a5a5a`, `text-muted` — `#9e9e9e`.
- **Красный текст тёмной темы светлее red-11** (`#ffaaa7`), зелёный —
  светлее grass-11 (`#84dc94`); в светлой теме `warning-text` и
  `success-text` темнее Radix (`#7d4800`, `#1f6630`) — каждый ради пары
  12 px на `surface-card` и `hover`.
- **Пол кегля — 12 px.** Для 11 px таблица шрифтов APCA требует Lc около
  120 — недостижимо ни одним цветом рядом с `text`.
- **Рамка ошибки была слабее обычной.** `accent-border` на `surface` —
  Lc 25 при пороге 30 (обычная `border` — 34): поле с ошибкой выглядело
  тише поля без неё. `danger-border` теперь — `accent-text`, Lc 68.

## Typography

Тело, подписи и данные — системный шрифт: San Francisco на macOS, Segoe UI
Variable на Windows, Roboto на Android. Заголовки (`display`, `title`,
`section`) — **Manrope** (SIL OFL 1.1, `ui/public/fonts/`), вложена в бандл:
внешние шрифты запрещены CSP; переменная 200–800, `font-display: swap`.
Ниже `section` гарнитура не спускается.

Шкала одна, у каждой ступени одно имя здесь и одна переменная в CSS:

| Ступень | CSS | Десктоп | Телефон ≤ 719 | Где |
|---|---|---|---|---|
| `display` | `--text-2xl` | 28/1.1, 700, −0.02em | 28 | название релиза и коллекции, раз на экран |
| `title` | `--text-xl` | 22/1.25, 600 | 22 | заголовок экрана, имя в профиле |
| `section` | `--text-lg` | 18/1.3, 600 | 18 | заголовок блока, название коллекции и баннера на обложке |
| `item` | `--text-md` | 15/1.4, 500 | 16/1.5 (`item-phone`) | название в списке и карточке |
| `body` | `--text-base` | 14/1.5, 400 | 15/1.5 (`body-phone`) | основной текст, поле ввода |
| `meta` · `label` · `numeric` | `--text-sm` | 13: 400 · 600 · tnum | 14 (`meta-phone`, `label-phone`) | метаданные, подписи полей; кнопки и полосы; числа |
| `caption` | `--text-xs` | 12/1.35, 500 | 12 | мета карточки, бейдж, подпись нижней панели |
| `hero-number` | `--text-3xl` | 44/1.05, 600, tnum | 44 | средняя оценка релиза, одно место |

- **12 px — пол.** Мельче не бывает ничего: микро-бейдж в 10 px и мета в
  11 px были ошибкой.
- **Межступенчатых размеров нет.** Понадобилось 16 px на десктопе — выбран
  не тот уровень иерархии.
- **Четыре насыщенности:** 400 текст, 500 названия и `caption`, 600
  заголовки, кнопки, полосы и крупная цифра, **700 — только `display`**.
  Название коллекции на обложке — `section` 600.
- **На Android выделение тела — 500, а не 600** (`--weight-strong`,
  метка `data-os="android"` на `<html>`; сравнение с оригиналом 10.0 на
  эмуляторе, 2026-11-25): тело там набрано Roboto, оригинал выделяет
  Roboto Medium, и 600 рядом с ним читался грубым жирным. Заголовки
  гарнитурой `font-display` (Manrope) держат 600 везде.
- **Под пальцем крупный значок — Regular, не Light** (`pointer: coarse`,
  `IconSize::weight_for`): линия Light при 24 — около 1,1 px, рядом с
  оригиналом (Material, 2 dp) значки шапки и нижней панели выглядели
  волосяными. Где ниже сказано «24 Light» — это под мышью. Затухания краёв
  у полосы вкладок и ряда управления под пальцем тоже нет: тающие буквы
  читались как прозрачные вкладки; обрезанная подпись — сама подсказка.
- `display` переносит длинное слово (`overflow-wrap: anywhere`) без
  дефиса: на 28 px он бросается в глаза. Названия в узких местах — карточка,
  строка списка, «Обсуждают», «Связанное», шторка, обложка коллекции —
  `overflow-wrap: anywhere` и `hyphens: auto` (`lang="ru"` у документа).
- Числа в таблицах, прогрессе и времени — `numeric` (`tabular-nums`).
- Подпись поля и группы — `meta` цветом `text-secondary`, без трекинга.

### Регистр

**Всё набирается как предложение:** заглавная — только первая буква. Подписи
полей, заголовки групп, чипы, вкладки, кнопки, бейджи-слова («Вы здесь»,
«Филлер», «Новинка»). **Капитель — только у маркировки-кода**, заглавной
уже в данных: «16+», «FHD», «4K»; средствами CSS — только у `[data-mark]`.
У бейджа-слова первую букву поднимает `::first-letter`. Следит
`checkLabelCase`.

## Layout

**Две раскладки, одна граница — 720 px.**

| Окно | Раскладка | Где бывает |
|---|---|---|
| ≤ 719 | телефонная: нижняя панель, сетка в три колонки, своя шкала текста | Android (360–436), узкое окно десктопа |
| 720…1007 | настольная, боковая панель значками (72) | Windows/macOS в половину экрана |
| ≥ 1008 | настольная, боковая панель с подписями (240) | **цель 1440**, диапазон до 2560 |

Прочие точки перелома — по месту и только эти: 520 (панель плеера в
портрете телефона), 1200 (панель фильтров рядом с сеткой; ниже — модальная
шторка; расписание неделей в семь колонок), 1280 (страница релиза в три
колонки), 1600 (`--grid-min` 160).
Новая точка — новая строка здесь.

**Минимум окна — 380×560** (`tauri.conf.json`). Телефонную раскладку на
маке проверяют, сузив окно: самопроверка ходит по 380 и 436 настоящим
`setSize`. 560 по высоте — шапка 48, нижняя панель 80 (до 2026-11-25 — 56) и два ряда
трёхколоночной сетки.

**Две ширины содержимого:** `reading` — 68ch для описаний, настроек, форм и
диалогов; `full` — вся ширина для сеток и таблиц. Страница релиза
ограничена 1280.

**Сетка карточек** — `repeat(auto-fill, minmax(var(--grid-min), 1fr))`.
Постер всегда 2:3, место под него зарезервировано `aspect-ratio`.
Плотность решает **ширина окна, а не тип указателя**.

| Окно | `--grid-min` | Зазор | Колонок |
|---|---|---|---|
| ≤ 719 | 104px | 8 / 16px | 3 на 360 (107px), 3 на 436 (132px) |
| 720…1599 | 150px | 12 / 24px | 5 на 1100, 6 на 1280, 7 на 1440 |
| ≥ 1600 | 160px | 12 / 24px | 9 на 1920, 13 на 2560 |

Числа — при закрытой панели фильтров; открытая забирает 340px, и сетка
честно подстраивается.

**Отступы.** Поле экрана — `space-5`, между секциями — `space-6`, между
крупными блоками страницы — `space-7`, под героем релиза — `space-8`.
Между секциями линии нет: секцию отделяет заголовок.

## Elevation & Depth

| Уровень | Где | Как |
|---|---|---|
| 0 | всё на поверхности | без тени; плитку отделяет заливка `surface-card`, каркас — линия `separator` |
| 1 | карточка под курсором | `0 1px 2px` чёрный 24 % (светлая 10 %) |
| 2 | меню, поповер, тост, окно плеера, панель фильтра, стрелки полки | `0 4px 16px` 32 % (12 %) + `surface-raised` + кромка `overlay-edge` |
| 3 | диалог, шторка | `0 12px 32px` 44 % (16 %) + `surface-raised` + кромка `overlay-edge` + `scrim` под ней |

На тёмном фоне одна тень не видна — уровни 2–3 всегда идут вместе со сменой
поверхности.

### Слои (`z-index`)

Слой — роль, а не число: в коде `z-index` пишется только токеном.

| Токен | Значение | Что лежит |
|---|---|---|
| `--z-sticky` | 5 | липкое внутри экрана: полоса вкладок, «Применить», панель выбора, индикатор обновления |
| `--z-header` | 10 | каркас: нижняя панель телефона |
| `--z-float` | 15 | плавающие кнопки поверх содержимого: «назад» на герое, «Ещё случайный» |
| `--z-toast` | 30 | тосты: сообщение видно над любым слоем каркаса |

Меню, диалоги и шторки в шкалу не входят: они живут в **верхнем слое**
браузера (`popover`, `showModal()`). Новый слой — новая строка здесь, а не
«поставим 25». Следит `checkZIndexTokens`.

`backdrop-filter` поверх непрозрачного фона не применяем: блюра не видно, а
слой композитора создаётся на каждый элемент.

## Shapes

**Скругления интерфейса:** `sm` 6 (микро-бейдж, тултип), `md` 10
(карточка, группа строк, меню, тост, **поле ввода** — везде, включая поле
комментария и настройки), `lg` 14 (диалог, баннер, панель фильтра), `xl` 20
(только верхние углы шторки снизу: у края экрана нужен радиус крупнее
диалога), `pill` (всё, что нажимают: кнопки, вкладки, пилюля поиска,
аватар, — и любой чип, метка он или кнопка: прямоугольник среди пилюль
читался чужим). Чем крупнее поверхность, тем больше радиус; на одном экране не
больше трёх из этой шкалы. Никаких `50%` и литералов. Строка внутри меню и
шторки — `sm`: вложенный радиус меньше внешнего `md` на величину поля.
Кольцо фокуса повторяет форму элемента, `sm` — только у того, у кого
своего скругления нет. Имя токена, которого нет в листе, CSS молча
превращает в прямой угол — это ловит тест `css_tokens` во фронте.

### Скругление постера — отдельная шкала

`poster-xs/sm/md/lg` — 7 / 11 / 14 / 18 px. Это одно правило оригинала:
радиус постера — 15.4 % его ширины (`dimens.xml`: 48→7.4, 72→11.1, 104→16,
112→17.2 dp), но с потолком: буквальные 15 % на 190 px дали бы лепесток.

| Ступень | Ширина постера | Где |
|---|---|---|
| `poster-xs` 7 | до 56 px | связанное, «Обсуждают», «Оценённые» в профиле, шторка действий |
| `poster-sm` 11 | 64–140 px | карточка в полке, «Продолжить» (64) |
| `poster-md` 14 | 104–210 px | карточка в сетке каталога, списков, расписания |
| `poster-lg` 18 | 200 px и шире | герой релиза, обложка коллекции |

Ступень выбирается по месту показа, а не по замеру. Полоса списка по
нижнему краю наследует углы постера через его `overflow: hidden` — своего
радиуса у неё нет.

## Components

Поведение берётся из WAI-ARIA APG и документации Radix Primitives. Часть
трудного делает сам вебвью: `popover`, `dialog.showModal()`, `anchor-name`,
`content-visibility` и `:has` поддерживаются (в Android WebView 124 нет
anchor positioning — `MenuButton` ставит меню руками).

### Кнопка

**У кнопки нет контура.** Уровень задаёт заливка. Контур есть ровно у поля
ввода (`border`) и у всплывающего (`overlay-edge`).

| Вариант | Фон | Подпись | Наведение / нажатие |
|---|---|---|---|
| primary | `accent-solid` | `accent-on-solid` | `accent-solid-hover` |
| secondary | `surface-raised` (на карточке — `surface-card-inner`) | `text` | `hover` / `active` |
| ghost | нет | `text-secondary` | `hover`, подпись `text` |
| danger | `accent-surface` | `danger-text` | `accent-surface-hover` / `-active`, подпись `danger-text-strong` |

Высота 28 (`label`), под пальцем 44 (`label-phone`), пилюля. Нажатие —
`scale(0.97)` за `dur-fast`. Фокус — `focus-ring`. Выключенная —
непрозрачность 45 %, курсор обычный. На экране одна primary.

**Главное действие экрана — крупная ступень:** высота 36 под мышью
(`label`, поля `space-5`, значок 16), под пальцем — те же 44. Одна на экран и
первая в своём ряду: «Смотреть» / «Продолжить 7 серию» в герое релиза.
Рядом с чипами в 28 главная кнопка той же высоты терялась.

**Ссылка-действие** — «Показать все», «Подробнее», «Все сведения»,
«Создать аккаунт», «Забыли пароль?»: подпись `accent-text` 600 без заливки,
подложка `hover` под курсором; текст стоит вровень с краем содержимого
(поля кнопки уходят наружу). Это переход или раскрытие, а не действие над
данными: действие — ghost или secondary.

**Кнопка из одного значка** — шестерня, загрузки, «назад», ⓘ, «⋯» — в
покое без заливки и контура; подложка `hover`, затем `active` появляется
под курсором и пальцем. Под мышью — цель 28, значок 16 Regular, цвет
`text-secondary`; под пальцем — цель 44, значок 24 Light, цвет `text`.

### Шапка

Десктоп: заголовок экрана `title`, пилюля поиска (28) с подсказкой клавиши
«⌘K» / «Ctrl K» на `surface-card-inner`, аватар. Телефон: пилюля поиска на
всю ширину (44, значок 24, подсказка `item-phone` 16 — пропорции 48 dp /
24 dp / 16 sp оригинала), затем «Загрузки» и «Настройки». Идущая загрузка —
точка 8 px `accent-solid` на значке, не число. Подсказка поиска называет,
где ищем («Поиск в списке», «Поиск людей»). Линия `separator` под шапкой —
только когда под ней прокрутилось содержимое.

Раскрытая пилюля — то же поле: кегль набранного равен кеглю подсказки
(десктоп `meta`, телефон `item-phone`), в фокусе — граница `border-focus`
2 px внутрь по контуру пилюли, у поля внутри своего кольца нет.

**Поле на экране поиска** — та же пилюля, что вход в шапке: заливка
`surface-raised` (2026-11-20, `docs/ux/` U5); рамка поля остаётся — граница
поля обязана читаться (APCA ≥ 30), рядом круглая
кнопка фильтра ростом с поле — открывает каталог с фильтром. Пока поле
пустое, под ним недавние запросы и полка «Популярное».

### Ряд управления выдачей

Ряд управляет выдачей и только ей. В каталоге — сортировка и фильтр
(F8, `docs/ux/`, 2026-11-20): «Случайный» живёт плиткой «Обзора» и ⌘⇧R,
«Обновить» — ⌘R, меню и жестом; кнопки, уводящие из выдачи, ряд не
держит. В «Списках» «Случайный» остаётся — там он выбирает из своего.
**Один ряд всегда**, и на 360 px: направление сортировки входит в кнопку
сортировки (значок `sort-ascending`/`sort-descending` и `aria-label`
словами), «Случайный» «Списков» на телефоне — кнопка-значок в конце; не
влезло — ряд прокручивается по горизонтали с затуханием края. Активный
фильтр — счётчик условий (`counter`) внутри кнопки.

Ряд начинается **от левого края** на каждом экране — каталог, списки,
коллекции; итог («12 всего») — `meta` `text-secondary` в конце ряда справа.
Переключатель вида «сетка / строки» живёт в ряду «Списков», а не в
настройках: на десктопе — `Segmented` из двух значков (`squares-four`,
`rows`) с тултипами, на телефоне — одна кнопка-значок, показывающая вид,
на который переключит («Показать строками»). На телефоне она стоит вне
прокручиваемого ряда, справа, а итог уходит строкой под ряд: иначе
переключатель виден был только после прокрутки.

### Меню и поповер

`popover` + `anchor-name`/`position-anchor`; `role="menu"`, стрелки,
`Home`/`End`, набор по первым буквам, возврат фокуса. Поверхность
`surface-raised`, кромка `overlay-edge`, тень уровня 2, радиус `md`; пункт —
`body`, высота 28; клавиша — `text-secondary`; галочка выбранного — значок
12 `accent-text`; опасный пункт — `danger-text`. Вход прозрачностью за
`dur-in`, уход за `dur-exit`, без сдвига.

### Шторка действий

Долгое нажатие на телефоне и правый клик на десктопе открывают одно и то же
(на десктопе — как меню у курсора). `<dialog>` + `showModal()`, подложка
`scrim`, поверхность `surface-raised`, радиус `xl` только сверху, тень
уровня 3, снизу `--safe-bottom`. Ручка 36×4 `separator`. Мини-шапка (идея
`bottom_sheet_release_info` оригинала): постер 48 `poster-xs`, название
`item` в две строки, метаданные по правилу карточки, линия `separator`.
Строка действия — 44, значок 24 Light `text-secondary`, подпись
`body-phone`, текущее значение справа `meta`. «Закрыть» — secondary во всю
ширину. Вход снизу за `dur-size` по `ease`, уход за `dur-exit-fade` по
`ease-exit`.

### Диалог

Только для необратимого. `<dialog>` + `showModal()`; возврат фокуса и
`aria-labelledby`. Подложка `scrim`, поверхность `surface-raised`, кромка
`overlay-edge`, тень уровня 3, радиус `lg`, отступ `space-5`, ширина не
больше `reading`. Заголовок — вопрос (`section`), текст — последствия,
действие справа глаголом, «Отмена» — ghost.

### Тост и тултип

Тост — `surface-raised`, кромка `overlay-edge`, тень 2, радиус `md`, `body`;
слой `--z-toast`; одна фраза в прошедшем времени и «Отменить» для
обратимого. Входит снизу на 8 px с прозрачностью за `dur-in`, уходит вниз
на 4 px с прозрачностью за `dur-exit-fade` с `ease-exit` (2026-11-20,
`docs/ux/` A1: раньше исчезал скачком). **Повтор не складывается стопкой:** тост с текстом, который уже на
экране, не добавляется вторым — у показанного продлевается срок. Тултип — то же на `meta` `text-secondary`, радиус `sm`; только под
`@media (hover: hover)`.

### Вкладки и переключатель значений

`Tabs` переключает содержимое (`role="tablist"`), `Segmented` выбирает
значение (`role="radiogroup"`). Под мышью оба — пилюли: дорожка `surface`,
вкладка `label` `text-secondary`, выбранная — `active` и `text`. **Под
пальцем вкладки — полоса** (`tab-strip`): подпись `body-phone` без заливки,
у выбранной — подчёркивание `accent-solid` 3 px. Подчёркивание и бегунок
`Segmented` **переезжают** к новому месту за `dur-in`. Полоса липнет к верху
(`--z-sticky`), край затухает маской `space-5` только с той стороны, куда
ещё можно прокрутить, выбранная подводится в кадр. Компонент `TabStrip` —
один на все полосы.

### Чип и бейдж

Чип — 24, пилюля, поля `space-3`, `meta`, `surface-raised` и `text-secondary`; на поднятой
поверхности (панель, шторка) — `hover`. Выбранный (`aria-pressed`) —
`accent-surface` и `accent-text` с галочкой 12. Крестик снимаемого — значок
12 `text-muted` в цели 16. Бейдж — 20, пилюля, `caption`: `accent-surface` +
`accent-text-strong`; успех — `surface-card-inner` + `success-text`.
Микро-бейдж — 16, `sm`, `caption`, `surface-raised` + `text-secondary`;
«Вы здесь» — `accent-surface` + `accent-text-strong`.

### Поле ввода и переключатель

Поле — `surface`, граница 1 px `border`, радиус `md`, высота 28 (под
пальцем 44), `body`. Подпись поля — `meta` `text-secondary` над полем.
**В фокусе** — граница `border-focus` 2 px (1 своя и 1 тенью внутрь: поле
не растёт), кольца `focus-ring` нет. **Ошибка** — граница `danger-border`
и строка `danger-text` со значком; в фокусе рамка остаётся красной, 2 px.
Пароль — кнопка-значок «глаз» внутри поля. Поле комментария — то же поле с
аватаром слева; в фокусе растёт до 4 строк, справа — «Отправить».

Переключатель — `<input type="checkbox" role="switch">` в `<label>` строки
группы: дорожка 36×20 (под пальцем 44×24), выключено — `text-muted`,
включено — `accent-solid`; бегунок 16 — `accent-on-solid` с тенью уровня 1;
сдвиг за `dur-fast`. Применяется сразу. Действие, требующее
подтверждения, — не переключатель.

**Что легко вернуть, сохраняется само.** Статус и ссылки на соцсети —
по уходу фокуса с тостом «Сохранено», переключатель — сразу. Смена ника
(раз в N дней) и пароля — действия с последствиями: у каждого своя группа
и своя кнопка, общей «Сохранить» на всю форму нет.

**Выбор из короткого набора — не родной `<select>`:** его рисует система,
и темы он не знает. Два–четыре значения — `Segmented`; больше — строка
«название — значение ›» с меню (десктоп) или списком выбора (телефон).

**Пояснение к переключателю** — `meta` `text-secondary` внутри его строки,
сразу под названием, а не отдельным абзацем под группой.

### Строки «название — значение ›» и списки выбора

Фильтр, серии, озвучка, настройки — строки **группой**: `surface-card` (в
панели и шторке на `surface-raised` — `surface`), радиус `md`, обрезка по
краю группы, `separator` только между строками, поле слева `space-4`.
Наведение и нажатие заливают строку целиком (`hover`, `active`). Фокус —
кольцо внутри строки. Выбранный вариант — значение и галочка `accent-text`;
строка целиком не красится.

**Строка серии:** просмотренная — галочка `success-text`; недосмотренная —
«осталось 11 мин» `caption` (доля «просмотрено 52 %», если длительность
неизвестна) и полоса 2 px `accent-solid` по нижнему краю строки, без
подложки; текущая (выбранная в плеере) — `surface-card-inner` и «▶» Fill.
Подложка одна на список — у текущей; черты слева нет ни у какой; филлер —
микро-бейдж. «Скачать» на десктопе — по наведению и фокусу строки, на
телефоне — в «⋯»: значок на каждой строке в покое — шум.

### Настройки

Разделы, а не одна лента: «Аккаунт», «Приватность»,
«Воспроизведение», «Интерфейс», «Клавиши» (только десктоп), «Данные»,
«О приложении». Раздел — группы
строк; «Приватность» есть только у вошедшего.

- **Телефон (≤ 719):** экран настроек — список разделов строками
  «название ›»; раздел открывается своим экраном, его имя стоит в строке
  шапки на месте «Настройки», и её единственная «назад» возвращает к
  списку — второй стрелки над разделом нет.
- **Десктоп (от 720):** две колонки — список разделов слева (220, липкий;
  пункт — значок 20 и имя `body`, высота 36; текущий — `active`, `text`,
  значок `accent-text`), справа выбранный раздел шириной до 720; пара по
  центру окна. Над разделом — имя и одна фраза о нём `text-secondary`.
  На телефоне строка раздела — значок в плашке 32 `surface-raised`, имя, ›.
- **Тема** — карточками: уменьшенное окно в цветах темы (свои цвета у
  каждой, не токены текущей), подпись под ним; выбранная — обводка 2
  `accent-solid`. Разметка — та же группа радиокнопок «Тема оформления».
- **Вход** — карточка: значок в круге `accent-surface`, заголовок «Вход в
  аккаунт Anixart», одна фраза, поля до 420. **«О приложении»** — знак 56
  `accent-solid`, «AnixApp x.y.z» и строка о том, что это; ниже группа
  «Сервер». **«Данные»** — группа «Загрузки» (сколько скачано и «Открыть»,
  каталог и «Показать» на десктопе) и группа «Кэш».
- **Группа строк** (2026-11-22): имя группы `meta` 600 `text-secondary`
  над карточкой `surface-card` `lg`; строки 56+ с полями `space-3`
  `space-5`, между ними `separator`; сноска группы — `meta` под карточкой.
  Строка одна на все случаи: подпись `body` и пояснение `meta` слева,
  управление справа — переключатель, сегменты по ширине вариантов, поле,
  кнопка или меню. Не помещается рядом — уходит под текст. Подписей над
  полями в разделах нет; исключение — форма входа (карточка с полями до
  420).
- Редкая форма свёрнута в строку и раскрывается на месте: «Сменить
  пароль ›» (три поля).
- **Аккаунт вошедшего** — карточка: аватар 56, логин `title`, «Вы вошли»,
  справа «Профиль» (secondary) и «Выйти» (ghost): выход обратим, красным
  он не кричит. «Пароль», «Приватность» и редактор профиля — теми же
  группами на карточках: «Аватар», «О себе»; «Кто что видит»,
  «Присутствие», «Чёрный список».
- **«Клавиши»** — справочник: строка «что делает — клавиши `kbd`», группы
  «Плеер» и «Приложение». Список сверяется с `player::rules::key_action`.
- Вид списков в настройках не дублируется — он в ряду управления
  «Списков».

### Карточка релиза

Постер 2:3 с зарезервированным местом, название до двух строк (`item`; на
телефоне `meta-phone`), **одна строка метаданных** сразу под ним. Места под
вторую строку названия нет (2026-11-20, `docs/ux/` U4): у короткого названия
резерв оставлял дыру до метаданных; ряд выровнен по верху постеров.
Переносов по слогам нет — слово рвётся, только если целиком не влезает.
Карточка — настоящая `<button>`.

- **Метаданные — не больше двух фактов:** число серий («24 эп.», «12 из
  24») и оценка со звездой 12 Fill цветом `text` (не жёлтым, U6: жёлтая
  звезда в каждой карточке спорила с постерами; от числа серий оценку
  отличает `text` против `text-secondary`). Категория на
  карточку не выносится: её говорит вкладка или фильтр. Года нет: он не
  помогает решить, смотреть ли. Строка не переносится и не режется
  многоточием посреди числа: не влезло — второй факт уходит целиком.
  Оценка — только при наличии голосов.
- **Избранное — сердце**, не вторая звезда: значок 12 Fill `on-image` в
  кружке 24 `image-veil` в правом верхнем углу постера.
- **Полоса списка** — во всю ширину по нижнему краю, высота 26, непрозрачный
  тон `list-*`, подпись `label` цветом `list-*-on`.
- Прогресс недосмотренного — 2 px `accent-solid` по нижней кромке постера,
  при полосе списка — по её верхней кромке.
- Наведение и `:focus-within` — тень уровня 1 и две кнопки в левом верхнем
  углу постера: «в список» (`bookmark-simple`; Fill, если релиз уже в
  списке) и «⋯». Круг 28 `image-veil`, значок 16 `on-image`, зазор
  `space-1`, появляются за `dur-fast`. «В список» открывает меню сразу на
  выборе списка, «⋯» — то же меню, что правый клик. Круглой «Смотреть» на
  постере нет: клик по карточке и так ведёт к релизу. В режиме выделения
  кнопок нет. На телефоне их нет вовсе — долгое нажатие открывает шторку;
  нажатие — `scale(0.97)`.
- Длинное слово в названии переносится, а не торчит; следят
  `checkRailCards`, `checkGridDensity`, `checkLargeText`.

### Полка, «Продолжить», баннер, «Обсуждают», плитки

- **Полка** — заголовок `section`, подзаголовок `meta` `text-secondary`,
  «Показать все» — `label` цветом `accent-text` со стрелкой. Ряд —
  `scroll-snap`, карточка фиксированной ширины (десктоп 140, телефон 104),
  постер `poster-sm`, название `meta`; край затухает с той стороны, где ещё
  есть карточки. На десктопе по наведению на полку — кнопки «‹ ›»: круг 32
  `surface-raised`, тень 2, значок 16 `text`, у краёв ряда по центру высоты
  постера; листают на видимую ширину без одной карточки; у края, где
  листать некуда, кнопки нет. Одно устройство на все полки — обзор, релиз,
  профиль; подложки-карточки под полкой нет ни у одной.
- **«Продолжить просмотр»** — плитка `surface-card` `md`: постер 56, название
  `item` в одну строку, «7 серия · осталось 18 мин» `meta`, трек 3 px
  `surface-card-inner` с заливкой `accent-solid`, справа круглая «▶» 32.
- **Баннер «Интересное»** — 16:9, радиус `lg`, ширина 320 на телефоне и
  440 от 720; заголовок `section` (до двух строк) и пояснение `meta` (одна
  строка) — **внутри кадра**, цвет `on-image`. Под текстом —
  `image-scrim-soft`, выше он тает на `space-7`: кадр виден больше чем
  наполовину. Полный `image-scrim` закрывал две трети баннера.
- **«Обсуждают»** — строка без подложки, постер 56 `poster-xs`, название,
  метаданные по правилу карточки, причина `meta` со значком `chat-circle`.
  На телефоне название и причина — в одну строку: строка не выше постера.
- **Плитки «Обзора»** (телефон) — сетка 2×2, `surface-card`, `md`, высота
  44, значок 20 Light `text-secondary`, подпись `body`.

### Карточка коллекции и связанные релизы

Обложка коллекции — радиус `poster-lg`, название `section` (600) цветом
`on-image` на `image-scrim`, до двух строк, `text-wrap: balance`; чип
`image-veil` со звездой `on-image-warning`.

Связанные релизы — линия 2 px `separator` с точками 8 px; текущий — точка
`accent-solid`, строка на `surface-card-inner` и микро-бейдж «Вы здесь».
Строка: постер 56, название `item`, «2023 · ТВ-сериал» `meta`. **Описание в
строку связанного не выносится.**

### Комментарии

Аватар 28; логин `label`, значок «Проверен» микро-бейджем, время и серия
`caption` `text-secondary`; текст `body` без пузыря (пузырь — только у
«Комментариев недели», на `surface-card`). Голос — `arrow-fat-up/down` в
целях 28 под мышью и 44 под пальцем; свой голос — Fill и `success-text` или `danger-text`; счёт —
`numeric`. **Видимы только частые действия:** голос, «Ответить», «N
ответов»; «Изменить» и «Удалить» — в «⋯». Удаление — с подтверждением
на месте: вернуть комментарий нельзя, и отмена тостом здесь была бы ложью.
Спойлер — кнопка-плашка `surface-card-inner` со значком `eye-slash`.

### Оценка, распределения, диаграмма

Своя оценка — пять звёзд в целях 44, `role="radiogroup"`; под пальцем
разнесены на всю строку, под мышью стоят подряд с шагом `space-1`; пустая — Light
`text-muted`, заполненная — Fill `warning-text`; рядом подпись «Ваша оценка» (`meta`
`text-secondary`), после выбора — «Ваша оценка · 4». Аватара перед
звёздами нет: чья оценка, говорит подпись.
Средняя оценка — `hero-number`, распределение — трек `surface-card-inner`
6 px с заливкой `accent-solid`. Доли «В списках у людей» — полоса из пяти
тонов, рядом всегда подписи словами. Доли профиля — кольцо 168 (телефон
144), толщина 24, в центре сумма `title`; легенда — квадрат 10, подпись,
число `numeric`.

**Показатели профиля** («Просмотрено серий», «Время просмотра»,
«Комментариев», «Избранное», «Коллекций») — плитки одного вида:
`surface-card`, `md`, число `title` `numeric` сверху, подпись `meta`
`text-secondary` снизу. Пять в ряд, когда колонке содержимого хватает
640; от 480 — три и две под ними во всю ширину ряда; уже — по две. Меряет
колонка (`@container profile-main`), а не окно. Под плитками — карточки
`surface-card` `lg` с полями `space-5` и заголовком `md` Manrope: «Списки»
(легенда слева, кольцо справа) и «Вкусы» рядом, «Динамика просмотра» во
всю ширину. Нет вкусов — «Списки» во всю ширину. На телефоне карточки без
подложки, тем же порядком. Время — коротко: «141 д 18 ч».

### Окна и панель плеера

Плеер всегда в тёмной теме. Панель — градиент `image-scrim` к прозрачному
вверх, значки 24 Light (пауза/воспроизведение — Fill) цветом `on-image`,
время `numeric`. Шкала: трек 4 px `video-track`, буфер `video-buffer`,
сыграно `accent-solid`, бегунок 12 `text` (на телефоне виден всегда),
участок заставки — метка `on-image` 40 %. Громкость — тем же `on-image`, а
не красным: красная полоса в панели одна, шкала. Подписи поверх кадра
(название, серия, время) — `on-image`, не `text-secondary`; верхняя полоса
стоит на градиенте `image-scrim-soft`. Автоскрытие за
`dur-fade`: через 3 с под мышью, через 5 с под пальцем.

**Надстройки лежат над панелью.** Плашка автопропуска, карточка следующей
серии, «Продолжаем с…» рисуются поверх градиента и затемнения панели: под
ними светлая кнопка выглядела серой, как выключенная.

**Перемотка опенинга — одна кнопка с одним правилом** на обеих раскладках:
значок `fast-forward` без подписи, в ряду всегда. Вне размеченного участка
прыгает вперёд на N секунд (85, из настроек); внутри размеченного опенинга
или эндинга — в его конец (эндинг до конца серии — к следующей серии), и
значок тогда Fill. Что произошло, говорит OSD («+1:25», «Опенинг пропущен»);
клавиша S делает то же. На десктопе кнопка стоит после ⏭, и на размеченном
участке над панелью справа есть ещё пилюля со словами («Пропустить опенинг»
и клавиша): `image-veil`, кромка `overlay-edge`, одного размера — крупной
светлой нет. У серии без меток пилюли нет: «пропустить опенинг» там было бы
догадкой. На телефоне вместо пилюли — сама кнопка поверх кадра (ниже).

**Десктоп, плеер в странице.** После запуска серии страница подводит плеер
в кадр целиком — панель управления не остаётся за нижним краем окна. В три
колонки кнопок «Озвучка» и «Серии» в панели нет: они рядом, в колонке
«Серии»; в полном экране и в одну колонку — есть. Значок озвучки —
`microphone`, не облачко комментариев.

**На телефоне (плеер только в полном экране) раскладка своя,** а не
десктопная с увеличенными целями:

- **Кадр под панелью затемнён** `player-dim` (40 %), пока панель видна:
  значки без подложек читаются и на белом кадре (Lc 53).
- **Верх:** «назад», название и серия; справа качество («720p ▾»),
  скорость («1× ▾») и замок. Под ними градиент `image-scrim-soft` к
  прозрачному на 96 px.
- **Центр:** ⏮ ⏯ ⏭ — значки Fill 36 / 56 / 36 в целях 56 / 72 / 56, без
  кружков, с мягкой тенью. ⏯ всегда в центре кадра, есть соседние серии
  или нет; при буферизации на её месте кольцо.
- **Низ:** шкала; под ней время слева, справа масштаб, PiP и перемотка
  опенинга. Шестерёнки нет: качество и скорость наверху, масштаб — кнопкой
  по кругу с подписью режима в OSD, автопропуск — в настройках приложения.
- **Перемотка опенинга** — крайняя справа в ряду, только вместе с панелью.
  Поверх кадра своих кнопок пропуска нет — ни на телефоне, ни на десктопе.
- **Касания.** Касание по свободному месту кадра показывает панель,
  следующее — прячет. Касание в полосах управления (верх, центр, низ)
  мимо кнопки панель не прячет, а продлевает. Двойное касание по краям —
  ±10 с, отметка появляется у того края, куда нажали. Два пальца не
  перематывают.

Окна — настройки, скорость, серии, озвучка, справка — одно устройство:
карточка 320 в правом нижнем углу над шкалой, шапка «название и ✕»,
`surface-raised`, кромка `overlay-edge`, тень 2, радиус `md`. Открыто одно
окно за раз; экран ошибки или конца серии закрывает любое; пока окно
открыто, плашки того же угла не показываются. Выбранное —
`accent-surface` и `accent-text`, в том числе текущая серия в окне «Серии»:
сплошной `accent-solid` — только главное действие. Следит
`checkPlayerPanels`.

### Панель условий каталога

От 1200 px — колонка 340 справа от сетки на `surface-raised`, кромка
`overlay-edge`, радиус `lg`; применяется сразу. Ниже — модальная шторка на
всю высоту (`xl` сверху) с подвалом «Сбросить» (ghost) и «Показать»
(primary). Короткий набор (≤ 6 значений) — чипы, длинный — строка группы,
открывающая список выбора.

### Расписание

Неделя видна целиком, а не по дню на вкладку: в дне обычно 2–5 релизов, и
вкладка оставляла почти пустой экран.

- **От 1200 px — семь колонок** Пн…Вс. Шапка колонки — день `label`
  `text-secondary`; у сегодняшнего — `text` и микро-бейдж «Сегодня»
  (`accent-surface` + `accent-text-strong`, как «Вы здесь»). В колонке —
  обычные карточки релиза шириной в колонку, постер `poster-md`. Пустой
  день — «Нет выходов» `meta` `text-secondary`.
- **Ниже 1200 и на телефоне — одна лента** по дням, начиная с
  сегодняшнего: «Сегодня, вторник», «Завтра, среда», дальше — название
  дня. Заголовок дня — `section`, липкий (`--z-sticky`) на `bg`; под ним
  обычная сетка карточек. Полосы вкладок нет.
- Подсказка «дни — это выход в Японии и Китае» остаётся над неделей.

### Страница релиза

- **Подсветка постером** (2026-11-20, `docs/ux/` U1): под героем — тот же
  постер, размытый на 56 px, насыщенность ×1.3, непрозрачность 0.5 (в
  светлой теме 0.28), высота 480 (телефон 560). Маска уводит его в фон вниз
  и по бокам (на телефоне — только вниз), так что текст лежит на тех же
  токенах `bg`. Страница окрашена тайтлом, как у оригинала; на странице
  серий подсветки нет.
- **Заголовок на телефоне** — `xl`, не `2xl` (U2): в 34 px длинное название
  занимало четыре строки и перебивало «Смотреть».
- **Главное действие первым.** Крупная primary стоит в герое перед чипами
  «список / избранное / комментарии». Без своей истории — «Смотреть»; с
  точкой продолжения — «Продолжить 7 серию», значок `play` Fill, и запуск
  сразу с этого места на любой ширине.
- **Одна колонка (до 1280).** «Смотреть» открывает страницу серий. Когда
  есть точка продолжения, рядом с «Продолжить 7 серию» стоит secondary
  «Все серии» — она ведёт на страницу серий; под кнопками — «осталось
  12 мин» `meta` `text-secondary`, если длительность известна. Не
  поместились в строку — «Все серии» уходит на вторую целиком и встаёт во
  всю её ширину. Во всю ширину ряд кнопок только на телефоне; на 720–1279
  главная — по содержимому (не уже 15rem).
- **Факты — по важности:** тип, год и статус; число серий; день выхода;
  сезон; страна; студия; автор; режиссёр. В одну колонку видны первые три,
  остальные раскрывает «Все сведения» (ghost, `aria-expanded`, подпись по
  левому краю фактов); в три
  колонки видны все.
- **Три колонки (от 1280).** Колонка «Серии» — часть страницы: не липнет
  и своей прокрутки не имеет (владелец, 2026-11-20: липкая панель во всю
  высоту окна читалась «как сбоку прилепленной», `docs/ux/`). У длинного
  сериала в ней 12 строк вокруг текущей серии (иначе той, где
  остановились) и «Показать все серии (N)» — раскрытие на месте. Над
  списком — строки «Озвучка ›» и, если источников несколько, «Источник ›»
  поменьше; нажатие ставит на место списка ту же страницу выбора, что на
  телефоне, со значками студий. Место под строку источника держится и без
  неё, чтобы список не прыгал при смене озвучки.
- **Под главной кнопкой** — тихая строка «AniLiberty, осталось 12 мин ›» со значком микрофона:
  в какой озвучке пойдёт серия; нажатие — выбор озвучки. Заметки
  администрации («материал лицензирован») не показываются: серий нет —
  это говорит главная кнопка («Серий нет»).
- «Рекомендуем также» — обычная полка без подложки-карточки.

### Нижняя панель

**Как у оригинала** (Material 3; решение владельца 2026-11-25 после
сравнения рядом: «нормально выглядит только у оригинала»). Четыре пункта,
значок 24 над подписью `caption` с разрядкой 0,03em. Панель —
`surface-raised` (на ступень светлее фона), без кромки; высота **80** плюс
`--safe-bottom`; `--z-header`. Неактивный — контурный значок и подпись
`text-secondary` (у оригинала тусклее, но наш порог контраста для 12 px
этого не пускает). **Текущий — значок Fill цвета `text` на пилюле 64×32
цветом `nav-indicator`** (приглушённый лиловый оригинала, `#494458`;
в светлой теме `#e2dcf0`), подпись жирная (700). Пилюля раскрывается от
центра (`clip-path`) за `dur-in`. Нажатие — значок `scale(0.9)` за
`dur-fast`; повторное нажатие на текущий пункт прокручивает экран к началу.
Прежняя панель (56, фон `bg`, пилюля `active`) отклонена.

### Телефон: перенятое у оригинала (2026-11-25)

По `docs/ux/ORIGINAL-COMPARE.md` и макетам, только до 720:

- **«Обзор».** Подпись баннера — под кадром (`label-phone` и `meta`), а
  не на градиенте поверх: читается на любой картинке. Заголовка
  «Интересное» и подзаголовков блоков нет.
- **«Показать все»** — цветом `text`, с «›»: переход, а не действие.
- **«Популярное».** Подписи под вкладками нет — она повторяла вкладку.
  Номера мест владелец отклонил.
- **Серии.** «Скачать» значком в строке (отменяет для телефона правку
  ADR-018 от 2026-11-09 «под пальцем — в „⋯“»); «⋯» остаётся только у
  серии с состоянием загрузки. Список без подложки, с линией
  `overlay-edge`.
- **Настройки, корень.** Плоский список: значок 24, имя раздела и подпись
  о содержимом, линия только между группами; каретки нет.

### Боковая панель

`surface`, справа `separator`. Пункт — высота 32, `body`, значок 16
Regular, `text-secondary`; наведение — `hover`; текущий — `active`, `text`
и значок Fill. Счётчик (очередь загрузок) — `caption` справа, пока не ноль.
Заголовок группы — `meta` `text-secondary`.

### «Назад»

**На телефоне одна форма — стрелка 24 в цели 44, без слова.** На герое
(релиз, профиль, коллекция) — плавающая: `surface-raised`, тень 2,
`--z-float`. Ушёл герой — её сменяет строка `collapsed-bar`: «назад» и
название на `bg`, высота 44 + `--safe-top`; она же скрим строки состояния.
Плавающая кнопка над текстом запрещена. На экране со строкой заголовка —
стрелка слева без подложки. На десктопе — ghost-кнопка «Назад» словом.
Доступное имя «Назад» обязательно.

### Шапка профиля

**Раскладка (2026-11-22, третья).** От 720 шапка — полоса: слева человек
(аватар 96, с обложкой заходит на неё; имя, статус, сводка, роли), справа
одним рядом соцсети, друзья и действие у правого края; обложка 140 над
обоими. **Сводка профиля без обложки помещается в окно 1440×900 без
прокрутки** — поля карточек сводки `space-4`, превью оценок — три строки,
постеры «Смотрел недавно» до 100. **Правка своего профиля — в профиле**:
«Редактировать» в шапке открывает редактор на месте содержимого, «Готово»
перечитывает профиль; в настройках раздела «Профиль» нет. Редактор —
строками настроек (вариант П3 из макетов, 2026-11-22): подпись слева
(9rem), значение правится на месте, строка 44. Рамки у значения нет —
подложка `surface-card-inner` под мышью, в фокусе фон `bg` и кромка
`border-focus`; приставка адреса («vk.com/», «t.me/») — текстом
`text-secondary` перед значением, вводится только имя страницы. «О себе» и
«Соцсети» — отдельные карточки, соцсети не свёрнуты. Статус и соцсети
сохраняются по уходу фокуса, никнейм — кнопкой «Сменить» в своей строке
(активна, когда значение изменено). На телефоне подпись встаёт над
значением. Отклонено: поля с подписью сверху («не красивее»), форма
«подпись 160 / поле 420» («больше, а не лучше»). Уже 1000
правая часть встаёт рядом под шапкой. Вкладки и содержимое — во всю ширину
страницы. Колонка человека слева (вариант А) отклонена: у большинства
профилей нет ни обложки, ни статуса, и колонка стояла полупустой.

**Сводка — резиновая сетка карточек.** Не колонки с правилами «кто с кем в
паре», а перенос с ростом (`flex-wrap` + `flex-grow`): у карточки есть
наименьшая ширина и вес — «Списки» 300 / 1, «Вкусы» 330 / 1, «Динамика»
400 / 2, «Последние оценки» 320 / 1, «Смотрел недавно» 400 / 2; ряд
набирается, пока карточки помещаются, и растягивает их до края. **Ряд
сводки всегда доходит до правого края** — дыр и полупустых рядов нет ни на
какой ширине (следит проверка профиля). Плитки показателей — своим рядом.
«Вкусы» — **пятиугольник** (вариант Р3 из макетов, 2026-11-22): оси —
три жанра, аудитория и тематика (столько отдаёт API у каждого профиля со
вкусами); у вершины название `text` и доля `text-secondary`, обе 12.
Сетка и оси `separator`, фигура — `accent-solid` четвертью плотности с
контуром `accent-text`. Масштаб от нуля до наибольшей доли профиля.
Подписи рядом с фигурой нет — владелец её убрал. Меньше трёх осей —
вкусы чипами. Отклонено: строки с полосами, чипы, кольца, облако, процент
совпадения (из пяти слов честной формулы нет).
«Последние оценки» — четыре строки и «Все ›» на вкладку; «Смотрел недавно»
— один ряд постеров (от 84, до 160) и «Все ›». Закрытый профиль — карточка
во всю ширину высотой от 280: значок, «Профиль закрыт», причина. «Оценки»
на своей вкладке — колонками от 340. «Комментарии» — **карточками по релизу**
`surface-card` `lg`, одной колонкой во всю ширину содержимого (в колонках
по 420 карточка занимала полстраницы); текст реплики не шире 80ch: слева постер релиза 80 (56 на телефоне),
справа название релиза своим лицом 600 и «3 комментария» `meta`, под ними
все реплики человека к этому релизу. Реплика — текст «облаком»
(`surface-card-inner`, верхний левый угол `sm`, остальные `lg`, цвет
`text`), под ним одной строкой `meta`: дата, метка «на N серии», справа
голоса и «Ответить». Аватара и имени автора нет — вся вкладка его.
«Оценки» — весь список с догрузкой и порядком (новые, старые, по звёздам),
а не превью из ответа профиля.
Вкладки «История» у профиля нет: её заменяет карточка «Смотрел недавно»
на сводке, а «Показать все ›» в ней (только у себя) ведёт в «Списки».

**Догрузка и переход — два разных действия с разными словами.** «Показать
ещё» догружает список на месте: компонент `LoadMore` — кнопка secondary по
центру под списком, по ширине подписи, на её месте «Загрузка…» (высота
блока не меняется). **Кнопки нет, когда показано всё**: признаку «есть
ещё» от API верить нельзя, поэтому лента заглядывает на страницу вперёд
(`profile_blocks::feed`) и показывает кнопку, только если следующая
страница не пуста; у друзей — по счётчику профиля. «Показать все ›» —
переход к полному списку: `section-action` в шапке блока. Других подписей
(«Все», «Ещё», «Загрузить ещё») у этих действий нет.

Аватар 64 с точкой присутствия 12 `success-solid` и кольцом цвета фона; имя
— `title` Manrope; статус — `body`; сводка — `meta`. Друзья — компактная кнопка под сводкой:
веер из трёх аватаров 24 и «14 друзей ›», ширина по содержимому (на
телефоне — высота 44), во всю ширину она не растягивается. Кнопка ничего
не раскрывает на месте: она открывает вкладку «Друзья» — люди плитками
`surface-card` колонками от 240 (аватар 40, логин, число друзей, «в сети»),
догрузка кнопкой «Показать ещё». Действие справа
— по отношению: «Изменить» (secondary), «В друзья» (primary), «Заявка
отправлена» (ghost, отмена в «⋯»).

### Таблица

Длинные однородные списки с колонками для сравнения. **«Загрузки» —
не таблица и не две вкладки** (2026-11-22): один список, **группами по
релизу**, во всю ширину содержимого (плитки серий добирают колонки сами;
предел 960 остался только у плеера скачанного). В группе вместе — скачанные серии и те, что ещё
не стали файлом (ждут, качаются, упали): вкладок «Очередь» и «Скачано» нет,
докачавшуюся серию не ищут на другом экране. Ключ группы — номер релиза (у
подложенных вручную — имя каталога); в очередь серия ставится с названием
релиза без «— N серия», иначе ядро разводит серии по каталогам. Группа —
карточка `lg`: шапка с постером 56 (40 на телефоне), названием и итогом
`meta` — первой озвучка: «AniLibria · 5 серий · 1,2 ГБ · загружается 2»
(имя озвучки хранит запись очереди; у старых записей — из справочника), полоса группы — пока в ней
что-то качается; **постер и название ведут к релизу**, сворачивает группу
своя кнопка-каретка; справа «Смотреть» (с первой скачанной) и «⋯» (к релизу,
повторить упавшие, удалить все — с подтверждением строкой). Шапка
сворачивает группу; группы с идущей загрузкой — наверху. **Серии —
плитки на своей подложке** `surface-card-inner`, `md`, зазор `space-2`:
без подложки они сливались. Скачанная — вся плитка «смотреть» (номер 600,
под ним размер `caption` `text-secondary` — в одну строку он резался) и
корзина; не ставшая файлом — значок состояния, номер,
фраза состояния, полоса 3 по нижней кромке, одно действие значком и «⋯»,
ширина — две колонки. От 720 плитки колонками от 220, на телефоне —
столбиком. Удаление файла снимает и запись очереди. Над списком — итог
`meta` и ряд управления: поиск, порядок (недавние, название, размер),
«Повторить упавшие», «Открыть папку» на десктопе.
**Серия на странице релиза показывает своё состояние на диске** — значок
и слово на месте кнопки «Скачать», в покое: «Скачана» (`success-text`),
«42 %», «В очереди», «Не скачалась» (`danger-text`); учитывается выбранная
озвучка и источник.
Контур `separator`, радиус
`md`; строка 36, отступ ячейки `space-3`; заголовок `meta`
`text-secondary`; сортируемый столбец — кнопка с `aria-sort`; числа
`numeric` по правому краю; наведение — `hover`; действия строки — справа.

**На телефоне (≤ 719) таблицы нет** — колонки на 360 px рвут заголовки
посреди слова. Каждая запись — строка группы: название `item-phone` в одну
строку, под ним состояние и числа одной фразой `meta` («Загружается ·
2,1 МБ/с · осталось 3 мин»), полоса прогресса 4 px во всю ширину строки,
справа одно действие — кнопка-значок в цели 44; остальные — в «⋯».

### Состояния списка

Четыре, и каждое обязано быть на каждом экране с выдачей:

1. **загрузка** — скелетоны `hover` формы карточек (и углы те же: постер —
   своей ступенью, аватар и чип — пилюлей), только на первую
   страницу; пульсируют непрозрачностью 1 → 0.55 с полупериодом `dur-pulse`;
   догрузка — строка состояния под списком; скелетон стоит с первого
   кадра экрана, а не после загрузки вкладок;
2. **пусто** — той же семьи и того же масштаба, что приглашение войти:
   **без подложки** (карточкой посреди пустого окна она читалась как
   недогруженный блок), по центру места на трети экрана, значок того, что
   здесь будет, 24 `text-secondary` в круге 56 на `hover` (нейтрально —
   акцент у кнопки), заголовок `xl`, одна фраза `meta` `text-secondary`
   (40ch), одно действие туда, где не пусто. Внутри блока (комментарии,
   вкладка профиля, полка) — `compact`: круг 40, заголовок `md`, без
   отступа сверху. Пустота говорит про себя:
   у каждого списка свой заголовок и как туда попадают, а не общее
   «Список пуст»;
   смена — кроссфейдом: снятая заготовка растворяется на своём месте за
   `dur-exit-fade` (`--ease-exit`), а то, что её сменило — данные, пустота
   или ошибка, — проявляется одновременно за `dur-fade`;
3. **ошибка** — `accent-surface`: значок `warning` и заголовок
   `accent-text-strong`, текст `text`, «Повторить» — primary (danger на той
   же подложке теряет форму). **Ошибка заменяет пустоту, а не стоит
   рядом;** технический текст не показывается;
4. **нет сети** — плашка каркаса под шапкой: `surface-card-inner`, значок
   `wifi-slash` `warning-text`, «Нет связи с сервером», «Повторить». Про
   кэш плашка не говорит — она не знает, есть ли он у экрана: есть —
   экран показывает его, нет — состояние ошибки, и «показываем
   сохранённое» над ним было неправдой.

**Приглашение войти** (`SignInInvite`, фаза 9 `docs/ux/`) — не пятое
состояние, а первый кадр личного раздела без входа («Списки», коллекции в
них, свой «Профиль»). Без подложки, по центру области на 14vh от верха:
круг 56 `accent-surface` со значком раздела 24 `accent-text-strong`,
заголовок `xl` о том, что здесь будет («Здесь будут ваши списки»), одна
фраза `text-secondary` до 36ch, две кнопки рядом — «Войти» (primary) и
«Создать аккаунт» (secondary, сразу форма регистрации). Серая плашка
«Нужен вход» в углу пустого экрана говорила «здесь ничего нет».

Итог выдачи без общего числа — нижней границей: «Более 25 релизов», а
когда выдача кончилась — «7 релизов». «Показано N, есть ещё» — язык
устройства списка, не человека.

Закрываемая подсказка (`Hint`) — `surface-card`, значок `info` 20
`text-muted`, текст `meta`, «✕»; до ответа ядра не показывается, закрытая
не возвращается.

## Do's and Don'ts

Это не общие советы, а решения, добытые замерами в этом приложении.

**Делай**

- Проверяй контраст расчётом APCA; при споре с красотой побеждает расчёт, и
  решение записывается сюда.
- Обращайся к роли (`hover`), а не к шагу шкалы (`gray-4`).
- Клади нажимаемое на подложку на шаг выше контейнера.
- Резервируй место под картинку (`aspect-ratio`) до её загрузки.
- Показывай кэш мгновенно, обновляй тихо.
- Приподнимай слои сразу и тенью, и сменой поверхности.
- Отменяй, а не подтверждай: у обратимого действия тост с «Отменить».
- Держи частое на виду, редкое — в «⋯».

**Не делай**

- **Не пиши литералы цвета, размеров и `z-index`** — только роли и токены.
- **Не набирай текст цветом `text-muted`** и не опускайся ниже 12 px.
- **Не давай 700 никому, кроме `display`**, и не заводи пятую
  насыщенность или пятое скругление интерфейса.
- **Не ставь на карточку больше двух фактов** и не повторяй один значок для
  двух смыслов (звезда — оценка, сердце — избранное).
- **Не переноси ряд управления на вторую строку** — прокручивай его.
- **Не показывай ошибку рядом с пустым состоянием** и не показывай
  технический текст ошибки.
- **Не обводи нажимаемое рамкой** и не давай кнопке-значку подложку в покое.
- **Не подсвечивай фокус текстового поля красным:** красная рамка у поля
  значит ошибку.
- **Не верстай таблицу на телефоне** и не ставь родной `<select>`.
- **Не складывай одинаковые тосты стопкой.**
- **Не прячь частое действие за правым кликом:** у карточки под мышью
  кнопки «в список» и «⋯» видны по наведению.
- **Не путай линии:** `separator` не обводит всплывающее, `overlay-edge` не
  делит содержимое.
- **Не красней «где я»:** текущий раздел, вкладка, вид — нейтральны.
- **Не рисуй черту слева** у карточек, строк и плашек.
- **Не вставляй новое над видимой областью** — в WebKit нет scroll
  anchoring.
- **Не растворяй экран в экран и не анимируй перестроение списка.**
  Исключение — перелёт постера (см. «Движение»).
- **Не ставь `backdrop-filter` поверх непрозрачного фона.**
- **Не показывай счётчики выдачи и «страница N из M»** — API их не
  заполняет (`total_page_count` у `/filter` всегда 0). Исключения —
  коллекции и итог, который ответ отдал честно (список профиля): тогда
  «N всего», а без честного итога — «загружено N».
- **Не читай флаги запрета релиза.** Пришли данные — показываем.
- **Не восстанавливай прокрутку одними пикселями** — нужен якорь на
  элементе; **не строй ничего на `window.scrollY`** — прокручивается экран.
- **Не оставляй плавающую кнопку над текстом.** Ушёл герой — пришла строка.
- **Не привязывай плотность сетки и шкалу текста к `pointer: coarse`** —
  только к ширине окна.

## Выбор и состояние

Одно правило на всё, что бывает «выбранным»:

| Что выбрано | Как показано | Где |
|---|---|---|
| **Где я** — раздел, вкладка, вид | нейтрально: `active` и `text`; значок — Fill | боковая и нижняя панели, вкладки, `Segmented` |
| **Что применено** — значение, меняющее выдачу | тонированно: `accent-surface` и `accent-text`, галочка 12 | чипы фильтра, вариант в списке выбора, озвучка, выбранное в окне плеера |
| **Моё** — своя отметка | Fill значка и цвет смысла | оценка `warning-text`, голос `success-text`/`danger-text`, избранное `on-image` на обложке, `text` на странице релиза (жёлтый — только оценка) |
| **Текущий элемент последовательности** | `surface-card-inner` на строке и «▶» Fill | текущая серия, «Вы здесь» в связанных; в расписании — микро-бейдж «Сегодня» |

- Красный никогда не обозначает «где я»: он значит действие или
  применённое условие.
- Выделение текста — `selection` (шаг 5 красной шкалы), текст остаётся
  `text`.
- Наведение — не выбор: выбранное под курсором остаётся выбранным.

## Движение

Вход — замедление `--ease` `cubic-bezier(0.2, 0, 0, 1)`, уход — ускорение
`--ease-exit` `cubic-bezier(0.3, 0, 1, 1)` и короче входа примерно на
треть.

| Токен | Значение | Где |
|---|---|---|
| `--dur-fast` | 110 мс | наведение, нажатие, переключатель, появление действий на постере |
| `--dur-in` | 180 мс | меню и поповер, тост, переезд индикатора вкладок и бегунка |
| `--dur-fade` | 200 мс | появление содержимого вместо заготовки, автоскрытие панели плеера |
| `--dur-size` | 280 мс | шторка снизу, размер панели, «Подробнее», потолок перелёта постера |
| `--dur-slow` | 360 мс | смена темы |
| `--dur-image` | 300 мс | проявление загрузившейся картинки (`FadeImage`): постеры, обложки, баннеры, кадры, аватары; фон релиза — `dur-slow` |
| `--dur-exit` | 120 мс | уход меню |
| `--dur-exit-fade` | 140 мс | уход шторки |
| `--dur-pulse` | 1400 мс | полупериод пульса скелетона |

- **Нажатие отвечает формой:** кнопка и постер — `scale(0.97)`, значок
  нижней панели — `scale(0.9)`. Цвет нажатия (`active`) — вместе с этим.
- **Картинка проявляется, а не выскакивает:** до загрузки прозрачна на
  подложке своего места, после `decode()` — `opacity` за `dur-image`.
  Загруженная к монтированию (кэш, возврат на экран) стоит сразу, без
  проявления; без движения правила прозрачности нет вовсе.
- **Содержимое сменяет заготовку кроссфейдом:** копия заготовки
  растворяется на своём месте за `dur-exit-fade` (`use:skeleton`), а
  содержимое одновременно, без задержки, проявляется за `dur-fade`
  (`use:arrive`) — пустых кадров между ними нет.
  Только когда перед этим была видна заготовка: данные из кэша, возврат на
  экран и догрузка страницы появляются сразу. Анимация из скрипта (WAAPI),
  а не правило CSS: правило перезапускалось бы при каждом выходе экрана из
  `display: none`.
- **Ничего не сдвигает экран после первого кадра.** «Обзор» держит
  остальное невидимым (место сохраняется), пока не ответила полка
  «Продолжить»; число, которого ещё нет, не показывается нулём
  («Комментарии» без счётчика до ответа).
- **Индикатор переезжает, а не мигает:** подчёркивание полосы вкладок и
  бегунок `Segmented`.
- `popover` и `<dialog>` остаются на экране на время ухода через
  `transition-behavior: allow-discrete`; где `overlay` не поддержан, уход
  мгновенный.
- **Экран в экран — только вход, направлением:** вглубь — справа на
  `space-6`, назад — слева, `dur-size`; между разделами — со стороны пункта
  меню на `space-4`, `dur-in`; всё `--ease`, `translate` и `opacity`
  (композитор), не `left`/`top`. Ухода нет — прежний экран исчезает сразу.
  С клавиатуры и из меню (⌘1…9, ⌘[, ⌘K, ⌘,) экран встаёт без анимации:
  сочетания жмут десятки раз в день. Плавающее на экране (`.release-reroll`)
  проявляется, когда экран встал: во время сдвига `fixed` привязан к экрану.
- Не анимируются: перестроение списка, всё, что двигает содержимое под
  курсором.
- **Одно исключение — перелёт постера** из карточки на страницу релиза:
  `document.startViewTransition()` и `view-transition-name` на постере,
  корень без снимка, не дольше `dur-size`; замерена цена — больше кадра на
  экране с двумя сотнями карточек, и отключаем.
- `prefers-reduced-motion: reduce` обнуляет всё, кроме индикаторов
  прогресса; пульса скелетона нет.

## Иконки

Набор — **Phosphor Icons** (`@phosphor-icons/core`, MIT, сетка 256).
Выбран вместо Radix Icons за три вещи: тоньше и спокойнее линия; у каждого
значка есть **пара контур / заливка** (у Radix залитых почти нет — правило
«выбранное залито» было невыполнимо); сетка 256 ложится в 12/16/20/24 без
дробных пикселей, а 15×15 Radix мылилась в 16 и 20. Инлайновый SVG с
`fill="currentColor"`: внешние шрифты и скрипты запрещены CSP. Эмодзи
(⛶ ↓ ✓ ★) запрещены — они рисуются шрифтом системы.

**Начертание зависит от размера** — оптическая компенсация:

| Токен | Размер | Начертание | Где |
|---|---|---|---|
| `--icon-xs` | 12 | Regular / Fill | внутри `caption`/`meta`: звезда оценки, галочка меню, каретка |
| `--icon-sm` | 16 | Regular | в строке текста, в кнопке с подписью, в пункте боковой панели |
| `--icon-md` | 20 | Light | одиночный значок под мышью, плитка, подсказка |
| `--icon-lg` | 24 | Light | пальцевая цель 44: шапка телефона, нижняя панель, шторка, плеер |

- **Fill — только состояние «выбрано / включено»:** текущий раздел,
  избранное, своя оценка, свой голос, пауза/воспроизведение. Исключение —
  крупные ⏮ ⏭ в центре кадра плеера на телефоне: над видео без подложки
  контур теряется.
- Цвет значка — цвет соседнего текста; одиночный значок-факт и пустая
  звезда — `text-muted`.
- Размер — только токеном. Значок не крупнее строчных своего текста: внутри
  `caption`/`meta` — 12.
- Новый значок берётся из Phosphor тремя путями (Regular, Light, Fill);
  значки других наборов не смешиваются.

## Прикосновение

Всё, чего на маке не видно.

- **Цель удваивается.** При `pointer: coarse` высота кнопок, строк и
  пунктов навигации — 44; значок в ней — 24.
- **Наведения нет.** Всё, что появлялось по наведению, на телефоне видно
  всегда или открывается долгим нажатием — той же шторкой, что правый клик.
  Каждое правило `:hover` живёт под `@media (hover: hover)`
  (`checkTouchFeedback`).
- **Нажатие рисуем сами:** `-webkit-tap-highlight-color: transparent` и
  `:active` у всего нажимаемого.
- **Вложенная прокрутка запрещена:** список серий на телефоне — обычная
  секция страницы.
- **Три колонки становятся одной** в порядке: постер и главная кнопка,
  факты, описание, серии, кадры, связанное. Панель условий — шторка с
  «Показать».
- **Телефонная шкала текста** — по ширине ≤ 719 (таблица в «Typography»).
  `pointer: coarse` на широком экране (планшет) поднимает только `caption`
  и `meta` до 12 и 14.
- **Безопасные области** — из `--safe-top/-right/-bottom/-left`, которые
  подставляет хозяин вебвью (`MainActivity.kt`); `env()` — значение по
  умолчанию. Экран без шапки прокручивается под строку состояния только со
  скримом `bg` → прозрачный высотой `--safe-top` + 8 px.
- **Плавающее уступает место строке:** под плавающей кнопкой не бывает
  текста на трёх положениях прокрутки; у содержимого под «Ещё случайный» —
  нижний отступ на её высоту.
- **Системная «назад»** перехватывается: стек экранов живёт во фронте.
  Повторное нажатие на текущий пункт нижней панели — к началу экрана.

## Тексты интерфейса

- По-русски; к человеку — на «вы» со строчной: «Здесь появится то, что вы
  смотрели». Кнопка — глагол в инфинитиве: «Смотреть», «Продолжить 7
  серию», «Удалить скачанное», «Повторить».
- Пустота объясняется по причине: «Релиз ещё не вышел», «Источников пока
  нет», «В этой озвучке нет серий».
- Ошибка — что случилось и выход: «Сервер не ответил за 5 секунд.
  Возможно, зеркало API недоступно.» + «Повторить». Имя поля, тип ошибки,
  текст исключения — никогда.
- Тост — прошедшее время: «Добавлено в «Смотрю»», «Сохранено».

## Данные и пустота

Почти всё, что показывает интерфейс, приходит из чужого API с известными
пробелами.

- Карточка из поиска беднее карточки из каталога (40 полей против 76) —
  часть бейджей на выдаче поиска отсутствует, и это показывается честно, а
  не пустыми местами.
- Источник, у которого нерабочность записана в названии («Sovet (не
  работает)»), не выбирается автоматически и помечается.
- Прогресс просмотра в секундах — локальный: API отдаёт только номер серии.
