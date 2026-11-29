use super::common::{DOWN, ENTER, ESC, LEFT, RIGHT, TestDataDir, UP, run_course_capture};
use serde_json::Value;

fn catalog() -> Value {
    serde_json::from_str(include_str!(concat!(
        env!("OUT_DIR"),
        "/spanish-course.json"
    )))
    .unwrap()
}
fn count() -> usize {
    catalog()["modules"][0]["topics"][0]["entries"]
        .as_array()
        .unwrap()
        .len()
}
fn answer(screen: &str) -> Vec<u8> {
    let catalog = catalog();
    for entry in catalog["modules"][0]["topics"][0]["entries"]
        .as_array()
        .unwrap()
    {
        if screen
            .lines()
            .any(|line| line.trim() == entry["ru"].as_str().unwrap())
        {
            return entry["target"].as_str().unwrap().as_bytes().to_vec();
        }
    }
    panic!("cannot identify question from screen: {screen}");
}
fn run(keys: &[&[u8]], data: &TestDataDir) -> super::common::TestRun {
    run_course_capture(keys, data.as_ref(), (80, 24), &[])
}

#[test]
fn centered_main_form_remembers_all_choices_and_module_topics() {
    for width in [80, 81, 120] {
        let data = TestDataDir::new();
        let result = run_course_capture(
            &[b"", RIGHT, DOWN, RIGHT, DOWN, RIGHT, ESC],
            data.as_ref(),
            (width, 30),
            &[],
        );
        let screen = &result.screens[0];
        for label in ["Испанский", "Модуль", "Раздел", "Режим"] {
            assert!(screen.contains(label), "{screen}");
        }
        for line in screen.lines().filter(|line| {
            line.contains('<')
                || ["Испанский", "Модуль:", "Раздел:", "Режим:"].contains(&line.trim())
        }) {
            let start = line.chars().take_while(|c| c.is_whitespace()).count();
            let len = line.trim().chars().count();
            assert!(
                (2 * start + len).abs_diff(width) <= 1,
                "uncentered {line:?}"
            );
        }
        let restart = run(&[b"", ESC], &data);
        let selected = &result.screens[5];
        for value in selected
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with('<'))
        {
            assert!(restart.screens[0].contains(value), "{value}");
        }
    }
}

fn training_text() -> String {
    catalog()["modules"][0]["topics"][0]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            format!(
                "{} {}",
                e["ru"].as_str().unwrap(),
                e["target"].as_str().unwrap()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn text_keys(text: &str) -> Vec<Vec<u8>> {
    let mut keys = Vec::new();
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            keys.push(ENTER.to_vec());
        }
        keys.push(line.as_bytes().to_vec());
    }
    keys
}

#[test]
fn training_types_both_sides_and_backspace_crosses_pair_boundary_with_cell_styles() {
    use termwiz::{cell::Underline, color::ColorAttribute};
    let data = TestDataDir::new();
    let result = super::common::run_course_observing(
        &[
            ENTER,
            b"x",
            b"\x7f",
            "в".as_bytes(),
            "ода agua".as_bytes(),
            ENTER,
            b"\x7f",
            ENTER,
            "кофе cafe".as_bytes(),
            ESC,
            ESC,
        ],
        data.as_ref(),
        &[],
        &[
            (1, |_, cells| {
                cells.iter().any(|(t, a)| t == "в" && a.strikethrough())
            }),
            (2, |_, cells| {
                cells
                    .iter()
                    .any(|(t, a)| t == "в" && a.underline() != Underline::None)
            }),
            (3, |_, cells| {
                cells
                    .iter()
                    .any(|(t, a)| t == "в" && a.foreground() == ColorAttribute::PaletteIndex(2))
            }),
            (5, |_, cells| {
                cells
                    .iter()
                    .any(|(t, a)| t == "к" && a.underline() != Underline::None)
            }),
            (6, |_, cells| {
                !cells
                    .iter()
                    .any(|(t, a)| t == "к" && a.underline() != Underline::None)
            }),
            (7, |_, cells| {
                cells
                    .iter()
                    .any(|(t, a)| t == "к" && a.underline() != Underline::None)
            }),
            (9, |screen, _| screen.contains("Модуль")),
        ],
    );
    assert!(
        result.screens[0].contains("вода agua"),
        "{}",
        result.screens[0]
    );
    for (index, color, struck) in [(1, 1, true), (3, 2, false)] {
        let attrs = &result.cells[index]
            .iter()
            .find(|(t, a)| {
                t == "в"
                    && a.strikethrough() == struck
                    && a.foreground() == ColorAttribute::PaletteIndex(color)
            })
            .unwrap()
            .1;
        assert_eq!(attrs.foreground(), ColorAttribute::PaletteIndex(color));
        assert_eq!(attrs.strikethrough(), struck);
    }
    let cursor = result.cells[2]
        .iter()
        .find(|(t, a)| t == "в" && a.foreground() == ColorAttribute::PaletteIndex(3))
        .unwrap();
    assert_ne!(cursor.1.underline(), Underline::None);
    // Cursor underline on the second pair disappears when Backspace removes its preceding newline.
    let second = |index: usize| {
        result.cells[index]
            .iter()
            .find(|(t, a)| t == "к" && a.underline() != Underline::None)
            .is_some()
    };
    assert!(second(5));
    assert!(!second(6));
    assert!(second(7));
    assert!(result.screens[9].contains("Модуль"));
}

#[test]
fn full_training_auto_finishes_with_metrics_and_restarts_same_text() {
    for wrong in [false, true] {
        let data = TestDataDir::new();
        let text = training_text();
        let text = if wrong {
            format!("X{}", &text["в".len()..])
        } else {
            text
        };
        let chunks = text_keys(&text);
        let mut keys = vec![ENTER];
        keys.extend(chunks.iter().map(Vec::as_slice));
        let finish = keys.len() - 1;
        keys.extend([ENTER, ESC, ESC]);
        let result = run(&keys, &data);
        let screen = &result.screens[finish];
        assert!(screen.contains("WPM"), "{screen}");
        assert!(screen.contains("Точность печати"), "{screen}");
        assert_eq!(screen.contains("100.0%"), !wrong, "{screen}");
        assert!(result.screens[finish + 1].contains("вода agua"));
    }
}

#[test]
fn exam_hides_answers_accepts_empty_and_offers_error_training() {
    let data = TestDataDir::new();
    let mut keys = vec![DOWN, DOWN, RIGHT, ENTER];
    keys.extend(std::iter::repeat_n(ENTER, count()));
    keys.extend([DOWN, ENTER, ESC, ESC]);
    let result = run(&keys, &data);
    assert!(result.screens[3].contains("Ваш ответ"));
    assert!(!result.screens[3].contains("По-испански"));
    assert!(
        result.screens[3 + count()].contains("0 %") || result.screens[3 + count()].contains("0%")
    );
    assert!(result.screens[3 + count()].contains("Потренировать ошибки"));
    assert!(result.screens[5 + count()].contains("wpm"));
}

#[test]
fn correct_exam_finishes_and_can_repeat() {
    let data = TestDataDir::new();
    let mut keys = vec![DOWN, DOWN, RIGHT, ENTER];
    let mut responses = Vec::new();
    for _ in 0..count() {
        responses.push((keys.len(), answer as fn(&str) -> Vec<u8>));
        keys.extend([b"".as_slice(), ENTER]);
    }
    let finish = keys.len() - 1;
    keys.extend([ENTER, ESC, ESC]);
    let result = run_course_capture(&keys, data.as_ref(), (80, 24), &responses);
    assert!(
        result.screens[finish].contains("100"),
        "{}",
        result.screens[finish]
    );
    assert!(!result.screens[finish].contains("Посмотреть ошибки"));
    assert!(!result.screens[finish].contains("Потренировать ошибки"));
    assert!(result.screens[finish + 1].contains("1 из"));
}

#[test]
fn malformed_or_unknown_choices_recover_and_narrow_terminal_works() {
    let data = TestDataDir::new();
    std::fs::write(data.as_ref().join("course-settings.json"), "broken").unwrap();
    let result = run(&[b"", ESC], &data);
    assert!(result.screens[0].contains("поврежд"));
    std::fs::write(
        data.as_ref().join("course-settings.json"),
        r#"{"module":"missing","topics":{},"mode":"Training"}"#,
    )
    .unwrap();
    let result = run_course_capture(&[b"", ENTER, ESC, ESC], data.as_ref(), (40, 24), &[]);
    assert!(result.screens[0].contains("Испанский"));
    let small = run_course_capture(&[b"", ESC], data.as_ref(), (40, 8), &[]);
    assert!(small.screens[0].contains("терминал") || small.screens[0].contains("окно"));
}

#[test]
fn each_module_is_available_and_round_trip_restores_topic() {
    let data = TestDataDir::new();
    let mut keys = vec![b"".as_slice()];
    keys.extend(std::iter::repeat_n(RIGHT, 7));
    keys.extend([DOWN, RIGHT, LEFT, ESC]);
    let result = run_course_capture(&keys, data.as_ref(), (180, 24), &[]);
    for (index, module) in catalog()["modules"].as_array().unwrap().iter().enumerate() {
        assert!(
            result.screens[index].contains(&format!(
                "< {}. {} >",
                index + 1,
                module["title"].as_str().unwrap()
            )),
            "{}",
            result.screens[index]
        );
    }
}

#[test]
fn long_module_introduction_is_clipped_centered_and_restored_at_narrow_width() {
    let data = TestDataDir::new();
    let mut keys = vec![RIGHT; 7];
    keys.extend([DOWN, RIGHT, DOWN, RIGHT, ESC]);
    let result = run_course_capture(&keys, data.as_ref(), (40, 24), &[]);
    let selected = &result.screens[10];
    let expected = "< 8. Me resulta fácil conversar en es… >";
    assert_eq!(
        selected
            .lines()
            .find(|line| line.contains("< 8."))
            .unwrap()
            .trim(),
        expected,
        "{selected}"
    );
    for line in selected.lines().filter(|line| {
        line.contains('<') || ["Модуль:", "Раздел:", "Режим:"].contains(&line.trim())
    }) {
        assert_centered(line, 40);
    }
    let restart = run_course_capture(&[b"", ESC], data.as_ref(), (40, 24), &[]);
    assert_eq!(restart.screens[0], *selected);
    assert!(restart.screens[0].contains("< Экзамен >"));
}

#[test]
fn partial_exam_result_and_error_subset_are_consistent() {
    let data = TestDataDir::new();
    let mut keys = vec![DOWN, DOWN, RIGHT, ENTER, b"".as_slice(), ENTER];
    keys.extend(std::iter::repeat_n(ENTER, count() - 1));
    let finish = keys.len() - 1;
    keys.extend([DOWN, ENTER, ESC, ESC]);
    let result = run_course_capture(&keys, data.as_ref(), (80, 24), &[(4, answer)]);
    assert!(
        result.screens[finish].contains(&format!("Правильно 1 из {}", count())),
        "{}",
        result.screens[finish]
    );
    assert!(
        result.screens[finish + 2].contains("wpm"),
        "{}",
        result.screens[finish + 2]
    );
}

#[test]
fn failed_save_is_visible_and_does_not_replace_previous_file() {
    let data = TestDataDir::new();
    let file = data.as_ref().join("blocked");
    std::fs::write(&file, b"keep").unwrap();
    let result = run_course_capture(&[RIGHT, ESC], &file, (80, 24), &[]);
    assert!(
        result.screens[0].contains("сохран"),
        "{}",
        result.screens[0]
    );
    assert_eq!(std::fs::read(file).unwrap(), b"keep");
}

#[test]
fn abrupt_process_exit_preserves_changed_choices_without_a_lesson() {
    let data = TestDataDir::new();
    let before =
        super::common::run_course_interrupted(&[RIGHT, DOWN, RIGHT, DOWN, RIGHT], data.as_ref());
    let restart = run(&[b"", ESC], &data);
    for value in before
        .screens
        .last()
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with('<'))
    {
        assert!(restart.screens[0].contains(value), "{value}");
    }
}

#[test]
fn stale_topic_id_recovers_to_first_topic_and_can_start() {
    let data = TestDataDir::new();
    let module = catalog()["modules"][1]["id"].as_str().unwrap().to_owned();
    std::fs::write(data.as_ref().join("course-settings.json"),
        serde_json::to_vec(&serde_json::json!({"module":module,"topics":{module.clone():"removed"},"mode":"Training"})).unwrap()).unwrap();
    let result = run(&[b"", ENTER, ESC, ESC], &data);
    let catalog = catalog();
    let first = &catalog["modules"][1]["topics"][0];
    assert!(
        result.screens[0].contains("< 2. Quiero aprender español. >"),
        "{}",
        result.screens[0]
    );
    assert!(
        result.screens[0].contains(first["title"].as_str().unwrap()),
        "{}",
        result.screens[0]
    );
    assert!(
        result.screens[1].contains(first["entries"][0]["target"].as_str().unwrap()),
        "{}",
        result.screens[1]
    );
}

#[test]
fn narrow_long_answer_and_paged_results_keep_final_correction_reachable() {
    let data = TestDataDir::new();
    let wrong = format!("{}TAILMARK", "x".repeat(240));
    let mut keys = vec![DOWN, DOWN, RIGHT, ENTER];
    keys.extend([wrong.as_bytes(), ENTER]);
    for _ in 1..count() {
        keys.extend([b"".as_slice(), ENTER]);
    }
    let final_question = keys.len() - 2;
    keys.push(ENTER);
    keys.extend(std::iter::repeat_n(b"\x1b[6~".as_slice(), 30));
    let final_page = keys.len() - 1;
    keys.extend([ESC, ESC, ESC]);
    let result =
        super::common::run_course_waiting(&keys, data.as_ref(), (40, 24), &[(4, "TAILMARK")]);
    assert!(
        result.screens[4].contains("TAILMARK"),
        "{}",
        result.screens[final_question]
    );
    let catalog = catalog();
    let entry = catalog["modules"][0]["topics"][0]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| {
            result.screens[final_question]
                .lines()
                .any(|line| line.trim() == entry["ru"].as_str().unwrap())
        })
        .unwrap();
    assert!(
        result.screens[final_page].contains(entry["target"].as_str().unwrap()),
        "{}",
        result.screens[final_page]
    );
    assert!(
        result.screens[final_page].contains("Верный ответ"),
        "{}",
        result.screens[final_page]
    );
}

#[test]
fn training_input_uses_translation_layout_accents_and_case_rules_at_narrow_width() {
    let data = TestDataDir::new();
    // ENG physical keys spell Russian "вода", RU physical keys spell Spanish "agua".
    let r = run_course_capture(
        &[
            ENTER,
            b"djlf ",
            "фпгф".as_bytes(),
            ENTER,
            "кофе cafe".as_bytes(),
            ESC,
            ESC,
        ],
        data.as_ref(),
        (40, 24),
        &[],
    );
    use termwiz::color::ColorAttribute;
    for index in [2, 4] {
        assert!(
            r.cells[index]
                .iter()
                .filter(|(_, a)| a.foreground() == ColorAttribute::PaletteIndex(1))
                .count()
                == 0,
            "{}",
            r.screens[index]
        );
    }
    let r = run(&[ENTER, "В".as_bytes(), ESC, ESC], &data);
    let attrs = &r.cells[1]
        .iter()
        .find(|(t, a)| t == "в" && a.strikethrough())
        .unwrap()
        .1;
    assert_eq!(attrs.foreground(), ColorAttribute::PaletteIndex(1));
}

fn exam_correct_except_two(screen: &str) -> Vec<u8> {
    if screen.lines().any(|l| ["вода", "кофе"].contains(&l.trim())) {
        b"wrong".to_vec()
    } else {
        answer(screen)
    }
}

fn four_error_rounds(screen: &str) -> Vec<u8> {
    let pairs = if screen.find("вода agua").unwrap() < screen.find("кофе café").unwrap() {
        ["вода agua", "кофе cafe"]
    } else {
        ["кофе cafe", "вода agua"]
    };
    format!("{}\r", pairs.repeat(4).join("\r")).into_bytes()
}
fn final_error_round(screen: &str) -> Vec<u8> {
    // After four rounds the three-line viewport includes the preceding pair.
    let pairs = if screen.rfind("вода agua").unwrap() < screen.rfind("кофе café").unwrap()
    {
        ["вода agua", "кофе cafe"]
    } else {
        ["кофе cafe", "вода agua"]
    };
    pairs.join("\r").into_bytes()
}

#[test]
fn exam_two_errors_train_and_repeat_only_the_missed_pairs() {
    let data = TestDataDir::new();
    let mut keys = vec![DOWN, DOWN, RIGHT, ENTER];
    let mut responses = vec![];
    let result_at =
        append_exam_answers(&mut keys, &mut responses, count(), exam_correct_except_two);
    keys.extend([DOWN, ENTER]);
    let mut rounds = Vec::new();
    for repeat in 0..3 {
        let start = keys.len() - 1;
        responses.push((keys.len(), four_error_rounds));
        keys.push(b"");
        let fourth = keys.len() - 1;
        responses.push((keys.len(), final_error_round));
        keys.push(b"");
        rounds.push((start, fourth, keys.len() - 1));
        if repeat < 2 {
            keys.push(ENTER);
        }
    }
    keys.extend([ESC, ESC]);
    let observations: Vec<super::common::CellObservation> = rounds
        .iter()
        .flat_map(|&(start, fourth, finish)| {
            [
                (
                    start,
                    (|s: &str, _: &[_]| s.contains("0 wpm") && s.contains("0.0s"))
                        as fn(&str, &[_]) -> bool,
                ),
                (
                    fourth,
                    (|s: &str, _: &[_]| s.contains("wpm") && !s.contains("Точность печати"))
                        as fn(&str, &[_]) -> bool,
                ),
                (
                    finish,
                    (|s: &str, _: &[_]| s.contains("Точность печати")) as fn(&str, &[_]) -> bool,
                ),
            ]
        })
        .collect();
    let r = super::common::run_course_observing(&keys, data.as_ref(), &responses, &observations);
    assert!(r.screens[result_at].contains("Правильно 18 из 20"));
    for (_, _, finish) in rounds {
        assert!(
            r.screens[finish].contains("100.0%"),
            "{}",
            r.screens[finish]
        );
    }
}

#[test]
fn exam_accepts_missing_accent_and_repeat_uses_empty_answers() {
    fn no_accent(screen: &str) -> Vec<u8> {
        if screen.lines().any(|l| l.trim() == "кофе") {
            b"cafe".to_vec()
        } else {
            answer(screen)
        }
    }
    let data = TestDataDir::new();
    let mut keys = vec![DOWN, DOWN, RIGHT, ENTER];
    let mut responses = vec![];
    for _ in 0..count() {
        responses.push((keys.len(), no_accent as fn(&str) -> Vec<u8>));
        keys.extend([b"".as_slice(), ENTER]);
    }
    let at = keys.len() - 1;
    keys.push(ENTER);
    let repeat = keys.len() - 1;
    for _ in 0..count() {
        responses.push((keys.len(), no_accent as fn(&str) -> Vec<u8>));
        keys.extend([b"".as_slice(), ENTER]);
    }
    let repeated_result = keys.len() - 1;
    keys.extend([ESC, ESC]);
    let r = run_course_capture(&keys, data.as_ref(), (80, 24), &responses);
    assert!(
        r.screens[at].contains("Правильно 20 из 20 (100 %)"),
        "{}",
        r.screens[at]
    );
    for index in [at, repeated_result] {
        let screen = &r.screens[index];
        assert!(screen.contains("Правильно 20 из 20 (100 %)"), "{screen}");
        assert!(screen.contains("Сдать экзамен ещё раз"));
        assert!(screen.contains("К выбору режима"));
        assert!(!screen.contains("Посмотреть ошибки"));
        assert!(!screen.contains("Потренировать ошибки"));
    }
    let screen = &r.screens[repeat];
    assert!(screen.contains("1 из 20"), "{screen}");
    let input = screen
        .lines()
        .find(|line| line.trim().ends_with('_'))
        .unwrap();
    assert_eq!(input.trim(), "_");
}

fn selected_exam(data: &TestDataDir, module: &Value, topic: &Value) {
    std::fs::write(
        data.as_ref().join("course-settings.json"),
        serde_json::to_vec(&serde_json::json!({
            "module": module["id"],
            "topics": {module["id"].as_str().unwrap(): topic["id"]},
            "mode": "Exam"
        }))
        .unwrap(),
    )
    .unwrap();
}

fn current_exam_entry(screen: &str) -> Value {
    for module in catalog()["modules"].as_array().unwrap() {
        for topic in module["topics"].as_array().unwrap() {
            if screen.contains(&format!("Экзамен · {}", topic["title"].as_str().unwrap())) {
                for entry in topic["entries"].as_array().unwrap() {
                    if screen
                        .lines()
                        .any(|line| line.trim() == entry["ru"].as_str().unwrap())
                    {
                        return entry.clone();
                    }
                }
            }
        }
    }
    panic!("cannot identify exam entry: {screen}");
}

fn spanish_replacements(target: &str) -> String {
    target
        .chars()
        .map(|c| match c {
            'ñ' => 'n',
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' => 'ü',
            'ü' => 'ú',
            'a' => 'á',
            'e' => 'é',
            'i' => 'í',
            'o' => 'ó',
            'u' => 'ú',
            'n' => 'ñ',
            c => c,
        })
        .collect()
}

fn mixed_layout(target: &str) -> String {
    let latin = "qwertyuiopasdfghjklzxcvbnm";
    let russian = "йцукенгшщзфывапролдячсмить";
    target
        .chars()
        .enumerate()
        .map(|(index, c)| {
            if index % 2 == 0 {
                latin
                    .chars()
                    .position(|key| key == c)
                    .map(|position| russian.chars().nth(position).unwrap())
                    .unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

fn replaced_exam_answer(screen: &str) -> Vec<u8> {
    let entry = current_exam_entry(screen);
    let target = entry["target"].as_str().unwrap();
    let input = match target {
        "café" => " СФАУ ".to_string(),
        "té" => " TE\u{301} ".to_string(),
        "con azúcar" => " CON AZUCAR ".to_string(),
        _ => format!(
            " {} ",
            mixed_layout(&spanish_replacements(target)).to_uppercase()
        ),
    };
    input.into_bytes()
}

fn append_exam_answers(
    keys: &mut Vec<&[u8]>,
    responses: &mut Vec<super::common::ScreenResponse>,
    count: usize,
    respond: fn(&str) -> Vec<u8>,
) -> usize {
    for _ in 0..count {
        responses.push((keys.len(), respond));
        keys.extend([b"".as_slice(), ENTER]);
    }
    keys.len() - 1
}

#[test]
fn exam_accepts_spanish_replacements_layout_case_and_unicode_across_topics() {
    fn plain_u(screen: &str) -> Vec<u8> {
        if current_exam_entry(screen)["target"] == "pingüino" {
            b" PINGUINO ".to_vec()
        } else {
            replaced_exam_answer(screen)
        }
    }
    let catalog = catalog();
    let mut covered = String::new();
    for (module_index, topic_id, respond) in [
        (0, "topic-001", replaced_exam_answer as fn(&str) -> Vec<u8>),
        (0, "topic-002", replaced_exam_answer),
        (0, "topic-003", replaced_exam_answer),
        (1, "topic-033", replaced_exam_answer),
        (1, "topic-033", plain_u),
    ] {
        let module = &catalog["modules"][module_index];
        let topic = module["topics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|topic| topic["id"] == topic_id)
            .unwrap();
        let entries = topic["entries"].as_array().unwrap();
        for entry in entries {
            covered.push_str(entry["target"].as_str().unwrap());
        }
        let data = TestDataDir::new();
        selected_exam(&data, module, topic);
        let mut keys = vec![ENTER];
        let mut responses = vec![];
        let finish = append_exam_answers(&mut keys, &mut responses, entries.len(), respond);
        keys.extend([ESC, ESC]);
        let result = run_course_capture(&keys, data.as_ref(), (120, 30), &responses);
        let screen = &result.screens[finish];
        assert!(
            screen.contains(&format!(
                "Правильно {} из {} (100 %)",
                entries.len(),
                entries.len()
            )),
            "{topic_id}: {screen}"
        );
        assert!(!screen.contains("Посмотреть ошибки"), "{screen}");
        assert!(!screen.contains("Потренировать ошибки"), "{screen}");
    }
    for letter in "ñáéíóúü".chars() {
        assert!(covered.contains(letter), "missing {letter}");
    }
}

#[test]
fn exam_accepts_catalog_alternative_with_russian_layout() {
    fn alternative(screen: &str) -> Vec<u8> {
        let entry = current_exam_entry(screen);
        if entry["target"] == "apartamento" {
            assert!(
                entry["alternatives"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|answer| answer == "piso")
            );
            " ЗШЫЩ ".as_bytes().to_vec()
        } else {
            replaced_exam_answer(screen)
        }
    }
    let catalog = catalog();
    let module = &catalog["modules"][1];
    let topic = module["topics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|topic| topic["id"] == "topic-011")
        .unwrap();
    assert!(
        topic["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["target"] == "apartamento")
    );
    let data = TestDataDir::new();
    selected_exam(&data, module, topic);
    let mut keys = vec![ENTER];
    let mut responses = vec![];
    let count = topic["entries"].as_array().unwrap().len();
    let finish = append_exam_answers(&mut keys, &mut responses, count, alternative);
    keys.extend([ESC, ESC]);
    let result = run_course_capture(&keys, data.as_ref(), (120, 30), &responses);
    assert!(
        result.screens[finish].contains(&format!("Правильно {count} из {count} (100 %)")),
        "{}",
        result.screens[finish]
    );
}

#[test]
fn exam_one_real_error_among_replacements_drives_review_and_training() {
    fn one_error(screen: &str) -> Vec<u8> {
        if current_exam_entry(screen)["target"] == "café" {
            b" CaFi ".to_vec()
        } else {
            replaced_exam_answer(screen)
        }
    }
    let data = TestDataDir::new();
    let mut keys = vec![DOWN, DOWN, RIGHT, ENTER];
    let mut responses = vec![];
    let finish = append_exam_answers(&mut keys, &mut responses, count(), one_error);
    keys.extend([ENTER, ESC, DOWN, ENTER]);
    let start = keys.len() - 1;
    for round in 0..5 {
        if round > 0 {
            keys.push(ENTER);
        }
        keys.push("кофе cafe".as_bytes());
    }
    let done = keys.len() - 1;
    keys.extend([ESC, ESC]);
    let r = super::common::run_course_observing(
        &keys,
        data.as_ref(),
        &responses,
        &[
            (start, |s, _| s.contains("wpm")),
            (done, |s, _| s.contains("Точность печати")),
        ],
    );
    assert!(r.screens[finish].contains("Правильно 19 из 20 (95 %)"));
    assert!(r.screens[finish + 1].contains("CaFi"));
    assert!(!r.screens[start].contains("вода agua"));
    assert!(r.screens[done].contains("100.0%"));
    for index in (start..done).step_by(2) {
        assert!(
            r.cells[index].iter().any(|(t, a)| t == "é"
                && a.background() == termwiz::color::ColorAttribute::PaletteIndex(8)),
            "{}",
            r.screens[index]
        );
    }
}

#[test]
fn exam_rejects_incomplete_wrong_and_extra_content_in_full_answers() {
    fn invalid(screen: &str) -> Vec<u8> {
        let entry = current_exam_entry(screen);
        let target = entry["target"].as_str().unwrap();
        match target {
            "agua" => b"".to_vec(),
            "café" => b"caf".to_vec(),
            "chao" => b"chaoo".to_vec(),
            "gracias" => b"gracixs".to_vec(),
            "con leche" => b"conleche".to_vec(),
            "con hielo" => b"con  hielo".to_vec(),
            "hola" => b"hola!".to_vec(),
            _ => replaced_exam_answer(screen),
        }
    }
    let data = TestDataDir::new();
    let mut keys = vec![DOWN, DOWN, RIGHT, ENTER];
    let mut responses = vec![];
    let finish = append_exam_answers(&mut keys, &mut responses, count(), invalid);
    keys.push(ENTER);
    for _ in 0..8 {
        keys.push(b"\x1b[6~");
    }
    let last_review = keys.len() - 1;
    keys.extend([ESC, ESC, ESC]);
    let result = run_course_capture(&keys, data.as_ref(), (120, 40), &responses);
    assert!(
        result.screens[finish].contains("Правильно 13 из 20 (65 %)"),
        "{}",
        result.screens[finish]
    );
    let review = result.screens[finish + 1..=last_review].join("\n");
    for answer in [
        "(пустой ответ)",
        "caf",
        "chaoo",
        "gracixs",
        "conleche",
        "con  hielo",
        "hola!",
    ] {
        assert!(review.contains(answer), "missing {answer}: {review}");
    }
    for target in [
        "agua",
        "café",
        "chao",
        "gracias",
        "con leche",
        "con hielo",
        "hola",
    ] {
        assert!(review.contains(target), "missing {target}: {review}");
    }
}

#[test]
fn training_final_combining_mark_matches_joined_event_and_freezes_time() {
    let catalog = catalog();
    let module = &catalog["modules"][0];
    let topic = &module["topics"][7];
    let text = topic["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            format!(
                "{} {}",
                e["ru"].as_str().unwrap(),
                e["target"].as_str().unwrap()
            )
        })
        .collect::<Vec<_>>()
        .join(
            "
",
        );
    assert!(text.ends_with('ú'));
    let prefix = &text[..text.len() - 'ú'.len_utf8()];
    for split in [false, true] {
        let data = TestDataDir::new();
        std::fs::write(data.as_ref().join("course-settings.json"),
            serde_json::to_vec(&serde_json::json!({"module":module["id"],"topics":{module["id"].as_str().unwrap():topic["id"]},"mode":"Training"})).unwrap()).unwrap();
        let mut chunks = text_keys(prefix);
        chunks.push(if split {
            b"u".to_vec()
        } else {
            "ú".as_bytes().to_vec()
        });
        if split {
            chunks.push("́".as_bytes().to_vec());
        }
        let mut keys = vec![ENTER];
        keys.extend(chunks.iter().map(Vec::as_slice));
        let end = keys.len() - 1;
        keys.extend([b"", ESC, ESC]);
        let r = run(&keys, &data);
        assert!(r.screens[end].contains("100.0%"), "{}", r.screens[end]);
        let time = |i: usize| {
            r.screens[i]
                .lines()
                .find(|l| l.contains("Время"))
                .unwrap()
                .trim()
        };
        assert_eq!(time(end), time(end + 1));
        if split {
            assert_eq!(time(end - 1), time(end));
        }
    }
}

fn assert_centered(line: &str, width: usize) {
    let start = line.chars().take_while(|c| c.is_whitespace()).count();
    // Terminal cells, including CJK and combining input, have a display width.
    let content = line.trim();
    let display = termwiz::cell::unicode_column_width(content, None);
    assert!(
        (2 * start + display).abs_diff(width) <= 1,
        "width={width} start={start} display={display} {line:?}"
    );
}

#[test]
fn exam_input_and_question_are_centered_in_terminal_cells() {
    for width in [40, 80, 81, 120] {
        let data = TestDataDir::new();
        let r = run_course_capture(
            &[
                DOWN,
                DOWN,
                RIGHT,
                ENTER,
                "á界".as_bytes(),
                b"\x7f",
                ESC,
                ESC,
            ],
            data.as_ref(),
            (width, 24),
            &[],
        );
        for index in [3, 4, 5] {
            let screen = &r.screens[index];
            for label in ["По-русски", "Ваш ответ"] {
                assert_centered(screen.lines().find(|l| l.trim() == label).unwrap(), width);
            }
            let cue = screen
                .lines()
                .find(|line| {
                    catalog()["modules"][0]["topics"][0]["entries"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|entry| line.trim() == entry["ru"].as_str().unwrap())
                })
                .unwrap();
            assert_centered(cue, width);
            let input = screen.lines().find(|l| l.trim().ends_with('_')).unwrap();
            assert_centered(input, width);
            assert!(
                !screen.contains("Верный ответ") && !screen.contains("Правильно"),
                "{screen}"
            );
        }
    }
}

#[test]
fn exam_result_opens_errors_on_request_and_returns_to_same_menu() {
    let data = TestDataDir::new();
    let mut keys = vec![DOWN, DOWN, RIGHT, ENTER];
    keys.extend(std::iter::repeat_n(ENTER, count()));
    let result_at = keys.len() - 1;
    keys.extend([
        ENTER, b"\x1b[6~", ESC, ENTER, ESC, UP, DOWN, DOWN, ENTER, ESC, ESC,
    ]);
    let r = run(&keys, &data);
    let result = &r.screens[result_at];
    assert!(
        result.contains("Посмотреть ошибки") && result.contains("0 %"),
        "{result}"
    );
    assert!(
        !result.contains("Верный ответ") && !result.contains("(пустой ответ)"),
        "{result}"
    );
    let review = &r.screens[result_at + 1];
    assert!(
        review.contains("(пустой ответ)") && review.contains("Верный ответ"),
        "{review}"
    );
    assert_eq!(r.screens[result_at + 3], *result);
    assert_eq!(r.screens[result_at + 4], *review);
    assert!(
        r.screens[result_at + 9].contains("wpm"),
        "{}",
        r.screens[result_at + 9]
    );
}

fn wrong_water(screen: &str, wrong: &[u8]) -> Vec<u8> {
    if current_exam_entry(screen)["target"] == "agua" {
        wrong.to_vec()
    } else {
        replaced_exam_answer(screen)
    }
}
fn missing_water(screen: &str) -> Vec<u8> {
    wrong_water(screen, b"aga")
}
fn extra_water(screen: &str) -> Vec<u8> {
    wrong_water(screen, b"agxua")
}
fn trailing_water(screen: &str) -> Vec<u8> {
    wrong_water(screen, b"aguax")
}
fn empty_water(screen: &str) -> Vec<u8> {
    wrong_water(screen, b" ")
}
fn composed_cafe(screen: &str) -> Vec<u8> {
    if current_exam_entry(screen)["target"] == "café" {
        "cafe\u{301}x".as_bytes().to_vec()
    } else {
        replaced_exam_answer(screen)
    }
}
fn highlighted_letters(cells: &[(String, termwiz::cell::CellAttributes)]) -> String {
    cells
        .iter()
        .filter(|(_, a)| a.background() == termwiz::color::ColorAttribute::PaletteIndex(8))
        .map(|(t, _)| t.as_str())
        .collect()
}

#[test]
fn error_training_marks_exact_edits_and_preserves_matching_suffixes() {
    for (respond, marked) in [
        (missing_water as fn(&str) -> Vec<u8>, "u"),
        (extra_water, "u"),
        (trailing_water, "a"),
        (empty_water, "agua"),
        (composed_cafe, "é"),
    ] {
        let data = TestDataDir::new();
        let mut keys = vec![DOWN, DOWN, RIGHT, ENTER];
        let mut responses = vec![];
        append_exam_answers(&mut keys, &mut responses, count(), respond);
        keys.extend([DOWN, ENTER]);
        let start = keys.len() - 1;
        keys.extend([ESC, ESC]);
        let r = super::common::run_course_observing(
            &keys,
            data.as_ref(),
            &responses,
            &[(start, |s, c| {
                s.contains("wpm") && !highlighted_letters(c).is_empty()
            })],
        );
        assert_eq!(highlighted_letters(&r.cells[start]), marked.repeat(3));
        assert_eq!(r.screens[start].contains("кофе café"), marked == "é");
    }
}

#[test]
fn error_training_background_survives_input_correction_repeat_and_boundary_backspace() {
    fn one_error(screen: &str) -> Vec<u8> {
        if current_exam_entry(screen)["target"] == "café" {
            " СФАИ ".as_bytes().to_vec()
        } else {
            replaced_exam_answer(screen)
        }
    }
    fn marked_cursor(_: &str, c: &[(String, termwiz::cell::CellAttributes)]) -> bool {
        use termwiz::{cell::Underline, color::ColorAttribute};
        c.iter().any(|(t, a)| {
            t == "é"
                && a.background() == ColorAttribute::PaletteIndex(8)
                && a.foreground() == ColorAttribute::PaletteIndex(3)
                && a.underline() != Underline::None
        })
    }
    let data = TestDataDir::new();
    let mut keys = vec![DOWN, DOWN, RIGHT, ENTER];
    let mut responses = vec![];
    append_exam_answers(&mut keys, &mut responses, count(), one_error);
    keys.extend([DOWN, ENTER]);
    let start = keys.len() - 1;
    keys.extend([
        "кофе caf".as_bytes(),
        b"x",
        b"\x7f",
        b"e",
        ENTER,
        b"\x7f",
        ENTER,
        "кофе cafe\rкофе cafe\rкофе cafe\rкофе cafx".as_bytes(),
        ENTER,
        ESC,
        ESC,
    ]);
    let done = start + 8;
    let r = super::common::run_course_observing(
        &keys,
        data.as_ref(),
        &responses,
        &[
            (start, |_, c| highlighted_letters(c) == "ééé"),
            (start + 1, marked_cursor),
            (start + 2, |_, c| {
                c.iter().any(|(t, a)| {
                    t == "é"
                        && a.strikethrough()
                        && a.background() == termwiz::color::ColorAttribute::PaletteIndex(8)
                })
            }),
            (start + 3, marked_cursor),
            (start + 4, |_, c| {
                c.iter().any(|(t, a)| {
                    t == "é"
                        && a.foreground() == termwiz::color::ColorAttribute::PaletteIndex(2)
                        && a.background() == termwiz::color::ColorAttribute::PaletteIndex(8)
                })
            }),
            (done, |s, _| s.contains("Точность печати")),
            (done + 1, |s, c| {
                s.contains("0 wpm") && s.contains("0.0s") && highlighted_letters(c) == "ééé"
            }),
        ],
    );
    assert!(!r.screens[done].contains("100.0%"));
    assert_eq!(
        r.cells[start + 5]
            .iter()
            .filter(|(_, a)| a.underline() != termwiz::cell::Underline::None)
            .count(),
        1
    );
    assert!(
        !r.cells[start + 6]
            .iter()
            .any(|(t, a)| t == "к" && a.underline() != termwiz::cell::Underline::None)
    );
    assert!(r.screens[done + 2].contains("Модуль"));
}

#[test]
fn error_training_keeps_original_positions_while_wrapping_and_resizing() {
    fn response(screen: &str) -> Vec<u8> {
        let entry = current_exam_entry(screen);
        if entry["target"] == "aquí tiene" {
            "aquí tienx".as_bytes().to_vec()
        } else {
            entry["target"].as_str().unwrap().as_bytes().to_vec()
        }
    }
    fn marks_e(_: &str, cells: &[(String, termwiz::cell::CellAttributes)]) -> bool {
        let marked = highlighted_letters(cells);
        !marked.is_empty() && marked.chars().all(|c| c == 'e')
    }
    let data = TestDataDir::new();
    let cat = catalog();
    let module = &cat["modules"][1];
    let topic = &module["topics"][8];
    selected_exam(&data, module, topic);
    let mut keys = vec![ENTER];
    let mut responses = vec![];
    append_exam_answers(
        &mut keys,
        &mut responses,
        topic["entries"].as_array().unwrap().len(),
        response,
    );
    keys.extend([DOWN, ENTER]);
    let start = keys.len() - 1;
    keys.extend([
        "вот, держите (вежливое обращение) aquí tien".as_bytes(),
        b"",
        b"",
        b"e",
        ENTER,
        ESC,
        ESC,
    ]);
    let r = super::common::run_course_resizing(
        &keys,
        data.as_ref(),
        &responses,
        &[
            (start, marks_e),
            (start + 1, marks_e),
            (start + 2, marks_e),
            (start + 3, marks_e),
            (start + 4, marks_e),
            (start + 5, marks_e),
        ],
        &[(start + 2, 40), (start + 3, 120)],
    );
    for index in [start + 1, start + 2, start + 3] {
        assert!(
            r.cells[index].iter().any(|(t, a)| t == "e"
                && a.underline() != termwiz::cell::Underline::None
                && a.background() == termwiz::color::ColorAttribute::PaletteIndex(8)),
            "{}",
            r.screens[index]
        );
    }
    assert!(r.screens[start + 6].contains("Модуль"));
}

#[test]
fn error_training_excludes_accepted_alternative_from_every_round() {
    fn response(screen: &str) -> Vec<u8> {
        let entry = current_exam_entry(screen);
        match entry["target"].as_str().unwrap() {
            "apartamento" | "piso" => " ЗШЫЩ ".as_bytes().to_vec(),
            "con" => b"xon".to_vec(),
            _ => replaced_exam_answer(screen),
        }
    }
    let data = TestDataDir::new();
    let cat = catalog();
    let module = &cat["modules"][1];
    let topic = module["topics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "topic-011")
        .unwrap();
    selected_exam(&data, module, topic);
    let mut keys = vec![ENTER];
    let mut responses = vec![];
    append_exam_answers(
        &mut keys,
        &mut responses,
        topic["entries"].as_array().unwrap().len(),
        response,
    );
    keys.extend([DOWN, ENTER]);
    let start = keys.len() - 1;
    for round in 0..5 {
        if round > 0 {
            keys.push(ENTER);
        }
        keys.push("с con".as_bytes());
    }
    let done = keys.len() - 1;
    keys.extend([ESC, ESC]);
    let r = super::common::run_course_observing(
        &keys,
        data.as_ref(),
        &responses,
        &[(done, |s, _| s.contains("Точность печати"))],
    );
    for index in start..done {
        assert!(!r.screens[index].contains("apartamento"));
        assert!(!r.screens[index].contains("piso"));
    }
    assert!(r.screens[done].contains("100.0%"));
}

#[test]
fn russian_yo_is_normalized_and_accepted_in_training_and_five_error_rounds() {
    fn entries() -> Vec<Value> {
        catalog()["modules"][0]["topics"][3]["entries"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn aunt_wrong(screen: &str) -> Vec<u8> {
        if screen.lines().any(|l| l.trim() == "тетя") {
            return b"wrong".to_vec();
        }
        for e in entries() {
            if screen
                .lines()
                .any(|l| l.trim() == e["ru"].as_str().unwrap())
            {
                return e["target"].as_str().unwrap().as_bytes().to_vec();
            }
        }
        panic!("unrecognized question {screen}");
    }
    let data = TestDataDir::new();
    let c = catalog();
    let module = &c["modules"][0];
    let topic = &module["topics"][3];
    selected_exam(&data, module, topic);
    let text = entries()
        .iter()
        .map(|e| {
            format!(
                "{} {}",
                e["ru"].as_str().unwrap().replace('е', "ё"),
                e["target"].as_str().unwrap()
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    // Switch the remembered exam to ordinary training.
    let mut keys = vec![DOWN, DOWN, LEFT, ENTER];
    let chunks = text_keys(&text);
    keys.extend(chunks.iter().map(Vec::as_slice));
    let finish = keys.len() - 1;
    keys.extend([ESC, ESC]);
    let r = run_course_capture(&keys, data.as_ref(), (120, 40), &[]);
    assert!(
        r.screens[finish].contains("100.0%"),
        "{}",
        r.screens[finish]
    );
    selected_exam(&data, module, topic);
    let mut keys = vec![ENTER];
    let mut responses = vec![];
    let exam_end = append_exam_answers(&mut keys, &mut responses, entries().len(), aunt_wrong);
    keys.extend([ENTER]); // open error review
    let review = keys.len() - 1;
    keys.extend([ESC, DOWN, ENTER]);
    keys.push("Т".as_bytes());
    let wrong_case = keys.len() - 1;
    keys.push(b"\x7f");
    keys.push("тё".as_bytes());
    let correct_yo = keys.len() - 1;
    keys.push("тя tía".as_bytes());
    keys.push(ENTER);
    let remaining = "тётя tía\n".repeat(3) + "тётя tía";
    let remaining_chunks = text_keys(&remaining);
    keys.extend(remaining_chunks.iter().map(Vec::as_slice));
    let first_end = keys.len() - 1;
    keys.push(ENTER);
    let rounds = "тётя tía\n".repeat(4) + "тётя tía";
    let chunks = text_keys(&rounds);
    keys.extend(chunks.iter().map(Vec::as_slice));

    let second_end = keys.len() - 1;
    keys.extend([ESC, ESC]);
    let r = run_course_capture(&keys, data.as_ref(), (120, 40), &responses);
    use termwiz::color::ColorAttribute;
    assert!(
        r.cells[wrong_case]
            .iter()
            .any(|(c, a)| c == "т" && a.foreground() == ColorAttribute::PaletteIndex(1))
    );
    assert!(
        r.cells[correct_yo]
            .iter()
            .any(|(c, a)| c == "е" && a.foreground() == ColorAttribute::PaletteIndex(2))
    );
    assert!(
        r.screens[exam_end].contains("12 из 13"),
        "{}",
        r.screens[exam_end]
    );
    assert!(r.screens[review].contains("тетя"), "{}", r.screens[review]);
    for end in [first_end, second_end] {
        assert!(r.screens[end].contains("100.0%"), "{}", r.screens[end]);
    }
}

#[test]
fn normalized_russian_topic_title_is_visible_on_menu_and_training() {
    let data = TestDataDir::new();
    let c = catalog();
    let module = &c["modules"][4];
    let topic = &module["topics"][2];
    selected_exam(&data, module, topic);
    let r = run_course_capture(
        &[b"", DOWN, DOWN, LEFT, ENTER, ESC, ESC],
        data.as_ref(),
        (120, 30),
        &[],
    );
    let title = topic["title"].as_str().unwrap();
    assert!(title.contains("своем"), "{title}");
    assert!(r.screens[0].contains(title), "{}", r.screens[0]);
    assert!(r.screens[4].contains(title), "{}", r.screens[4]);
}
