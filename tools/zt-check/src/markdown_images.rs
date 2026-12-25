//! CommonMark image occurrences and their byte-preserving semantic projection.

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};
use std::borrow::Cow;
use std::ops::Range;

pub const ARTIFACT_SCHEME: &str = "artifact:";
pub const MAX_CAPTION_CHARS: usize = 1024;
pub const REVERSE_MARKER: &str = "<!-- zt:reverse-links -->";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageSyntax {
    Inline,
    Reference,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageOccurrence {
    /// Zero-based order among outermost images in the authored body.
    pub index: u32,
    /// UTF-8 byte span of the full image markup.
    pub span: Range<usize>,
    pub destination: String,
    /// The lowercase digest of an Artifact destination, when well formed.
    pub digest: Option<String>,
    /// Decoded CommonMark alt text.
    pub caption: String,
    pub syntax: ImageSyntax,
    /// Raw bytes strictly inside the first square brackets.
    pub alt_span: Option<Range<usize>>,
    /// Raw inline destination, excluding angle brackets. References share a definition.
    pub dest_span: Option<Range<usize>>,
    /// Whether the source spans are safe for a surgical edit.
    pub editable: bool,
}

pub fn is_artifact_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn authored_slice(text: &str) -> &str {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if line.trim() == REVERSE_MARKER {
            return &text[..offset];
        }
        offset += line.len();
    }
    text
}

fn image_parser_options() -> Options {
    // Raw table rows can have unescaped pipes inside image markup.
    Options::ENABLE_FOOTNOTES | Options::ENABLE_MATH
}

/// Read rendered Markdown images. A nested alt image belongs to its outer occurrence.
pub fn occurrences(authored_body: &str) -> Vec<ImageOccurrence> {
    occurrences_with_options(authored_body, image_parser_options())
}

/// Read rendered Markdown images using caller-supplied `pulldown_cmark` options.
pub fn occurrences_with_options(authored_body: &str, options: Options) -> Vec<ImageOccurrence> {
    let body = authored_slice(authored_body);
    if !body.contains("![") {
        return Vec::new();
    }
    let mut images = Vec::new();
    let mut current: Option<(ImageOccurrence, LinkType)> = None;
    let mut depth = 0;
    for (event, span) in Parser::new_ext(body, options).into_offset_iter() {
        match event {
            Event::Start(Tag::Image { link_type, dest_url, .. }) => {
                depth += 1;
                if let Some((image, _)) = current.as_mut() {
                    image.editable = false;
                    continue;
                }
                let (syntax, editable) = match link_type {
                    LinkType::Inline => (ImageSyntax::Inline, true),
                    LinkType::Reference | LinkType::ReferenceUnknown
                    | LinkType::Collapsed | LinkType::CollapsedUnknown
                    | LinkType::Shortcut | LinkType::ShortcutUnknown => {
                        (ImageSyntax::Reference, true)
                    }
                    _ => (ImageSyntax::Reference, false),
                };
                let image = ImageOccurrence {
                    index: images.len() as u32,
                    span,
                    digest: dest_url.strip_prefix(ARTIFACT_SCHEME)
                        .filter(|digest| is_artifact_digest(digest))
                        .map(str::to_owned),
                    destination: dest_url.into_string(),
                    caption: String::new(),
                    syntax,
                    alt_span: None,
                    dest_span: None,
                    editable,
                };
                current = Some((image, link_type));
            }
            Event::End(TagEnd::Image) => {
                depth -= 1;
                if depth != 0 {
                    continue;
                }
                let (mut image, link_type) = current.take().expect("image start before image end");
                image.span.end = image.span.end.max(span.end);
                let Some(markup) = body.get(image.span.clone()).filter(|s| s.starts_with("![")) else {
                    continue;
                };
                let close = alt_end(markup.as_bytes());
                // pulldown-cmark 0.13 consumes the collapsed suffix but ends both
                // offsets at the alt's closing bracket. Include exactly one suffix.
                if matches!(link_type, LinkType::Collapsed | LinkType::CollapsedUnknown)
                    && close == Some(markup.len() - 1)
                    && body[image.span.end..].starts_with("[]")
                {
                    image.span.end += 2;
                }
                // A block quote's continuation marker is outside the image even when
                // it lies inside the parser's contiguous source span.
                let quoted_continuation = markup
                    .split(['\n', '\r'])
                    .skip(1)
                    .any(|line| line.trim_start().starts_with('>'));
                if let Some(close) = close {
                    let start = image.span.start;
                    if !quoted_continuation {
                        image.alt_span = Some(start + 2..start + close);
                    }
                    if image.syntax == ImageSyntax::Inline {
                        image.dest_span = inline_destination(markup, close + 1)
                            .map(|range| start + range.start..start + range.end);
                        image.editable &= image.dest_span.is_some();
                    }
                    image.editable &= image.alt_span.is_some();
                } else {
                    image.editable = false;
                }
                images.push(image);
            }
            event => {
                let Some((image, _)) = current.as_mut() else { continue };
                match event {
                    Event::Text(text) => image.caption.push_str(&text),
                    Event::Code(text) => {
                        image.caption.push_str(&text);
                        image.editable = false;
                    }
                    Event::InlineMath(text) => {
                        image.caption.push('$');
                        image.caption.push_str(&text);
                        image.caption.push('$');
                        image.editable = false;
                    }
                    Event::DisplayMath(text) => {
                        image.caption.push_str("$$");
                        image.caption.push_str(&text);
                        image.caption.push_str("$$");
                        image.editable = false;
                    }
                    Event::SoftBreak | Event::HardBreak => image.caption.push(' '),
                    Event::Start(_) | Event::Html(_) | Event::InlineHtml(_) => image.editable = false,
                    _ => {}
                }
            }
        }
    }
    images
}

fn escapes_punctuation(bytes: &[u8], at: usize) -> bool {
    bytes[at] == b'\\' && bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation)
}

fn alt_end(bytes: &[u8]) -> Option<usize> {
    let mut depth = 1;
    let mut at = 2;
    while at < bytes.len() {
        if escapes_punctuation(bytes, at) {
            at += 2;
            continue;
        }
        match bytes[at] {
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// The Markdown parser already validated the destination and optional title.
/// Locate the raw destination token within that parsed image's source span.
fn inline_destination(markup: &str, after_alt: usize) -> Option<Range<usize>> {
    let args = markup.get(after_alt..)?.strip_prefix('(')?.strip_suffix(')')?;
    let trimmed = args.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if args[..args.len() - trimmed.len()].contains(['\n', '\r']) && trimmed.starts_with('>') {
        return None;
    }
    let start = after_alt + 1 + args.len() - trimmed.len();
    let bytes = trimmed.as_bytes();
    let angled = bytes.first() == Some(&b'<');
    let first = usize::from(angled);
    let mut at = first;
    let mut depth = 0;
    while at < bytes.len() {
        if escapes_punctuation(bytes, at) {
            at += 2;
            continue;
        }
        if angled {
            if bytes[at] == b'>' {
                return Some(start + first..start + at);
            }
        } else {
            match bytes[at] {
                b'(' => depth += 1,
                b')' if depth == 0 => return None,
                b')' => depth -= 1,
                b if b <= b' ' => break,
                _ => {}
            }
        }
        at += 1;
    }
    (!angled && depth == 0).then_some(start..start + at)
}

/// Mask authored image bytes while preserving offsets, CRLF, and generated Reverse links.
pub fn without_images(authored_body: &str) -> Cow<'_, str> {
    let images = occurrences(authored_body);
    if images.is_empty() {
        return Cow::Borrowed(authored_body);
    }
    let mut bytes = authored_body.as_bytes().to_vec();
    for image in images {
        mask(&mut bytes[image.span]);
    }
    Cow::Owned(String::from_utf8(bytes).expect("image spans were on UTF-8 boundaries"))
}

/// Mask images and their reference metadata, including standalone Artifact definitions
/// left behind after the last image is removed. Preserve byte offsets and line endings.
pub fn without_images_or_definitions(authored_body: &str) -> Cow<'_, str> {
    let projected = without_images(authored_body);
    let authored = authored_slice(authored_body);
    // A reference definition requires a colon directly after its closing bracket.
    if !authored.contains("]:") {
        return projected;
    }

    let has_images = matches!(&projected, Cow::Owned(_));
    let parser = Parser::new_ext(authored, image_parser_options());
    let mut definitions = parser.reference_definitions()
        .iter()
        .filter(|(_, definition)| has_images || definition.dest.starts_with(ARTIFACT_SCHEME))
        .peekable();
    if definitions.peek().is_none() {
        return projected;
    }
    let mut bytes = projected.into_owned().into_bytes();
    for (_, definition) in definitions {
        mask(&mut bytes[definition.span.clone()]);
    }
    Cow::Owned(String::from_utf8(bytes).expect("reference definitions were on UTF-8 boundaries"))
}

fn mask(bytes: &mut [u8]) {
    for byte in bytes {
        if !matches!(*byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
}

/// Encode a plain caption without creating Markdown styling or lexical ZT Links.
pub fn encode_caption(caption: &str) -> Result<String, String> {
    let mut normalized = String::new();
    let mut chars = caption.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                normalized.push(' ');
            }
            '\n' | '\t' => normalized.push(' '),
            c if c.is_control() => return Err("an image caption cannot contain control characters".into()),
            c => normalized.push(c),
        }
    }
    let normalized = normalized.trim();
    if normalized.chars().count() > MAX_CAPTION_CHARS {
        return Err(format!("an image caption may hold at most {MAX_CAPTION_CHARS} characters"));
    }
    let mut encoded = String::new();
    for c in normalized.chars() {
        match c {
            '&' => encoded.push_str("&amp;"),
            '[' => encoded.push_str("&#91;"),
            ']' => encoded.push_str("&#93;"),
            '\\' | '*' | '_' | '<' | '\x60' => {
                encoded.push('\\');
                encoded.push(c);
            }
            c => encoded.push(c),
        }
    }
    Ok(encoded)
}

pub fn figure_markdown(caption: &str, digest: &str) -> Result<String, String> {
    if !is_artifact_digest(digest) {
        return Err("an artifact digest must contain 64 lowercase hexadecimal digits".into());
    }
    let encoded = encode_caption(caption)?;
    Ok(format!("![{encoded}]({ARTIFACT_SCHEME}{digest})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn inline_spans_use_source_bytes_and_exclude_titles_and_angle_brackets() {
        for (token, raw_destination, destination) in [
            (format!("artifact:{DIGEST}"), format!("artifact:{DIGEST}"), format!("artifact:{DIGEST}")),
            (format!("<artifact:{DIGEST}> \"标题\""), format!("artifact:{DIGEST}"), format!("artifact:{DIGEST}")),
            ("fig(a).png 'title'".into(), "fig(a).png".into(), "fig(a).png".into()),
            (r"fig\(a\).png (title)".into(), r"fig\(a\).png".into(), "fig(a).png".into()),
        ] {
            let prefix = "前文🖼 ";
            let markup = format!(r"![图 &#91;x&#93; \] &amp;]({token})");
            let body = format!("{prefix}{markup}后文");
            let images = occurrences(&body);
            assert_eq!(images.len(), 1, "{body}");
            let image = &images[0];
            assert_eq!(image.index, 0);
            assert_eq!(image.span, prefix.len()..prefix.len() + markup.len());
            assert_eq!(image.syntax, ImageSyntax::Inline);
            assert_eq!(&body[image.alt_span.clone().unwrap()], r"图 &#91;x&#93; \] &amp;");
            assert_eq!(&body[image.dest_span.clone().unwrap()], raw_destination);
            assert_eq!(image.destination, destination);
            assert_eq!(image.caption, "图 [x] ] &");
            assert_eq!(image.digest.as_deref(), destination.starts_with(ARTIFACT_SCHEME).then_some(DIGEST));
            assert!(image.editable);
        }
    }

    #[test]
    fn reference_images_share_the_definition_and_keep_occurrence_order() {
        let definition = format!("[ref]: <artifact:{DIGEST}> '共享标题'");
        let body = format!(
            "![图][Ref][] ![Ref][][] ![Ref]正文 ![missing][nope]\n\n{definition}"
        );
        let images = occurrences(&body);
        assert_eq!(images.len(), 3);
        for (index, (image, markup)) in images.iter().zip(["![图][Ref]", "![Ref][]", "![Ref]"]).enumerate() {
            assert_eq!(image.index as usize, index);
            assert_eq!(image.syntax, ImageSyntax::Reference);
            assert_eq!(image.digest.as_deref(), Some(DIGEST));
            assert_eq!(&body[image.span.clone()], markup);
            assert_eq!(&body[image.alt_span.clone().unwrap()], &markup[2..markup.find(']').unwrap()]);
            assert!(image.dest_span.is_none() && image.editable);
        }
        let projected = without_images(&body);
        assert_eq!(
            projected.as_ref(),
            format!(
                "{}[] {}[] {}正文 ![missing][nope]\n\n{definition}",
                " ".repeat("![图][Ref]".len()),
                " ".repeat("![Ref][]".len()),
                " ".repeat("![Ref]".len()),
            ),
        );
    }

    #[test]
    fn artifact_reference_definitions_are_masked_with_or_without_the_image() {
        let definition = format!("[fig]: artifact:{DIGEST}");
        let angled = format!("   [图]: <artifact:{DIGEST}> '说明'");
        let fenced = format!("````md\r\n```\r\n{definition}\r\n````");
        let reverse = format!("{REVERSE_MARKER}\r\n{definition}");
        for image in ["![Diagram][fig]", ""] {
            let body = format!("**引入**\r\n\r\n{image}\r\n\r\n{definition}\r\n{angled}\r\n\r\n{fenced}\r\n\r\n{reverse}");
            let projected = without_images_or_definitions(&body);
            assert_eq!(projected.len(), body.len());
            assert_eq!(projected.as_ref(), format!(
                "**引入**\r\n\r\n{}\r\n\r\n{}\r\n{}\r\n\r\n{fenced}\r\n\r\n{reverse}",
                " ".repeat(image.len()), " ".repeat(definition.len()), " ".repeat(angled.len()),
            ));
        }
    }

    #[test]
    fn orphaned_artifact_definitions_use_decoded_destinations_and_full_spans() {
        for (definition, expected) in [
            (
                format!("[fig]:\r\n  artifact:{DIGEST}"),
                format!(
                    "{}\r\n{}",
                    " ".repeat("[fig]:".len()),
                    " ".repeat("  artifact:".len() + DIGEST.len()),
                ),
            ),
            (
                format!("[fig]: artif&#97;ct:{DIGEST}"),
                " ".repeat("[fig]: artif&#97;ct:".len() + DIGEST.len()),
            ),
        ] {
            let body = format!("Intro\r\n\r\n{definition}\r\n[other]: image.png\r\n\r\nEnd");
            assert!(occurrences(&body).is_empty());
            assert_eq!(
                without_images_or_definitions(&body),
                format!("Intro\r\n\r\n{expected}\r\n[other]: image.png\r\n\r\nEnd"),
            );
        }
    }

    #[test]
    fn footnote_images_have_source_spans_and_are_masked() {
        let image = format!("![plot](artifact:{DIGEST})");
        let body = format!("Result[^1]\n\n[^1]: {image}");
        let images = occurrences(&body);
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].digest.as_deref(), Some(DIGEST));
        assert_eq!(&body[images[0].span.clone()], image);
        let expected = format!("Result[^1]\n\n[^1]: {}", " ".repeat(image.len()));
        assert_eq!(without_images(&body), expected);
        assert_eq!(without_images_or_definitions(&body), expected);
    }

    #[test]
    fn raw_table_images_keep_unescaped_pipes_in_the_caption() {
        let image = format!("![A|B](artifact:{DIGEST})");
        let body = format!("| Figure |\n| --- |\n| {image} |");
        let images = occurrences(&body);
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].caption, "A|B");
        assert_eq!(images[0].digest.as_deref(), Some(DIGEST));
        assert_eq!(&body[images[0].span.clone()], image);
    }

    #[test]
    fn image_projection_preserves_all_line_endings_and_reverse_text() {
        let markup = format!("![第一行  \r\n第二行](artifact:{DIGEST})");
        let reverse = format!(" \t{REVERSE_MARKER}\r\n![generated](artifact:{DIGEST})");
        let prefix = "前文 ";
        let body = format!("{prefix}{markup}后文。\r\n{reverse}");
        let image = &occurrences(&body)[0];
        assert_eq!(image.caption, "第一行 第二行");
        assert_eq!(authored_slice(&body), format!("{prefix}{markup}后文。\r\n"));
        let projected = without_images(&body);
        let (before_break, after_break) = markup.split_once("\r\n").unwrap();
        assert_eq!(
            projected,
            format!("{prefix}{}\r\n{}后文。\r\n{reverse}", " ".repeat(before_break.len()), " ".repeat(after_break.len()))
        );
        assert_eq!(projected.len(), body.len());
        assert!(matches!(without_images(&reverse), Cow::Borrowed(_)));
    }

    #[test]
    fn nested_or_styled_alt_text_is_readable_but_unsafe_for_quick_edits() {
        let nested = format!("![外层 ![内层](other.png) 后缀](artifact:{DIGEST})");
        let linked = "![alt [link](https://example.com)](image.png)";
        let styled = format!("![用 *强调* 和 {0}code{0}](image.png)", '\x60');
        let body = format!("{nested}\n{linked}\n{styled}");
        let images = occurrences(&body);
        assert_eq!(images.len(), 3);
        assert_eq!(images[0].caption, "外层 内层 后缀");
        assert_eq!(images[1].caption, "alt link");
        assert_eq!(images[2].caption, "用 强调 和 code");
        assert!(images.iter().all(|image| !image.editable));
        assert_eq!(images[0].digest.as_deref(), Some(DIGEST));
        assert!(without_images(&body).trim().is_empty());
    }

    #[test]
    fn a_block_quote_prefix_is_never_reported_as_the_destination() {
        let body = format!("> ![caption](\n> artifact:{DIGEST})");
        let images = occurrences(&body);
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].digest.as_deref(), Some(DIGEST));
        assert!(images[0].dest_span.is_none());
        assert!(!images[0].editable);
    }

    #[test]
    fn code_and_escaped_image_openers_are_literal_text() {
        let body = format!("{0}![inline](artifact:{DIGEST}){0}\n\n{0}{0}{0}\n![fenced](artifact:{DIGEST})\n{0}{0}{0}\n\n\\![escaped](artifact:{DIGEST})", '\x60');
        assert!(occurrences(&body).is_empty());
        assert!(matches!(without_images(&body), Cow::Borrowed(_)));
    }

    #[test]
    fn captions_round_trip_as_plain_text_and_do_not_author_zt_links() {
        let caption = " \t图 & [[3/1]] \\ path\r\n*星号* _线_ <b> \x60码\x60\r下一行\n末尾\t ";
        let encoded = encode_caption(caption).unwrap();
        assert!(encoded.contains(r"图 &amp; &#91;&#91;3/1&#93;&#93; \\ path "));
        let markdown = figure_markdown(caption, DIGEST).unwrap();
        let images = occurrences(&markdown);
        assert_eq!(images[0].caption, "图 & [[3/1]] \\ path *星号* _线_ <b> \x60码\x60 下一行 末尾");
        assert!(images[0].editable);
        assert!(crate::text::link_occurrences(&markdown).is_empty());
    }

    #[test]
    fn caption_limits_apply_to_normalized_scalars_and_digest_spelling_is_strict() {
        let limit = "[".repeat(MAX_CAPTION_CHARS);
        assert_eq!(encode_caption(&format!("\n{limit}\r")).unwrap().len(), 5 * MAX_CAPTION_CHARS);
        assert!(encode_caption(&"🖼".repeat(MAX_CAPTION_CHARS)).is_ok());
        assert!(encode_caption(&format!("{limit}图")).is_err());
        for c in ['\0', '\u{001F}', '\u{007F}', '\u{0085}'] {
            assert!(encode_caption(&format!("invalid{c}")).is_err());
        }
        assert!(is_artifact_digest(DIGEST));
        for digest in [&DIGEST[..63], &DIGEST.to_ascii_uppercase(), &"ａ".repeat(64)] {
            assert!(!is_artifact_digest(digest));
            assert!(figure_markdown("", digest).is_err());
        }
    }

    #[test]
    fn math_interval_in_caption_is_recognized_and_masked() {
        let digest = "d".repeat(64);
        let body = format!("![Domain $[0,1)$](artifact:{digest})\n\nAfter.");
        let found = occurrences(&body);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].digest.as_deref(), Some(digest.as_str()));
        assert_eq!(found[0].caption, "Domain $[0,1)$");
        assert!(!found[0].editable);
        assert_eq!(without_images(&body).trim(), "After.");
    }
}
