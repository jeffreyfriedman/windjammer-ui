#[allow(unused_imports)]
use super::*;
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[repr(C)]
pub struct Escaped {
    pub value: String,
}

impl Escaped {
#[inline]
pub fn as_str(&self) -> String {
        self.value.clone()
}
#[inline]
pub fn into_string(&self) -> String {
        self.value.clone()
}
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[repr(C)]
pub struct RawHtml {
    pub value: String,
}

impl RawHtml {
/// Trusted markup, emitted verbatim.
#[inline]
pub fn new(html: String) -> RawHtml {
        RawHtml { value: html }
}
/// Plain text, escaped, as a (safe) `RawHtml` for slots that take markup.
#[inline]
pub fn text(text: String) -> RawHtml {
        RawHtml { value: escape_text(&text).into_string() }
}
#[inline]
pub fn empty() -> RawHtml {
        RawHtml { value: String::new() }
}
#[inline]
pub fn as_str(&self) -> String {
        self.value.clone()
}
#[inline]
pub fn is_empty(&self) -> bool {
        self.value.is_empty()
}
/// An already-escaped string used as markup.
#[inline]
pub fn from_escaped(e: &Escaped) -> RawHtml {
        RawHtml { value: e.into_string() }
}
}

/// Escape for element text content.

pub fn escape_text(input: &str) -> Escaped {
    let mut out = String::new();
    for c in input.chars() {
        if c == '&' {
            out.push_str("&amp;")
        } else {
            if c == '<' {
                out.push_str("&lt;")
            } else {
                if c == '>' {
                    out.push_str("&gt;")
                } else {
                    if c == '"' {
                        out.push_str("&quot;")
                    } else {
                        if c == '\'' {
                            out.push_str("&#39;")
                        } else {
                            if c == '`' {
                                out.push_str("&#96;")
                            } else {
                                out.push(c)
                            }
                        }
                    }
                }
            }
        }
    }
    Escaped { value: out }
}

/// Attributes whose value is a URL and must pass `sanitize_url`.
#[inline]
pub fn is_url_attr(name: &str) -> bool {
    let n = name.to_lowercase();
    n == "href" || n == "src" || n == "action" || n == "formaction" || n == "xlink:href" || n == "poster" || n == "data" || n == "cite" || n == "background" || n == "ping" || n == "srcset"
}

#[inline]
fn is_safe_scheme(head: &str) -> bool {
    head == "http" || head == "https" || head == "mailto" || head == "tel"
}

#[inline]
fn is_safe_data_image(probe: &str) -> bool {
    let types = vec!["png".to_string(), "gif".to_string(), "jpeg".to_string(), "jpg".to_string(), "webp".to_string()];
    for t in types {
        if { let _temp0 = format!("data:image/{};", t); probe.starts_with(&_temp0) } || { let _temp0 = format!("data:image/{},", t); probe.starts_with(&_temp0) } {
            return true;
        }
    }
    false
}

/// Return `url` if it is relative or uses an allowlisted scheme, otherwise `"#"`.
/// 
/// Browsers ignore ASCII whitespace/control characters inside a scheme
/// (`java\tscript:`), so those are stripped before the scheme check.

pub fn sanitize_url(url: String) -> String {
    let mut probe = String::new();
    for c in url.chars() {
        if !c.is_control() && !c.is_whitespace() {
            probe.push(c);
        }
    }
    let probe = probe.to_lowercase();
    match probe.find(":") {
        None => url,
        Some(i) => {
            let head = probe[0..i].to_string();
            if head.contains("/") || head.contains("?") || head.contains("#") {
                return url;
            }
            if is_safe_scheme(&head) || is_safe_data_image(&probe) {
                url
            } else {
                String::from("#")
            }
        },
    }
}

#[inline]
fn is_blocked_tag(lower: &str) -> bool {
    lower == "script" || lower == "iframe" || lower == "object" || lower == "embed" || lower == "base" || lower == "noscript"
}

/// True for `[a-zA-Z][a-zA-Z0-9-]*` tags that are not blocked.
#[inline]
pub fn is_valid_tag(tag: &str) -> bool {
    let mut first = true;
    for c in tag.chars() {
        if first {
            if !c.is_ascii_alphabetic() {
                return false;
            }
            first = false;
        } else {
            if !(c.is_ascii_alphanumeric() || c == '-') {
                return false;
            }
        }
    }
    if first {
        return false;
    }
    !is_blocked_tag(&tag.to_lowercase())
}

/// True for attribute names that cannot terminate the tag or inject other attributes.
#[inline]
pub fn is_valid_attr_name(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    for c in name.chars() {
        if !(c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':' || c == '.') {
            return false;
        }
    }
    true
}

/// Static attributes named `onclick`, `onerror`, ... are inline script; always rejected.
/// Event handlers must be `VAttr::Event` (`on_click`).
#[inline]
pub fn is_inline_handler_name(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("on") && !n.starts_with("on_") && n.len() > 2_usize
}

/// Escape for a double- or single-quoted attribute value.
#[inline]
pub fn escape_attr(input: &str) -> Escaped {
    escape_text(input)
}

/// Decide the value to emit for an attribute, or `None` to drop it.
#[inline]
pub fn safe_attr(name: String, value: String) -> Option<String> {
    if !is_valid_attr_name(&name) || is_inline_handler_name(&name) {
        return None;
    }
    if is_url_attr(&name) {
        Some(sanitize_url(value.clone()))
    } else {
        Some(value)
    }
}

