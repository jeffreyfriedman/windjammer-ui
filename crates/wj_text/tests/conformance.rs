//! Conformance fixtures for `wj-text`: font fallback, metrics, line breaking and text accessibility.
//!
//! Oracles come from the embedded font's own tables (cmap, hmtx, hhea/OS/2 via `ttf-parser`), so
//! the fixtures need no extra font files and no system fonts, and give the same answer on every
//! platform. Line contents are reconstructed from glyph ids, so a fixture checks which characters
//! land on which line, not just how many lines there are.
use std::collections::BTreeMap;

use wj_paint::{TextLayout, TextLayouter};
use wj_scene::{Role, Scene, Semantics, TextProps};
use wj_text::{TextEngine, DEFAULT_FONT};

/// Font id `wj-text` gives the embedded font (stable across runs and processes).
const EMBEDDED_FONT_ID: u64 = 1;

fn face() -> ttf_parser::Face<'static> {
    ttf_parser::Face::parse(DEFAULT_FONT, 0).expect("embedded font parses")
}

fn gid(ch: char) -> u32 {
    face().glyph_index(ch).unwrap_or_else(|| panic!("embedded font lacks {ch:?}")).0 as u32
}

fn glyph_ids(l: &TextLayout) -> Vec<u32> {
    l.runs.iter().flat_map(|r| r.glyphs.iter().map(|g| g.id)).collect()
}

/// Text of each line, in order: glyphs are grouped by run baseline and mapped back to characters
/// through the cmap of the characters in `source`; trailing spaces are trimmed.
fn lines(l: &TextLayout, source: &str) -> Vec<String> {
    let back: BTreeMap<u32, char> = source.chars().filter(|c| !c.is_control()).map(|c| (gid(c), c)).collect();
    let mut by_baseline: Vec<(f32, String)> = vec![];
    for run in &l.runs {
        let text: String = run.glyphs.iter().filter_map(|g| back.get(&g.id)).collect();
        match by_baseline.iter_mut().find(|(y, _)| (*y - run.y).abs() < 0.01) {
            Some((_, s)) => s.push_str(&text),
            None => by_baseline.push((run.y, text)),
        }
    }
    by_baseline.sort_by(|a, b| a.0.total_cmp(&b.0));
    by_baseline.into_iter().map(|(_, s)| s.trim_end().to_string()).collect()
}

// ---------------------------------------------------------------- font fallback

#[test]
fn uncovered_characters_fall_back_to_notdef_in_the_embedded_font() {
    let f = face();
    assert!(f.glyph_index('A').is_some(), "precondition: the embedded font covers Latin");
    assert!(f.glyph_index('\u{6F22}').is_none(), "precondition: the embedded font lacks CJK ideographs");
    let mut e = TextEngine::new();
    let l = e.layout("A\u{6F22}A", 20.0, None);
    assert_eq!(glyph_ids(&l), vec![gid('A'), 0, gid('A')], "an uncovered character becomes .notdef (glyph 0), in place");
    for run in &l.runs {
        assert_eq!(run.font.id, EMBEDDED_FONT_ID, "no system font is consulted by the default engine");
    }
    let notdef = l.runs.iter().flat_map(|r| &r.glyphs).nth(1).unwrap();
    let after = l.runs.iter().flat_map(|r| &r.glyphs).nth(2).unwrap();
    assert!(after.x > notdef.x, "the .notdef glyph has a visible advance, so it stays visible: {} vs {}", after.x, notdef.x);
}

#[test]
fn fallback_layout_is_identical_across_engines() {
    let a = TextEngine::new().layout("mixed \u{6F22}\u{5B57} text", 16.0, Some(80.0));
    let b = TextEngine::new().layout("mixed \u{6F22}\u{5B57} text", 16.0, Some(80.0));
    assert_eq!(*a, *b, "same input, same layout, with no machine-dependent font discovery");
}

// ---------------------------------------------------------------- metrics

#[test]
fn advances_match_the_font_hmtx_table() {
    let f = face();
    let upem = f.units_per_em() as f32;
    let adv = |c: char| f.glyph_hor_advance(f.glyph_index(c).unwrap()).unwrap() as f32;
    let mut e = TextEngine::new();
    for (text, size) in [("H", 20.0), ("HH", 20.0), ("H", 33.0), ("ll", 12.0)] {
        let l = e.layout(text, size, None);
        let want: f32 = text.chars().map(adv).sum::<f32>() * size / upem;
        assert!((l.width - want).abs() < 0.01, "{text:?} at {size}: width {} vs hmtx {want}", l.width);
    }
    // Glyph pen positions advance by exactly the hmtx width.
    let l = e.layout("HH", 20.0, None);
    let g: Vec<_> = l.runs.iter().flat_map(|r| &r.glyphs).collect();
    assert!((g[1].x - g[0].x - adv('H') * 20.0 / upem).abs() < 0.01);
}

#[test]
fn line_height_and_baseline_come_from_the_font_vertical_metrics() {
    let f = face();
    let upem = f.units_per_em() as f32;
    let (asc, desc, gap) = (f.ascender() as f32, f.descender() as f32, f.line_gap() as f32);
    assert!(asc > 0.0 && desc < 0.0, "precondition: ascender {asc}, descender {desc}");
    let mut e = TextEngine::new();
    for size in [12.0f32, 20.0, 48.0] {
        let l = e.layout("Hxg", size, None);
        let font_line = (asc - desc + gap) * size / upem;
        // Line metrics are snapped to whole pixels, so allow one pixel; a wrong size or the wrong
        // font's metrics is off by more than that at these sizes.
        assert!((l.height - font_line).abs() <= 1.0, "size {size}: height {} vs font line {font_line}", l.height);
        let baseline = l.runs[0].y;
        let ascent = asc * size / upem;
        assert!((baseline - ascent).abs() <= 1.0, "size {size}: baseline {baseline} vs ascent {ascent}");
    }
}

#[test]
fn paragraph_height_is_line_count_times_line_height() {
    let mut e = TextEngine::new();
    let one = e.layout("line", 16.0, None).height;
    let three = e.layout("line\nline\nline", 16.0, None);
    assert!((three.height - 3.0 * one).abs() < 0.01, "{} vs 3 x {one}", three.height);
    let baselines: Vec<f32> = three.runs.iter().map(|r| r.y).collect();
    assert_eq!(baselines.len(), 3, "one run per line: {baselines:?}");
    assert!((baselines[1] - baselines[0] - one).abs() < 0.01 && (baselines[2] - baselines[1] - one).abs() < 0.01, "{baselines:?}");
}

// ---------------------------------------------------------------- line breaking

#[test]
fn lines_break_at_spaces_when_the_next_word_does_not_fit() {
    let mut e = TextEngine::new();
    let two = e.layout("abc abc", 16.0, None).width;
    let text = "abc abc abc abc abc";
    let l = e.layout(text, 16.0, Some(two + 0.5));
    assert_eq!(lines(&l, text), ["abc abc", "abc abc", "abc"]);
    // The reported width includes the trailing space that hangs at the end of a wrapped line.
    let space = e.layout(" ", 16.0, None).width;
    assert!(l.width <= two + space + 0.5, "no line is wider than the limit plus its hanging space: {}", l.width);
}

#[test]
fn unwrapped_text_stays_on_one_line() {
    let mut e = TextEngine::new();
    let text = "the quick brown fox";
    assert_eq!(lines(&e.layout(text, 16.0, None), text), [text]);
    let wide = e.layout(text, 16.0, None).width;
    assert_eq!(lines(&e.layout(text, 16.0, Some(wide + 1.0)), text), [text], "a limit wider than the text breaks nothing");
}

#[test]
fn mandatory_breaks_split_lines_regardless_of_width() {
    let mut e = TextEngine::new();
    let text = "first\nsecond line";
    assert_eq!(lines(&e.layout(text, 16.0, None), text), ["first", "second line"]);
    let w = e.layout("second", 16.0, None).width;
    assert_eq!(lines(&e.layout(text, 16.0, Some(w + 0.5)), text), ["first", "second", "line"]);
}

#[test]
fn narrowing_the_width_never_loses_glyphs_or_lines() {
    let mut e = TextEngine::new();
    let text = "pack my box with five dozen liquor jugs";
    let all = glyph_ids(&e.layout(text, 14.0, None)).into_iter().filter(|&g| g != gid(' ')).count();
    let mut prev = 0;
    for w in [400.0, 200.0, 120.0, 80.0, 60.0] {
        let l = e.layout(text, 14.0, Some(w));
        let n = lines(&l, text);
        assert!(n.len() >= prev, "width {w}: {} lines after {prev}", n.len());
        prev = n.len();
        assert_eq!(n.join(" "), text, "width {w}: every word, in order: {n:?}");
        assert_eq!(glyph_ids(&l).into_iter().filter(|&g| g != gid(' ')).count(), all, "width {w}");
    }
    assert!(prev >= 4, "the narrowest width wraps into several lines: {prev}");
}

// ---------------------------------------------------------------- accessibility

#[test]
fn text_nodes_expose_role_text_with_their_content_as_name() {
    let s = Scene::new();
    let t = s.create(s.root());
    s.set_text(t, TextProps::new("Hello world"));
    let tree = s.semantic_tree();
    assert_eq!(tree.count(), 1);
    let n = &tree.roots[0];
    assert_eq!((n.role, n.name.as_deref()), (Role::Text, Some("Hello world")));
    assert!(n.children.is_empty());
}

#[test]
fn a_wrapped_paragraph_is_one_accessible_text_node_with_the_full_label() {
    let content = "pack my box with five dozen liquor jugs";
    let mut e = TextEngine::new();
    assert!(lines(&e.layout(content, 14.0, Some(80.0)), content).len() > 1, "precondition: the paragraph wraps");
    let s = Scene::new();
    let t = s.create(s.root());
    s.set_text(t, TextProps { content: content.into(), font_size: 14.0, ..TextProps::new("") });
    let tree = s.semantic_tree();
    assert_eq!(tree.count(), 1, "line breaking is visual: assistive tech sees one node");
    assert_eq!(tree.roots[0].name.as_deref(), Some(content));
}

#[test]
fn buttons_take_their_label_from_text_without_duplicating_it() {
    let s = Scene::new();
    let b = s.create(s.root());
    s.set_semantics(b, Semantics { role: Role::Button, focusable: true, ..Default::default() });
    let label = s.create(b);
    s.set_text(label, TextProps::new("Save changes"));
    let tree = s.semantic_tree();
    let n = &tree.roots[0];
    assert_eq!((n.role, n.name.as_deref()), (Role::Button, Some("Save changes")));
    assert!(n.children.iter().all(|c| c.role != Role::Text), "the label text is not repeated as a child: {:?}", n.children);
    assert!(s.audit_semantics().is_empty(), "{:?}", s.audit_semantics());
}

#[test]
fn an_explicit_name_overrides_the_visible_text() {
    let s = Scene::new();
    let t = s.create(s.root());
    s.set_text(t, TextProps::new("\u{2715}"));
    s.set_semantics(t, Semantics { name: Some("Close".into()), ..Default::default() });
    assert_eq!(s.semantic_tree().roots[0].name.as_deref(), Some("Close"));
}

#[test]
fn an_unlabeled_button_is_reported() {
    let s = Scene::new();
    let b = s.create(s.root());
    s.set_semantics(b, Semantics { role: Role::Button, focusable: true, ..Default::default() });
    let issues = s.audit_semantics();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].contains("no accessible name"), "{issues:?}");
}
