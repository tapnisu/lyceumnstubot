use lyceumnstubot::nika::{formatter::NikaFormatter, response::NikaResponse};
use serde_json::{from_value, json};

fn schedule() -> NikaResponse {
    NikaResponse {
        periods: from_value(json!({
            "p": {"b": "05.01.2026", "e": "11.01.2026", "name": "Week"}
        }))
        .unwrap(),
        day_names: vec!["Monday".into(), "Tuesday".into()],
        lesson_times: from_value(json!({
            "1": ["8:00", "8:45"], "2": ["9:00", "9:45"], "3": ["10:00", "10:45"]
        }))
        .unwrap(),
        lesson_canceled_str: "Отменён".into(),
        classes: from_value(json!({"a": "7A", "b": "7B"})).unwrap(),
        subjects: from_value(json!({"1": "Math", "2": "Art"})).unwrap(),
        teachers: from_value(json!({"x": "X", "y": "Y"})).unwrap(),
        rooms: from_value(json!({"1": "101", "2": "202"})).unwrap(),
        class_schedule: from_value(json!({"p": {"a": {
            "101": {"s": ["1"], "t": ["x"], "r": ["1"]},
            "102": {"s": ["1"], "t": ["x"], "r": ["1"]},
            "201": {"s": ["1"], "t": ["x"], "r": ["1"]}
        }}}))
        .unwrap(),
        teach_schedule: from_value(json!({"p": {"x": {
            "101": {"s": "1", "c": ["a"], "r": "1"},
            "102": {"s": "1", "c": ["a"], "r": "1"},
            "103": {"s": "M"}
        }}}))
        .unwrap(),
        ..Default::default()
    }
}

#[test]
fn class_exchanges_apply_to_the_matching_date_and_lesson() {
    let mut nika = schedule();
    nika.class_exchange = from_value(json!({"a": {
        "05.01.2026": {
            "1": {"s": ["2", "1"], "t": ["y", "x"], "r": ["2", "1"]},
            "2": {"s": "F"}
        },
        "12.01.2026": {"1": {"s": "F"}}
    }}))
    .unwrap();

    assert_eq!(
        NikaFormatter::format_class_schedule(&nika, "a"),
        concat!(
            "<i>Расписание для 7A:</i>\n\n<b>Monday / 05.01.2026:</b>\n",
            "1. <i>(Груп.1)</i> 202: Art | Y <code>8:00-8:45</code>\n",
            "1. <i>(Груп.2)</i> 101: Math | X <code>8:00-8:45</code>\n",
            "2. <b>Отменён</b>\n\n<b>Tuesday / 06.01.2026:</b>\n",
            "1. 101: Math | X <code>8:00-8:45</code>"
        )
    );
}

#[test]
fn teacher_exchanges_keep_rooms_and_classes_and_add_new_lessons() {
    let mut nika = schedule();
    nika.teach_exchange = from_value(json!({"x": {
        "05.01.2026": {"1": {"s": "F"}, "2": {"s": "2", "c": ["b", "a"], "r": "2"}},
        "06.01.2026": {"3": {"s": "2", "c": ["b"]}}
    }}))
    .unwrap();

    assert_eq!(
        NikaFormatter::format_teacher_schedule(&nika, "x"),
        concat!(
            "<i>Расписание для X:</i>\n\n<b>Monday / 05.01.2026:</b>\n",
            "1. <b>Отменён</b>\n2. 202: Art | 7B, 7A <code>9:00-9:45</code>\n\n",
            "<b>Tuesday / 06.01.2026:</b>\n3. -: Art | 7B <code>10:00-10:45</code>"
        )
    );
}

#[test]
fn an_exchange_can_be_the_only_lesson() {
    let mut nika = schedule();
    nika.class_exchange = from_value(json!({"b": {
        "06.01.2026": {"3": {"s": ["2"], "t": ["y"], "r": ["2"]}}
    }}))
    .unwrap();

    let schedule = NikaFormatter::format_class_schedule(&nika, "b");
    assert!(schedule.contains("3. 202: Art | Y <code>10:00-10:45</code>"));
    assert_eq!(
        NikaFormatter::format_teacher_schedule(&nika, "y"),
        "<i>Расписание для Y:</i>"
    );
}

#[test]
fn sunday_period_start_keeps_monday_changes_on_monday() {
    let mut nika = schedule();
    nika.periods.get_mut("p").unwrap().b = "04.01.2026".into();
    nika.teach_exchange = from_value(json!({"x": {
        "05.01.2026": {"3": {"s": "2", "r": "2"}},
        "06.01.2026": {"2": {"s": "F"}}
    }}))
    .unwrap();

    let schedule = NikaFormatter::format_teacher_schedule(&nika, "x");
    assert!(schedule.contains("Monday / 05.01.2026"));
    assert!(schedule.contains("3. 202: Art | - <code>10:00-10:45</code>"));
    assert!(!schedule.contains("Tuesday"));
}

#[test]
fn exchanges_do_not_leak_between_people_or_past_the_period_end() {
    let mut nika = schedule();
    nika.periods.get_mut("p").unwrap().e = "05.01.2026".into();
    nika.teach_exchange = from_value(json!({
        "x": {"06.01.2026": {"1": {"s": "2", "r": "2"}}},
        "y": {"05.01.2026": {"1": {"s": "F"}}}
    }))
    .unwrap();

    assert_eq!(
        NikaFormatter::format_teacher_schedule(&nika, "x"),
        concat!(
            "<i>Расписание для X:</i>\n\n<b>Monday / 05.01.2026:</b>\n",
            "1. 101: Math | 7A <code>8:00-8:45</code>\n",
            "2. 101: Math | 7A <code>9:00-9:45</code>"
        )
    );
}
