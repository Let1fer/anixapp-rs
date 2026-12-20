//! Тема до первого кадра (`docs/archive/UX-PASS-2.md`, этап 11).
//!
//! Сигнал темы во фронте стартовал с `auto`, а сохранённая приезжала ответом
//! `settings` уже после монтирования: у того, кто выбрал тёмную при светлой
//! системе (или наоборот), первый кадр красился по системе. Окна из конфига
//! Tauri создаёт до хука `setup`, а плагины инициализирует раньше окон —
//! поэтому тему читает плагин и отдаёт её скриптом инициализации, который
//! вебвью выполняет до любого скрипта страницы. Скрипт сообщает значение
//! (`window.__ANIX_BOOT_THEME__`) и ставит `data-theme` до первого кадра;
//! дальше тему ведёт фронт. Плагин один на все платформы: Android вставляет
//! скрипты инициализации так же.

use tauri::plugin::Plugin;
use tauri::{AppHandle, Runtime};

/// Темы, которые понимает фронт. Прочее — `auto`.
const THEMES: [&str; 4] = ["auto", "dark", "light", "amoled"];

/// Сохранённая тема из текста `settings.json`. Только чтение одного поля:
/// повреждённый файл здесь не трогаем — его отложит загрузка настроек.
pub fn saved_theme(raw: Option<&str>) -> &'static str {
    raw.and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
        .and_then(|value| value.get("theme")?.as_str().map(str::to_owned))
        .and_then(|theme| THEMES.into_iter().find(|known| *known == theme))
        .unwrap_or("auto")
}

/// Скрипт инициализации с темой: кладёт её в `window.__ANIX_BOOT_THEME__`
/// и сразу ставит `data-theme` на `<html>`. До монтирования фронта страница
/// стоит в теме по умолчанию (тёмной), и светлая вспыхивала тёмным фоном
/// (замер самопроверки: первый кадр — без `data-theme`). `auto` скрипт
/// разрешает тем же правилом, что фронт (`shell::apply_theme`):
/// `prefers-color-scheme` — иначе «как в системе» при светлой системе
/// вспыхивало так же. Фронт потом ставит то же значение и ведёт его дальше.
pub fn script(theme: &str) -> String {
    let resolved = if theme == "auto" {
        "(matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light')".to_string()
    } else {
        format!("{theme:?}")
    };
    format!(
        "window.__ANIX_BOOT_THEME__ = {theme:?};\
         document.documentElement && document.documentElement.setAttribute(\"data-theme\", {resolved});"
    )
}

#[derive(Default)]
pub struct BootTheme {
    script: Option<String>,
}

impl<R: Runtime> Plugin<R> for BootTheme {
    fn name(&self) -> &'static str {
        "boot-theme"
    }

    fn initialize(
        &mut self,
        app: &AppHandle<R>,
        _config: serde_json::Value,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let raw = crate::config_dir(app)
            .ok()
            .and_then(|dir| std::fs::read_to_string(dir.join("settings.json")).ok());
        let theme = saved_theme(raw.as_deref());
        log::info!("тема до первого кадра: {theme}");
        self.script = Some(script(theme));
        Ok(())
    }

    fn initialization_script(&self) -> Option<String> {
        self.script.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{saved_theme, script};

    #[test]
    fn saved_theme_reads_known_values_only() {
        assert_eq!(saved_theme(Some(r#"{"theme":"dark","x":1}"#)), "dark");
        assert_eq!(saved_theme(Some(r#"{"theme":"amoled"}"#)), "amoled");
        // Незнакомое, нет поля, нет файла, мусор — «как в системе».
        assert_eq!(saved_theme(Some(r#"{"theme":"sepia"}"#)), "auto");
        assert_eq!(saved_theme(Some("{}")), "auto");
        assert_eq!(saved_theme(None), "auto");
        assert_eq!(saved_theme(Some("{не json")), "auto");
    }

    #[test]
    fn script_names_the_theme() {
        let light = script("light");
        assert!(light.starts_with(r#"window.__ANIX_BOOT_THEME__ = "light";"#));
        assert!(light.contains(r#"setAttribute("data-theme", "light")"#));
        // «Как в системе» — по системе, тем же правилом, что у фронта.
        let auto = script("auto");
        assert!(auto.starts_with(r#"window.__ANIX_BOOT_THEME__ = "auto";"#));
        assert!(auto.contains("prefers-color-scheme: dark"));
    }
}
