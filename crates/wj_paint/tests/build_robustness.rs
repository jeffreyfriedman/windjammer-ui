//! Rule for malformed build inputs (task t-03e6ad). `build_display_list` is the shipped entry point
//! and must not trust its callers:
//!
//! - a viewport that is not finite, or has a non-positive width or height, shows nothing: the result
//!   is an empty, balanced list and no node is visited;
//! - a scroll offset that is not finite is treated as 0 (the node is not scrolled), so no node is
//!   positioned at NaN or infinity and the output equals the unscrolled output.
//!
//! The frame-intent parser in `frame_projection.rs` rejects these values early; this file pins the
//! behavior of the builder itself for callers that skip the parser.
use std::sync::Arc;

use wj_paint::{build_display_list, BuildStats, DisplayList, FontData, Glyph, GlyphRun, TextLayout, TextLayouter};
use wj_scene::{Color, NodeId, Paint, Rect, Scene, TextProps};

struct MonoLayouter;

impl TextLayouter for MonoLayouter {
    fn layout(&mut self, text: &str, size: f32, _max_width: Option<f32>) -> Arc<TextLayout> {
        let adv = size * 0.5;
        let glyphs: Vec<Glyph> = text.chars().enumerate().map(|(i, c)| Glyph { id: c as u32, x: i as f32 * adv, y: 0.0 }).collect();
        let font = FontData { id: 7, bytes: Arc::new(vec![]), index: 0 };
        let run = GlyphRun { font, size, x: 0.0, y: size * 0.75, color: Color::BLACK, glyphs };
        Arc::new(TextLayout { width: text.len() as f32 * adv, height: size * 1.25, runs: vec![run] })
    }
}

/// A white root holding a clipping panel with two text rows.
fn scene() -> (Scene, NodeId) {
    let scene = Scene::new();
    let root = scene.root();
    scene.set_rect(root, Rect::new(0.0, 0.0, 200.0, 120.0));
    scene.set_paint(root, Paint { background: Some(Color::WHITE), ..Default::default() });
    let panel = scene.create(root);
    scene.set_rect(panel, Rect::new(10.0, 10.0, 180.0, 60.0));
    scene.set_paint(panel, Paint { background: Some(Color::rgb(240, 240, 240)), clip: true, ..Default::default() });
    for (i, label) in ["alpha", "beta"].iter().enumerate() {
        let row = scene.create(panel);
        scene.set_rect(row, Rect::new(0.0, i as f32 * 30.0, 180.0, 30.0));
        scene.set_text(row, TextProps { content: label.to_string(), font_size: 16.0, color: Color::rgb(20, 20, 20) });
    }
    (scene, panel)
}

fn build(scene: Scene, viewport: (f32, f32)) -> (DisplayList, BuildStats) {
    build_display_list(scene, viewport, &mut MonoLayouter)
}

#[test]
fn an_empty_or_non_finite_viewport_builds_an_empty_list() {
    let (s, _) = scene();
    let (sane, _) = build(s, (200.0, 120.0));
    assert!(!sane.is_empty(), "control: a sane viewport draws something");
    for vp in [(200.0, 0.0), (0.0, 120.0), (0.0, 0.0), (-5.0, 120.0), (200.0, -1.0), (f32::NAN, 120.0), (200.0, f32::NAN), (f32::INFINITY, 120.0), (200.0, f32::NEG_INFINITY)] {
        let (list, stats) = build(s, vp);
        assert!(list.is_empty(), "viewport {vp:?} must build an empty list, got {} commands", list.len());
        assert!(list.is_balanced());
        assert_eq!(stats.visited, 0, "viewport {vp:?} must visit no node");
    }
}

#[test]
fn a_non_finite_scroll_is_treated_as_unscrolled() {
    let (s, panel) = scene();
    s.set_scroll(panel, 0.0, 0.0);
    let (want, want_stats) = build(s, (200.0, 120.0));
    for (x, y) in [(0.0, f32::NAN), (f32::NAN, 0.0), (f32::NAN, f32::NAN), (0.0, f32::INFINITY), (f32::NEG_INFINITY, 0.0)] {
        s.set_scroll(panel, x, y);
        let (got, got_stats) = build(s, (200.0, 120.0));
        assert_eq!(got, want, "scroll ({x}, {y}) must build the same list as no scroll");
        assert_eq!(got_stats, want_stats, "scroll ({x}, {y}) must visit and cull like no scroll");
        assert!(got.is_balanced());
    }
}
