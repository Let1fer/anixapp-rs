//! Таблица подмены заголовков по хосту.
//!
//! Перенос из `anixapp/electron/setup/session-headers.js`.
//!
//! Заголовки нужны не всем хостам: `solodcdn`, например, отдаёт контент и без них
//! (замер в `docs/API.md`). Но правила дешевле держать целиком, чем выяснять
//! поштучно, какой CDN когда закрутит гайки.

/// Браузерный UA. Windows-Chrome, как в `anixapp`: на UA приложения часть хостов
/// отвечает 403, а менять фингерпринт на другую ОС без причины не стоит.
pub const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36";

/// Сайт Anixart — источник картинок и постеров.
const ANIXART_ORIGIN: &str = "https://anixart.tv";
const ANIXART_REFERER: &str = "https://anixart.tv/";

/// Заголовки, которые надо подставить запросу к конкретному хосту.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostRule {
    pub referer: Option<&'static str>,
    pub origin: Option<&'static str>,
    pub user_agent: Option<&'static str>,
}

impl HostRule {
    const fn referer(referer: &'static str) -> Self {
        Self {
            referer: Some(referer),
            origin: None,
            user_agent: Some(BROWSER_UA),
        }
    }
}

/// Как сопоставлять хост с правилом.
#[derive(Debug, Clone, Copy)]
enum Match {
    /// Сам домен или любой его поддомен.
    Domain(&'static str),
    /// Хост начинается с префикса — так устроены грани VK (`vkvd42.mycdn.me`).
    Prefix(&'static str),
}

impl Match {
    fn matches(&self, host: &str) -> bool {
        match self {
            Self::Domain(domain) => host == *domain || host.ends_with(&format!(".{domain}")),
            Self::Prefix(prefix) => host.starts_with(prefix),
        }
    }
}

/// Правила по убыванию специфичности: первое совпадение выигрывает.
///
/// Порядок важен. `mycdn.me` — это и грани VK (`vkvd*`), и CDN Одноклассников,
/// поэтому префиксное правило VK стоит раньше доменного правила OK.
const RULES: &[(&[Match], HostRule)] = &[
    // CDN самого Anixart: постеры и скриншоты.
    (
        &[
            Match::Domain("anixmirai.com"),
            Match::Domain("anixart.tv"),
            Match::Domain("anixsekai.com"),
        ],
        HostRule {
            referer: Some(ANIXART_REFERER),
            origin: Some(ANIXART_ORIGIN),
            user_agent: Some(BROWSER_UA),
        },
    ),
    // Грани VK — по префиксу, до общего правила OK на mycdn.me.
    (
        &[Match::Prefix("vkvd"), Match::Domain("vkuservideo.net")],
        HostRule::referer("https://vk.com/"),
    ),
    (
        &[
            Match::Domain("kodikplayer.com"),
            Match::Domain("kodik-cdn.com"),
            Match::Domain("kodik-storage.com"),
            Match::Domain("solodcdn.com"),
            Match::Domain("zerocdn.com"),
            Match::Domain("animedia.tv"),
            Match::Domain("aniqit.com"),
            Match::Domain("aniqart.com"),
            Match::Domain("anixis.com"),
        ],
        HostRule::referer("https://kodikplayer.com/"),
    ),
    (
        &[Match::Domain("sibnet.ru")],
        HostRule::referer("https://video.sibnet.ru/"),
    ),
    (
        &[
            Match::Domain("okcdn.ru"),
            Match::Domain("mycdn.me"),
            Match::Domain("userapi.com"),
        ],
        HostRule::referer("https://ok.ru/"),
    ),
    (
        &[Match::Domain("studiomir.club")],
        HostRule::referer("https://api.studiomir.club/"),
    ),
    (
        &[Match::Domain("rutube.ru"), Match::Domain("rutubelist.ru")],
        HostRule::referer("https://rutube.ru/"),
    ),
    (
        &[Match::Domain("mail.ru"), Match::Domain("imgsmail.ru")],
        HostRule::referer("https://my.mail.ru/"),
    ),
    (
        &[Match::Domain("myvi.top"), Match::Domain("myvi.tv")],
        HostRule::referer("https://www.myvi.top/"),
    ),
    (
        &[
            Match::Domain("secvideo1.online"),
            Match::Domain("csst.online"),
            Match::Domain("sstrge.online"),
        ],
        HostRule::referer("https://secvideo1.online/"),
    ),
    (
        &[Match::Domain("sovetromantica.com")],
        HostRule::referer("https://sovetromantica.com/"),
    ),
    (
        &[
            Match::Domain("anilibria.top"),
            Match::Domain("anilibria.tv"),
            Match::Domain("aniliberty.top"),
            Match::Domain("libria.fun"),
        ],
        HostRule::referer("https://anilibria.top/"),
    ),
    (
        &[Match::Domain("collaps.io")],
        HostRule::referer("https://collaps.io/"),
    ),
];

/// Хосты, у которых есть зеркало `mirror-*`.
const MIRRORED: &[&str] = &["anixmirai.com", "anixart.tv", "anixsekai.com"];

/// Зеркало для хоста, если оно у него есть.
///
/// `s.anixmirai.com` → `mirror-s.anixmirai.com`. Основной CDN Anixart отвечает
/// через раз (замеры в `docs/API.md`), и без зеркала постеры превращаются
/// в тёмные прямоугольники. Схема взята из `buildMirrorUrl` в
/// `anixapp/electron/cdn-proxy.js`.
pub fn mirror_for(host: &str) -> Option<String> {
    let host = host.trim_start_matches("www.").to_ascii_lowercase();
    // Уже зеркало — второго уровня не бывает.
    if host.starts_with("mirror-") || host.starts_with("mirror.") {
        return None;
    }
    if !MIRRORED
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
    {
        return None;
    }
    let (first, rest) = host.split_once('.')?;
    Some(if rest.contains('.') {
        format!("mirror-{first}.{rest}")
    } else {
        format!("mirror.{host}")
    })
}

/// Правило для хоста, если оно есть.
pub fn rule_for(host: &str) -> Option<HostRule> {
    let host = host.trim_start_matches("www.").to_ascii_lowercase();
    RULES
        .iter()
        .find(|(matchers, _)| matchers.iter().any(|m| m.matches(&host)))
        .map(|(_, rule)| *rule)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn referer(host: &str) -> Option<&'static str> {
        rule_for(host).and_then(|r| r.referer)
    }

    #[test]
    fn kodik_family_shares_one_referer() {
        for host in [
            "kodikplayer.com",
            "cloud.kodik-storage.com",
            "s1.solodcdn.com",
            "radium.cloud.solodcdn.com",
            "zerocdn.com",
        ] {
            assert_eq!(
                referer(host),
                Some("https://kodikplayer.com/"),
                "хост {host}"
            );
        }
    }

    #[test]
    fn vk_edges_win_over_ok_on_shared_cdn() {
        // vkvd*.mycdn.me принадлежит VK, хотя mycdn.me — домен Одноклассников.
        assert_eq!(referer("vkvd42.mycdn.me"), Some("https://vk.com/"));
        assert_eq!(referer("st.mycdn.me"), Some("https://ok.ru/"));
    }

    #[test]
    fn subdomains_match_but_lookalikes_do_not() {
        assert!(rule_for("video.sibnet.ru").is_some());
        assert!(rule_for("sibnet.ru").is_some());
        // Проверка идёт по границе точки, а не по подстроке.
        assert!(rule_for("notsibnet.ru").is_none());
        assert!(rule_for("sibnet.ru.evil.com").is_none());
    }

    #[test]
    fn anixart_cdn_gets_origin_too() {
        let rule = rule_for("s.anixmirai.com").unwrap();
        assert_eq!(rule.referer, Some(ANIXART_REFERER));
        assert_eq!(rule.origin, Some(ANIXART_ORIGIN));
    }

    #[test]
    fn www_prefix_and_case_are_ignored() {
        assert!(rule_for("WWW.KodikPlayer.com").is_some());
    }

    #[test]
    fn mirror_is_built_for_anixart_cdn() {
        assert_eq!(
            mirror_for("s.anixmirai.com").as_deref(),
            Some("mirror-s.anixmirai.com")
        );
        assert_eq!(
            mirror_for("s3.anixmirai.com").as_deref(),
            Some("mirror-s3.anixmirai.com")
        );
        // Домен второго уровня целиком — префикс ставится перед ним.
        assert_eq!(
            mirror_for("anixmirai.com").as_deref(),
            Some("mirror.anixmirai.com")
        );
    }

    #[test]
    fn mirror_is_not_built_twice_or_for_strangers() {
        assert!(mirror_for("mirror-s.anixmirai.com").is_none());
        assert!(mirror_for("mirror.anixmirai.com").is_none());
        // У видеохостов зеркал нет.
        assert!(mirror_for("cloud.solodcdn.com").is_none());
        assert!(mirror_for("example.com").is_none());
    }

    #[test]
    fn unknown_host_has_no_rule() {
        assert!(rule_for("example.com").is_none());
    }

    #[test]
    fn every_rule_sets_a_user_agent() {
        // Смысл правила — не только Referer: часть хостов отвечает 403 на UA приложения.
        for (matchers, rule) in RULES {
            assert!(rule.user_agent.is_some(), "правило без UA: {matchers:?}");
        }
    }
}
