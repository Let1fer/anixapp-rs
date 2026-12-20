//! Общее для резолверов: браузерный UA и загрузка страницы.

use crate::error::ResolveError;

/// Браузерный UA. Windows-Chrome, как в `anix-proxy`: на UA приложения
/// часть хостов отвечает 403.
pub const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36";

/// Скачивает страницу с браузерным UA и указанным `Referer`.
pub(crate) async fn fetch_text(
    http: &reqwest::Client,
    url: &str,
    referer: &str,
) -> Result<String, ResolveError> {
    let response = http
        .get(url)
        .header(reqwest::header::USER_AGENT, BROWSER_UA)
        .header(reqwest::header::REFERER, referer)
        .header(
            reqwest::header::ACCEPT,
            "text/html,application/xhtml+xml,*/*;q=0.8",
        )
        .send()
        .await
        .map_err(|source| ResolveError::Network {
            url: url.to_owned(),
            source,
        })?;

    let status = response.status();
    if !status.is_success() {
        return Err(ResolveError::Http {
            url: url.to_owned(),
            status: status.as_u16(),
        });
    }
    response
        .text()
        .await
        .map_err(|source| ResolveError::Network {
            url: url.to_owned(),
            source,
        })
}
