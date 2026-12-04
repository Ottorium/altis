use super::{day_heading, lesson_text_style};
use super::lesson_block::render_lesson_group;
use super::lesson_modal::LessonModal;
use super::week_layout::{fill_breaks, group_by_time, time_slots, TimeSlot};
use crate::components::now_line::NowLine;
use crate::hooks::use_now;
use altis_core::models::ascii_timetable;
use altis_core::models::timetable::{DayTimeTable, Entity, LessonBlock, WeekTimeTable};
use altis_core::settings::VisualSettings;
use chrono::{Datelike, NaiveTime};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;
use yew::prelude::*;

/// Sets `--lesson-uniform-size` on the grid: the largest text size that fits the longest line of
/// every lesson across it and all its lines down it, so every lesson is written the same size.
/// The same estimate as `.lesson-line` makes per lesson. Lessons hidden for the other screen size
/// are left out.
fn fit_lesson_text(grid: &NodeRef) {
    let Some(grid) = grid.cast::<HtmlElement>() else { return };
    let Ok(texts) = grid.query_selector_all(".lesson .dynamic-text[data-chars]") else { return };
    let number = |element: &web_sys::Element, name: &str| element.get_attribute(name).and_then(|value| value.parse::<f64>().ok()).filter(|value| *value > 0.0);

    let mut size = f64::INFINITY;
    for index in 0..texts.length() {
        let Some(text) = texts.item(index).and_then(|node| node.dyn_into::<web_sys::Element>().ok()) else { continue };
        let Some(lesson) = text.parent_element().and_then(|lesson| lesson.dyn_into::<HtmlElement>().ok()) else { continue };
        let (width, height) = (f64::from(lesson.offset_width()), f64::from(lesson.offset_height()));
        let (Some(chars), Some(lines)) = (number(&text, "data-chars"), number(&text, "data-lines")) else { continue };
        if width == 0.0 || height == 0.0 {
            continue;
        }
        size = size.min(((width - 14.0) / (chars * 0.7)).min((height - 10.0) / (lines * 1.15)));
    }

    let style = grid.style();
    let _ = match size.is_finite() {
        true => style.set_property("--lesson-uniform-size", &format!("{size}px")),
        false => style.remove_property("--lesson-uniform-size").map(|_| ()),
    };
}

#[derive(Properties, PartialEq, Clone)]
pub struct WeekGridProps {
    pub timetable: WeekTimeTable,
    pub visual: VisualSettings,
    /// a teacher, class or room was picked in the lesson details, to show its timetable
    pub on_entity_select: Callback<Entity>,
}

/// The days of the week that are shown, in order, with the lessons that are shown of them in
/// the colours set for them
fn shown_days(timetable: &WeekTimeTable, visual: &VisualSettings) -> Vec<DayTimeTable> {
    let mut days: Vec<DayTimeTable> = timetable
        .days
        .iter()
        .map(|day| DayTimeTable { date: day.date, lessons: day.lessons.iter().filter(|lesson| visual.lesson_display.shows(lesson)).cloned().collect() })
        .filter(|day| visual.weekday_override.should_show(day.date.weekday(), !day.lessons.is_empty()))
        .collect();
    days.sort_by_key(|day| day.date);

    for lesson in days.iter_mut().flat_map(|day| &mut day.lessons) {
        visual.apply_color_override(lesson);
    }
    days
}

/// A week's timetable: a column per day, the lessons sized and placed by their times
#[function_component(WeekGrid)]
pub fn week_grid(props: &WeekGridProps) -> Html {
    let selected_group = use_state(|| None::<Vec<LessonBlock>>);
    let now = use_now();
    let grid = use_node_ref();

    // after every render the lessons may be others, and on resizing their blocks other sizes
    {
        let grid = grid.clone();
        use_effect(move || fit_lesson_text(&grid));
    }
    {
        let grid = grid.clone();
        use_effect_with((), move |_| {
            let on_resize = Closure::<dyn FnMut()>::new(move || fit_lesson_text(&grid));
            let window = web_sys::window();
            if let Some(window) = &window {
                let _ = window.add_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref());
            }
            move || {
                if let Some(window) = window {
                    let _ = window.remove_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref());
                }
            }
        });
    }

    let on_group_click = {
        let selected_group = selected_group.clone();
        Callback::from(move |lessons: Vec<LessonBlock>| {
            // a break has no details to show
            if lessons.iter().any(|lesson| !lesson.is_break()) {
                selected_group.set(Some(lessons));
            }
        })
    };

    let on_close = {
        let selected_group = selected_group.clone();
        Callback::from(move |_| selected_group.set(None))
    };

    let on_entity_click = {
        let selected_group = selected_group.clone();
        let on_entity_select = props.on_entity_select.clone();
        Callback::from(move |entity| {
            selected_group.set(None);
            on_entity_select.emit(entity);
        })
    };

    let days = shown_days(&props.timetable, &props.visual);

    if props.visual.force_ascii_timetable {
        return html! {
            <div class="d-flex flex-grow-1 flex-column">
                <pre>{ ascii_timetable::render(&WeekTimeTable { days }) }</pre>
            </div>
        };
    }

    let lessons: Vec<LessonBlock> = days.iter().flat_map(|day| day.lessons.clone()).collect();
    let first_start = lessons.iter().map(|lesson| lesson.time_range.start.time()).min();
    let last_end = lessons.iter().map(|lesson| lesson.time_range.end.time()).max();
    let (Some(first_start), Some(last_end)) = (first_start, last_end) else {
        return html! {
            <div class="d-flex flex-grow-1 flex-column">
                {"No lessons!"}
            </div>
        };
    };

    // the grid runs from `start` to `end`, and everything in it is placed in percent of that
    let (start, end) = props.visual.padded_range(first_start, last_end);
    let total_seconds = (end - start).num_seconds() as f64;
    let percent_of_day = |seconds: i64| seconds as f64 / total_seconds * 100.0;

    let render_time_slot = |slot: &TimeSlot| {
        let top = percent_of_day((slot.start - start).num_seconds());
        let height = percent_of_day((slot.end - slot.start).num_seconds());
        let label = |show: bool, time: NaiveTime| if show { time.format("%H:%M").to_string() } else { String::new() };

        html! {
            <div style={format!("top: {top}%; height: {height}%;")}
                  class={classes!("d-flex", "flex-column", "justify-content-between", "align-items-end", "border-bottom", "m-0", "week-time-slot", slot.after_break.then_some("border-top"))}>
                <div class="small pe-1">{ label(slot.label_start, slot.start) }</div>
                <div class="small pe-1">{ label(slot.label_end, slot.end) }</div>
            </div>
        }
    };

    let render_day = |day: &DayTimeTable| {
        let shows_now = props.visual.lesson_display.show_now_line && day.date == now.date() && (start..=end).contains(&now.time());
        let now_top = shows_now.then(|| percent_of_day((now.time() - start).num_seconds()));
        html! {
            <div class="border-start week-day">
                { for group_by_time(fill_breaks(day.lessons.clone(), start)).iter().map(|group| {
                    render_lesson_group(group, end - start, now, &props.visual, on_group_click.clone())
                })}
                if let Some(top) = now_top {
                    <NowLine {top} />
                }
            </div>
        }
    };

    html! {
        <>
            if let Some(lessons) = (*selected_group).clone() {
                <LessonModal {lessons} {on_close} {on_entity_click} />
            }

            <div ref={grid} class="d-flex flex-grow-1 flex-column h-100 w-100 overflow-hidden" style={lesson_text_style(&props.visual.lesson_text)}>
                <div class="d-flex w-100 bg-dark border-bottom">
                    <div class="week-time-column"></div>
                    <div class="d-flex flex-grow-1">
                        { for days.iter().map(|day| html! {
                            <div class="text-center border-start pb-1 week-day-head">
                                { day_heading(day.date) }
                            </div>
                        })}
                    </div>
                </div>

                <div class="d-flex flex-grow-1 w-100">
                    <div class="d-flex flex-column week-time-column">
                        { for time_slots(&lessons).iter().map(render_time_slot) }
                    </div>
                    <div class="d-flex flex-grow-1">
                        { for days.iter().map(render_day) }
                    </div>
                </div>
            </div>
        </>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use altis_core::models::timetable::LessonStatus;
    use chrono::NaiveDate;

    fn week(cancelled_on_monday: bool) -> WeekTimeTable {
        let day = |day: u32, lessons: Vec<LessonBlock>| DayTimeTable { date: NaiveDate::from_ymd_opt(2026, 9, day).unwrap(), lessons };
        let monday_status = if cancelled_on_monday { LessonStatus::Cancelled } else { LessonStatus::default() };
        WeekTimeTable {
            // out of order, the way nothing promises they aren't
            days: vec![day(19, vec![]), day(15, vec![LessonBlock::default()]), day(14, vec![LessonBlock { status: monday_status, ..Default::default() }])],
        }
    }

    #[test]
    fn shows_the_days_that_are_set_or_have_lessons_in_order() {
        let days = shown_days(&week(false), &VisualSettings::default());

        // the Saturday has no lessons and isn't always shown
        assert_eq!(days.iter().map(|day| day.date.day()).collect::<Vec<_>>(), vec![14, 15]);
    }

    #[test]
    fn a_day_with_nothing_but_hidden_lessons_counts_as_empty() {
        let mut visual = VisualSettings::default();
        visual.lesson_display.hide_cancelled = true;
        visual.weekday_override.only_lessons = true;

        let days = shown_days(&week(true), &visual);
        assert_eq!(days.iter().map(|day| day.date.day()).collect::<Vec<_>>(), vec![15]);

        // unless hidden, the cancelled lesson keeps its day
        visual.lesson_display.hide_cancelled = false;
        assert_eq!(shown_days(&week(true), &visual).len(), 2);
    }
}
