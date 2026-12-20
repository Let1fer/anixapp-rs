# Фикстура видео для самопроверки плеера

60 секунд HLS в MPEG-TS, два качества (720p и 360p), сегменты по 4 с с
ключевым кадром на каждой границе — как у kodik, у которого сегменты
качеств совпадают (замер K1). Картинка `testsrc2`, звук — синус 440 Гц.

Отдаётся подставным «CDN» на `127.0.0.1` (`crates/anix-proxy/src/fixture.rs`)
через обычный прокси; вшивается в отладочную сборку
(`src-tauri/src/fixture.rs`). Лежит в git — решение пользователя
(`docs/PLAYER.md`, вопрос 9).

Пересобрать (имена файлов должны остаться прежними — их перечисляет
`src-tauri/src/fixture.rs`):

```sh
cd harness/fixtures/hls && rm -rf 720 360
for q in 720:1280:110k 360:640:40k; do
  IFS=: read h w br <<<"$q"; mkdir -p $h
  ffmpeg -loglevel error -y \
    -f lavfi -i "testsrc2=size=${w}x${h}:rate=24:duration=60" \
    -f lavfi -i "sine=frequency=440:sample_rate=22050:duration=60" \
    -c:v libx264 -profile:v main -preset veryslow -b:v $br -maxrate $br -bufsize $br \
    -g 96 -keyint_min 96 -sc_threshold 0 -pix_fmt yuv420p \
    -c:a aac -b:a 24k -ac 1 \
    -f hls -hls_time 4 -hls_playlist_type vod \
    -hls_segment_filename "$h/seg%02d.ts" $h/index.m3u8
done
```
