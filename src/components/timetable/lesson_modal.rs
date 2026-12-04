use crate::components::modal::Modal;
use altis_core::models::timetable::{ChangeStatus, Entity, LessonBlock, LessonStatus, Tracked};
use web_sys::MouseEvent;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct LessonModalProps {
    /// the lessons of the block that was clicked
    pub lessons: Vec<LessonBlock>,
    pub on_close: Callback<()>,
    /// a teacher, class or room was clicked, to show its timetable
    pub on_entity_click: Callback<Entity>,
}

/// The details of the lessons that take place at the same time
#[function_component(LessonModal)]
pub fn lesson_modal(props: &LessonModalProps) -> Html {
    html! {
        <Modal title="Time Block Details" on_close={props.on_close.clone()} large=true body_class="p-4" limit_body_height=true>
            { for props.lessons.iter().filter(|lesson| !lesson.is_break()).map(|lesson| render_lesson(lesson, &props.on_entity_click)) }
        </Modal>
    }
}

/// What became of the lesson, and the colour that is told in. `None` for a lesson that takes place
/// as planned.
fn status_badge(lesson: &LessonBlock) -> Option<(String, &'static str)> {
    let (label, class) = match &lesson.status {
        LessonStatus::Cancelled => ("Cancelled", "bg-danger"),
        LessonStatus::Changed => ("Changed", "bg-info text-dark"),
        LessonStatus::Additional => ("Additional", "bg-success"),
        LessonStatus::Other(status) if status.is_empty() || status == "REGULAR" => return None,
        LessonStatus::Other(status) => return Some((status.clone(), "bg-primary text-black")),
    };
    Some((label.to_string(), class))
}

/// What one of the texts Untis sends along with a lesson is, in words
fn text_label(key: &str) -> &str {
    match key {
        "notesAll" => "Notes",
        "lessonText" => "Lesson text",
        "substitutionText" => "Substitution",
        "statusDetail" => "Status",
        "name" => "Name",
        "userName" => "User",
        other => other,
    }
}

/// An Untis code such as `NORMAL_TEACHING_PERIOD` written as words
fn humanize(code: &str) -> String {
    let words = code.replace('_', " ").to_lowercase();
    let mut chars = words.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// The lesson's subjects written out in full, its kind if it has none
fn lesson_title(lesson: &LessonBlock) -> String {
    let subjects: Vec<String> = lesson.entities.iter().filter(|entity| entity.inner.is_subject() && entity.status != ChangeStatus::Removed).map(|entity| entity.inner.long_name()).filter(|name| !name.is_empty()).collect();
    match subjects.is_empty() {
        true => humanize(lesson.kind.as_str()),
        false => subjects.join(", "),
    }
}

fn render_lesson(lesson: &LessonBlock, on_entity_click: &Callback<Entity>) -> Html {
    let hex = lesson.color_hex.trim_start_matches('#');
    // an entity without a name is one Untis doesn't show, it is left out
    let named = lesson.entities.iter().filter(|entity| !entity.inner.name().is_empty());
    let cancelled = lesson.is_cancelled();

    html! {
        <div class="card mb-3 shadow-sm border-0 lesson-detail-card" style={format!("--lesson-color: #{hex};")}>
            <div class="card-body text-light">
                <h5 class="card-title fw-bold mb-1 text-white">{ lesson_title(lesson) }</h5>
                <div class="small text-light opacity-75 mb-2">{ humanize(lesson.kind.as_str()) }</div>

                <div class="d-flex flex-wrap align-items-center gap-2 mb-3">
                    if lesson.is_exam() {
                        <span class="badge bg-warning text-dark">{"Exam"}</span>
                    }
                    if let Some((label, class)) = status_badge(lesson) {
                        <span class={format!("badge {class}")}>{ label }</span>
                    }
                    <span class="text-light small">
                        <i class="bi bi-clock me-1"></i>
                        { format!("{} {} - {}", lesson.time_range.start.format("%a %d.%m."), lesson.time_range.start.format("%H:%M"), lesson.time_range.end.format("%H:%M")) }
                    </span>
                </div>

                <div class="d-flex flex-wrap gap-2">
                    { for named.map(|entity| render_entity(entity, cancelled, on_entity_click)) }
                </div>

                // Untis sends its icons by name, not as anything that can be drawn
                if !lesson.icons.is_empty() {
                    <div class="d-flex flex-wrap gap-2 mt-2">
                        { for lesson.icons.iter().map(|icon| html! {
                            <span class="badge bg-secondary"><i class="bi bi-tag me-1" aria-hidden="true"></i>{ humanize(icon) }</span>
                        })}
                    </div>
                }

                { for lesson.texts.iter().filter(|texts| texts.values().any(|text| !text.trim().is_empty())).map(|texts| html! {
                    <div class="mt-2 pt-2 border-top border-secondary">
                        { for texts.iter().filter(|(_, text)| !text.trim().is_empty()).map(|(key, text)| html! {
                            <div class="small text-light lesson-detail-text">
                                <strong>{ format!("{}: ", text_label(key)) }</strong>
                                { text }
                            </div>
                        })}
                    </div>
                })}

                if !lesson.link.is_empty() {
                    <div class="mt-3">
                        <a href={lesson.link.clone()} target="_blank" rel="noopener noreferrer" class="btn btn-sm btn-outline-info p-1 px-2 text-decoration-none">
                            <i class="bi bi-link-45deg me-1"></i>{"View Attachment"}
                        </a>
                    </div>
                }
            </div>
        </div>
    }
}

/// What a change did to a teacher, class, room or subject of the lesson, in words. `None` for
/// one that is there as planned.
fn change_label(entity: &Tracked<Entity>, cancelled: bool) -> Option<&'static str> {
    let is_teacher = entity.inner.is_teacher();
    match entity.status {
        ChangeStatus::Removed if is_teacher => Some("absent"),
        ChangeStatus::Removed => Some("removed"),
        // a lesson that doesn't take place has no one there, whoever was planned
        _ if cancelled => Some("cancelled"),
        ChangeStatus::Changed if is_teacher => Some("substitute"),
        ChangeStatus::Changed => Some("instead"),
        ChangeStatus::New => Some("added"),
        ChangeStatus::Regular => None,
    }
}

/// A chip for a teacher, class, room, subject or note of the lesson. The ones that have a
/// timetable of their own open it when clicked.
fn render_entity(entity: &Tracked<Entity>, cancelled: bool, on_entity_click: &Callback<Entity>) -> Html {
    let (background_class, icon) = match entity.inner {
        Entity::Teacher(_) => ("bg-primary", "bi-person-badge"),
        Entity::Class(_) => ("bg-success", "bi-people"),
        Entity::Room(_) => ("bg-warning text-dark", "bi-geo-alt"),
        Entity::Subject(_) => ("bg-info text-dark", "bi-book"),
        Entity::Info(_) => ("bg-secondary", "bi-info-circle"),
    };

    let has_timetable = entity.inner.kind().is_some();
    let onclick = has_timetable.then(|| {
        let (on_entity_click, entity) = (on_entity_click.clone(), entity.inner.clone());
        Callback::from(move |_: MouseEvent| on_entity_click.emit(entity.clone()))
    });

    // what is not there is struck through and faded, so what is stands out
    let gone = entity.status == ChangeStatus::Removed || cancelled;
    let label = change_label(entity, cancelled);
    let label_class = match entity.status {
        ChangeStatus::Removed => "bg-danger text-white",
        _ if cancelled => "bg-danger text-white",
        ChangeStatus::Changed | ChangeStatus::New => "bg-dark text-success",
        ChangeStatus::Regular => "",
    };

    // one that opens a timetable is a button, so it can be reached and pressed without a pointer
    html! {
        <@{if has_timetable { "button" } else { "div" }}
             type={has_timetable.then_some("button")}
             class={classes!("d-inline-flex", "align-items-center", "px-2", "py-1", "rounded-1", "border-0", "text-black", "shadow-sm", "entity-chip",
                             background_class, has_timetable.then_some("has-timetable"), gone.then_some("is-gone"))}
             title={has_timetable.then_some("Show timetable")}
             {onclick}>
            <i class={format!("bi {icon} me-2")} aria-hidden="true"></i>
            <span>
                if gone {
                    <del><strong>{ entity.inner.name() }</strong></del>
                } else {
                    <strong>{ entity.inner.name() }</strong>
                }
                // the name written out, where Untis has one beside the abbreviation
                if entity.inner.long_name() != entity.inner.name() {
                    <span class="ms-1 opacity-75">{ entity.inner.long_name() }</span>
                }
            </span>
            if let Some(label) = label {
                <span class={format!("badge ms-2 entity-chip-label {label_class}")}>{ label }</span>
            }
            if has_timetable {
                <i class="bi bi-chevron-right ms-1" aria-hidden="true"></i>
            }
        </@>
    }
}
