//! Снимок вебвью — только для самопроверки (`ANIX_SMOKE=1`).
//!
//! Глядеть на окно скриншотом экрана нельзя: тихий прогон держит окно
//! прозрачным и за чужими окнами (`quiet.rs`). WKWebView умеет отрисовать
//! своё содержимое сам — `takeSnapshotWithConfiguration:completionHandler:`,
//! публичный API WebKit, — и прозрачность окна на снимок не влияет.
//! Снимок нужен для разбора интерфейса (`docs/ux/`): экраны на разных
//! ширинах, рядом с оригиналом. Режим самопроверки `--only=capture`.
//!
//! Обычному пользователю команда недоступна: без `ANIX_SMOKE` — отказ.

use std::path::PathBuf;

/// Каталог снимков: `ANIX_SNAPSHOT_DIR` (его ставит `scripts/smoke.sh` —
/// `target/snapshots`) или временный каталог системы.
fn dir() -> PathBuf {
    std::env::var_os("ANIX_SNAPSHOT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("anix-snapshots"))
}

/// Имя файла — только буквы, цифры, `-` и `_`: путь собирает ядро.
fn safe(name: &str) -> Option<String> {
    let ok = !name.is_empty()
        && name.len() <= 80
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| format!("{name}.png"))
}

/// Снять вебвью окна в PNG. Возвращает путь к файлу.
#[cfg(target_os = "macos")]
pub async fn take(window: &tauri::WebviewWindow, name: &str) -> Result<PathBuf, String> {
    use std::sync::mpsc;

    if !std::env::var("ANIX_SMOKE").is_ok_and(|value| value == "1") {
        return Err("снимок вебвью — только для самопроверки".into());
    }
    let file = safe(name).ok_or("имя снимка: буквы, цифры, «-» и «_»")?;
    let folder = dir();
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let path = folder.join(file);

    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    let target = path.clone();
    window
        .with_webview(move |webview| {
            use block2::RcBlock;
            use objc2::runtime::AnyObject;
            use objc2::{class, msg_send};

            let done = tx.clone();
            // Обработчик завершения — `void (^)(NSImage *, NSError *)`,
            // зовётся на главном потоке.
            let handler = RcBlock::new(move |image: *mut AnyObject, _error: *mut AnyObject| {
                if image.is_null() {
                    let _ = done.send(Err("WebKit не отдал снимок".into()));
                    return;
                }
                // SAFETY: обычные сообщения AppKit/Foundation к живым объектам
                // на главном потоке; байты читаются, пока жив `png`.
                let written = unsafe {
                    let tiff: *mut AnyObject = msg_send![image, TIFFRepresentation];
                    let rep: *mut AnyObject =
                        msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff];
                    if rep.is_null() {
                        Err("снимок не разобрался".to_string())
                    } else {
                        let props: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
                        // NSBitmapImageFileTypePNG = 4.
                        let png: *mut AnyObject =
                            msg_send![rep, representationUsingType: 4usize, properties: props];
                        if png.is_null() {
                            Err("PNG не собрался".to_string())
                        } else {
                            let length: usize = msg_send![png, length];
                            let bytes: *const u8 = msg_send![png, bytes];
                            let data = std::slice::from_raw_parts(bytes, length);
                            std::fs::write(&target, data).map_err(|error| error.to_string())
                        }
                    }
                };
                let _ = done.send(written);
            });
            // SAFETY: `inner()` — живой WKWebView; конфигурация `nil` — снимок
            // видимой области целиком.
            unsafe {
                let wk: *mut AnyObject = webview.inner().cast();
                if wk.is_null() {
                    let _ = tx.send(Err("вебвью нет".into()));
                    return;
                }
                let none: *mut AnyObject = std::ptr::null_mut();
                let _: () = msg_send![wk, takeSnapshotWithConfiguration: none, completionHandler: &*handler];
            }
        })
        .map_err(|error| error.to_string())?;

    tokio::task::spawn_blocking(move || {
        rx.recv_timeout(std::time::Duration::from_secs(10))
            .map_err(|_| "снимок не пришёл за 10 с".to_string())?
    })
    .await
    .map_err(|error| error.to_string())??;
    Ok(path)
}

#[cfg(not(target_os = "macos"))]
pub async fn take(_window: &tauri::WebviewWindow, _name: &str) -> Result<PathBuf, String> {
    Err("снимок вебвью есть только на macOS".into())
}

#[cfg(test)]
mod tests {
    use super::safe;

    #[test]
    fn name_is_a_plain_file_name() {
        assert_eq!(
            safe("release-1440-dark").as_deref(),
            Some("release-1440-dark.png")
        );
        assert_eq!(safe("../etc/passwd"), None);
        assert_eq!(safe("a b"), None);
        assert_eq!(safe(""), None);
    }
}
