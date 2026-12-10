#[allow(unused_imports)]
use super::*;
use windjammer_runtime::test::*;

use crate::safe_dom_js::safe_dom_runtime_js;
use crate::safe_dom_js::SAFE_DOM_RUNTIME_JS;
#[inline]
fn has(hay: &str, needle: &str) -> bool {
    hay.contains(needle)
}

#[test]

pub fn test_helper_defines_wjdom_once() {
    let js = safe_dom_runtime_js();
    assert!(js.contains("if (window.wjDom) return;"), "idempotent guard");
    assert!(js.contains("window.wjDom = {"), "exports wjDom");
}

#[test]

pub fn test_helper_exposes_audited_api() {
    let js = SAFE_DOM_RUNTIME_JS.to_string();
    for name in ["setText", "note", "clear", "setSafeHtml", "sanitize", "safeUrl", "setTrustedHtml"] {
        assert!({ let _temp0 = format!("{}: {}", name, name); has(&js, &_temp0) }, "exports {}", name);
    }
}

#[test]

pub fn test_helper_blocks_script_capable_content() {
    let js = safe_dom_runtime_js();
    assert!(js.contains("script|iframe|frame|frameset|object|embed|base|link|meta|noscript|template"), "blocked tags");
    assert!(js.contains("n.indexOf('on') === 0"), "on* attributes removed");
    assert!(js.contains("return '#';"), "unsafe schemes become #");
}

#[test]

pub fn test_inner_html_is_assigned_only_in_the_trusted_sink() {
    let parts: Vec<String> = SAFE_DOM_RUNTIME_JS.split("innerHTML").map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(parts.len(), 2_usize);
    assert!(SAFE_DOM_RUNTIME_JS.contains("function setTrustedHtml(el, html) { el.innerHTML = html; }"), "single sink");
}

