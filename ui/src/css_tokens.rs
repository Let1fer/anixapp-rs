//! Каждое `var(--имя)` во фронте обязано ссылаться на объявленное свойство.
//!
//! Необъявленное свойство CSS не ошибка, а молчаливое «значение по
//! умолчанию»: скругление токеном `radius-full`, которого в листе не было,
//! давало прямой угол, и скелетон круглого аватара был квадратом. Ни сборка,
//! ни самопроверка такого не видят — видит только сверка имён.

use std::collections::BTreeSet;
use std::path::Path;

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// Имена после `--`, для которых `accept(хвост после имени)` истинно.
fn names(text: &str, prefix: &str, accept: impl Fn(&str) -> bool) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(i) = rest.find(prefix) {
        let after = &rest[i + prefix.len()..];
        let len = after
            .find(|c: char| !is_name_char(c))
            .unwrap_or(after.len());
        if len > 0 && accept(&after[len..]) {
            out.insert(after[..len].to_string());
        }
        rest = &after[len..];
    }
    out
}

fn sources(dir: &Path, out: &mut String) {
    for entry in std::fs::read_dir(dir).expect("каталог исходников") {
        let path = entry.expect("запись каталога").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push_str(&std::fs::read_to_string(&path).expect("исходник"));
        }
    }
}

#[test]
fn every_used_custom_property_is_declared() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let css = std::fs::read_to_string(root.join("styles/app.css")).expect("app.css");
    let mut rust = String::new();
    sources(&root.join("src"), &mut rust);

    let mut declared = names(&css, "--", |tail| tail.trim_start().starts_with(':'));
    // Ставятся из кода: `set_property("--имя", …)` и разметка `style="--имя: …"`.
    declared.extend(names(&rust, "\"--", |tail| tail.starts_with('"')));
    declared.extend(names(&rust, "--", |tail| {
        tail.trim_start().starts_with(':')
    }));

    let mut used = names(&css, "var(--", |_| true);
    used.extend(names(&rust, "var(--", |_| true));

    let missing: Vec<_> = used.difference(&declared).collect();
    assert!(missing.is_empty(), "не объявлены: {missing:?}");
}
