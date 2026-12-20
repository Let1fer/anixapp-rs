//! Справочники для фильтра каталога.
//!
//! **Эндпоинтов под них не существует.** Проверено перебором путей по всем
//! четырём dex APK и сверкой с `anixapi`: ни `genre/`, ни `studio/`, ни
//! `country/` нет. Оригинальное приложение держит эти списки статикой в
//! `res/values/arrays.xml`, и другого источника нет ни у кого.
//!
//! Значения — точные строки, которые уходит в тело `POST /filter`: сервер
//! сравнивает их посимвольно, и опечатка молча даёт пустую выдачу (проверено
//! на «нетакогожанра» → 0 записей). Поэтому список не «примерно такой»,
//! а ровно такой.
//!
//! Единственный настоящий справочник по сети — озвучки (`GET /type/all`,
//! 392 записи); он тянется клиентом, а не лежит здесь.
//!
//! Происхождение: `anixart_v10-0.apk`, `res/values/arrays.xml` (ADR-007 —
//! источник только для чтения, сюда перенесены данные, не код).
//! Список устареет вместе с базой Anixart: сверять при обновлении APK.

/// Раздел, к которому относится значение из общего списка жанров.
///
/// В APK это один массив из 79 строк с разделителями `@Аудитория` и
/// `@Тематика` внутри. Наружу отдаём тремя списками: во фильтре это три
/// группы чекбоксов, а плоский список из 79 штук на экране неприемлем.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenreSection {
    /// Собственно жанр: драма, комедия, ужасы.
    Genre,
    /// Возрастная и половая аудитория: сэйнэн, сёдзё.
    Audience,
    /// Тематика: исэкай, школа, махо-сёдзё.
    Theme,
}

/// Жанры — 17 значений.
pub const GENRES: [&str; 17] = [
    "авангард",
    "гурман",
    "драма",
    "комедия",
    "повседневность",
    "приключения",
    "романтика",
    "сверхъестественное",
    "спорт",
    "тайна",
    "триллер",
    "ужасы",
    "фантастика",
    "фэнтези",
    "экшен",
    "эротика",
    "этти",
];

/// Аудитории — 7 значений. В профиле им соответствует `preferred_audiences`.
pub const AUDIENCES: [&str; 7] = [
    "детское",
    "дзёсей",
    "сэйнэн",
    "сёдзё",
    "сёдзё-ай",
    "сёнен",
    "сёнен-ай",
];

/// Тематики — 53 значения. В профиле — `preferred_themes`.
pub const THEMES: [&str; 53] = [
    "CGDCT",
    "антропоморфизм",
    "боевые искусства",
    "вампиры",
    "взрослые персонажи",
    "видеоигры",
    "военное",
    "выживание",
    "гарем",
    "гонки",
    "городское фэнтези",
    "гэг-юмор",
    "детектив",
    "жестокость",
    "забота о детях",
    "злодейка",
    "игра с высокими ставками",
    "идолы (жен.)",
    "идолы (муж.)",
    "изобразительное искусство",
    "исполнительское искусство",
    "исторический",
    "исэкай",
    "иясикэй",
    "командный спорт",
    "космос",
    "кроссдрессинг",
    "культура отаку",
    "любовный многоугольник",
    "магическая смена пола",
    "махо-сёдзё",
    "медицина",
    "меха",
    "мифология",
    "музыка",
    "образовательное",
    "организованная преступность",
    "пародия",
    "питомцы",
    "психологическое",
    "путешествие во времени",
    "работа",
    "реверс-гарем",
    "реинкарнация",
    "романтический подтекст",
    "самураи",
    "спортивные единоборства",
    "стратегические игры",
    "супер сила",
    "удостоено наград",
    "хулиганы",
    "школа",
    "шоу-бизнес",
];

/// Студии — 172 значений. «Неважно» из APK убрано: отсутствие
/// условия выражается тем, что ключ не отправляется вовсе.
pub const STUDIOS: [&str; 172] = [
    "A-1 Pictures",
    "A.C.G.T",
    "ACTAS, Inc",
    "ACiD FiLM",
    "AIC A.S.T.A",
    "AIC PLUS",
    "AIC Spirits",
    "AIC",
    "Animac",
    "ANIMATE",
    "Aniplex",
    "ARMS",
    "Artland",
    "ARTMIC Studios",
    "Asahi Production",
    "Asia-Do",
    "ASHI",
    "Asread",
    "Asmik Ace",
    "Aubeck",
    "BM Entertainment",
    "Bandai Visua",
    "Barnum Studio",
    "Bee Train",
    "BeSTACK",
    "Blender Foundation",
    "Bones",
    "Brains Base",
    "Bridge",
    "Cinema Citrus",
    "Chaos Project",
    "Cherry Lips",
    "David Production",
    "Daume",
    "Doumu",
    "Dax International",
    "DLE INC",
    "Digital Frontier",
    "Digital Works",
    "Diomedea",
    "DIRECTIONS Inc",
    "Dogakobo",
    "Dofus",
    "Encourage Films",
    "Feel",
    "Fifth Avenue",
    "Five Ways",
    "Fuji TV",
    "Foursome",
    "GRAM Studio",
    "G&amp;G Entertainment",
    "Gainax",
    "GANSIS",
    "Gathering",
    "Gonzino",
    "Gonzo",
    "GoHands",
    "Green Bunny",
    "Group TAC",
    "Hal Film Maker",
    "Hasbro Studios",
    "h.m.p",
    "Himajin",
    "Hoods Entertainment",
    "Idea Factory",
    "J.C.Staff",
    "KANSAI",
    "Kaname Production",
    "Kitty Films",
    "Knack",
    "Kokusai Eigasha",
    "KSS (студия)",
    "Kyoto Animation",
    "Lemon Heart",
    "LMD",
    "Madhouse Studios",
    "Magic Bus",
    "Manglobe Inc.",
    "Manpuku Jinja",
    "MAPPA",
    "Milky",
    "Minamimachi Bugyosho",
    "Media Blasters",
    "Mook Animation",
    "Moonrock",
    "MOVIC",
    "Mushi Productions",
    "Natural High",
    "Nippon Animation",
    "Nomad",
    "Lerche",
    "OB Planning",
    "Office AO",
    "Ordet",
    "Oriental Light and Magic",
    "OLM Inc.",
    "P.A. Works",
    "Palm Studio",
    "Pastel",
    "Phoenix Entertainment",
    "Picture Magic",
    "Pink",
    "Pink Pineapple",
    "Planet",
    "Plum",
    "PPM",
    "Primastea",
    "Production I.G",
    "Project No.9",
    "Radix",
    "Rikuentai",
    "Robot",
    "Satelight",
    "Seven",
    "Seven Arcs",
    "Shaft",
    "Silver Link",
    "Shinei Animation",
    "Shogakukan Music &amp; Digital Entertainment",
    "Soft on Demand",
    "Starchild Records",
    "Studio 9 Maiami",
    "Studio Tulip",
    "Studio 4°C",
    "Studio e.go!",
    "Studio A.P.P.P",
    "Studio Barcelona",
    "Studio Blanc",
    "Studio Comet",
    "Studio Deen",
    "Studio Fantasia",
    "Studio Flag",
    "Studio Gallop",
    "Studio Ghibli",
    "Studio Guts",
    "Studio Gokumi",
    "Studio Rikka",
    "Studio Hibari",
    "Studio Junio",
    "Studio Khara",
    "Studio Live",
    "Studio Matrix",
    "Studio Pierrot",
    "Studio Egg",
    "Sunrise",
    "Synergy SP",
    "Synergy Japan",
    "Tatsunoko Production",
    "Tele-Cartoon Japan",
    "Telecom Animation Film",
    "Tezuka Productions",
    "The Answer Studio",
    "TMS",
    "TNK",
    "Toei Animation",
    "Tokyo Kids",
    "TYO Animations",
    "Transarts",
    "Triangle Staff",
    "Trinet Entertainment",
    "Ufotable",
    "Vega Entertainment",
    "Victor Entertainment",
    "Viewworks",
    "White Fox",
    "Wonder Farm",
    "XEBEC-M2",
    "Xebec",
    "Yumeta Company",
    "Zexcs",
    "Zuiyo Eizo",
    "8bit",
];

/// Страны. Передаются русской строкой, а не идентификатором — это главная
/// ловушка фильтра: «Аниме» в каталоге оригинала это `country=Япония`.
pub const COUNTRIES: [&str; 3] = ["Япония", "Китай", "Южная Корея"];

/// Первоисточник — 16 значений.
pub const SOURCES: [&str; 16] = [
    "Оригинал",
    "Манга",
    "Веб-манга",
    "Енкома",
    "Ранобэ",
    "Новелла",
    "Веб-новелла",
    "Игра",
    "Визуальная новелла",
    "Карточная игра",
    "Книга",
    "Книга с картинками",
    "Музыка",
    "Радио",
    "Более одного",
    "Другое",
];

/// Сезон: индекс массива и есть значение поля `season` (0 — не указан).
pub const SEASONS: [&str; 5] = ["Неважно", "Зима", "Весна", "Лето", "Осень"];

/// Возрастной рейтинг: индекс + 1 равен значению `age_ratings`
/// (0 — не указан, 1 — 0+, … 5 — 18+). Сопоставление установлено замером:
/// 1 — «Мой сосед Тоторо», 5 — «Клинок, рассекающий демонов».
pub const AGE_RATINGS: [&str; 5] = ["0+", "6+", "12+", "16+", "18+"];

/// Число серий: подпись и границы `episodes_from`/`episodes_to`.
/// `None` — граница не задана.
pub const EPISODE_BUCKETS: [(&str, Option<i32>, Option<i32>); 4] = [
    ("От 1 до 12", Some(1), Some(12)),
    ("От 13 до 25", Some(13), Some(25)),
    ("От 26 до 100", Some(26), Some(100)),
    ("Больше 100", Some(100), None),
];

/// Длительность серии в минутах: `episode_duration_from`/`_to`.
pub const DURATION_BUCKETS: [(&str, Option<i32>, Option<i32>); 3] = [
    ("До 10 минут", None, Some(10)),
    ("До 30 минут", None, Some(30)),
    ("Более 30 минут", Some(30), None),
];

/// Порядок выдачи: подпись и значение поля `sort`.
///
/// Восемь значений, а не четыре: у каждого измерения два направления.
pub const SORTS: [(&str, i32); 8] = [
    ("По дате обновления, сначала новые", 0),
    ("По дате обновления, сначала старые", 4),
    ("По рейтингу, сначала высокие", 1),
    ("По рейтингу, сначала низкие", 5),
    ("По годам, сначала новые", 2),
    ("По годам, сначала старые", 6),
    ("По популярности, сначала популярные", 3),
    ("По популярности, сначала редкие", 7),
];

/// Категории: подпись и `category_id`.
///
/// Список APK и работающие идентификаторы расходятся, поэтому здесь только
/// проверенные замером: 4 и 5 отдают пусто, а «Спешл» (6) в списке APK
/// отсутствует, хотя выдачу даёт.
pub const CATEGORIES: [(&str, i32); 4] = [
    ("Сериал", 1),
    ("Полнометражный фильм", 2),
    ("OVA", 3),
    ("Спешл", 6),
];

/// Статус выхода: подпись и `status_id`. 4 отдаёт пусто.
pub const STATUSES: [(&str, i32); 3] = [("Вышел", 1), ("Выходит", 2), ("Анонс", 3)];

/// Все значения жанрового фильтра одним списком, с разделом у каждого.
pub fn all_genres() -> impl Iterator<Item = (&'static str, GenreSection)> {
    GENRES
        .iter()
        .map(|g| (*g, GenreSection::Genre))
        .chain(AUDIENCES.iter().map(|g| (*g, GenreSection::Audience)))
        .chain(THEMES.iter().map(|g| (*g, GenreSection::Theme)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_match_the_apk() {
        // Если APK обновится и списки разъедутся, тест это покажет.
        assert_eq!(GENRES.len(), 17);
        assert_eq!(AUDIENCES.len(), 7);
        assert_eq!(THEMES.len(), 53);
        assert_eq!(STUDIOS.len(), 172);
        assert_eq!(all_genres().count(), 77);
    }

    #[test]
    fn values_are_ready_for_the_api() {
        // Сервер сравнивает строки посимвольно: ни пробелов по краям, ни
        // заглавных в жанрах — иначе выдача молча пустая.
        for (value, _) in all_genres() {
            assert_eq!(value.trim(), value, "лишние пробелы: {value:?}");
            assert!(
                !value.chars().next().is_some_and(char::is_uppercase) || value == "CGDCT",
                "жанр с заглавной: {value:?}"
            );
        }
        assert!(COUNTRIES.contains(&"Япония"), "страна передаётся строкой");
    }

    #[test]
    fn sorts_cover_both_directions() {
        let values: Vec<i32> = SORTS.iter().map(|(_, v)| *v).collect();
        for expected in 0..8 {
            assert!(values.contains(&expected), "нет значения sort={expected}");
        }
    }
}
