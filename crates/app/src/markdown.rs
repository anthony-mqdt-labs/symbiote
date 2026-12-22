//! Markdown for the Focus region: the subset LLM replies actually use. Headings, bullet and
//! numbered lists, quotes, rules, fenced code, and inline **bold**, *italic*, `code`, [links].
//! Hand-rolled to avoid a parser dependency; anything else renders as plain text.
// ponytail: no tables, nested emphasis inside code, or reference links; add when replies use them.

use gpui::{div, prelude::*, px, rgb, Context, Div, FontStyle, FontWeight, HighlightStyle, Hsla, SharedString, StyledText};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Span {
    Bold,
    Italic,
    Code,
    Link,
}

#[derive(Debug, PartialEq)]
pub struct Inline {
    pub text: String,
    /// Byte ranges in `text` to style.
    pub spans: Vec<(Range<usize>, Span)>,
    /// Byte ranges in `text` paired with the URL they open (primary-source links).
    pub links: Vec<(Range<usize>, String)>,
}

/// The only links that open. The assistant writes some of this text, and `open_url` would hand a
/// `file:` or app link straight to macOS.
fn is_web(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    url.starts_with("https://") || url.starts_with("http://")
}

/// Strips inline markers; returns visible text, style ranges and clickable link ranges.
pub fn inline(src: &str) -> Inline {
    fn push(out: &mut String, spans: &mut Vec<(Range<usize>, Span)>, links: &mut Vec<(Range<usize>, String)>, inner: &str, kind: Span, url: Option<String>) {
        if kind == Span::Code {
            let start = out.len();
            out.push_str(inner);
            spans.push((start..out.len(), kind));
            return;
        }
        let part = inline(inner);
        let start = out.len();
        out.push_str(&part.text);
        spans.extend(part.spans.into_iter().map(|(r, k)| (r.start + start..r.end + start, k)));
        links.extend(part.links.into_iter().map(|(r, u)| (r.start + start..r.end + start, u)));
        if let Some(u) = url {
            links.push((start..out.len(), u));
        }
        spans.push((start..out.len(), kind));
    }

    let mut out = String::new();
    let mut spans = vec![];
    let mut links = vec![];
    let b = src.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let rest = &src[i..];
        let found = if let Some(r) = rest.strip_prefix('`') {
            r.find('`').map(|e| (1, e + 1, 1, Span::Code))
        } else if rest.starts_with("**") || rest.starts_with("__") {
            let m = &rest[..2];
            rest[2..].find(m).filter(|&e| e > 0).map(|e| (2, e + 2, 2, Span::Bold))
        } else if (rest.starts_with('*') || rest.starts_with('_')) && rest.len() > 1 && !rest[1..].starts_with(' ') {
            let m = &rest[..1];
            // `_` must sit on a word boundary, so snake_case identifiers stay intact.
            let boundary_ok = m != "_" || i == 0 || !b[i - 1].is_ascii_alphanumeric();
            rest[1..]
                .find(m)
                .filter(|&e| e > 0 && boundary_ok && (m != "_" || !rest.as_bytes().get(e + 2).is_some_and(|c| c.is_ascii_alphanumeric())))
                .map(|e| (1, e + 1, 1, Span::Italic))
        } else if rest.starts_with('[') {
            rest.find("](").and_then(|mid| rest[mid..].find(')').map(|end| (mid, end + mid))).filter(|&(mid, end)| is_web(&rest[mid + 2..end])).map(|(mid, end)| (1, mid, end - mid + 1, Span::Link))
        } else {
            None
        };
        match found {
            Some((open, close_at, close_len, kind)) => {
                let url = if kind == Span::Link {
                    // close_at is ']'; close_len covers ']' '(' url ')'.
                    Some(rest[close_at + 2..close_at + close_len - 1].to_string())
                } else {
                    None
                };
                push(&mut out, &mut spans, &mut links, &rest[open..close_at], kind, url);
                i += close_at + close_len;
            }
            None => {
                let ch = rest.chars().next().unwrap_or(' ');
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    Inline { text: out, spans, links }
}

/// Splits nested spans (bold around `code`) into sorted, non-overlapping runs, each with every
/// span covering it: `StyledText::with_highlights` needs non-overlapping ranges.
pub fn runs(spans: &[(Range<usize>, Span)]) -> Vec<(Range<usize>, Vec<Span>)> {
    let mut cuts: Vec<usize> = spans.iter().flat_map(|(r, _)| [r.start, r.end]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .filter_map(|w| {
            let mut kinds: Vec<Span> = spans.iter().filter(|(r, _)| r.start <= w[0] && w[1] <= r.end).map(|(_, k)| *k).collect();
            kinds.sort_unstable();
            kinds.dedup();
            (!kinds.is_empty()).then(|| (w[0]..w[1], kinds))
        })
        .collect()
}

/// Pieces of a line in order, each a plain run (`None`) or a link (`Some(url)`). A line without
/// links is one piece, rendered as a single block of wrapping text.
pub fn pieces(p: &Inline) -> Vec<(Range<usize>, Option<&str>)> {
    let mut out = vec![];
    let mut pos = 0;
    for (r, url) in &p.links {
        if r.start > pos {
            out.push((pos..r.start, None));
        }
        out.push((r.clone(), Some(url.as_str())));
        pos = r.end;
    }
    if pos < p.text.len() {
        out.push((pos..p.text.len(), None));
    }
    out
}

/// A styled slice of one line, with highlight ranges translated into slice-local coordinates.
fn part(text: &str, hl: &[(Range<usize>, HighlightStyle)], offset: usize) -> Div {
    let end = offset + text.len();
    let shifted: Vec<(Range<usize>, HighlightStyle)> = hl
        .iter()
        .filter_map(|(r, s)| {
            let (a, b) = (r.start.max(offset), r.end.min(end));
            (a < b).then(|| ((a - offset)..(b - offset), *s))
        })
        .collect();
    div().child(StyledText::new(text.to_string()).with_highlights(shifted))
}

fn style_of(k: Span) -> HighlightStyle {
    match k {
        Span::Bold => HighlightStyle { font_weight: Some(FontWeight::BOLD), ..Default::default() },
        Span::Italic => HighlightStyle { font_style: Some(FontStyle::Italic), ..Default::default() },
        Span::Code => HighlightStyle { color: Some(Hsla::from(rgb(0xe0af68))), background_color: Some(Hsla::from(rgb(0x171a20))), ..Default::default() },
        Span::Link => HighlightStyle { color: Some(Hsla::from(rgb(0x7aa2f7))), ..Default::default() },
    }
}

/// One line of inline markdown that wraps within its parent's width. Also renders Task steps.
pub fn styled<V: 'static>(src: &str, color: u32, cx: &Context<V>) -> Div {
    let parsed = inline(src);
    let hl: Vec<(Range<usize>, HighlightStyle)> = runs(&parsed.spans).into_iter().map(|(r, ks)| (r, ks.into_iter().map(style_of).fold(HighlightStyle::default(), HighlightStyle::highlight))).collect();
    let pieces = pieces(&parsed);
    // No links: one block of text, so it wraps like a paragraph. Flex items don't shrink below
    // their content width by default, which is what ran long lines off the pane edge.
    if pieces.iter().all(|(_, u)| u.is_none()) {
        return part(&parsed.text, &hl, 0).min_w_0().text_color(rgb(color));
    }
    let mut line = div().min_w_0().flex().flex_wrap().text_color(rgb(color));
    for (range, url) in pieces {
        let p = part(&parsed.text[range.clone()], &hl, range.start).min_w_0().flex_shrink();
        line = match url {
            None => line.child(p),
            Some(url) => {
                let url = url.to_string();
                line.child(p.id(SharedString::from(format!("md-link-{url}"))).text_color(rgb(0x7aa2f7)).underline().cursor_pointer().on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))))
            }
        }
    }
    line
}

fn list_item<V: 'static>(indent: usize, lead: String, body: &str, text: u32, dim: u32, cx: &Context<V>) -> Div {
    div().flex().gap_2().pl(px(indent as f32 * 6.0)).child(div().flex_none().text_color(rgb(dim)).child(lead)).child(styled(body, text, cx).flex_1())
}

/// Ordered-list marker (`1.` / `1)`) and the text after it.
fn numbered(t: &str) -> Option<(&str, &str)> {
    let digits = t.find(|c: char| !c.is_ascii_digit())?;
    let rest = &t[digits..];
    (digits > 0 && (rest.starts_with(". ") || rest.starts_with(") "))).then(|| (&t[..digits], &rest[2..]))
}

/// Renders a reply. `code_block` draws fenced code so it matches the rest of the pane.
/// Links from `[text](url)` open in the platform's default browser.
pub fn render<V: 'static>(md: &str, text: u32, dim: u32, code_block: impl Fn(&str) -> Div, cx: &Context<V>) -> Div {
    let mut body = div().flex().flex_col().gap_1();
    let (mut in_code, mut code) = (false, String::new());
    for line in md.lines() {
        let t = line.trim_start();
        let indent = line.len() - t.len();
        if t.starts_with("```") {
            if in_code {
                body = body.child(code_block(code.trim_end_matches('\n')));
                code.clear();
            }
            in_code = !in_code;
        } else if in_code {
            code.push_str(line);
            code.push('\n');
        } else if t.is_empty() {
            body = body.child(div().h(px(4.0)));
        } else if let Some(h) = t.strip_prefix("# ").or_else(|| t.strip_prefix("## ")).or_else(|| t.strip_prefix("### ")).or_else(|| t.strip_prefix("#### ")) {
            body = body.child(styled(h, text, cx).font_weight(FontWeight::BOLD));
        } else if matches!(t, "---" | "***" | "___") {
            body = body.child(div().h(px(1.0)).my_1().bg(rgb(0x2f3440)));
        } else if let Some(q) = t.strip_prefix("> ").or_else(|| t.strip_prefix('>').filter(|q| q.is_empty())) {
            body = body.child(div().pl_2().border_l_2().border_color(rgb(0x2f3440)).child(styled(q, dim, cx)));
        } else if let Some(item) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) {
            body = body.child(list_item(indent, "•".into(), item, text, dim, cx));
        } else if let Some((n, item)) = numbered(t) {
            body = body.child(list_item(indent, format!("{n}."), item, text, dim, cx));
        } else {
            body = body.child(styled(line, text, cx));
        }
    }
    if in_code && !code.is_empty() {
        body = body.child(code_block(code.trim_end_matches('\n'))); // unclosed fence (clamped reply)
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(s: &str) -> String {
        inline(s).text
    }

    #[test]
    fn inline_markers() {
        let (t, spans) = {
            let p = inline("**Task:** run `go test` now");
            (p.text, p.spans)
        };
        assert_eq!(t, "Task: run go test now");
        assert_eq!(spans, vec![(0..5, Span::Bold), (10..17, Span::Code)]);
        assert_eq!(strip("use *select* with `default`"), "use select with default");
        assert_eq!(strip("see [the docs](https://go.dev)"), "see the docs");
        assert_eq!(strip("**bold with `code`**"), "bold with code");
    }

    #[test]
    fn links_are_extracted_in_stripped_coordinates() {
        let p = inline("see [the docs](https://go.dev) now");
        assert_eq!(p.text, "see the docs now");
        assert_eq!(p.links, vec![(4..12, "https://go.dev".to_string())]);
        assert!(inline("no links here").links.is_empty());
    }

    /// Assistant text can hold any link; only web pages may open from a click.
    #[test]
    fn only_web_links_open() {
        for url in ["file:///Applications/Calculator.app", "smb://host/share", "x-apple.systempreferences:", "javascript:1", " https://go.dev", "httpsx://a", "/etc/passwd"] {
            let src = format!("see [docs]({url}) now");
            let p = inline(&src);
            assert!(p.links.is_empty(), "{url}");
            assert_eq!(p.text, src, "the target stays readable");
        }
        assert_eq!(inline("[a](HTTPS://go.dev) [b](http://localhost:8080)").links.len(), 2);
    }

    #[test]
    fn plain_text_survives() {
        assert_eq!(strip("snake_case_name and a_b"), "snake_case_name and a_b");
        assert_eq!(strip("2 * 3 * 4"), "2 * 3 * 4");
        assert_eq!(strip("unclosed `tick and **bold"), "unclosed `tick and **bold");
        assert_eq!(strip("ünïcödé → ok"), "ünïcödé → ok");
        assert_eq!(numbered("12. step"), Some(("12", "step")));
        assert_eq!(numbered("1.5 is a float"), None);
    }

    #[test]
    fn bold_around_code_gives_non_overlapping_runs() {
        use Span::*;
        let p = inline("**Task: Return `X` directly**");
        assert_eq!(p.text, "Task: Return X directly");
        assert_eq!(runs(&p.spans), vec![(0..13, vec![Bold]), (13..14, vec![Bold, Code]), (14..23, vec![Bold])]);

        let p = inline("**Standards — Keep `Validate`**");
        let (k, v) = (p.text.find("Keep").unwrap(), p.text.find("Validate").unwrap());
        assert_eq!(runs(&p.spans), vec![(0..v, vec![Bold]), (v..p.text.len(), vec![Bold, Code])]);
        assert!(k < v);
        // Disjoint spans pass through; gaps carry no run.
        assert_eq!(runs(&inline("**a** b `c`").spans), vec![(0..1, vec![Bold]), (4..5, vec![Code])]);
        assert!(runs(&[]).is_empty());
    }

    #[test]
    fn link_free_line_is_one_wrapping_piece() {
        let p = inline("Each call to `t.Run` starts a subtest, and a long reply line must wrap inside the pane");
        assert_eq!(pieces(&p), vec![(0..p.text.len(), None)]);
        let p = inline("see [the docs](https://go.dev) now");
        assert_eq!(pieces(&p), vec![(0..4, None), (4..12, Some("https://go.dev")), (12..16, None)]);
        assert!(pieces(&inline("")).is_empty());
    }
}
