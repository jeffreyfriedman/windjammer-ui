#[allow(unused_imports)]
use super::*;
use windjammer_runtime::test::*;

use crate::escape::escape_attr;
use crate::escape::escape_text;
use crate::escape::is_valid_attr_name;
use crate::escape::is_valid_tag;
use crate::escape::safe_attr;
use crate::escape::sanitize_url;
use crate::escape::RawHtml;
#[inline]
fn payloads() -> Vec<String> {
    vec!["<script>alert(1)</script>".to_string(), "\" onmouseover=\"alert(1)".to_string(), "' onfocus='alert(1)".to_string(), "</div><img src=x onerror=alert(1)>".to_string(), "&lt;already&gt;".to_string(), "`backtick`".to_string(), "<svg/onload=alert(1)>".to_string()]
}

#[test]

pub fn test_text_escape_neutralizes_markup_characters() {
    for p in payloads() {
        let e = escape_text(&p).into_string();
        assert!(!e.contains("<") && !e.contains(">") && !e.contains("\"") && !e.contains("'"), "markup characters escaped: {}", e);
    }
}

#[test]

pub fn test_escape_is_not_idempotent_so_double_escaping_is_visible() {
    assert_eq!(escape_text("&lt;").into_string(), "&amp;lt;");
}

#[test]

pub fn test_unicode_is_preserved() {
    assert_eq!(escape_text("héllo 日本語 🚀 <b>").into_string(), "héllo 日本語 🚀 &lt;b&gt;");
}

#[test]

pub fn test_attr_breakout_quotes_are_escaped() {
    assert_eq!(escape_attr("\" onmouseover=\"x").into_string(), "&quot; onmouseover=&quot;x");
    assert_eq!(escape_attr("' onfocus='x").into_string(), "&#39; onfocus=&#39;x");
}

#[test]

pub fn test_dangerous_url_schemes_are_neutralized() {
    let urls = vec!["javascript:alert(1)".to_string(), "JaVaScRiPt:alert(1)".to_string(), "  javascript:alert(1)".to_string(), "java\tscript:alert(1)".to_string(), "java\nscript:alert(1)".to_string(), "javascript:alert(1)".to_string(), "vbscript:msgbox(1)".to_string(), "data:text/html,<script>alert(1)</script>".to_string(), "data:image/svg+xml;base64,AAAA".to_string(), "file:///etc/passwd".to_string()];
    for u in urls {
        assert_eq!(sanitize_url(u), "#");
    }
}

#[test]

pub fn test_safe_urls_pass_through() {
    let urls = vec!["https://example.com/a?b=c:d".to_string(), "http://x.test".to_string(), "  https://example.com/leading-space".to_string(), "ht\ttps://example.com/tab-in-scheme".to_string(), "mailto:a@b.c".to_string(), "tel:+15551234".to_string(), "/path:with:colons".to_string(), "relative/path".to_string(), "#frag:ment".to_string(), "?q=a:b".to_string(), "data:image/png;base64,AAAA".to_string(), "".to_string()];
    for u in urls {
        assert_eq!(sanitize_url(u.clone()), u.clone());
    }
}

#[test]

pub fn test_entity_encoded_scheme_is_not_decoded_here_but_is_escaped_on_output() {
    let u = sanitize_url("javascript&colon;alert(1)".to_string());
    assert_eq!(escape_attr(&u).into_string(), "javascript&amp;colon;alert(1)");
}

#[test]

pub fn test_tag_name_validation() {
    assert!(is_valid_tag("div") && is_valid_tag("my-element") && is_valid_tag("H1"), "valid tags");
    let bad = vec!["".to_string(), "1a".to_string(), "div onclick=x".to_string(), "a>b".to_string(), "script".to_string(), "SCRIPT".to_string(), "iframe".to_string(), "a/b".to_string()];
    for t in bad {
        assert!(!is_valid_tag(&t), "rejected tag: {}", t.clone());
    }
}

#[test]

pub fn test_attr_name_validation() {
    assert!(is_valid_attr_name("data-x") && is_valid_attr_name("aria-label") && is_valid_attr_name("xlink:href"), "valid attr names");
    let bad = vec!["".to_string(), "a b".to_string(), "a=b".to_string(), "a\"b".to_string(), "a>b".to_string(), "a/b".to_string()];
    for n in bad {
        assert!(!is_valid_attr_name(&n), "rejected attr name: {}", n.clone());
    }
}

#[inline]
fn attr_or_dropped(name: String, value: String) -> String {
    match safe_attr(name, value) {
        Some(v) => v,
        None => String::from("<dropped>"),
    }
}

#[test]

pub fn test_safe_attr_drops_inline_handlers_and_sanitizes_urls() {
    assert_eq!(attr_or_dropped("onclick".to_string(), "alert(1)".to_string()), "<dropped>");
    assert_eq!(attr_or_dropped("OnError".to_string(), "x".to_string()), "<dropped>");
    assert_eq!(attr_or_dropped("on_click".to_string(), "x".to_string()), "x");
    assert_eq!(attr_or_dropped("href".to_string(), "javascript:x".to_string()), "#");
    assert_eq!(attr_or_dropped("HREF".to_string(), "javascript:x".to_string()), "#");
    assert_eq!(attr_or_dropped("class".to_string(), "a b".to_string()), "a b");
    assert_eq!(attr_or_dropped("a b".to_string(), "x".to_string()), "<dropped>");
}

#[test]

pub fn test_raw_html_text_escapes_and_new_is_verbatim() {
    assert_eq!(RawHtml::text("<b>&\"x\"</b>".to_string()).value, "&lt;b&gt;&amp;&quot;x&quot;&lt;/b&gt;");
    assert_eq!(RawHtml::new("<b>ok</b>".to_string()).value, "<b>ok</b>");
    assert!(RawHtml::empty().is_empty(), "empty is empty");
    assert_eq!(RawHtml::from_escaped(&escape_text("<")).value, "&lt;");
}

