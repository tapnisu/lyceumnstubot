use std::collections::BTreeMap;

use chrono::{Datelike, Duration, NaiveDate};
use itertools::Itertools;

use super::response::{
    ClassExchangeEntry, ClassScheduleEntry, NikaResponse, Schedule, TeachScheduleEntry,
};

const DATE_FORMAT: &str = "%d.%m.%Y";

pub struct NikaFormatter {}

impl NikaFormatter {
    pub fn format_class_schedule(nika: &NikaResponse, class_id: &str) -> String {
        format_week(
            nika,
            class_id,
            &nika.classes[class_id],
            &nika.class_schedule,
            &nika.class_exchange,
            |change, original| match change {
                ClassExchangeEntry::ClassScheduleEntry(entry) => Some(entry),
                ClassExchangeEntry::ClassExchangeOnlyS(marker) if marker.s == "F" => None,
                ClassExchangeEntry::ClassExchangeOnlyS(_) => original,
            },
            format_class_lesson,
        )
    }

    pub fn format_teacher_schedule(nika: &NikaResponse, teacher_id: &str) -> String {
        format_week(
            nika,
            teacher_id,
            &nika.teachers[teacher_id],
            &nika.teach_schedule,
            &nika.teach_exchange,
            |change, _| (change.s != "F").then_some(change),
            format_teacher_lesson,
        )
    }
}

fn format_week<'a, T, E>(
    nika: &NikaResponse,
    id: &str,
    name: &str,
    schedule: &'a Schedule<T>,
    exchanges: &'a Schedule<E>,
    replacement: impl Fn(&'a E, Option<&'a T>) -> Option<&'a T>,
    format_lesson: fn(&NikaResponse, u32, &T) -> Option<String>,
) -> String {
    let mut result = vec![format!("<i>Расписание для {name}:</i>")];
    let (period_id, period) = nika.periods.first_key_value().unwrap();
    let start = NaiveDate::parse_from_str(&period.b, DATE_FORMAT).unwrap();
    let end = NaiveDate::parse_from_str(&period.e, DATE_FORMAT).ok();
    let regular = schedule.get(period_id).and_then(|entries| entries.get(id));

    for offset in 0..7 {
        let date = start + Duration::days(offset);
        if end.is_some_and(|end| date > end) {
            break;
        }
        let day = date.weekday().number_from_monday();
        let Some(day_name) = nika.day_names.get(day as usize - 1) else {
            continue;
        };
        let date = date.format(DATE_FORMAT).to_string();

        // Regular slots use weekday * 100 + lesson. Exchanges use date and lesson.
        let mut lessons: BTreeMap<_, _> = regular
            .into_iter()
            .flatten()
            .filter_map(|(id, entry)| {
                let id = id.parse::<u32>().ok()?;
                (id / 100 == day).then_some((id % 100, Some(entry)))
            })
            .collect();

        if let Some(changes) = exchanges.get(id).and_then(|days| days.get(&date)) {
            for (number, exchange) in changes {
                let Ok(number) = number.parse() else { continue };
                let original = lessons.get(&number).copied().flatten();
                let entry = replacement(exchange, original);
                // Only show cancellations for lessons that were scheduled.
                if entry.is_some() || original.is_some() {
                    lessons.insert(number, entry);
                }
            }
        }

        let lines = lessons
            .into_iter()
            .filter_map(|(number, entry)| match entry {
                Some(entry) => format_lesson(nika, number, entry),
                None => Some(format!("{number}. <b>{}</b>", nika.lesson_canceled_str)),
            })
            .join("\n");
        if !lines.is_empty() {
            result.push(format!("<b>{day_name} / {date}:</b>\n{lines}"));
        }
    }
    result.join("\n\n")
}

fn format_class_lesson(
    nika: &NikaResponse,
    number: u32,
    entry: &ClassScheduleEntry,
) -> Option<String> {
    let mut entries = Vec::new();
    for (i, subject_id) in entry.s.iter().enumerate() {
        let tag = if entry.s.len() == 1 {
            format!("{number}.")
        } else {
            format!("{number}. <i>(Груп.{})</i>", i + 1)
        };
        let details = if subject_id == "F" {
            format!("<b>{}</b>", nika.lesson_canceled_str)
        } else if subject_id.is_empty()
            || entry.t.get(i).is_none_or(String::is_empty)
            || entry.r.get(i).is_none_or(String::is_empty)
        {
            "<b>нет занятий</b>".to_string()
        } else {
            let room = nika.rooms.get(&entry.r[i])?;
            let subject = nika.subjects.get(subject_id)?;
            let teacher = nika.teachers.get(&entry.t[i])?;
            let times = nika.lesson_times.get(&number.to_string())?;
            format!(
                "{room}: {subject} | {teacher} <code>{}-{}</code>",
                times[0], times[1]
            )
        };
        entries.push(format!("{tag} {details}"));
    }
    Some(entries.join("\n"))
}

fn format_teacher_lesson(
    nika: &NikaResponse,
    number: u32,
    entry: &TeachScheduleEntry,
) -> Option<String> {
    if entry.s == "M" {
        return None;
    }
    let subject = nika.subjects.get(&entry.s)?;
    let times = nika.lesson_times.get(&number.to_string())?;
    let room = entry
        .r
        .as_ref()
        .and_then(|id| nika.rooms.get(id))
        .map_or("-", String::as_str);
    let classes = entry.c.as_ref().map_or_else(
        || "-".to_string(),
        |ids| ids.iter().filter_map(|id| nika.classes.get(id)).join(", "),
    );

    Some(format!(
        "{number}. {room}: {subject} | {classes} <code>{}-{}</code>",
        times[0], times[1]
    ))
}

#[cfg(test)]
mod tests {
    use crate::nika::{client::NikaClient, formatter::NikaFormatter};

    #[tokio::test]
    async fn test_format() -> Result<(), Box<dyn std::error::Error>> {
        let nika = NikaClient::get_data().await?;

        for (class_id, class_name) in nika.classes.iter() {
            println!("testing class \"{class_name}\"");
            println!(
                "{:?}",
                nika.class_schedule
                    .clone()
                    .values()
                    .next()
                    .and_then(|classes| classes.get(class_id))
            );
            let schedule = NikaFormatter::format_class_schedule(&nika, class_id);
            assert!(
                !schedule.is_empty(),
                "format class \"{class_name}\" schedule"
            );
        }

        for (teacher_id, teacher_name) in nika.teachers.iter() {
            println!("testing teacher \"{teacher_name}\"");
            println!(
                "{:?}",
                nika.teach_schedule
                    .clone()
                    .values()
                    .next()
                    .and_then(|teachers| teachers.get(teacher_id))
            );
            let schedule = NikaFormatter::format_teacher_schedule(&nika, teacher_id);
            assert!(
                !schedule.is_empty(),
                "format teacher \"{teacher_name}\" schedule"
            );
        }

        Ok(())
    }
}
