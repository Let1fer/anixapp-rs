//! Поведение, когда API недоступен.
//!
//! Сети не требует: базовый URL указывает в никуда, соединение отваливается
//! локально. Проверяем, что приложение поднимается и внятно сообщает о проблеме,
//! а не виснет и не падает.

use anixapp_lib::state::App;

/// Зарезервированный под документацию адрес: маршрута до него нет ни у кого.
const UNREACHABLE: &str = "http://192.0.2.1:9";

async fn app_with_unreachable_api(dir: &tempfile::TempDir) -> App {
    let path = dir.path().join("settings.json");
    // Базовый URL читается из настроек при старте, поэтому пишем его заранее.
    std::fs::write(
        &path,
        serde_json::json!({ "base_url": UNREACHABLE }).to_string(),
    )
    .unwrap();

    App::start(
        path,
        Box::new(anix_config::MemoryStore::new()),
        dir.path().join("Загрузки"),
        // Кэш картинок тесту не нужен: за постерами он не ходит.
        None,
    )
    .await
    .expect("состояние должно подниматься и без доступа к API")
}

#[tokio::test]
async fn app_starts_when_api_is_unreachable() {
    let dir = tempfile::tempdir().unwrap();
    let app = app_with_unreachable_api(&dir).await;

    // Прокси — локальный, он обязан подняться независимо от доступности API.
    assert!(app.proxy().port() > 0);
}

#[tokio::test]
async fn requests_fail_as_network_errors_not_panics() {
    let dir = tempfile::tempdir().unwrap();
    let app = app_with_unreachable_api(&dir).await;

    let err = app
        .api()
        .await
        .release(609)
        .await
        .expect_err("недоступный API не может отдать релиз");

    assert!(
        matches!(err, anix_api::ApiError::Network { .. }),
        "ожидалась сетевая ошибка, получено: {err}"
    );
    // Путь обязан быть в сообщении: иначе в логах не понять, что именно упало.
    assert!(err.to_string().contains("release/609"), "{err}");
}

#[tokio::test]
async fn settings_still_work_without_network() {
    let dir = tempfile::tempdir().unwrap();
    let app = app_with_unreachable_api(&dir).await;

    // Локальное состояние не должно зависеть от сети: «Продолжить» и настройки
    // обязаны открываться в самолёте.
    app.store()
        .await
        .set_progress(
            609,
            7,
            1,
            anix_config::ProgressUpdate {
                seconds: 300.0,
                duration: Some(1440.0),
                voiceover_id: 2,
                title: "Наруто".into(),
                image: None,
                ending_start: None,
            },
        )
        .expect("запись прогресса не ходит в сеть");

    let unfinished = app.store().await.unfinished(10);
    assert_eq!(unfinished.len(), 1);
    assert_eq!(unfinished[0].title, "Наруто");
}
