use super::Configuration;
use rusqlite::Result;
use serde::Deserialize;
use serde_json::value::RawValue;

fn russian(text: &str) -> String {
    text.replace("е\u{308}", "е")
        .replace("Е\u{308}", "Е")
        .replace('ё', "е")
        .replace('Ё', "Е")
}

#[derive(Deserialize)]
struct RawPair<'a> {
    #[serde(borrow)]
    ru: &'a RawValue,
    #[serde(rename = "en")]
    _en: serde::de::IgnoredAny,
}

fn translation_json(raw: &str) -> Option<String> {
    let pairs = super::catalog::parse_translation_pairs(raw).ok()?;
    let tokens: Vec<RawPair<'_>> = serde_json::from_str(raw).ok()?;
    let mut normalized_json = String::new();
    let mut copied_until = 0;
    for ((original, _), token) in pairs.iter().zip(tokens) {
        let normalized = russian(original);
        if original != &normalized {
            // RawValue borrows the original input. Replace only this string token,
            // retaining every byte of foreign fields, numbers and unknown values.
            let start = token.ru.get().as_ptr() as usize - raw.as_ptr() as usize;
            normalized_json.push_str(&raw[copied_until..start]);
            normalized_json.push_str(&serde_json::to_string(&normalized).unwrap());
            copied_until = start + token.ru.get().len();
        }
    }
    if copied_until == 0 {
        return None;
    }
    normalized_json.push_str(&raw[copied_until..]);
    Some(normalized_json)
}

impl Configuration {
    pub(super) fn normalize_russian(&self) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let mut words = tx.prepare("SELECT id,words FROM word_sets WHERE language='ru'")?;
        let rows = words.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (id, original) = row?;
            let normalized = russian(&original);
            if original != normalized {
                tx.execute(
                    "UPDATE word_sets SET words=?1 WHERE id=?2",
                    (&normalized, id),
                )?;
            }
        }
        drop(words);
        let mut translations = tx.prepare("SELECT id,pairs_json FROM translation_sets WHERE source_lang='ru' AND target_lang='en'")?;
        let rows = translations.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (id, original) = row?;
            if let Some(normalized) = translation_json(&original) {
                tx.execute(
                    "UPDATE translation_sets SET pairs_json=?1 WHERE id=?2",
                    (&normalized, id),
                )?;
            }
        }
        drop(translations);
        let mut vocabulary = tx.prepare("SELECT e.id,e.ru FROM vocabulary_entries e JOIN vocabulary_sets s ON s.name=e.set_name WHERE s.source_lang='ru' AND s.target_lang='es'")?;
        let rows = vocabulary.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (id, original) = row?;
            let normalized = russian(&original);
            if original != normalized {
                tx.execute(
                    "UPDATE vocabulary_entries SET ru=?1 WHERE id=?2",
                    (&normalized, &id),
                )?;
            }
        }
        drop(vocabulary);
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn normalization_preserves_structure_languages_and_damaged_neighbors() {
        let config = Configuration::in_memory().unwrap();
        config.conn.execute_batch(r#"
            INSERT INTO word_sets VALUES(900,'personal','ru',4,'все всё Ёж ё');
            INSERT INTO word_sets VALUES(901,'foreign','en',1,'ё');
            INSERT INTO translation_sets VALUES(900,'personal_translation','ru','en',2,
            '[{"ru":"ёлка","en":"ё","extra":{"a":1}},{"ru":"\u0401ж","en":"hedgehog","id":"ё"}]');
            INSERT INTO translation_sets VALUES(901,'damaged','ru','en',1,'{ё');
            INSERT INTO vocabulary_sets VALUES('personal_vocabulary','ru','es','custom');
            INSERT INTO vocabulary_entries VALUES('personal:ё','personal_vocabulary','Ёлка','árbol');
        "#).unwrap();
        config.normalize_russian().unwrap();
        let words: String = config
            .conn
            .query_row("SELECT words FROM word_sets WHERE id=900", [], |r| r.get(0))
            .unwrap();
        assert_eq!(words, "все все Еж е");
        let foreign: String = config
            .conn
            .query_row("SELECT words FROM word_sets WHERE id=901", [], |r| r.get(0))
            .unwrap();
        assert_eq!(foreign, "ё");
        let raw: String = config
            .conn
            .query_row(
                "SELECT pairs_json FROM translation_sets WHERE id=900",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&raw).unwrap(),
            serde_json::json!([
                {"ru":"елка","en":"ё","extra":{"a":1}}, {"ru":"Еж","en":"hedgehog","id":"ё"}
            ])
        );
        let damaged: String = config
            .conn
            .query_row(
                "SELECT pairs_json FROM translation_sets WHERE id=901",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(damaged, "{ё");
        let ru: String = config
            .conn
            .query_row(
                "SELECT ru FROM vocabulary_entries WHERE id='personal:ё'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ru, "Елка");
        config.normalize_russian().unwrap();
        let repeated: String = config
            .conn
            .query_row(
                "SELECT pairs_json FROM translation_sets WHERE id=900",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(raw, repeated);
    }

    #[test]
    fn translation_updates_only_russian_tokens_and_preserves_exact_numbers() {
        let raw = r#"[ { "ru" : "\u0451лка", "en":"x", "large":18446744073709551617, "decimal":1.234567890123456789, "extra":1, "extra":2, "nested":{"ru":"ёж"} }, {"ru":"Ёж", "en":"\u0079"} ]"#;
        let expected = raw
            .replace(r#""\u0451лка""#, r#""елка""#)
            .replace(r#""Ёж""#, r#""Еж""#);
        let normalized = translation_json(raw).unwrap();
        assert_eq!(normalized, expected);
        assert!(translation_json(&normalized).is_none());
        assert_eq!(
            super::super::catalog::parse_translation_pairs(&normalized).unwrap(),
            vec![("елка".into(), "x".into()), ("Еж".into(), "y".into())]
        );
    }

    #[test]
    fn mixed_object_and_positional_pairs_normalize_and_load_consistently() {
        let config = Configuration::in_memory().unwrap();
        let raw = r#"[ {"ru":"ёж", "en":"hedgehog", "extra":18446744073709551617}, [ "\u0401лка", "tree" ] ]"#;
        config.conn.execute("INSERT INTO translation_sets(name,source_lang,target_lang,pair_count,pairs_json) VALUES('mixed','ru','en',2,?1)",[raw]).unwrap();
        assert_eq!(
            config.get_translation_pairs("mixed").unwrap(),
            vec![
                ("ёж".into(), "hedgehog".into()),
                ("Ёлка".into(), "tree".into())
            ]
        );
        config.normalize_russian().unwrap();
        let expected = raw
            .replace(r#""ёж""#, r#""еж""#)
            .replace(r#""\u0401лка""#, r#""Елка""#);
        for _ in 0..2 {
            assert_eq!(
                config.get_translation_pairs("mixed").unwrap(),
                vec![
                    ("еж".into(), "hedgehog".into()),
                    ("Елка".into(), "tree".into())
                ]
            );
            let stored: String = config
                .conn
                .query_row(
                    "SELECT pairs_json FROM translation_sets WHERE name='mixed'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(stored, expected);
            config.normalize_russian().unwrap();
        }
    }

    #[test]
    fn duplicate_required_fields_remain_damaged_and_byte_identical() {
        let config = Configuration::in_memory().unwrap();
        for (index, raw) in [
            r#"[{"ru":"кот","ru":"ёж","en":"hedgehog"}]"#,
            r#"[{"ru":"ёж","en":"cat","en":"hedgehog"}]"#,
            r#"[{"ru":"ёж","en":""}]"#,
        ]
        .iter()
        .enumerate()
        {
            let name = format!("damaged_{index}");
            config.conn.execute("INSERT INTO translation_sets(name,source_lang,target_lang,pair_count,pairs_json) VALUES(?1,'ru','en',1,?2)", (&name,raw)).unwrap();
            assert!(config.get_translation_pairs(&name).is_err());
            config.normalize_russian().unwrap();
            assert!(config.get_translation_pairs(&name).is_err());
            let stored: String = config
                .conn
                .query_row(
                    "SELECT pairs_json FROM translation_sets WHERE name=?1",
                    [&name],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(&stored, raw);
        }
    }

    #[test]
    fn failed_write_rolls_back_entire_normalization() {
        let config = Configuration::in_memory().unwrap();
        config.conn.execute_batch("INSERT INTO word_sets VALUES(900,'personal','ru',1,'ёж'); INSERT INTO vocabulary_sets VALUES('personal','ru','es','custom'); INSERT INTO vocabulary_entries VALUES('personal:1','personal','ёлка','árbol'); CREATE TRIGGER reject_normalization BEFORE UPDATE ON vocabulary_entries BEGIN SELECT RAISE(ABORT,'forced failure'); END;").unwrap();
        assert!(config.normalize_russian().is_err());
        let words: String = config
            .conn
            .query_row("SELECT words FROM word_sets WHERE id=900", [], |r| r.get(0))
            .unwrap();
        assert_eq!(words, "ёж");
        config
            .conn
            .execute_batch("DROP TRIGGER reject_normalization")
            .unwrap();
        config.normalize_russian().unwrap();
        assert_eq!(
            config
                .conn
                .query_row::<String, _, _>("SELECT words FROM word_sets WHERE id=900", [], |r| r
                    .get(0))
                .unwrap(),
            "еж"
        );
    }
}
