#!/usr/bin/env bash
# Самопроверка в окне — одной командой (CLAUDE.md, ADR-016).
#
#   scripts/smoke.sh                  ответы API из кассеты — по умолчанию
#   scripts/smoke.sh --live           живое API и видео: проверка дрейфа API
#   scripts/smoke.sh --record         живое API, кассета перезаписывается
#   scripts/smoke.sh --only=release   набор проверок, через запятую
#   scripts/smoke.sh --keep           окно остаётся открытым — смотреть глазами
#   scripts/smoke.sh --show           окно на экране и настоящий полный экран
#                                     (по умолчанию прогон тихий: окно за краем
#                                     экрана, без фокуса и Dock, src-tauri/src/quiet.rs)
#   scripts/smoke.sh --manual=player  ручной стенд плеера (замеры M2, M3 из docs/PLAYER.md)
#   scripts/smoke.sh --manual=panel   ручной проход по своей панели (docs/PLAYER-MANUAL.md)
#
# Лог — target/smoke.log (или SMOKE_LOG=...). Код выхода: 0 — FAIL нет,
# 1 — есть FAIL, 2 — прогон не состоялся или фронт не собрался (тогда
# проверялся прежний бандл, и зелёный результат ничего не значит).

set -u

root=$(git rev-parse --show-toplevel) || exit 2
mode=replay
only=""
keep=""
show=""
manual=""
for arg in "$@"; do
  case "$arg" in
    --live) mode=live ;;
    --record) mode=record ;;
    --only=*) only=${arg#--only=} ;;
    --keep) keep=1 ;;
    --show) show=1 ;;
    --manual=*) manual=${arg#--manual=} ;;
    -h | --help)
      sed -n '2,15p' "$0"
      exit 0
      ;;
    *)
      echo "неизвестный ключ: $arg (см. --help)" >&2
      exit 2
      ;;
  esac
done

log=${SMOKE_LOG:-$root/target/smoke.log}
cassette=$root/harness/cassette

# Без входа всегда: прогон не должен ни читать настоящий токен, ни писать
# в secrets.json, а кассета с токеном и не включается — личные ответы на
# диск не пишутся.
export ANIX_SECRETS=off
# Окно прогона перекрыто терминалом, и WebKit тормозит ему таймеры до раза
# в секунду; ANIX_SMOKE снимает торможение (`src-tauri/src/throttling.rs`).
export ANIX_SMOKE=1
# Снимки вебвью режима `--only=capture` (`src-tauri/src/snapshot.rs`).
export ANIX_SNAPSHOT_DIR="$root/target/snapshots"
# Свои настройки и загрузки (`src-tauri/src/lib.rs`, `config_dir`): прогон не
# пишет в настоящий settings.json и в «Загрузки» человека.
export ANIX_CONFIG_DIR="$root/target/smoke-config"
query="smoke=1"
case $mode in
  replay) export ANIX_CASSETTE="replay:$cassette" ;;
  record)
    export ANIX_CASSETTE="record:$cassette"
    query="$query&net=1"
    ;;
  live)
    unset ANIX_CASSETTE
    query="$query&net=1"
    ;;
esac
if [ -n "$only" ]; then query="$query&only=$only"; fi
if [ -n "$keep" ]; then query="$query&keep=1"; fi
# Тихо — всегда, кроме случаев, когда на окно хотят смотреть.
quiet=""
if [ -z "$show" ] && [ -z "$keep" ] && [ -z "$manual" ]; then quiet=1; fi
# Дополнительные флаги страницы для разовых замеров.
if [ -n "${SMOKE_QUERY:-}" ]; then query="$query&$SMOKE_QUERY"; fi
# Ручной стенд: вместо прогона — панель с кнопками, нажимает человек.
# Видео идёт из kodik, поэтому нужна живая сеть. `MANUAL_CLOSE_AFTER` —
# закрыть окно само через столько секунд (проверка самого стенда).
if [ -n "$manual" ]; then
  query="smoke=1&manual=$manual&net=1"
  if [ -n "${MANUAL_CLOSE_AFTER:-}" ]; then query="$query&closeAfter=$MANUAL_CLOSE_AFTER"; fi
fi

# Занятый порт — значит, приложение уже запущено: второй экземпляр упал бы
# на «Address already in use», да и хранилище у них общее.
if command -v lsof >/dev/null 2>&1 && lsof -nP -iTCP:1420 -sTCP:LISTEN >/dev/null 2>&1; then
  echo "порт 1420 занят: закрой запущенное приложение (cargo tauri dev)" >&2
  exit 2
fi

# Спящий дисплей останавливает кадры и анимации, и прогон замирает (CLAUDE.md).
awake=()
if command -v caffeinate >/dev/null 2>&1; then awake=(caffeinate -dimsu); fi

# Тихий прогон: окно создаётся невидимым и без фокуса, а хозяин уводит его
# за край экрана (`quiet.rs`) — на экране оно не мелькает ни на кадр.
config="{\"build\":{\"devUrl\":\"http://localhost:1420/?$query\"}}"
if [ -n "$quiet" ]; then
  export ANIX_QUIET=1
  query="$query&quiet=1"
  config="{\"build\":{\"devUrl\":\"http://localhost:1420/?$query\"},\"app\":{\"windows\":[{\"label\":\"main\",\"title\":\"AnixApp\",\"width\":1280,\"height\":800,\"minWidth\":380,\"minHeight\":560,\"resizable\":true,\"fullscreen\":false,\"visible\":false,\"focus\":false}]}}"
fi

mkdir -p "$(dirname "$log")"
echo "самопроверка: $mode${only:+, набор $only} → $log"
started=$(date +%s)
(
  cd "$root/src-tauri" &&
    ${awake[@]+"${awake[@]}"} cargo tauri dev \
      --config "$config"
) >"$log" 2>&1
elapsed=$(($(date +%s) - started))

# `grep -c` печатает 0 и при отсутствии совпадений — код возврата не нужен.
# Не только `error[E…]`: падение линковщика (`error: linking with …`)
# и любой отказ сборки trunk пишут `error from build pipeline`, а trunk
# всё равно отдаёт прежний бандл — прогон шёл бы на старом коде.
broken=$(grep -cE 'error\[E|error: could not compile|error from build pipeline' "$log")
fails=$(grep -c '\[ui\] FAIL' "$log")
oks=$(grep -c '\[ui\] OK' "$log")
finished=$(grep -c 'самопроверка завершена' "$log")
walked=$(grep -c 'обход вёрстки' "$log")

if [ -n "$manual" ]; then
  echo "ручной стенд: $((elapsed / 60)) мин $((elapsed % 60)) с"
  grep '\[ui\] ручной замер:' "$log" | sed 's/.*ручной замер: /  /'
  if [ "$broken" -ne 0 ]; then
    echo "фронт не собрался ($broken ошибок)" >&2
    exit 2
  fi
  exit 0
fi
echo "время: $((elapsed / 60)) мин $((elapsed % 60)) с; OK $oks, FAIL $fails"
grep '\[ui\] FAIL' "$log" | sed 's/.*\[ui\] /  /'
grep -E '\[ui\] (замер|кассета|набор)' "$log" | sed 's/.*\[ui\] /  /' | head -14

if [ "$broken" -ne 0 ]; then
  echo "фронт не собрался ($broken ошибок): проверялся прежний бандл" >&2
  exit 2
fi
if [ "$finished" -eq 0 ]; then
  echo "прогон не дошёл до конца — смотри $log" >&2
  exit 2
fi
# Прогон, прошедший только путь ядра, «зелёный» и пустой: так было, когда
# обход стартовал раньше, чем смонтировался фронт.
if [ "$walked" -eq 0 ]; then
  echo "обхода вёрстки не было — проверялся только путь ядра" >&2
  exit 2
fi
if [ "$fails" -ne 0 ]; then exit 1; fi
exit 0
