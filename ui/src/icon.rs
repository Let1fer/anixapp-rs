//! Значки.
//!
//! Набор — Material Symbols Rounded (Apache 2.0, сетка 960), см. `DESIGN.md`
//! → «Иконки». Имена в коде остались от прежнего набора (`house`,
//! `gear-six`): какое имя Material за каким стоит — `scripts/icons.txt`.
//! Геометрия вшита в `icon_paths.rs` генератором `scripts/gen-icons.mjs`:
//! внешние шрифты и ресурсы запрещены нашим CSP, а иконочный шрифт не отдаёт
//! `currentColor` по частям.
//!
//! Эмодзи в интерфейсе не используются: они рисуются шрифтом системы и
//! выглядят по-разному на macOS, Windows и Android.

use leptos::prelude::*;

use crate::icon_paths::{VIEW_BOX, Weight, path};

/// Размер значка — только токеном (`DESIGN.md` → «Иконки»): 12/16/20/24 и
/// 22 — в плитках действий. Совпадает с `--icon-*` в `app.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconSize {
    /// 12 — внутри `caption`/`meta`: звезда оценки, галочка меню, каретка.
    Xs,
    /// 16 — в строке текста, в кнопке с подписью, в пункте боковой панели.
    #[default]
    Sm,
    /// 20 — одиночный значок под мышью, плитка, подсказка.
    Md,
    /// 24 — пальцевая цель 44: шапка телефона, нижняя панель, шторка, плеер.
    Lg,
    /// 22 — значок плитки действия над подписью (DESIGN.md, «Плитки
    /// действий»). Больше нигде.
    Tile,
}

impl IconSize {
    pub fn px(self) -> u32 {
        match self {
            IconSize::Xs => 12,
            IconSize::Sm => 16,
            IconSize::Md => 20,
            IconSize::Lg => 24,
            IconSize::Tile => 22,
        }
    }

    /// Начертание: контур или заливка. От размера оно больше не зависит —
    /// у Material Symbols одна толщина линии на все размеры (прежний набор
    /// давал мелкому значку линию толще, а под пальцем — Regular и крупному).
    /// Заливка — только состояние «выбрано / включено» и задаётся явно.
    pub fn weight(self, filled: bool) -> Weight {
        if filled {
            Weight::Fill
        } else {
            Weight::Regular
        }
    }
}

#[component]
pub fn Icon(
    /// Наше имя значка, например `magnifying-glass`; список и соответствие
    /// именам Material Symbols — `scripts/icons.txt`.
    ///
    /// Сигналом, а не строкой: у кнопки «пауза/смотреть» значок меняется
    /// вместе с состоянием, и пересоздавать ради этого весь узел незачем.
    #[prop(into)]
    name: Signal<String>,
    /// Размер токеном; по умолчанию `Sm` (16).
    #[prop(optional)]
    size: IconSize,
    /// Заливка — только состояние «выбрано / включено»: текущий
    /// раздел, избранное, своя оценка, свой голос, пауза/воспроизведение.
    #[prop(into, optional)]
    filled: MaybeProp<bool>,
) -> impl IntoView {
    let weight = move || size.weight(filled.get().unwrap_or(false));
    view! {
        <svg
            width=size.px()
            height=size.px()
            viewBox=VIEW_BOX
            fill="currentColor"
            aria-hidden="true"
            focusable="false"
            // Имя и начертание — приметы для самопроверки: по имени видно,
            // что пункты навигации рисуют разные значки, по начертанию —
            // что текущий пункт залит.
            data-icon=move || name.get()
            data-weight=move || weight().as_str()
            inner_html=move || path(&name.get(), weight())
        ></svg>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icon_paths::NAMES;

    #[test]
    fn every_name_has_both_weights() {
        for name in NAMES {
            for weight in [Weight::Regular, Weight::Fill] {
                assert!(!path(name, weight).is_empty(), "{name} {weight:?}");
            }
        }
    }

    /// Заливка обязана отличаться от контура: у Material это отдельный файл,
    /// и одинаковая геометрия значит, что «выбрано» не видно. Исключения —
    /// значки без замкнутой области: у них заливать нечего.
    #[test]
    fn fill_differs_from_outline() {
        const SAME: &[&str] = &[
            "magnifying-glass",
            "shuffle",
            "arrow-down",
            "arrow-left",
            "arrow-up",
            "caret-down",
            "caret-left",
            "caret-right",
            "sort-ascending",
            "sort-descending",
            "check",
            "x",
            "plus",
            "arrow-clockwise",
            "arrow-square-out",
            "share",
            "sliders-horizontal",
            "dots-three",
            "corners-in",
            "corners-out",
            "download-simple",
            "wifi-slash",
            "globe-simple",
            "clock-counter-clockwise",
        ];
        for name in NAMES {
            let same = path(name, Weight::Regular) == path(name, Weight::Fill);
            assert_eq!(
                same,
                SAME.contains(name),
                "{name}: контур и заливка совпадают — {same}"
            );
        }
    }

    /// Начертание от размера не зависит: контур у всех, заливка — по признаку.
    #[test]
    fn weight_follows_filled_only() {
        for size in [IconSize::Xs, IconSize::Sm, IconSize::Md, IconSize::Lg] {
            assert_eq!(size.weight(false), Weight::Regular);
            assert_eq!(size.weight(true), Weight::Fill);
        }
    }

    /// Сетка Material: пути лежат в отрицательных Y, и `viewBox` обязан
    /// начинаться с −960 — иначе значок рисуется за пределами рамки.
    #[test]
    fn view_box_is_material_grid() {
        assert_eq!(VIEW_BOX, "0 -960 960 960");
    }
}
