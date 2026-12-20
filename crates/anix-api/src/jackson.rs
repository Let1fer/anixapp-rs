//! Обратные ссылки Jackson.
//!
//! Бэкенд Anixart сериализует объекты через `@JsonIdentityInfo`: при первом
//! появлении объект приходит целиком и с полем `@id`, а все последующие вхождения
//! того же объекта в том же документе схлопываются в голое число — это значение `@id`.
//!
//! Пример из `/episode/17052/2/7`: у первой серии `release` — объект с `"@id": 2`,
//! у остальных одиннадцати `release` равен `2`.
//!
//! Ловушка: `@id` — это порядковый номер внутри документа, а не идентификатор
//! сущности. Иногда они совпадают, и это совпадение обманчиво.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize, Serializer};

/// Поле, которое могло приехать как обратная ссылка.
///
/// Методы клиента раскрывают такие ссылки перед возвратом, поэтому на практике
/// приходит [`Ref::Inline`]. [`Ref::Backref`] остаётся только если объект,
/// на который ссылаются, в документ не попал.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Ref<T> {
    /// Объект целиком.
    Inline(Box<T>),
    /// Ссылка на ранее встреченный объект по его `@id`.
    Backref(u64),
}

/// Наружу (во фронт) обратная ссылка отдаётся как `null`: её номер имеет смысл
/// только внутри того документа, из которого она приехала.
impl<T: Serialize> Serialize for Ref<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Inline(value) => value.serialize(serializer),
            Self::Backref(_) => serializer.serialize_none(),
        }
    }
}

impl<T> Ref<T> {
    /// Объект, если он есть.
    pub fn get(&self) -> Option<&T> {
        match self {
            Self::Inline(value) => Some(value),
            Self::Backref(_) => None,
        }
    }

    /// Номер нераскрытой ссылки.
    pub fn backref(&self) -> Option<u64> {
        match self {
            Self::Backref(id) => Some(*id),
            Self::Inline(_) => None,
        }
    }
}

/// Тип, участвующий в схеме `@id`.
pub(crate) trait JsonId {
    fn json_id(&self) -> u64;
}

/// Раскрывает обратные ссылки внутри одного списка.
///
/// Проход один: Jackson всегда выдаёт объект целиком раньше ссылок на него,
/// поэтому к моменту встречи ссылки объект уже в таблице.
pub(crate) fn expand_backrefs<X, T>(items: &mut [X], field: impl Fn(&mut X) -> &mut Option<Ref<T>>)
where
    T: JsonId + Clone,
{
    let mut seen: BTreeMap<u64, T> = BTreeMap::new();
    for item in items.iter_mut() {
        match field(item) {
            Some(Ref::Inline(value)) => {
                seen.insert(value.json_id(), (**value).clone());
            }
            Some(slot) => {
                if let Some(id) = slot.backref()
                    && let Some(found) = seen.get(&id)
                {
                    *slot = Ref::Inline(Box::new(found.clone()));
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    struct Dubber {
        json_id: u64,
        name: &'static str,
    }

    impl JsonId for Dubber {
        fn json_id(&self) -> u64 {
            self.json_id
        }
    }

    struct Row(Option<Ref<Dubber>>);

    fn dubber(json_id: u64, name: &'static str) -> Option<Ref<Dubber>> {
        Some(Ref::Inline(Box::new(Dubber { json_id, name })))
    }

    #[test]
    fn backref_serializes_as_null() {
        #[derive(Serialize)]
        struct Named {
            name: &'static str,
        }
        let inline = Ref::Inline(Box::new(Named { name: "AniLibria" }));
        assert_eq!(
            serde_json::to_string(&inline).unwrap(),
            r#"{"name":"AniLibria"}"#
        );
        let backref: Ref<Named> = Ref::Backref(2);
        assert_eq!(serde_json::to_string(&backref).unwrap(), "null");
    }

    #[test]
    fn backref_is_replaced_by_earlier_object() {
        let mut rows = vec![
            Row(dubber(2, "AniLibria")),
            Row(Some(Ref::Backref(2))),
            Row(Some(Ref::Backref(2))),
        ];
        expand_backrefs(&mut rows, |row| &mut row.0);
        for row in &rows {
            assert_eq!(row.0.as_ref().unwrap().get().unwrap().name, "AniLibria");
        }
    }

    #[test]
    fn several_objects_do_not_mix() {
        let mut rows = vec![
            Row(dubber(2, "AniLibria")),
            Row(dubber(5, "AniDUB")),
            Row(Some(Ref::Backref(5))),
            Row(Some(Ref::Backref(2))),
        ];
        expand_backrefs(&mut rows, |row| &mut row.0);
        assert_eq!(rows[2].0.as_ref().unwrap().get().unwrap().name, "AniDUB");
        assert_eq!(rows[3].0.as_ref().unwrap().get().unwrap().name, "AniLibria");
    }

    #[test]
    fn dangling_backref_survives_as_is() {
        // Объекта в документе не было — раскрыть нечего, но и падать нельзя.
        let mut rows = vec![Row(Some(Ref::Backref(99)))];
        expand_backrefs(&mut rows, |row| &mut row.0);
        assert_eq!(rows[0].0.as_ref().unwrap().backref(), Some(99));
    }

    #[test]
    fn empty_field_is_left_alone() {
        let mut rows = vec![Row(None)];
        expand_backrefs(&mut rows, |row| &mut row.0);
        assert!(rows[0].0.is_none());
    }
}
