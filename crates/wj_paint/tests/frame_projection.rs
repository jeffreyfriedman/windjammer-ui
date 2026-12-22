//! Conformance fixture: frame intent -> display list projection.
//!
//! A frame intent is a short sequence of frames over one synthetic scene (viewport size, the scroll
//! offset of a clipping panel, the opacity of a badge). Each frame is projected with
//! `build_display_list` and serialized to a canonical text form; the whole run must match
//! `fixtures/frame_projection/three_frames.expected` byte for byte. Downstream consumers that replay
//! or export frames (animation, video and image export) depend on this projection being exact and
//! stable, so any change to it shows up here as a reviewed fixture diff.
//!
//! Text uses a synthetic monospace layouter (no font files), so the expected output is identical
//! on every platform.
//!
//! On a mismatch the actual output is written to the system temp dir and the path is printed; copy
//! it over the expected file only when the change is intended.
use std::fmt::Write as _;
use std::sync::Arc;

use wj_paint::{build_display_list, BuildStats, DisplayList, DrawCmd, FontData, Glyph, GlyphRun, TextLayout, TextLayouter};
use wj_scene::{Color, NodeId, Paint, Rect, Scene, TextProps};

const INTENT: &str = include_str!("fixtures/frame_projection/three_frames.intent");
const EXPECTED: &str = include_str!("fixtures/frame_projection/three_frames.expected");
const MALFORMED: &str = include_str!("fixtures/frame_projection/malformed.intent");

/// One frame of a frame intent.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FrameStep {
    viewport: (f32, f32),
    scroll: f32,
    badge_opacity: f32,
}

fn num(key: &str, v: &str, line: usize) -> Result<f32, String> {
    let x: f32 = v.parse().map_err(|_| format!("line {line}: {key}: not a number: {v:?}"))?;
    if !x.is_finite() {
        return Err(format!("line {line}: {key}: not finite: {v:?}"));
    }
    Ok(x)
}

/// Parse a frame intent. Rejects unknown keys, missing keys, non-finite numbers, empty viewports,
/// negative scroll offsets and opacities outside [0, 1].
fn parse_intent(src: &str) -> Result<Vec<FrameStep>, String> {
    let mut frames = vec![];
    for (i, raw) in src.lines().enumerate() {
        let line = i + 1;
        let text = raw.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let mut parts = text.split_whitespace();
        if parts.next() != Some("frame") {
            return Err(format!("line {line}: expected `frame`"));
        }
        let (mut viewport, mut scroll, mut opacity) = (None, None, None);
        for kv in parts {
            let (k, v) = kv.split_once('=').ok_or_else(|| format!("line {line}: expected key=value, got {kv:?}"))?;
            match k {
                "viewport" => {
                    let (w, h) = v.split_once('x').ok_or_else(|| format!("line {line}: viewport: expected <w>x<h>, got {v:?}"))?;
                    let (w, h) = (num(k, w, line)?, num(k, h, line)?);
                    if w <= 0.0 || h <= 0.0 {
                        return Err(format!("line {line}: viewport: must be positive, got {v}"));
                    }
                    viewport = Some((w, h));
                }
                "scroll" => {
                    let s = num(k, v, line)?;
                    if s < 0.0 {
                        return Err(format!("line {line}: scroll: must be >= 0, got {v}"));
                    }
                    scroll = Some(s);
                }
                "badge_opacity" => {
                    let o = num(k, v, line)?;
                    if !(0.0..=1.0).contains(&o) {
                        return Err(format!("line {line}: badge_opacity: must be in [0, 1], got {v}"));
                    }
                    opacity = Some(o);
                }
                _ => return Err(format!("line {line}: unknown key {k:?}")),
            }
        }
        frames.push(FrameStep {
            viewport: viewport.ok_or_else(|| format!("line {line}: missing viewport"))?,
            scroll: scroll.ok_or_else(|| format!("line {line}: missing scroll"))?,
            badge_opacity: opacity.ok_or_else(|| format!("line {line}: missing badge_opacity"))?,
        });
    }
    if frames.is_empty() {
        return Err("intent has no frames".into());
    }
    Ok(frames)
}

/// Monospace layouter: advance = size / 2, glyph id = Unicode scalar, baseline at 0.75 * size (all exact in f32 for the fixture sizes).
/// Deterministic and font-free, so projection fixtures do not depend on shaping.
struct MonoLayouter;

impl TextLayouter for MonoLayouter {
    fn layout(&mut self, text: &str, size: f32, _max_width: Option<f32>) -> Arc<TextLayout> {
        let adv = size * 0.5;
        let glyphs: Vec<Glyph> = text.chars().enumerate().map(|(i, c)| Glyph { id: c as u32, x: i as f32 * adv, y: 0.0 }).collect();
        let n = glyphs.len() as f32;
        let font = FontData { id: 7, bytes: Arc::new(vec![]), index: 0 };
        let run = GlyphRun { font, size, x: 0.0, y: size * 0.75, color: Color::BLACK, glyphs };
        Arc::new(TextLayout { width: n * adv, height: size * 1.25, runs: vec![run] })
    }
}

/// The synthetic scene: a white root, a clipping panel with a border and three text rows (the third
/// starts below the panel's clip), and a semi-transparent badge below the panel.
struct Fixture {
    scene: Scene,
    panel: NodeId,
    badge: NodeId,
}

fn fixture() -> Fixture {
    let scene = Scene::new();
    let root = scene.root();
    scene.set_rect(root, Rect::new(0.0, 0.0, 200.0, 120.0));
    scene.set_paint(root, Paint { background: Some(Color::WHITE), ..Default::default() });

    let panel = scene.create(root);
    scene.set_rect(panel, Rect::new(10.0, 10.0, 180.0, 60.0));
    scene.set_paint(
        panel,
        Paint { background: Some(Color::rgb(240, 240, 240)), corner_radius: 4.0, border_width: 1.0, border_color: Color::rgb(128, 128, 128), clip: true, ..Default::default() },
    );
    for (i, label) in ["alpha", "beta", "gamma"].iter().enumerate() {
        let row = scene.create(panel);
        scene.set_rect(row, Rect::new(0.0, i as f32 * 30.0, 180.0, 30.0));
        scene.set_text(row, TextProps { content: label.to_string(), font_size: 16.0, color: Color::rgb(20, 20, 20) });
    }

    let badge = scene.create(root);
    scene.set_rect(badge, Rect::new(10.0, 80.0, 60.0, 30.0));
    scene.set_text(badge, TextProps { content: "OK".into(), font_size: 12.0, color: Color::rgb(0, 96, 0) });
    Fixture { scene, panel, badge }
}

fn rgba(c: Color) -> String {
    format!("{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
}

fn rect(r: Rect) -> String {
    format!("x={} y={} w={} h={}", r.x, r.y, r.w, r.h)
}

/// Canonical text form of one display list: one command per line, floats in shortest round-trip form.
fn canon(list: &DisplayList, out: &mut String) {
    for c in &list.cmds {
        match c {
            DrawCmd::PushClip { rect: r, radius } => writeln!(out, "  push_clip {} r={radius}", rect(*r)),
            DrawCmd::PopClip => writeln!(out, "  pop_clip"),
            DrawCmd::PushLayer { opacity } => writeln!(out, "  push_layer opacity={opacity}"),
            DrawCmd::PopLayer => writeln!(out, "  pop_layer"),
            DrawCmd::FillRRect { rect: r, radius, color } => writeln!(out, "  fill_rrect {} r={radius} rgba={}", rect(*r), rgba(*color)),
            DrawCmd::StrokeRRect { rect: r, radius, width, color } => {
                writeln!(out, "  stroke_rrect {} r={radius} width={width} rgba={}", rect(*r), rgba(*color))
            }
            DrawCmd::Text { run } => {
                let glyphs: Vec<String> = run.glyphs.iter().map(|g| format!("{}@{},{}", g.id, g.x, g.y)).collect();
                writeln!(out, "  text font={} size={} x={} y={} rgba={} glyphs={}", run.font.id, run.size, run.x, run.y, rgba(run.color), glyphs.join(" "))
            }
        }
        .unwrap();
    }
}

/// Project every frame of an intent and serialize the run. Fails if any list breaks the painter
/// contract (unbalanced clip or layer pairs).
fn project(intent: &[FrameStep]) -> Result<String, String> {
    let f = fixture();
    let mut out = String::new();
    for (i, step) in intent.iter().enumerate() {
        f.scene.set_scroll(f.panel, 0.0, step.scroll);
        let mut p = f.scene.paint(f.badge);
        p.opacity = step.badge_opacity;
        f.scene.set_paint(f.badge, p);
        let (list, stats): (DisplayList, BuildStats) = build_display_list(f.scene, step.viewport, &mut MonoLayouter);
        if !list.is_balanced() {
            return Err(format!("frame {i}: display list is not balanced"));
        }
        writeln!(out, "frame {i} viewport={}x{} cmds={} visited={} culled={}", step.viewport.0, step.viewport.1, list.len(), stats.visited, stats.culled).unwrap();
        canon(&list, &mut out);
    }
    Ok(out)
}

fn assert_matches_expected(actual: &str) {
    if actual != EXPECTED {
        let path = std::env::temp_dir().join("wj_paint-three_frames.actual");
        std::fs::write(&path, actual).unwrap();
        let first = actual.lines().zip(EXPECTED.lines()).position(|(a, e)| a != e);
        panic!(
            "projection differs from fixtures/frame_projection/three_frames.expected (first differing line: {first:?}).\n\
             Actual output written to {}.\n--- actual ---\n{actual}",
            path.display()
        );
    }
}

#[test]
fn frame_intent_projects_to_the_expected_display_lists() {
    let intent = parse_intent(INTENT).expect("fixture intent parses");
    assert_eq!(intent.len(), 3);
    let actual = project(&intent).expect("every frame projects to a balanced list");
    assert_matches_expected(&actual);
}

#[test]
fn projection_is_deterministic_across_runs() {
    let intent = parse_intent(INTENT).unwrap();
    assert_eq!(project(&intent).unwrap(), project(&intent).unwrap());
}

#[test]
fn malformed_intent_is_rejected() {
    let err = parse_intent(MALFORMED).expect_err("a zero-height viewport and a NaN scroll must not parse");
    assert!(err.starts_with("line 3: viewport"), "rejects the first defect, with its line: {err}");
    // Each defect on its own is also rejected.
    for (src, want) in [
        ("frame viewport=200x120 scroll=NaN badge_opacity=1", "scroll: not finite"),
        ("frame viewport=200x120 scroll=0 badge_opacity=1.5", "badge_opacity: must be in [0, 1]"),
        ("frame viewport=200x120 scroll=-1 badge_opacity=1", "scroll: must be >= 0"),
        ("frame viewport=200x120 scroll=0", "missing badge_opacity"),
        ("frame viewport=200x120 scroll=0 badge_opacity=1 zoom=2", "unknown key"),
        ("# only a comment", "no frames"),
    ] {
        let err = parse_intent(src).expect_err(src);
        assert!(err.contains(want), "{src}: {err}");
    }
}

#[test]
fn a_list_that_loses_a_pop_breaks_the_painter_contract() {
    let intent = parse_intent(INTENT).unwrap();
    let f = fixture();
    let (mut list, _) = build_display_list(f.scene, intent[0].viewport, &mut MonoLayouter);
    assert!(list.is_balanced());
    let pop = list.cmds.iter().rposition(|c| matches!(c, DrawCmd::PopClip)).expect("the panel clips");
    list.cmds.remove(pop);
    assert!(!list.is_balanced(), "a missing PopClip is a contract violation");
    let mut swapped = DisplayList::new();
    swapped.push(DrawCmd::PopLayer);
    swapped.push(DrawCmd::PushLayer { opacity: 0.5 });
    assert!(!swapped.is_balanced(), "a pop before its push is a contract violation");
}
