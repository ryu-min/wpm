//! Closed v1 dataset format, shared by the build script and runtime adapters.
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Profile {
    TypingRu,
    TypingEn,
    TranslationRuEn,
    SpanishWords,
    SpanishPhrases,
}
impl Profile {
    pub(crate) fn typing(self) -> bool {
        matches!(self, Self::TypingRu | Self::TypingEn)
    }
    pub(crate) fn spanish(self) -> bool {
        matches!(self, Self::SpanishWords | Self::SpanishPhrases)
    }
    pub(crate) fn language(self) -> &'static str {
        if self == Self::TypingRu {
            "ru"
        } else if self.spanish() {
            "es"
        } else {
            "en"
        }
    }
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Dataset {
    pub(crate) schema_version: u32,
    pub(crate) id: String,
    pub(crate) description: String,
    pub(crate) profile: Profile,
    #[serde(default, deserialize_with = "optional_level")]
    pub(crate) level: Option<String>,
    pub(crate) entries: Vec<Value>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pair {
    pub(crate) id: String,
    pub(crate) ru: String,
    pub(crate) target: String,
}
fn optional_level<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(Some)
}
fn text(s: &str) -> bool {
    !s.is_empty()
        && s.trim() == s
        && s.nfc().collect::<String>() == s
        && !s.chars().any(char::is_control)
}
impl Dataset {
    pub(crate) fn parse(source: &str, raw: &str) -> Result<Self, String> {
        let data: Self = serde_json::from_str(raw).map_err(|e| format!("{source}: {e}"))?;
        data.validate().map_err(|e| format!("{source}: {e}"))?;
        let filename = std::path::Path::new(source)
            .file_stem()
            .and_then(|x| x.to_str());
        if filename != Some(data.id.as_str()) {
            return Err(format!("{source}: id must match filename: {}", data.id));
        }
        Ok(data)
    }
    fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err("unsupported schema_version".into());
        }
        if !self
            .id
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_lowercase)
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err("invalid dataset id".into());
        }
        if !text(&self.description) || self.level.as_ref().is_some_and(|l| !text(l)) {
            return Err(
                "description/level must be nonempty NFC text without outer whitespace or controls"
                    .into(),
            );
        }
        if self.description.contains(['ё', 'Ё']) {
            return Err("description must use е/Е instead of ё/Ё".into());
        }
        if self.entries.is_empty() {
            return Err("entries must not be empty".into());
        }
        let mut ids = BTreeSet::new();
        let mut targets = BTreeSet::new();
        for (index, value) in self.entries.iter().enumerate() {
            let check = || -> Result<(), String> {
                if self.profile.typing() {
                    let word = value.as_str().ok_or("expected a word string")?;
                    if self.profile == Profile::TypingRu && word.contains(['ё', 'Ё']) {
                        return Err("typing-ru word must use е/Е instead of ё/Ё".into());
                    }
                    if !text(word) || word.chars().any(char::is_whitespace) {
                        return Err("invalid typing word".into());
                    }
                } else {
                    let pair: Pair =
                        serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
                    if !text(&pair.id)
                        || !pair.id.starts_with(&format!("{}:", self.id))
                        || pair.id.len() <= self.id.len() + 1
                    {
                        return Err("invalid entry id/prefix".into());
                    }
                    if !ids.insert(pair.id.clone()) {
                        return Err(format!("duplicate entry id {}", pair.id));
                    }
                    if pair.ru.contains(['ё', 'Ё']) {
                        return Err(format!("entry {} ru must use е/Е instead of ё/Ё", pair.id));
                    }
                    if !text(&pair.ru)
                        || !pair
                            .ru
                            .chars()
                            .any(|c| ('А'..='я').contains(&c) || c == 'ё' || c == 'Ё')
                        || !text(&pair.target)
                    {
                        return Err(
                            "ru/target must be nonempty NFC text (ru must contain Russian text)"
                                .into(),
                        );
                    }
                    if !targets.insert(pair.target.clone()) {
                        return Err(format!("duplicate target {}", pair.target));
                    }
                    if self.profile.spanish() {
                        let allowed = |c: char| {
                            c.is_ascii_alphabetic()
                                || "áéíóúüñÁÉÍÓÚÜÑ".contains(c)
                                || (c == ' ' && self.profile == Profile::SpanishPhrases)
                        };
                        if !pair.target.chars().all(allowed) || pair.target.contains("  ") {
                            return Err("invalid Spanish target letters/spaces".into());
                        }
                        if self.profile == Profile::SpanishWords
                            && pair.target != pair.target.to_lowercase()
                        {
                            return Err("spanish-words requires lowercase lemmas".into());
                        }
                    }
                }
                Ok(())
            };
            let mut check = check;
            check().map_err(|e| format!("entry {}: {e}", index + 1))?;
        }
        Ok(())
    }
    pub(crate) fn words(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }
    pub(crate) fn pairs(&self) -> Vec<Pair> {
        self.entries
            .iter()
            .map(|v| serde_json::from_value(v.clone()).unwrap())
            .collect()
    }
}

#[cfg(test)]
mod russian_tests {
    use super::*;
    #[test]
    fn rejects_yo_with_field_and_source_diagnostics() {
        let base = serde_json::json!({"schema_version":1,"id":"test_ru","description":"Русские слова","profile":"typing-ru","entries":["еж"]});
        for field in ["description", "entries"] {
            let mut value = base.clone();
            if field == "description" {
                value[field] = "Ёж".into();
            } else {
                value[field][0] = "ёж".into();
            }
            let error = Dataset::parse("test_ru.json", &value.to_string()).unwrap_err();
            assert!(error.contains("test_ru.json"));
            assert!(error.contains(if field == "description" {
                "description"
            } else {
                "entry 1"
            }));
        }
        let value = serde_json::json!({"schema_version":1,"id":"test_ru","description":"Переводы","profile":"translation-ru-en","entries":[{"id":"test_ru:0","ru":"ёж","target":"hedgehog"}]});
        let error = Dataset::parse("test_ru.json", &value.to_string()).unwrap_err();
        assert!(error.contains("test_ru:0 ru"));
    }
}
