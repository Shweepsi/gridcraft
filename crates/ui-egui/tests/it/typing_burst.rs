//! A barcode scanner, or a slow frame, delivers several keystrokes in one frame: the character
//! that opens the cell editor, the rest of the entry, Enter or Tab, and even the next entry. Every
//! one of them reaches its cell.

use egui::{Event, Key, Modifiers};
use gridcraft_engine::Session;
use gridcraft_engine::core::{CellRef, Value};

use crate::common::{Harness, app, builder, harness_with};

fn harness() -> Harness {
    let mut session = Session::new();
    session.new_workbook();
    harness_with(builder().with_size(egui::vec2(1200.0, 800.0)), app(session), 4)
}

/// Every event of `typed` in one frame: `\n` is Enter, `\t` is Tab, the rest are characters.
fn burst(h: &mut Harness, typed: &str) {
    let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    for c in typed.chars() {
        match c {
            '\n' => h.input_mut().events.extend([key(Key::Enter, true), key(Key::Enter, false)]),
            '\t' => h.input_mut().events.extend([key(Key::Tab, true), key(Key::Tab, false)]),
            c => h.input_mut().events.push(Event::Text(c.to_string())),
        }
    }
    h.run_steps(12);
}

fn value(h: &Harness, cell: &str) -> Value {
    h.state().session.active().unwrap().wb.active().unwrap().value(CellRef::parse(cell).unwrap())
}

#[test]
fn a_scan_arriving_in_one_frame_is_entered_whole() {
    let mut h = harness();
    burst(&mut h, "2112053184\n");
    assert_eq!(value(&h, "A1"), Value::Number(2_112_053_184.0));
    assert!(h.state().editor.is_none(), "Enter commits the entry");
}

#[test]
fn two_scans_arriving_in_one_frame_fill_two_cells() {
    let mut h = harness();
    burst(&mut h, "2112053184\n2112052900\n");
    assert_eq!(value(&h, "A1"), Value::Number(2_112_053_184.0));
    assert_eq!(value(&h, "A2"), Value::Number(2_112_052_900.0));
}

#[test]
fn tab_in_a_burst_moves_to_the_next_column() {
    let mut h = harness();
    burst(&mut h, "11\t22\n");
    assert_eq!(value(&h, "A1"), Value::Number(11.0));
    assert_eq!(value(&h, "B1"), Value::Number(22.0));
}

#[test]
fn a_burst_without_enter_stays_in_the_editor() {
    let mut h = harness();
    burst(&mut h, "123");
    assert_eq!(h.state().editor.as_ref().map(|ed| ed.text.as_str()), Some("123"));
}

/// A drop-down list on A1, set up before anything is typed.
fn with_list(entries: &str) -> Harness {
    let mut h = harness();
    h.state_mut()
        .session
        .execute("data.validation", serde_json::json!({"range": "A1", "type": "list", "formula1": format!("\"{entries}\"")}))
        .unwrap();
    h
}

fn typed(h: &Harness) -> Option<&str> {
    h.state().editor.as_ref().map(|ed| ed.text.as_str())
}

#[test]
fn the_scan_behind_a_refused_entry_leaves_its_warning_up() {
    let mut h = with_list("First,Second");
    burst(&mut h, "zzz\n22\n");
    assert!(h.state().message.is_some(), "the next Enter must not close a warning nobody has seen");
    assert_eq!(typed(&h), Some("zzz"));
    assert_eq!(value(&h, "A2"), Value::Empty);
}

#[test]
fn the_scan_behind_an_entry_that_waits_for_a_choice_is_not_appended_to_it() {
    let mut h = with_list("A6 - Flaking,A7 - Flaking");
    burst(&mut h, "flaking\n22\n");
    assert_eq!(typed(&h), Some("flaking"));
    assert_eq!(value(&h, "A1"), Value::Empty);
}

/// Types "1" then Shift and `key` in one frame, Shift being up again by the time it is replayed.
fn shifted_from_c3(key: Key) -> String {
    let mut h = harness();
    h.state_mut().session.execute("edit.goTo", serde_json::json!({"reference": "C3"})).unwrap();
    h.run_steps(2);
    let event = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::SHIFT };
    h.input_mut().events.extend([Event::Text("1".into()), event(true), event(false)]);
    h.run_steps(12);
    assert_eq!(value(&h, "C3"), Value::Number(1.0));
    h.state().session.active().unwrap().selection.active.a1()
}

#[test]
fn a_held_shift_enter_still_moves_up() {
    assert_eq!(shifted_from_c3(Key::Enter), "C2");
}

#[test]
fn a_held_shift_tab_still_moves_left() {
    assert_eq!(shifted_from_c3(Key::Tab), "B3");
}
