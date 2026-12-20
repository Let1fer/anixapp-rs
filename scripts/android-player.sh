#!/usr/bin/env bash
# Самопроверка плеера на Android-эмуляторе с настоящими касаниями
# (docs/PLAYER.md, этап 3).
#
#   scripts/android-player.sh                 сборка, установка, прогон набора player
#   scripts/android-player.sh --no-build      без сборки — последний APK
#   AVD=Nexus_5_API_33 scripts/android-player.sh   другой эмулятор
#   ONLY=player,release scripts/android-player.sh  другой набор
#   SHOW=1 scripts/android-player.sh          эмулятор с окном (по умолчанию -no-window)
#   ONLY=Shots scripts/android-player.sh      снимки экранов для дизайна → target/shots/
#   scripts/android-player.sh --release       релиз, подписанный отладочным ключом,
#                                             живой kodik (фикстуры в релизе нет)
#
# Проверки на странице просят касания строками `adb: input …` в логе;
# скрипт выполняет их через `adb shell` и пишет вывод в тот же лог —
# так полный экран получает настоящий жест. Лог — target/android-player.log.
# Код выхода: 0 — FAIL нет, 1 — есть, 2 — прогон не состоялся.
#
# Эмулятор поднимается заново, если его нет: простоявший часы теряет сеть.
# Тяжёлые прогоны — по очереди: сборка Android и десктопный смок вместе не
# помещаются в память.

set -u
root=$(git rev-parse --show-toplevel) || exit 2
build=1
release=""
for arg in "$@"; do
  case "$arg" in
    --no-build) build="" ;;
    --release) release=1 ;;
    -h | --help) sed -n '2,17p' "$0"; exit 0 ;;
    *) echo "неизвестный ключ: $arg" >&2; exit 2 ;;
  esac
done

export JAVA_HOME=${JAVA_HOME:-/opt/homebrew/opt/openjdk@21}
export ANDROID_HOME=${ANDROID_HOME:-$HOME/Library/Android/sdk}
export NDK_HOME=${NDK_HOME:-$ANDROID_HOME/ndk/26.3.11579264}
adb=$ANDROID_HOME/platform-tools/adb
avd=${AVD:-Phone_2640x1200_API_35}
only=${ONLY:-player}
log=$root/target/android-player.log
apk=$root/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
query="smoke=1&adb=1&only=$only"
if [ -n "$release" ]; then
  apk=$root/target/app-release-signed.apk
  # В релизе фикстуры нет: видео — живой kodik.
  query="$query&net=1"
fi
mkdir -p "$root/target"
: >"$log"

if [ -n "$build" ]; then
  echo "сборка: набор $only"
  config='{"app":{"windows":[{"label":"main","title":"AnixApp","url":"index.html?'"$query"'","width":1280,"height":800,"minWidth":380,"minHeight":560,"resizable":true,"fullscreen":false}]}}'
  mode=--debug
  [ -n "$release" ] && mode=""
  if ! (cd "$root/src-tauri" && cargo tauri android build $mode --target aarch64 --config "$config") >>"$log" 2>&1; then
    echo "сборка упала — $log" >&2
    exit 2
  fi
  if [ -n "$release" ]; then
    unsigned=$root/src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk
    "$ANDROID_HOME/build-tools/35.0.1/apksigner" sign --ks "$HOME/.android/debug.keystore" \
      --ks-pass pass:android --ks-key-alias androiddebugkey --key-pass pass:android \
      --out "$apk" "$unsigned" >>"$log" 2>&1 || { echo "подпись не удалась" >&2; exit 2; }
  fi
fi
[ -f "$apk" ] || { echo "нет APK: $apk" >&2; exit 2; }

if ! "$adb" get-state >/dev/null 2>&1; then
  echo "эмулятор $avd: поднимаю заново"
  # Лог эмулятора — в файл: он падает молча (например, «Not enough disk
  # space»), и без лога скрипт ждал бы устройство вечно.
  # Без окна: касания идут через adb, а окно эмулятора только мелькает
  # поверх работы. `SHOW=1` — посмотреть глазами.
  window_flag=(-no-window)
  if [ -n "${SHOW:-}" ]; then window_flag=(); fi
  "$ANDROID_HOME/emulator/emulator" -avd "$avd" -no-snapshot-load -no-audio ${window_flag[@]+"${window_flag[@]}"} >"$root/target/emulator.log" 2>&1 &
  emulator=$!
  waited=0
  until [ "$("$adb" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ]; do
    if ! kill -0 "$emulator" 2>/dev/null; then
      echo "эмулятор не поднялся:" >&2
      grep -E 'FATAL|ERROR|Error' "$root/target/emulator.log" | head -5 >&2
      exit 2
    fi
    if [ "$waited" -gt 300 ]; then echo "эмулятор не загрузился за 5 минут" >&2; exit 2; fi
    sleep 3
    waited=$((waited + 3))
  done
fi

# Отладочный APK весит сотни мегабайт: на маленьком эмуляторе поверх
# старой установки он не помещается — тогда ставим начисто.
if ! "$adb" install -r "$apk" >>"$log" 2>&1; then
  if grep -q INSUFFICIENT_STORAGE "$log"; then
    "$adb" uninstall com.anixapp.rs >>"$log" 2>&1
    "$adb" install "$apk" >>"$log" 2>&1 || { echo "установка не удалась — $log" >&2; exit 2; }
  else
    echo "установка не удалась — $log" >&2
    exit 2
  fi
fi
# Подсказка системы «Полноэкранный режим — проведите вниз» при первом входе
# в иммерсивный режим — отдельное окно поверх приложения: она забирает
# свайп и первую «назад». У пользователя она бывает один раз; прогону она
# только мешает.
"$adb" shell settings put secure immersive_mode_confirmations confirmed
"$adb" logcat -c
"$adb" shell am start -n com.anixapp.rs/.MainActivity >/dev/null
started=$(date +%s)
echo "прогон на $("$adb" shell getprop ro.product.model | tr -d '\r'), лог $log"

# Просьбы страницы выполняются по одной, в порядке прихода. Разрешены
# только ввод, окно и запуск своей активити.
finished=""
exec 3< <("$adb" logcat -v brief 2>/dev/null)
reader=$!
while IFS= read -r line <&3; do
  case "$line" in
    *"[ui]"* | *"[host]"*) echo "$line" >>"$log" ;;
    *) continue ;;
  esac
  case "$line" in
    *"[ui] adb: "*)
      command=${line#*\[ui\] adb: }
      command=${command%$'\r'}
      case "$command" in
        "input "* | "dumpsys window"* | "am start -n com.anixapp.rs/"*)
          echo "  выполняю: $command" >>"$log"
          "$adb" shell "$command" 2>&1 | sed 's/^/    > /' >>"$log"
          ;;
        # Снимок экрана для дизайна: `shot <имя>` → target/shots/<имя>.png.
        # Имя — только [a-z0-9-], иначе отказ: строка приходит со страницы.
        "shot "*)
          name=${command#shot }
          if [[ "$name" =~ ^[a-z0-9-]+$ ]]; then
            mkdir -p "$root/target/shots"
            "$adb" exec-out screencap -p >"$root/target/shots/$name.png" 2>>"$log"
            echo "  снимок: target/shots/$name.png" >>"$log"
          else
            echo "  отклонено (имя снимка): $command" >>"$log"
          fi
          ;;
        *) echo "  отклонено: $command" >>"$log" ;;
      esac
      ;;
    *"самопроверка завершена"*) finished=1; break ;;
  esac
  if [ $(($(date +%s) - started)) -gt 1500 ]; then break; fi
done
kill "$reader" 2>/dev/null
exec 3<&-
# Сырой logcat целиком — для разбора того, что не дошло до лога страницы.
"$adb" logcat -d >"$root/target/android-logcat.txt" 2>/dev/null

elapsed=$(($(date +%s) - started))
fails=$(grep -c '\[ui\] FAIL' "$log")
oks=$(grep -c '\[ui\] OK' "$log")
echo "время: $((elapsed / 60)) мин $((elapsed % 60)) с; OK $oks, FAIL $fails"
grep -E '\[ui\] (FAIL|замер A)|\[host\]' "$log" | sed 's/.*\] //' | head -40
[ -n "$finished" ] || { echo "прогон не дошёл до конца — смотри $log" >&2; exit 2; }
[ "$fails" -eq 0 ] || exit 1
exit 0
