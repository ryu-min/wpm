use crate::common::*;
use rusqlite::Connection;
use serde_json::json;
use std::time::Duration;

fn fixture(word: &str) -> TestDataDir {
    let data = TestDataDir::new();
    data.seed_wordset(word);
    let conn = Connection::open(data.as_ref().join("wordset.db")).unwrap();
    conn.execute("UPDATE word_sets SET name='personal_ru',language='ru'", [])
        .unwrap();
    conn.execute(
        "INSERT INTO word_sets(name,language,word_count,words) VALUES('en_1000','ru',1,?1)",
        [word],
    )
    .unwrap();
    data.write_settings(json!({"quick_start_wordset":"personal_ru"}));
    data
}
fn perfect(screen: &str) {
    assert!(screen.contains(PERFECT_ACCURACY), "{screen}");
    let wpm: f64 = screen
        .split("WPM:")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(wpm > 0.0, "{screen}");
}
#[test]
fn old_personal_typing_is_normalized_reopened_and_accepts_both_start_paths() {
    let data = fixture("ёлка");
    for _ in 0..2 {
        let run = run_wpm_capture(
            &[ENTER, "ёлка".as_bytes(), ENTER, "елка".as_bytes(), ESC, ESC],
            data.as_ref(),
        );
        assert!(run.screens[0].contains("елка"));
        perfect(&run.screens[1]);
        perfect(&run.screens[3]);
    }
    let run = run_wpm_capture(
        &[
            DOWN,
            DOWN,
            ENTER,
            DOWN,
            RIGHT,
            ENTER,
            "ёлка".as_bytes(),
            ESC,
            ESC,
        ],
        data.as_ref(),
    );
    perfect(&run.screens[6]);
    let conn = Connection::open(data.as_ref().join("wordset.db")).unwrap();
    assert_eq!(
        conn.query_row::<String, _, _>(
            "SELECT words FROM word_sets WHERE name='personal_ru'",
            [],
            |r| r.get(0)
        )
        .unwrap(),
        "елка"
    );
}
#[test]
fn typing_case_layout_backspace_and_highlight_follow_russian_rule() {
    use termwiz::color::ColorAttribute;
    for layout in [false, true] {
        for ignore_case in [false, true] {
            let data = fixture("Ёж");
            data.write_settings(json!({"quick_start_wordset":"personal_ru","typing_layout_conversion":layout,"typing_ignore_case":ignore_case}));
            let run = run_wpm_capture(
                &[
                    ENTER,
                    "э".as_bytes(),
                    b"\x7f",
                    "Ё".as_bytes(),
                    "ж".as_bytes(),
                    ESC,
                    ESC,
                ],
                data.as_ref(),
            );
            assert!(
                run.cells[3]
                    .iter()
                    .any(|(c, a)| c == "Е" && a.foreground() == ColorAttribute::PaletteIndex(2)),
                "{}",
                run.screens[3]
            );
            perfect(&run.screens[4]);
            let input = if ignore_case { "ёж" } else { "еж" };
            let run = run_wpm_capture(&[ENTER, input.as_bytes(), ESC, ESC], data.as_ref());
            assert_eq!(
                run.screens[1].contains(PERFECT_ACCURACY),
                ignore_case,
                "{}",
                run.screens[1]
            );
            let run = run_wpm_capture(&[ENTER, b"e", "ж".as_bytes(), ESC, ESC], data.as_ref());
            assert!(!run.screens[2].contains(PERFECT_ACCURACY));
            let run = run_wpm_capture(&[ENTER, b"~", "ж".as_bytes(), ESC, ESC], data.as_ref());
            assert_eq!(
                run.screens[2].contains(PERFECT_ACCURACY),
                layout,
                "{}",
                run.screens[2]
            );
        }
    }
}
#[test]
fn final_decomposed_yo_keeps_result_accuracy_and_time() {
    let data = fixture("е");
    let run = run_wpm_capture_with_pause(
        &[ENTER, "е".as_bytes(), "\u{308}".as_bytes(), ESC, ESC],
        data.as_ref(),
        Some((1, Duration::from_millis(1100))),
    );
    perfect(&run.screens[1]);
    perfect(&run.screens[2]);
    assert_eq!(run.screens[1], run.screens[2]);
}
#[test]
fn translations_normalize_old_cues_and_use_yo_after_restart_and_every_entry() {
    for spanish in [false, true] {
        let data = TestDataDir::new();
        data.seed_wordset("abc");
        let name = if spanish {
            data.seed_spanish("ru_es_a1", &[("ёлка", "x")]);
            "ru_es_a1"
        } else {
            data.seed_translation("ёлка", "x");
            "ru_en_a1"
        };
        data.write_settings(json!({"quick_start_mode":"translation","quick_start_translation_set":name,"translation_set":name}));
        for _ in 0..2 {
            let run = run_wpm_capture(
                &[
                    ENTER,
                    "ёлка x".as_bytes(),
                    ENTER,
                    "ёлка x".as_bytes(),
                    ESC,
                    ESC,
                ],
                data.as_ref(),
            );
            assert!(run.screens[0].contains("елка x"));
            perfect(&run.screens[1]);
            perfect(&run.screens[3]);
        }
        let run = run_wpm_capture(&[DOWN, ENTER, "ёлка x".as_bytes(), ESC, ESC], data.as_ref());
        perfect(&run.screens[2]);
        let run = run_wpm_capture(
            &[
                DOWN,
                DOWN,
                ENTER,
                RIGHT,
                ENTER,
                "ёлка x".as_bytes(),
                ESC,
                ESC,
            ],
            data.as_ref(),
        );
        perfect(&run.screens[5]);
    }
}
#[test]
fn damaged_neighbor_is_preserved_while_valid_set_runs() {
    let data = fixture("ёлка");
    data.seed_translation("кот", "cat");
    let conn = Connection::open(data.as_ref().join("wordset.db")).unwrap();
    conn.execute("UPDATE translation_sets SET pairs_json='{ё'", [])
        .unwrap();
    let run = run_wpm_capture(&[ENTER, "ёлка".as_bytes(), ESC, ESC], data.as_ref());
    perfect(&run.screens[1]);
    assert_eq!(
        conn.query_row::<String, _, _>("SELECT pairs_json FROM translation_sets", [], |r| r.get(0))
            .unwrap(),
        "{ё"
    );
    let run = run_wpm_capture(&[DOWN, ENTER, ESC, ESC], data.as_ref());
    assert!(!run.screens[1].contains("кот cat"));
    assert!(
        run.transcript.contains("Vocabulary")
            || run.transcript.contains("Error")
            || run.transcript.contains("error")
            || run.transcript.contains("Failed"),
        "{}",
        run.transcript
    );
}

#[test]
fn fresh_installation_persists_normalized_russian_training_fields() {
    let data = TestDataDir::new();
    data.write_settings(json!({"quick_start_wordset":"ru_50000"}));
    let run = run_wpm_capture(&[ENTER, ESC, CTRL_C], data.as_ref());
    assert!(!run.screens[0].contains(['ё', 'Ё']));
    let conn = Connection::open(data.as_ref().join("wordset.db")).unwrap();
    let words: i64 = conn.query_row("SELECT COUNT(*) FROM word_sets WHERE language='ru' AND (instr(words,'ё')>0 OR instr(words,'Ё')>0)", [], |r|r.get(0)).unwrap();
    let vocabulary: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM vocabulary_entries WHERE instr(ru,'ё')>0 OR instr(ru,'Ё')>0",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!((words, vocabulary), (0, 0));
    let mut query = conn
        .prepare(
            "SELECT pairs_json FROM translation_sets WHERE source_lang='ru' AND target_lang='en'",
        )
        .unwrap();
    for raw in query.query_map([], |r| r.get::<_, String>(0)).unwrap() {
        let pairs: serde_json::Value = serde_json::from_str(&raw.unwrap()).unwrap();
        assert!(
            pairs
                .as_array()
                .unwrap()
                .iter()
                .all(|p| !p["ru"].as_str().unwrap().contains(['ё', 'Ё']))
        );
    }
}

#[test]
fn old_translation_preserves_exact_extra_values_across_real_reopens() {
    let data = TestDataDir::new();
    data.seed_wordset("abc");
    data.seed_translation("ёлка", "x");
    data.write_settings(json!({"quick_start_mode":"translation"}));
    let conn = Connection::open(data.as_ref().join("wordset.db")).unwrap();
    let raw = r#"[ { "ru" : "\u0451лка", "en":"x", "integer":18446744073709551617, "decimal":1.234567890123456789, "nested":{"ru":"ёж"}, "extra":1, "extra":2 } ]"#;
    conn.execute(
        "UPDATE translation_sets SET pairs_json=?1 WHERE name='ru_en_a1'",
        [raw],
    )
    .unwrap();
    let expected = raw.replace(r#""\u0451лка""#, r#""елка""#);
    for _ in 0..2 {
        let run = run_wpm_capture(&[ENTER, "ёлка x".as_bytes(), ESC, ESC], data.as_ref());
        perfect(&run.screens[1]);
        let stored: String = conn
            .query_row(
                "SELECT pairs_json FROM translation_sets WHERE name='ru_en_a1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored, expected);
    }
}

#[test]
fn duplicate_translation_fields_keep_selection_error_and_original_json() {
    for raw in [
        r#"[{"ru":"кот","ru":"ёж","en":"hedgehog"}]"#,
        r#"[{"ru":"ёж","en":"cat","en":"hedgehog"}]"#,
    ] {
        let data = TestDataDir::new();
        data.seed_wordset("abc");
        data.seed_translation("кот", "cat");
        data.write_settings(json!({"quick_start_mode":"translation"}));
        let conn = Connection::open(data.as_ref().join("wordset.db")).unwrap();
        conn.execute(
            "UPDATE translation_sets SET pairs_json=?1 WHERE name='ru_en_a1'",
            [raw],
        )
        .unwrap();
        for _ in 0..2 {
            let run = run_wpm_capture(&[ENTER, ESC, ESC], data.as_ref());
            assert!(
                run.screens[0].contains("Vocabulary set unavailable or damaged"),
                "{}",
                run.screens[0]
            );
            let stored: String = conn
                .query_row(
                    "SELECT pairs_json FROM translation_sets WHERE name='ru_en_a1'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(stored, raw);
        }
    }
}

#[test]
fn mixed_object_and_positional_translation_pairs_normalize_on_real_reopens() {
    let data = TestDataDir::new();
    data.seed_wordset("abc");
    data.seed_translation("ёлка", "x");
    data.write_settings(json!({"quick_start_mode":"translation"}));
    let conn = Connection::open(data.as_ref().join("wordset.db")).unwrap();
    let raw =
        r#"[ { "ru":"ёлка", "en":"x", "extra":1.234567890123456789 }, [ "\u0451лка", "x" ] ]"#;
    conn.execute(
        "UPDATE translation_sets SET pair_count=2,pairs_json=?1 WHERE name='ru_en_a1'",
        [raw],
    )
    .unwrap();
    let expected = raw
        .replace(r#""ёлка""#, r#""елка""#)
        .replace(r#""\u0451лка""#, r#""елка""#);
    for _ in 0..2 {
        let run = run_wpm_capture(
            &[
                ENTER,
                "ёлка x".as_bytes(),
                ENTER,
                "ёлка x".as_bytes(),
                ESC,
                ESC,
            ],
            data.as_ref(),
        );
        assert!(run.screens[0].contains("елка x"), "{}", run.screens[0]);
        perfect(&run.screens[3]);
        let stored: String = conn
            .query_row(
                "SELECT pairs_json FROM translation_sets WHERE name='ru_en_a1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored, expected);
    }
}
