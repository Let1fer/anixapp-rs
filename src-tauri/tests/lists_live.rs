//! Добавление и удаление релиза из списка — против настоящего аккаунта.
//!
//! Помечено `#[ignore]`: требует сети, входа и системной связки ключей.
//! В обычном `cargo test` не гоняется и гоняться не должен.
//!
//! Тест **восстанавливает исходное состояние**: он сначала запоминает, в каком
//! списке релиз лежал, а в конце возвращает его туда же. Иначе прогон менял бы
//! данные живого аккаунта.
//!
//! Запуск: `cargo test -p anixapp --test lists_live -- --ignored --nocapture`

use anix_api::BookmarkList;
use anixapp_lib::state::App;

/// «Сильнейший герой, обученный в тайном подземелье!» — на нём же гоняются
/// остальные живые тесты.
const RELEASE: i64 = 17052;

/// Куда добавляем на время проверки. `on_hold` выбран потому, что список
/// у большинства пустой, и лишняя запись там заметнее всего, если что-то
/// пойдёт не так и восстановление не сработает.
const PROBE_LIST: BookmarkList = BookmarkList::OnHold;

/// Настройки настоящего приложения. Путь тот же, что вычисляет Tauri.
fn real_config_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").expect("HOME");
    std::path::Path::new(&home).join("Library/Application Support/com.anixapp.rs/settings.json")
}

#[tokio::test]
#[ignore = "требует сети и входа"]
async fn release_moves_in_and_out_of_a_list() {
    let path = real_config_path();
    if !path.exists() {
        eprintln!("настроек нет — приложение ещё не запускали, пропускаем");
        return;
    }

    // Секреты настоящие: токен нужен, но видеть его тесту незачем.
    let secrets = path.with_file_name("secrets.json");
    let app = App::start(
        path.clone(),
        Box::new(anix_config::FileStore::new(secrets)),
        std::env::temp_dir().join("anixapp-test-downloads"),
        // Кэш картинок тесту не нужен: за постерами он не ходит.
        None,
    )
    .await
    .expect("состояние поднимается");

    if app.store().await.settings().active().is_none() {
        eprintln!("вход не выполнен — проверять нечего, пропускаем");
        return;
    }

    let status_of = async |app: &App| {
        app.api()
            .await
            .release(RELEASE)
            .await
            .expect("релиз читается")
            .expect("релиз существует")
            .profile_list_status
    };

    let original = status_of(&app).await;
    eprintln!("исходный список: {original:?}");
    assert_ne!(
        original,
        Some(PROBE_LIST),
        "релиз уже в списке для проверки — выберите другой, иначе тест ничего не покажет"
    );

    // ── Добавляем ──
    app.api()
        .await
        .add_to_list(PROBE_LIST, RELEASE)
        .await
        .expect("добавление в список");
    assert_eq!(
        status_of(&app).await,
        Some(PROBE_LIST),
        "после добавления релиз должен оказаться в списке"
    );
    eprintln!("добавлен в {PROBE_LIST:?}");

    // ── Убираем ──
    app.api()
        .await
        .remove_from_list(PROBE_LIST, RELEASE)
        .await
        .expect("удаление из списка");
    assert_eq!(
        status_of(&app).await,
        None,
        "после удаления релиз не должен быть ни в одном списке"
    );
    eprintln!("убран из {PROBE_LIST:?}");

    // ── Возвращаем как было ──
    if let Some(list) = original {
        app.api()
            .await
            .add_to_list(list, RELEASE)
            .await
            .expect("восстановление исходного списка");
        assert_eq!(status_of(&app).await, Some(list), "состояние восстановлено");
        eprintln!("исходный список {list:?} восстановлен");
    } else {
        eprintln!("релиз и был вне списков — восстанавливать нечего");
    }
}
