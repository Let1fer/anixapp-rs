//! «Свой профиль» — это вход, а не запись в настройках.
//!
//! Аккаунт остаётся в общем конфиге и после того, как токен стал недоступен:
//! файл секретов удалили, прогон идёт с `ANIX_SECRETS=off` (ADR-014). Раньше
//! вкладка «Профиль» брала номер прямо оттуда и читала профиль публично —
//! и показывала чужие уже данные как свои, пока соседние личные разделы
//! честно просили вход.
//!
//! Сети тест не требует: до запроса дело не доходит, а базовый URL всё равно
//! указывает в никуда.

use anix_config::Account;
use anixapp_lib::bridge::own_profile_id;
use anixapp_lib::state::App;

/// Зарезервированный под документацию адрес: маршрута до него нет ни у кого.
const UNREACHABLE: &str = "http://192.0.2.1:9";

const ACCOUNT: i64 = 887_339;

/// Состояние с запомненным аккаунтом и пустым хранилищем секретов.
async fn app_with_remembered_account(dir: &tempfile::TempDir) -> App {
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        serde_json::json!({
            "base_url": UNREACHABLE,
            "active_account": ACCOUNT,
            "accounts": [{ "id": ACCOUNT, "login": "Let1fer" }],
        })
        .to_string(),
    )
    .unwrap();

    let app = App::start(
        path,
        Box::new(anix_config::MemoryStore::new()),
        dir.path().join("Загрузки"),
        None,
    )
    .await
    .expect("состояние должно подниматься и без доступа к API");
    // То же, что делает фоновая задача при старте: без неё запросы к API
    // ждут токен десять секунд, а тесту нужен тот же момент, в котором
    // команду моста застаёт живое приложение.
    app.load_token().await;
    app
}

#[tokio::test]
async fn remembered_account_without_a_token_is_not_a_sign_in() {
    let dir = tempfile::tempdir().unwrap();
    let app = app_with_remembered_account(&dir).await;

    assert_eq!(
        own_profile_id(&app).await,
        None,
        "токена нет — значит нет и своего профиля, даже когда аккаунт записан"
    );
}

#[tokio::test]
async fn token_makes_the_remembered_account_ours() {
    let dir = tempfile::tempdir().unwrap();
    let app = app_with_remembered_account(&dir).await;

    app.sign_in(
        Account {
            id: ACCOUNT,
            login: "Let1fer".into(),
            avatar: None,
        },
        "токен-из-теста".into(),
    )
    .await
    .expect("вход в память обязан записаться");

    assert_eq!(own_profile_id(&app).await, Some(ACCOUNT));
}
