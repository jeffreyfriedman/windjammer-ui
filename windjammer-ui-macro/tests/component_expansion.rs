//! Expansion test for `#[component]`: the macro runs on a real struct and the generated
//! constructors, `Default` and `Clone` behave as documented. Compiling this file is itself
//! part of the proof: a macro that stops emitting `new`, `with_state` or `Default` breaks it.

use windjammer_ui_macro::component;

#[component]
struct Counter {
    count: i32,
    label: String,
}

#[component]
struct Generic<T: Clone + Default> {
    value: T,
}

#[test]
fn new_defaults_every_field() {
    let c = Counter::new();
    assert_eq!(c.count, 0);
    assert_eq!(c.label, "");
}

#[test]
fn with_state_sets_fields_in_declaration_order() {
    let c = Counter::with_state(7, "seven".to_string());
    assert_eq!(c.count, 7);
    assert_eq!(c.label, "seven");
}

#[test]
fn default_matches_new() {
    let d = Counter::default();
    let n = Counter::new();
    assert_eq!(d.count, n.count);
    assert_eq!(d.label, n.label);
}

#[test]
fn derives_clone() {
    let c = Counter::with_state(3, "x".to_string());
    let d = c.clone();
    assert_eq!(d.count, 3);
    assert_eq!(d.label, "x");
}

#[test]
fn generics_are_carried_through() {
    let g: Generic<u8> = Generic::with_state(9);
    assert_eq!(g.value, 9);
    assert_eq!(Generic::<u8>::new().value, 0);
}
