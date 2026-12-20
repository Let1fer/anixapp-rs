//! Приложение Tauri: окна, плагины и хендлеры моста.
//!
//! Вся платформенно-зависимая часть живёт здесь; крейты `crates/*` остаются
//! платформенно-нейтральными (см. `docs/ARCHITECTURE.md`).

mod boot_theme;
pub mod bridge;
mod disk;
pub mod downloads;
mod fixture;
mod fullscreen;
#[cfg(desktop)]
mod quiet;
mod refresh;
// Меню и трей — вещи оконные: на мобильных их нет, и `tauri::menu`
// с `tauri::tray` там просто не существуют. Под `desktop` должны быть
// сами модули, а не только места вызова.
#[cfg(target_os = "macos")]
mod menu;
mod presentation;
mod qr_sign_in;
mod snapshot;
pub mod state;
mod throttling;
#[cfg(desktop)]
mod tray;

use tauri::{Emitter, Manager};
use tauri_plugin_deep_link::DeepLinkExt;

use state::App;

/// Событие, по которому фронт открывает нужный экран.
const DEEP_LINK_EVENT: &str = "anix://deep-link";

/// Разбирает ссылку и отдаёт её фронту.
///
/// Разбор живёт в `anix-api`, потому что это семантика Anixart, а не Tauri;
/// здесь только доставка.
fn dispatch_deep_link(app: &tauri::AppHandle, raw: &str) {
    match anix_api::DeepLink::parse(raw) {
        Some(link) => {
            log::info!("переход по ссылке: {link:?}");
            // Сначала отложить, потом сообщить: при холодном старте событие
            // уходит в пустоту, и фронт заберёт ссылку сам, когда поднимется.
            if let Some(state) = app.try_state::<std::sync::Arc<crate::state::App>>() {
                state.stash_link(link);
            }
            if let Err(err) = app.emit(DEEP_LINK_EVENT, link) {
                log::warn!("не удалось доставить ссылку во фронт: {err}");
            }
        }
        // Чужие схемы приходят регулярно (та же VK ID), это не ошибка.
        None => log::debug!("ссылка не распознана: {raw}"),
    }
}

/// Идёт ли самопроверка: `ANIX_SMOKE=1` от `scripts/smoke.sh`.
///
/// На Android переменную приложению не передать — там прогон признаёт
/// отладочная сборка: самопроверка вшивается в её адрес (`?smoke=1`), а
/// релиз крючков не получает никогда.
pub fn smoke_mode() -> bool {
    std::env::var("ANIX_SMOKE").is_ok_and(|value| value == "1")
        || cfg!(all(target_os = "android", debug_assertions))
}

/// Каталог настроек и секретов. Под самопроверкой (`ANIX_SMOKE=1`) — свой,
/// из `ANIX_CONFIG_DIR` (его ставит `scripts/smoke.sh`: `target/smoke-config`):
/// иначе прогон писал в настоящий `settings.json` — историю поиска,
/// порядок каталога, прогресс фикстуры в «Продолжить просмотр» (2026-11-20).
pub(crate) fn config_dir<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> tauri::Result<std::path::PathBuf> {
    use tauri::Manager;
    if let Some(dir) = smoke_config_dir() {
        std::fs::create_dir_all(&dir)?;
        return Ok(dir);
    }
    app.path().app_config_dir()
}

/// Свой каталог самопроверки, если он задан.
pub(crate) fn smoke_config_dir() -> Option<std::path::PathBuf> {
    let smoke = std::env::var("ANIX_SMOKE").is_ok_and(|value| value == "1");
    smoke
        .then(|| std::env::var_os("ANIX_CONFIG_DIR"))
        .flatten()
        .map(std::path::PathBuf::from)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[allow(unused_mut)]
    let mut builder = tauri::Builder::default();

    // Размер и позиция окна между запусками. На мобильных окон в этом смысле нет.
    // В тихом прогоне — нет: он запомнил бы окно за краем экрана, и там же
    // открылся бы обычный запуск.
    #[cfg(desktop)]
    if !quiet::requested() {
        builder = builder.plugin(tauri_plugin_window_state::Builder::default().build());
    }

    builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(presentation::init())
        // Тема до первого кадра: скриптом инициализации окна (этап 11).
        .plugin(boot_theme::BootTheme::default())
        .setup(|app| {
            // Лог нужен и в релизе: без него разбирать жалобу пользователя
            // не по чему. В отладке дублируется в консоль.
            let mut logger = tauri_plugin_log::Builder::default()
                .level(log::LevelFilter::Info)
                // Свои цели вместо стандартных: у плагина в них уже есть LogDir,
                // и без сброса каждая строка попадала бы в файл дважды.
                .clear_targets()
                .target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::LogDir { file_name: None },
                ))
                // Один предыдущий файл: больше нужно редко, а место жалко.
                .max_file_size(2 * 1024 * 1024)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne);
            // На мобильных — всегда: консоли там нет, а стандартный поток
            // приложения система сама кладёт в logcat, и это единственный
            // способ увидеть лог на устройстве, не вынимая файл из
            // приватного каталога (у релизной сборки его не вынуть вовсе:
            // `run-as` работает только с отлаживаемой).
            if cfg!(debug_assertions) || cfg!(mobile) {
                logger = logger.target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::Stdout,
                ));
            }
            app.handle().plugin(logger.build())?;

            // Каталоги приложения знает Tauri, поэтому пути вычисляются здесь,
            // а не в крейте настроек.
            let config_path = config_dir(app.handle())?.join("settings.json");
            log::info!("настройки: {}", config_path.display());

            // ANIX_SECRETS=off — для прогонов без человека у машины: вход
            // не сохраняется и чужой токен не подхватывается, приложение
            // работает анонимно.
            let secrets_path = config_dir(app.handle())?.join("secrets.json");
            let without_secrets = std::env::var("ANIX_SECRETS").is_ok_and(|value| value == "off");
            let secrets: Box<dyn anix_config::SecretStore> = if without_secrets {
                log::warn!("ANIX_SECRETS=off: вход не сохраняется");
                Box::new(anix_config::MemoryStore::new())
            } else {
                log::info!("секреты: {}", secrets_path.display());
                Box::new(anix_config::FileStore::new(secrets_path))
            };

            // Состояние нужно до первого запроса фронта, поэтому синхронно.
            let downloads_dir = downloads::default_dir(app.handle());
            let cache_dir = app.path().app_cache_dir().ok();
            let state = std::sync::Arc::new(tauri::async_runtime::block_on(App::start(
                config_path,
                secrets,
                downloads_dir,
                cache_dir,
            ))?);
            app.manage(std::sync::Arc::clone(&state));
            // Вход по QR: своё состояние, опрос ведёт ядро (`qr_sign_in.rs`).
            app.manage(qr_sign_in::QrSignIn::default());
            state.restore_token(app.handle().clone());

            downloads::spawn(app.handle().clone(), state);

            #[cfg(desktop)]
            tray::setup(app.handle())?;

            // Меню приложения: на macOS без него не работает даже правка
            // в полях ввода — система вешает её на пункты меню. На Windows
            // и Linux меню — полоса внутри окна: она оставалась над видео
            // в полном экране (замечание с Windows, 2026-11-04), а правка
            // и горячие клавиши там работают без неё — их ведёт фронт.
            #[cfg(target_os = "macos")]
            {
                app.set_menu(menu::build(app.handle())?)?;
                app.on_menu_event(|app, event| menu::on_event(app, event.id().as_ref()));
            }

            // Полноэкранный API вебвью выключен по умолчанию, и из-за этого
            // у видео нет кнопки полного экрана. Включаем до первого показа.
            if let Some(window) = app.get_webview_window("main") {
                let on = fullscreen::enable(&window);
                log::info!("полноэкранный API вебвью: {on}");
                // Экран 120 Гц: без этого WebKit рисует страницу на 60
                // (`refresh.rs`).
                let fast = refresh::unlock(&window);
                log::info!("предел 60 кадров/с у вебвью снят: {fast}");
                // Самопроверка идёт за чужим окном, а перекрытому WebKit
                // тормозит таймеры до раза в секунду (`throttling.rs`).
                if std::env::var("ANIX_SMOKE").is_ok_and(|value| value == "1") {
                    let pulled = throttling::disable(&window);
                    log::warn!("ANIX_SMOKE: торможение скрытого окна снято, рычагов {pulled}");
                }
                #[cfg(desktop)]
                if quiet::requested() {
                    quiet::hide(app, &window);
                }
            }

            // Ссылка, с которой приложение запустили: на Windows и Linux она
            // приходит аргументом командной строки, а не событием.
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                for url in &urls {
                    dispatch_deep_link(app.handle(), url.as_str());
                }
            }

            // Ссылки, пришедшие в уже запущенное приложение.
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    dispatch_deep_link(&handle, url.as_str());
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(desktop)]
            tray::on_window_event(window, event);
            #[cfg(not(desktop))]
            let _ = (window, event);
        })
        .invoke_handler(bridge::handlers())
        .run(tauri::generate_context!())
        .expect("не удалось запустить приложение")
}
