//! Content-addressed Card images and their provenance.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use zt_check::markdown_images;

pub(crate) const SCHEME: &str = markdown_images::ARTIFACT_SCHEME;
pub(crate) const MAX_UPLOAD_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const MAX_MCP_BASE64_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const MAX_DIMENSION: u32 = 16_384;
pub(crate) const MAX_PIXELS: u64 = 32_000_000;

const KINDS: [(&str, &str); 6] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("svg", "image/svg+xml"),
    ("bmp", "image/bmp"),
];
const MAX_CONTAINER_BLOCKS: usize = 65_536;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ImageInfo {
    pub(crate) extension: &'static str,
    pub(crate) media_type: &'static str,
    pub(crate) width: Option<u32>,
    pub(crate) height: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ValidationError {
    TooLarge { bytes: usize, max: usize },
    Unsupported(String),
    Invalid(String),
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { bytes, max } => {
                write!(f, "image has {bytes} bytes, exceeding the {max}-byte limit")
            }
            Self::Unsupported(reason) | Self::Invalid(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for ValidationError {}

type ImageResult<T> = std::result::Result<T, ValidationError>;
type ImageSize = (Option<u32>, Option<u32>);

fn invalid(reason: &str) -> ValidationError {
    ValidationError::Invalid(reason.to_owned())
}

fn unsupported() -> ValidationError {
    ValidationError::Unsupported("an artifact must be a PNG, JPEG, GIF, WebP, SVG, or BMP image".into())
}

fn checked_size(width: Option<u32>, height: Option<u32>) -> ImageResult<ImageSize> {
    if width.into_iter().chain(height).any(|side| side == 0 || side > MAX_DIMENSION)
        || width.zip(height).is_some_and(|(w, h)| u64::from(w) * u64::from(h) > MAX_PIXELS)
    {
        return Err(invalid("image dimensions must be positive, at most 16384 pixels per side and 32000000 pixels in total"));
    }
    Ok((width, height))
}

pub(crate) fn validate_image(bytes: &[u8], max_bytes: usize) -> ImageResult<ImageInfo> {
    if bytes.len() > max_bytes {
        return Err(ValidationError::TooLarge { bytes: bytes.len(), max: max_bytes });
    }
    let (kind, (width, height)) = if bytes.starts_with(PNG_SIGNATURE) {
        ("png", png_size(&bytes[PNG_SIGNATURE.len()..])?)
    } else if bytes.starts_with(b"\xff\xd8") {
        ("jpg", jpeg_size(&bytes[2..])?)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        ("gif", gif_size(bytes)?)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12).is_some_and(|tag| tag == b"WEBP") {
        ("webp", webp_size(bytes)?)
    } else if bytes.starts_with(b"BM") {
        ("bmp", bmp_size(bytes)?)
    } else {
        let xml = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        if xml.iter().copied().find(|byte| !xml_space(char::from(*byte))) != Some(b'<') {
            return Err(unsupported());
        }
        let xml = std::str::from_utf8(xml).map_err(|_| invalid("SVG must be valid UTF-8"))?;
        ("svg", svg_size(xml)?)
    };
    let (extension, media_type) = KINDS.into_iter().find(|(ext, _)| *ext == kind).unwrap();
    Ok(ImageInfo { extension, media_type, width, height })
}

fn png_size(mut chunks: &[u8]) -> ImageResult<ImageSize> {
    let malformed = || invalid("invalid PNG chunk framing");
    let mut size = None;
    let mut has_data = false;
    for _ in 0..MAX_CONTAINER_BLOCKS {
        let length = u32::from_be_bytes(chunks.first_chunk().copied().ok_or_else(malformed)?) as usize;
        let end = length.checked_add(12).filter(|&end| end <= chunks.len()).ok_or_else(malformed)?;
        let kind = &chunks[4..8];
        let payload = &chunks[8..end - 4];
        chunks = &chunks[end..];
        if size.is_none() {
            if kind != b"IHDR" || length != 13 {
                return Err(invalid("PNG must start with a 13-byte IHDR chunk"));
            }
            let width = u32::from_be_bytes(payload[..4].try_into().unwrap());
            let height = u32::from_be_bytes(payload[4..8].try_into().unwrap());
            size = Some(checked_size(Some(width), Some(height))?);
        } else if kind == b"IDAT" && length > 0 {
            has_data = true;
        } else if kind == b"IEND" {
            if length != 0 || !chunks.is_empty() {
                return Err(malformed());
            }
            if !has_data {
                return Err(invalid("PNG has no nonempty IDAT chunk"));
            }
            return size.ok_or_else(malformed);
        } else if kind == b"IHDR" {
            return Err(malformed());
        }
        if chunks.is_empty() {
            return Err(invalid("PNG has no terminating IEND chunk"));
        }
    }
    Err(invalid("PNG has too many chunks"))
}

fn jpeg_size(mut markers: &[u8]) -> ImageResult<ImageSize> {
    let malformed = || invalid("invalid JPEG marker or segment framing");
    let mut size = None;
    for _ in 0..MAX_CONTAINER_BLOCKS {
        if !markers.starts_with(b"\xff") {
            return Err(malformed());
        }
        let pad = markers.iter().take_while(|&&byte| byte == 0xff).count();
        let (&marker, rest) = markers.get(pad..).and_then(|bytes| bytes.split_first())
            .ok_or_else(malformed)?;
        markers = rest;
        match marker {
            0x00 | 0xd9 => return Err(invalid("JPEG ended before its first scan")),
            0x01 | 0xd0..=0xd8 => continue,
            _ => {}
        }
        let length = usize::from(u16::from_be_bytes(markers.first_chunk().copied().ok_or_else(malformed)?));
        if !(2..=markers.len()).contains(&length) {
            return Err(malformed());
        }
        let (segment, rest) = markers.split_at(length);
        markers = rest;
        match marker {
            0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                let dimensions = segment.get(3..7).ok_or_else(malformed)?;
                let height = u32::from(u16::from_be_bytes(dimensions[..2].try_into().unwrap()));
                let width = u32::from(u16::from_be_bytes(dimensions[2..].try_into().unwrap()));
                size = Some(checked_size(Some(width), Some(height))?);
            }
            0xda => {
                let scan_end = markers.iter().rposition(|&byte| byte != 0xff).map_or(0, |last| last + 1);
                let scan = markers[..scan_end].strip_suffix(b"\xff\xd9")
                    .ok_or_else(|| invalid("JPEG has no terminating EOI marker"))?;
                // A stuffed FF is scan data. A marker immediately after the header is not.
                if scan.is_empty() || (scan.starts_with(b"\xff") && !scan.starts_with(b"\xff\x00")) {
                    return Err(invalid("JPEG has no scan data"));
                }
                return size.ok_or_else(|| invalid("JPEG scan has no frame dimensions"));
            }
            _ => {}
        }
    }
    Err(invalid("JPEG has too many markers"))
}

fn gif_color_table(flags: u8) -> usize {
    if flags & 0x80 != 0 { 3 * (1 << ((flags & 7) + 1)) } else { 0 }
}

fn gif_size(bytes: &[u8]) -> ImageResult<ImageSize> {
    let malformed = || invalid("invalid GIF block framing");
    let screen = bytes.get(..13).ok_or_else(malformed)?;
    let width = u32::from(u16::from_le_bytes(screen[6..8].try_into().unwrap()));
    let height = u32::from(u16::from_le_bytes(screen[8..10].try_into().unwrap()));
    let size = checked_size(Some(width), Some(height))?;
    let mut blocks = bytes.get(13 + gif_color_table(screen[10])..).ok_or_else(malformed)?;
    let mut has_image = false;
    // The same budget covers image data and extension sub-blocks.
    let mut remaining = 2 * MAX_CONTAINER_BLOCKS;
    loop {
        let (&kind, rest) = blocks.split_first().ok_or_else(malformed)?;
        blocks = match kind {
            0x3b if has_image && rest.is_empty() => return Ok(size),
            0x2c => {
                let descriptor = rest.get(..9).ok_or_else(malformed)?;
                let width = u32::from(u16::from_le_bytes(descriptor[4..6].try_into().unwrap()));
                let height = u32::from(u16::from_le_bytes(descriptor[6..8].try_into().unwrap()));
                checked_size(Some(width), Some(height))?;
                let pixels = rest.get(9 + gif_color_table(descriptor[8])..).ok_or_else(malformed)?;
                let (&code_size, data) = pixels.split_first().ok_or_else(malformed)?;
                if !(2..=8).contains(&code_size) || data.first() == Some(&0) {
                    return Err(malformed());
                }
                has_image = true;
                data
            }
            0x21 => rest.get(1..).ok_or_else(malformed)?,
            _ => return Err(malformed()),
        };
        loop {
            remaining = remaining.checked_sub(1).ok_or_else(|| invalid("GIF has too many blocks"))?;
            let (&length, rest) = blocks.split_first().ok_or_else(malformed)?;
            blocks = rest.get(usize::from(length)..).ok_or_else(malformed)?;
            if length == 0 {
                break;
            }
        }
    }
}

fn webp_size(bytes: &[u8]) -> ImageResult<ImageSize> {
    let malformed = || invalid("invalid WebP RIFF or chunk framing");
    let end = (u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize)
        .checked_add(8).ok_or_else(malformed)?;
    if end > bytes.len() || bytes.len() - end > 1 || (end < bytes.len() && bytes[end] != 0) {
        return Err(malformed());
    }
    let mut chunks = bytes.get(12..end).ok_or_else(malformed)?;
    let mut size = None;
    let mut has_image = false;
    for _ in 0..MAX_CONTAINER_BLOCKS {
        let header = chunks.get(..8).ok_or_else(malformed)?;
        let length = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
        let (payload, rest) = chunks[8..].split_at_checked(length).ok_or_else(malformed)?;
        let kind = &header[..4];
        if size.is_none() {
            let (width, height) = match kind {
                b"VP8 " if payload.len() >= 10 && &payload[3..6] == b"\x9d\x01\x2a" => (
                    u32::from(u16::from_le_bytes(payload[6..8].try_into().unwrap()) & 0x3fff),
                    u32::from(u16::from_le_bytes(payload[8..10].try_into().unwrap()) & 0x3fff),
                ),
                b"VP8L" if payload.len() >= 5 && payload[0] == 0x2f => {
                    let bits = u32::from_le_bytes(payload[1..5].try_into().unwrap());
                    ((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1)
                }
                b"VP8X" if payload.len() >= 10 => {
                    let dimension = |offset: usize| {
                        let [a, b, c] = payload[offset..][..3].try_into().unwrap();
                        u32::from_le_bytes([a, b, c, 0]) + 1
                    };
                    (dimension(4), dimension(7))
                }
                _ => return Err(invalid("invalid WebP image header")),
            };
            size = Some(checked_size(Some(width), Some(height))?);
        }
        has_image |= !payload.is_empty() && matches!(kind, b"VP8 " | b"VP8L" | b"ANMF");
        chunks = if length % 2 == 1 && !rest.is_empty() {
            rest.strip_prefix(b"\0").ok_or_else(malformed)?
        } else {
            rest
        };
        if chunks.is_empty() {
            if !has_image {
                return Err(invalid("WebP has no image chunk"));
            }
            return size.ok_or_else(malformed);
        }
    }
    Err(invalid("WebP has too many chunks"))
}

fn bmp_size(bytes: &[u8]) -> ImageResult<ImageSize> {
    let malformed = || invalid("invalid BMP header or pixel offset");
    let header = bytes.get(..26).ok_or_else(malformed)?;
    let file_size = u32::from_le_bytes(header[2..6].try_into().unwrap()) as usize;
    let offset = u32::from_le_bytes(header[10..14].try_into().unwrap()) as usize;
    let dib = u32::from_le_bytes(header[14..18].try_into().unwrap()) as usize;
    if !matches!(dib, 40 | 52 | 56 | 108 | 124)
        || !(14 + dib..file_size).contains(&offset)
        || file_size > bytes.len()
    {
        return Err(malformed());
    }
    let width = i32::from_le_bytes(header[18..22].try_into().unwrap());
    let height = i32::from_le_bytes(header[22..26].try_into().unwrap());
    if width <= 0 {
        return Err(invalid("BMP width must be positive"));
    }
    let width = width as u32;
    let height = height.unsigned_abs();
    let size = checked_size(Some(width), Some(height))?;
    let compression = u32::from_le_bytes(bytes[30..34].try_into().unwrap());
    if compression == 0 {
        let bits_per_pixel = u16::from_le_bytes(bytes[28..30].try_into().unwrap());
        let pixel_bytes = u64::from(width).checked_mul(u64::from(bits_per_pixel))
            .and_then(|bits| bits.div_ceil(32).checked_mul(4))
            .and_then(|stride| stride.checked_mul(u64::from(height)));
        let available_pixel_bytes = file_size.saturating_sub(offset) as u64;
        if !pixel_bytes.is_some_and(|size| (1..=available_pixel_bytes).contains(&size)) {
            return Err(invalid("BMP has invalid or truncated pixel data"));
        }
    }
    Ok(size)
}

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
const MAX_SVG_ELEMENTS: usize = 50_000;
const MAX_SVG_DEPTH: usize = 128;

fn xml_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

fn xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}

fn xml_name_start(c: char) -> bool {
    matches!(c, 'a'..='z' | 'A'..='Z' | '_' | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}'
        | '\u{f8}'..='\u{2ff}' | '\u{370}'..='\u{37d}' | '\u{37f}'..='\u{1fff}'
        | '\u{200c}'..='\u{200d}' | '\u{2070}'..='\u{218f}' | '\u{2c00}'..='\u{2fef}'
        | '\u{3001}'..='\u{d7ff}' | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}'
        | '\u{10000}'..='\u{effff}')
}

fn xml_name_char(c: char) -> bool {
    xml_name_start(c) || matches!(c, ':' | '-' | '.' | '0'..='9' | '\u{b7}' | '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}')
}

fn xml_error() -> ValidationError {
    invalid("malformed XML in SVG")
}

fn xml_entities(value: &str) -> ImageResult<std::borrow::Cow<'_, str>> {
    if !value.contains('&') {
        return Ok(value.into());
    }
    let mut decoded = String::with_capacity(value.len());
    let mut rest = value;
    while let Some((text, reference)) = rest.split_once('&') {
        decoded.push_str(text);
        let (entity, after) = reference.split_once(';').ok_or_else(xml_error)?;
        let character = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => {
                let (digits, radix) = if let Some(hex) = entity.strip_prefix("#x") {
                    (hex, 16)
                } else {
                    (entity.strip_prefix('#').ok_or_else(xml_error)?, 10)
                };
                if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                    return Err(xml_error());
                }
                u32::from_str_radix(digits, radix).ok().and_then(char::from_u32)
            }
        };
        decoded.push(character.filter(|&c| xml_char(c)).ok_or_else(xml_error)?);
        rest = after;
    }
    decoded.push_str(rest);
    Ok(decoded.into())
}

fn local_name(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, local)| local)
}

struct Xml<'a> {
    rest: &'a str,
}

impl<'a> Xml<'a> {
    fn take(&mut self, prefix: &str) -> bool {
        if let Some(rest) = self.rest.strip_prefix(prefix) {
            self.rest = rest;
            true
        } else {
            false
        }
    }

    fn space(&mut self) -> bool {
        let before = self.rest.len();
        self.rest = self.rest.trim_start_matches(xml_space);
        self.rest.len() < before
    }

    fn until(&mut self, end: &str) -> ImageResult<&'a str> {
        let (value, rest) = self.rest.split_once(end).ok_or_else(xml_error)?;
        self.rest = rest;
        Ok(value)
    }

    fn name(&mut self) -> ImageResult<&'a str> {
        let end = self.rest.find(|c| !xml_name_char(c)).unwrap_or(self.rest.len());
        let (name, after) = self.rest.split_at(end);
        let valid_start = |part: &str| part.starts_with(xml_name_start);
        if !valid_start(name) || name.split_once(':').is_some_and(|(_, local)| {
            !valid_start(local) || local.contains(':')
        }) {
            return Err(xml_error());
        }
        self.rest = after;
        Ok(name)
    }

    fn attribute(&mut self) -> ImageResult<(&'a str, &'a str)> {
        let name = self.name()?;
        self.space();
        if !self.take("=") {
            return Err(xml_error());
        }
        self.space();
        let quote = if self.take("\"") { "\"" } else if self.take("'") { "'" } else { return Err(xml_error()) };
        let value = self.until(quote)?;
        if value.contains('<') {
            return Err(xml_error());
        }
        Ok((name, value))
    }

    fn declaration(&mut self) -> ImageResult<()> {
        if !self.space() || self.attribute()? != ("version", "1.0") {
            return Err(xml_error());
        }
        let mut separated = self.space();
        if separated && self.rest.starts_with("encoding") {
            let (name, value) = self.attribute()?;
            if name != "encoding" || !value.eq_ignore_ascii_case("UTF-8") {
                return Err(invalid("SVG must declare UTF-8 encoding"));
            }
            separated = self.space();
        }
        if separated && self.rest.starts_with("standalone") {
            let (name, value) = self.attribute()?;
            if name != "standalone" || !matches!(value, "yes" | "no") {
                return Err(xml_error());
            }
            self.space();
        }
        if !self.take("?>") {
            return Err(xml_error());
        }
        Ok(())
    }
}

struct SvgElement<'a> {
    name: &'a str,
    style: Option<String>,
}

fn svg_size(document: &str) -> ImageResult<ImageSize> {
    if !document.chars().all(xml_char) {
        return Err(xml_error());
    }
    let mut xml = Xml { rest: document };
    if xml.take("<?xml") {
        xml.declaration()?;
    }
    let mut stack: Vec<SvgElement<'_>> = Vec::new();
    let mut elements = 0;
    let mut root_size = (None, None);
    while !xml.rest.is_empty() {
        if xml.take("<!--") {
            let comment = xml.until("-->")?;
            if comment.contains("--") || comment.ends_with('-') {
                return Err(xml_error());
            }
        } else if xml.take("<![CDATA[") {
            let element = stack.last_mut().ok_or_else(xml_error)?;
            let text = xml.until("]]>")?;
            if let Some(style) = &mut element.style {
                style.push_str(text);
            }
        } else if xml.rest.starts_with("<!") || xml.rest.starts_with("<?") {
            return Err(invalid("SVG declarations, DTDs, and processing instructions are forbidden"));
        } else if xml.take("</") {
            let name = xml.name()?;
            xml.space();
            let element = stack.pop().ok_or_else(xml_error)?;
            if element.name != name || !xml.take(">") {
                return Err(xml_error());
            }
            if let Some(style) = element.style {
                static_css(&style)?;
            }
        } else if xml.take("<") {
            let root = stack.is_empty();
            if (root && elements != 0) || stack.last().is_some_and(|element| element.style.is_some()) {
                return Err(xml_error());
            }
            let name = xml.name()?;
            if root && !matches!(name, "svg" | "svg:svg") {
                return Err(invalid("SVG root element must be svg"));
            }
            let local = local_name(name).to_ascii_lowercase();
            if matches!(local.as_str(), "script" | "foreignobject" | "iframe" | "object" | "embed"
                | "applet" | "audio" | "video" | "animate" | "animatemotion" | "animatetransform"
                | "animatecolor" | "set" | "handler" | "listener" | "discard" | "animation")
            {
                return Err(invalid("SVG contains a forbidden active element"));
            }
            elements += 1;
            if elements > MAX_SVG_ELEMENTS || stack.len() >= MAX_SVG_DEPTH {
                return Err(invalid("SVG exceeds the element or nesting limit"));
            }
            let (closed, size) = svg_attributes(&mut xml, root.then_some(name))?;
            if root {
                root_size = size;
            }
            if !closed {
                stack.push(SvgElement { name, style: (local == "style").then(String::new) });
            }
        } else {
            let end = xml.rest.find('<').unwrap_or(xml.rest.len());
            let (text, rest) = xml.rest.split_at(end);
            xml.rest = rest;
            if text.contains("]]>") || (stack.is_empty() && !text.chars().all(xml_space)) {
                return Err(xml_error());
            }
            let decoded = xml_entities(text)?;
            if let Some(style) = stack.last_mut().and_then(|element| element.style.as_mut()) {
                style.push_str(&decoded);
            }
        }
    }
    if elements == 0 || !stack.is_empty() {
        return Err(xml_error());
    }
    Ok(root_size)
}

fn svg_attributes(xml: &mut Xml<'_>, root: Option<&str>) -> ImageResult<(bool, ImageSize)> {
    let mut names = BTreeSet::new();
    let (mut width, mut height, mut view_box) = (None, None, None);
    let mut namespace = None;
    let closed = loop {
        let separated = xml.space();
        if xml.take("/>") {
            break true;
        }
        if xml.take(">") {
            break false;
        }
        if !separated {
            return Err(xml_error());
        }
        let (name, raw) = xml.attribute()?;
        if !names.insert(name) {
            return Err(xml_error());
        }
        let value = xml_entities(raw)?;
        if name == "xmlns" || name.starts_with("xmlns:") {
            if matches!((root, name), (Some("svg"), "xmlns") | (Some("svg:svg"), "xmlns:svg")) {
                namespace = Some(value);
            }
            continue;
        }
        let local = local_name(name).to_ascii_lowercase();
        if local.starts_with("on") || (local == "base" && name.contains(':')) {
            return Err(invalid("SVG contains a forbidden attribute"));
        }
        if matches!(local.as_str(), "href" | "src" | "action" | "formaction" | "data") {
            let reference = value.trim_matches(xml_space);
            if !reference.is_empty() && !fragment(reference) {
                return Err(invalid("SVG resource references must be internal fragments"));
            }
        } else {
            // Presentation attributes such as clip-path and fill can carry CSS URLs too.
            static_css(&value)?;
        }
        if root.is_some() {
            match name {
                "width" => width = svg_length(&value)?,
                "height" => height = svg_length(&value)?,
                "viewBox" => view_box = Some(value),
                _ => {}
            }
        }
    };

    if (root == Some("svg:svg") && namespace.as_deref() != Some(SVG_NAMESPACE))
        || namespace.is_some_and(|namespace| namespace != SVG_NAMESPACE)
    {
        return Err(invalid("SVG root has an invalid namespace"));
    }
    if let Some(view_box) = view_box {
        let malformed = || invalid("SVG viewBox must contain four finite numbers with positive dimensions");
        if view_box.split(',').any(|part| part.trim_matches(xml_space).is_empty()) {
            return Err(malformed());
        }
        let mut numbers = view_box.split(|c| c == ',' || xml_space(c)).filter(|s| !s.is_empty());
        let mut values = [0.0; 4];
        for value in &mut values {
            *value = numbers.next().and_then(|s| s.parse::<f64>().ok())
                .filter(|value| value.is_finite()).ok_or_else(malformed)?;
        }
        let [_, _, w, h] = values;
        if numbers.next().is_some() || w <= 0.0 || h <= 0.0 {
            return Err(malformed());
        }
        if width.is_none() {
            width = Some(svg_pixels(w)?);
        }
        if height.is_none() {
            height = Some(svg_pixels(h)?);
        }
    }
    Ok((closed, checked_size(width, height)?))
}

fn svg_length(value: &str) -> ImageResult<Option<u32>> {
    let value = value.trim_matches(xml_space).to_ascii_lowercase();
    let (number, scale) = [
        ("px", Some(1.0)), ("pt", Some(96.0 / 72.0)), ("pc", Some(16.0)),
        ("in", Some(96.0)), ("cm", Some(96.0 / 2.54)), ("mm", Some(96.0 / 25.4)),
        ("em", None), ("ex", None), ("%", None),
    ].into_iter().find_map(|(unit, scale)| value.strip_suffix(unit).map(|number| (number, scale)))
        .unwrap_or((value.as_str(), Some(1.0)));
    let malformed = || invalid("SVG width and height must be positive finite lengths");
    if number.ends_with('.') || number.contains(".e") {
        return Err(malformed());
    }
    let length = number.parse::<f64>().ok().filter(|length| length.is_finite() && *length > 0.0)
        .ok_or_else(malformed)?;
    scale.map(|scale| svg_pixels(length * scale)).transpose()
}

fn svg_pixels(px: f64) -> ImageResult<u32> {
    if !px.is_finite() || px <= 0.0 || px > f64::from(MAX_DIMENSION) {
        return Err(invalid("SVG dimensions must be positive and at most 16384 pixels per side"));
    }
    Ok(px.ceil() as u32)
}

fn fragment(value: &str) -> bool {
    value.strip_prefix('#').is_some_and(|id| !id.is_empty())
}

fn css_space(c: char) -> bool {
    xml_space(c) || c == '\x0c'
}

fn css_escape(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<char> {
    let first = chars.next()?;
    if matches!(first, '\r' | '\n' | '\x0c') {
        if first == '\r' && chars.peek() == Some(&'\n') {
            chars.next();
        }
        return None;
    }
    let Some(mut code) = first.to_digit(16) else {
        return Some(first);
    };
    for _ in 1..6 {
        let Some(digit) = chars.peek().and_then(|c| c.to_digit(16)) else { break };
        chars.next();
        code = 16 * code + digit;
    }
    if chars.peek().copied().is_some_and(css_space) && chars.next() == Some('\r') && chars.peek() == Some(&'\n') {
        chars.next();
    }
    Some(char::from_u32(code).filter(|&c| c != '\0').unwrap_or('\u{fffd}'))
}

fn static_css(css: &str) -> ImageResult<()> {
    if !css.contains(['(', ':', '@', '\\', '/']) {
        return Ok(());
    }
    let mut decoded = String::with_capacity(css.len());
    let mut chars = css.chars().peekable();
    let mut quote = None;
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(escaped) = css_escape(&mut chars) {
                // Escaped quotes are URL data, never delimiters around a URL.
                decoded.push(if matches!(escaped, '\'' | '"') { '\u{fffd}' } else { escaped });
            }
            continue;
        }
        if quote.is_none() && c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            loop {
                match chars.next() {
                    Some('*') if chars.peek() == Some(&'/') => {
                        chars.next();
                        break;
                    }
                    Some(_) => {}
                    None => return Err(invalid("unterminated CSS comment in SVG")),
                }
            }
            // Preserve where the comment was. A comment-looking sequence inside an
            // unquoted CSS URL can be part of the resource path before its fragment.
            decoded.push('\0');
            continue;
        }
        if quote == Some(c) {
            quote = None;
        } else if quote.is_none() && matches!(c, '\'' | '"') {
            quote = Some(c);
        }
        decoded.push(c);
    }
    decoded.make_ascii_lowercase();
    let compact: String = decoded.chars().filter(|&c| !css_space(c) && c != '\0').collect();
    if ["javascript:", "vbscript:", "expression(", "@import", "behavior:", "-moz-binding",
        "image(", "image-set(", "src("].iter().any(|&token| compact.contains(token))
    {
        return Err(invalid("SVG contains forbidden CSS"));
    }
    for (offset, _) in decoded.match_indices("url") {
        let Some(arguments) = decoded[offset + 3..].trim_start_matches(css_space).strip_prefix('(') else {
            continue;
        };
        let (target, _) = arguments.split_once(')').ok_or_else(|| invalid("unterminated CSS URL in SVG"))?;
        let target = target.trim_matches(css_space);
        let target = target.strip_prefix('"').and_then(|t| t.strip_suffix('"'))
            .or_else(|| target.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')))
            .unwrap_or(target)
            .trim_matches(css_space);
        if !fragment(target) || target.contains(['\0', '"', '\'', '(']) {
            return Err(invalid("SVG CSS URLs must be internal fragments"));
        }
    }
    Ok(())
}

/// The address directory and fixed file naming are shared with export and prune.
pub(crate) fn folder(root: &Path) -> PathBuf {
    root.join("artifacts")
}

pub(crate) fn is_digest(text: &str) -> bool {
    markdown_images::is_artifact_digest(text)
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn sniff(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    validate_image(bytes, MAX_UPLOAD_BYTES).ok().map(|info| (info.extension, info.media_type))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArtifactStatus {
    /// A single matching file has the expected format and digest.
    Present,
    /// No matching file exists.
    Missing,
    /// A matching file fails verification or multiple file extensions conflict.
    Corrupt,
}

struct VerifiedBlob {
    path: PathBuf,
    bytes: Vec<u8>,
    info: ImageInfo,
}

fn read_blob(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(MAX_UPLOAD_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

// A second matching name is corruption even if exactly one of the blobs is valid.
// Callers that need a stable snapshot can hold the shared artifact lock across reads.
fn verified_blob(root: &Path, digest: &str) -> Result<VerifiedBlob, (ArtifactStatus, Option<u64>)> {
    use ArtifactStatus::{Corrupt, Missing};

    if !is_digest(digest) {
        return Err((Missing, None));
    }
    let directory = folder(root);
    let mut candidate = None;
    for (extension, _) in KINDS {
        let path = directory.join(format!("{digest}.{extension}"));
        match fs::symlink_metadata(&path) {
            Ok(metadata) if candidate.is_none() => candidate = Some((extension, path, metadata)),
            Ok(_) => return Err((Corrupt, None)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return Err((Corrupt, None)),
        }
    }
    let (extension, path, metadata) = candidate.ok_or((Missing, None))?;
    let corrupt = (Corrupt, Some(metadata.len()));
    if !metadata.is_file() || metadata.len() > MAX_UPLOAD_BYTES as u64 {
        return Err(corrupt);
    }
    let bytes = read_blob(&path).map_err(|_| corrupt)?;
    let info = validate_image(&bytes, MAX_UPLOAD_BYTES).map_err(|_| corrupt)?;
    if info.extension != extension || sha256_hex(&bytes) != digest {
        return Err(corrupt);
    }
    Ok(VerifiedBlob { path, bytes, info })
}

pub(crate) fn verify(root: &Path, digest: &str) -> ArtifactStatus {
    match verified_blob(root, digest) {
        Ok(_) => ArtifactStatus::Present,
        Err((status, _)) => status,
    }
}

pub(crate) fn inspect_stored(
    root: &Path,
    digest: &str,
) -> (ArtifactStatus, Option<ImageInfo>, Option<u64>) {
    match verified_blob(root, digest) {
        Ok(blob) => (ArtifactStatus::Present, Some(blob.info), Some(blob.bytes.len() as u64)),
        Err((status, bytes)) => (status, None, bytes),
    }
}

pub(crate) fn path(root: &Path, digest: &str) -> Option<PathBuf> {
    verified_blob(root, digest).ok().map(|blob| blob.path)
}

pub(crate) fn read(root: &Path, digest: &str) -> Option<(Vec<u8>, &'static str)> {
    verified_blob(root, digest).ok().map(|blob| (blob.bytes, blob.info.media_type))
}

/// Keep the guard alive for the full operation. When both locks are needed,
/// acquire zt.edit.lock before zt.artifacts.lock.
pub(crate) struct ArtifactLock {
    _file: fs::File,
}

fn open_lock_file(root: &Path) -> Result<fs::File> {
    fs::create_dir_all(root).with_context(|| format!("failed to create {}", root.display()))?;
    let path = root.join("zt.artifacts.lock");
    OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path)
        .with_context(|| format!("failed to open {}", path.display()))
}

pub(crate) fn lock_shared(root: &Path) -> Result<ArtifactLock> {
    let file = open_lock_file(root)?;
    file.lock_shared().context("failed to acquire shared zt.artifacts.lock")?;
    Ok(ArtifactLock { _file: file })
}

pub(crate) fn lock_exclusive(root: &Path) -> Result<ArtifactLock> {
    let file = open_lock_file(root)?;
    file.lock().context("failed to acquire exclusive zt.artifacts.lock")?;
    Ok(ArtifactLock { _file: file })
}

pub(crate) fn local_source() -> Value {
    json!({ "kind": "local" })
}

pub(crate) fn is_scholar_source(source: &Value) -> bool {
    source.get("file_id").and_then(Value::as_u64).is_some()
        && source.get("path").and_then(Value::as_str).is_some_and(|path| !path.is_empty())
}

pub(crate) fn validate_sidecar(
    raw: &[u8],
    digest: &str,
    expected_file: Option<&str>,
    expected_bytes: Option<u64>,
) -> Option<Value> {
    let record: Value = serde_json::from_slice(raw).ok()?;
    let fields = record.as_object()?;
    let sha256 = fields.get("sha256")?.as_str()?;
    let file = fields.get("file")?.as_str()?;
    let bytes = fields.get("bytes")?.as_u64()?;
    let source = fields.get("source")?;
    (sha256 == digest
        && !file.is_empty()
        && file.starts_with(digest)
        && expected_file.is_none_or(|expected| file == expected)
        && expected_bytes.is_none_or(|expected| bytes == expected)
        && source.is_object()
        && (is_scholar_source(source) || source.get("kind").and_then(Value::as_str) == Some("local")))
        .then_some(record)
}

#[derive(Debug)]
pub(crate) struct StoredArtifact {
    pub(crate) sha256: String,
    pub(crate) extension: &'static str,
    pub(crate) media_type: &'static str,
    pub(crate) bytes: usize,
    pub(crate) width: Option<u32>,
    pub(crate) height: Option<u32>,
    pub(crate) deduplicated: bool,
}

pub(crate) fn store(root: &Path, bytes: &[u8], source: &Value) -> Result<String> {
    store_validated(root, bytes, source, MAX_UPLOAD_BYTES).map(|stored| stored.sha256)
}

pub(crate) fn store_validated(
    root: &Path,
    bytes: &[u8],
    source: &Value,
    max_bytes: usize,
) -> Result<StoredArtifact> {
    let info = validate_image(bytes, max_bytes.min(MAX_UPLOAD_BYTES))?;
    let digest = sha256_hex(bytes);
    let filename = format!("{digest}.{}", info.extension);
    let directory = folder(root);
    let target = directory.join(&filename);

    let _lock = lock_exclusive(root)?;
    fs::create_dir_all(&directory)
        .with_context(|| format!("failed to create {}", directory.display()))?;
    let sidecar = directory.join(format!("{digest}.json"));
    let record = merged_record(root, &sidecar, &digest, &filename, bytes.len(), source)?;

    // Exact byte equality also proves the existing file has the validated format and digest.
    let deduplicated = fs::symlink_metadata(&target).is_ok_and(|meta| {
        meta.is_file() && meta.len() == bytes.len() as u64
    }) && read_blob(&target).is_ok_and(|stored| stored.as_slice() == bytes);
    if deduplicated {
        OpenOptions::new().write(true).open(&target)
            .and_then(|file| file.set_modified(SystemTime::now()))
            .with_context(|| format!("failed to refresh mtime for {}", target.display()))?;
    } else {
        persist_bytes(&directory, &target, bytes)
            .with_context(|| format!("failed to write {}", target.display()))?;
    }
    for (extension, _) in KINDS {
        if extension != info.extension {
            let sibling = directory.join(format!("{digest}.{extension}"));
            match fs::remove_file(&sibling) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                result => result.with_context(|| format!("failed to remove conflicting artifact {}", sibling.display()))?,
            }
        }
    }
    if let Some(record) = record {
        persist_bytes(&directory, &sidecar, &serde_json::to_vec_pretty(&record)?)
            .with_context(|| format!("failed to write {}", sidecar.display()))?;
    }
    Ok(StoredArtifact {
        sha256: digest,
        extension: info.extension,
        media_type: info.media_type,
        bytes: bytes.len(),
        width: info.width,
        height: info.height,
        deduplicated,
    })
}

fn merged_record(
    root: &Path,
    sidecar: &Path,
    digest: &str,
    filename: &str,
    length: usize,
    incoming: &Value,
) -> Result<Option<Value>> {
    let mut recoverable_source = None;
    let incoming_scholar = is_scholar_source(incoming);
    match fs::read(sidecar) {
        Ok(bytes) => {
            if validate_sidecar(&bytes, digest, Some(filename), Some(length as u64)).is_some() {
                if !incoming_scholar {
                    return Ok(None);
                }
            } else {
                warn(root, &format!("artifact {digest}: repairing corrupt provenance sidecar"));
                // Preserve usable Scholar provenance when repairing the outer record.
                recoverable_source = serde_json::from_slice::<Value>(&bytes).ok()
                    .and_then(|record| record.get("source").filter(|source| is_scholar_source(source)).cloned());
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).with_context(|| format!("failed to read {}", sidecar.display())),
    }
    let source = recoverable_source.unwrap_or_else(|| {
        if incoming_scholar { incoming.clone() } else { local_source() }
    });
    Ok(Some(json!({ "sha256": digest, "bytes": length, "file": filename, "source": source })))
}

fn warn(root: &Path, message: &str) {
    if crate::log_event(root, message).is_err() {
        eprintln!("{message}");
    }
}

fn persist_bytes(directory: &Path, target: &Path, bytes: &[u8]) -> Result<()> {
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    temporary.write_all(bytes)?;
    temporary.persist(target)?;
    Ok(())
}

pub(crate) fn source(root: &Path, digest: &str) -> Option<Value> {
    if !is_digest(digest) {
        return None;
    }
    let raw = fs::read(folder(root).join(format!("{digest}.json"))).ok()?;
    serde_json::from_slice::<Value>(&raw).ok().map(|record| record["source"].clone())
}

pub(crate) fn encode_caption(caption: &str) -> Result<String> {
    markdown_images::encode_caption(caption).map_err(anyhow::Error::msg)
}

pub(crate) fn figure_markdown(caption: &str, digest: &str) -> Result<String> {
    markdown_images::figure_markdown(caption, digest).map_err(anyhow::Error::msg)
}

fn artifact_image_positions(
    text: &str,
    images: Vec<markdown_images::ImageOccurrence>,
) -> Vec<(usize, String)> {
    // The Reader's Markdown preprocessors preserve all literal `!` bytes in order,
    // so their ordinals place images from raw and rendered parses in the same source order.
    let mut marks = text.match_indices('!').enumerate();
    images
        .into_iter()
        .filter_map(|image| {
            let suffix = image.destination.strip_prefix(SCHEME)?;
            let (position, _) = marks.find(|(_, (at, _))| *at == image.span.start)?;
            Some((position, suffix.to_owned()))
        })
        .collect()
}

/// Distinct suffixes in source order and their occurrence counts across raw and Reader parses.
pub(crate) fn image_artifact_occurrences(text: &str) -> (Vec<String>, BTreeMap<String, usize>) {
    let authored = markdown_images::authored_slice(text);
    if !authored.contains('!') {
        return (Vec::new(), BTreeMap::new());
    }

    let mut positions: BTreeSet<_> =
        artifact_image_positions(authored, markdown_images::occurrences(authored))
            .into_iter()
            .collect();
    let rendered = crate::gui::card_markdown_source(authored);
    let rendered_positions = artifact_image_positions(
        &rendered,
        markdown_images::occurrences_with_options(&rendered, crate::gui::card_markdown_options()),
    );
    let mut unmatched_rendered = None;
    if authored.matches('!').count() == rendered.matches('!').count() {
        positions.extend(rendered_positions);
    } else {
        unmatched_rendered = Some(rendered_positions);
    }

    let mut first = BTreeMap::new();
    let mut counts = BTreeMap::<String, usize>::new();
    for (at, suffix) in positions {
        first.entry(suffix.clone()).or_insert(at);
        *counts.entry(suffix).or_default() += 1;
    }

    if let Some(rendered_positions) = unmatched_rendered {
        // If the ordinals cannot be compared, retain every suffix and use the
        // larger count from either parse to avoid counting the same image twice.
        let mut rendered_counts = BTreeMap::<String, usize>::new();
        for (at, suffix) in rendered_positions {
            first
                .entry(suffix.clone())
                .and_modify(|first_at| *first_at = (*first_at).min(at))
                .or_insert(at);
            *rendered_counts.entry(suffix).or_default() += 1;
        }
        for (suffix, count) in rendered_counts {
            let raw_count = counts.entry(suffix).or_default();
            *raw_count = (*raw_count).max(count);
        }
    }

    let mut first: Vec<_> = first.into_iter().collect();
    first.sort_unstable_by(|a, b| (a.1, &a.0).cmp(&(b.1, &b.0)));
    (first.into_iter().map(|(suffix, _)| suffix).collect(), counts)
}

fn image_artifact_suffixes(text: &str) -> impl Iterator<Item = String> {
    image_artifact_occurrences(text).0.into_iter()
}

/// Valid artifact digests in authored image destinations, in order of first appearance.
pub(crate) fn references(text: &str) -> Vec<String> {
    image_artifact_suffixes(text).filter(|suffix| is_digest(suffix)).collect()
}

/// Malformed or unavailable artifact suffixes in order of first appearance.
pub(crate) fn missing(root: &Path, text: &str) -> Vec<String> {
    image_artifact_suffixes(text).filter(|suffix| verify(root, suffix) != ArtifactStatus::Present).collect()
}

pub(crate) fn require_present(root: &Path, text: &str) -> Result<()> {
    require_present_with_ratchet(root, None, text, None)
}

pub(crate) fn require_present_with_ratchet(
    root: &Path,
    before: Option<&str>,
    proposed: &str,
    mut cache: Option<&mut BTreeMap<String, ArtifactStatus>>,
) -> Result<()> {
    let (suffixes, proposed_counts) = image_artifact_occurrences(proposed);
    if let Some(digest) = suffixes.iter().find(|digest| !is_digest(digest)) {
        bail!("the Card shows artifact:{digest}, which must use exactly 64 lowercase ASCII hex digits");
    }
    if suffixes.is_empty() {
        return Ok(());
    }
    let previous = before.map(|text| image_artifact_occurrences(text).1).unwrap_or_default();
    for digest in suffixes {
        if proposed_counts[&digest] <= previous.get(&digest).copied().unwrap_or(0) {
            continue;
        }
        let status = if let Some(cache) = cache.as_deref_mut() {
            *cache.entry(digest.clone()).or_insert_with(|| verify(root, &digest))
        } else {
            verify(root, &digest)
        };
        match status {
            ArtifactStatus::Present => {}
            ArtifactStatus::Missing => bail!(
                "the Card shows artifact:{digest}, which this archive does not hold; upload a local image, run `zt artifact add`, call `store_artifact`, or take it from Scholar Archive first"
            ),
            ArtifactStatus::Corrupt => bail!(
                "the Card shows artifact:{digest}, which is corrupt on disk in this archive; re-upload or replace the image first"
            ),
        }
    }
    Ok(())
}

pub(crate) fn has_title_artifact_image(title: &str) -> bool {
    image_artifact_suffixes(title).next().is_some()
}

pub(crate) fn refuse_new_title_artifact_images(
    before_title: Option<&str>,
    proposed_title: &str,
) -> Result<()> {
    if before_title != Some(proposed_title) && has_title_artifact_image(proposed_title) {
        bail!("a Card title cannot contain an Artifact image; put the image in the Card body");
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    // Complete 1 × 1 RGBA PNGs with different pixel values.
    pub(crate) const PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\
        \x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\
        \x10\x49\x44\x41\x54\x78\x01\x01\x05\x00\xfa\xff\x00\x00\x00\x00\xff\x01\
        \x04\x01\x00\x79\x7e\x5e\x31\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\
        \x82";
    pub(crate) const SECOND_PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\
        \x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\
        \x10\x49\x44\x41\x54\x78\x01\x01\x05\x00\xfa\xff\x00\xff\x00\x00\xff\x05\
        \x00\x01\xff\xfa\x5c\x88\xd1\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\
        \x82";

    const GIF: &[u8] = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\
        \x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b";
    const WEBP: &[u8] = b"RIFF\x16\x00\x00\x00WEBPVP8L\x09\x00\x00\x00\
        \x2f\x00\x00\x00\x00\x88\x88\xfe\x07\x00";
    const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#;

    fn jpeg() -> Vec<u8> {
        // One grayscale block with DC difference zero and an immediate end-of-block.
        let mut bytes = b"\xff\xd8\xff\xdb\x00\x43\x00".to_vec();
        bytes.extend([1; 64]);
        bytes.extend(b"\xff\xc0\x00\x0b\x08\x00\x01\x00\x01\x01\x01\x11\x00");
        for class in [0x00, 0x10] {
            bytes.extend([0xff, 0xc4, 0x00, 0x14, class, 1]);
            bytes.extend([0; 16]);
        }
        bytes.extend(b"\xff\xda\x00\x08\x01\x01\x00\x00\x3f\x00\x3f\xff\xd9");
        bytes
    }

    fn bmp() -> Vec<u8> {
        let mut bytes = vec![0; 58];
        bytes[..2].copy_from_slice(b"BM");
        bytes[2..6].copy_from_slice(&58_u32.to_le_bytes());
        bytes[10] = 54;
        bytes[14] = 40;
        bytes[18] = 1;
        bytes[22] = 1;
        bytes[26] = 1;
        bytes[28] = 24;
        bytes[34] = 4;
        bytes
    }

    #[test]
    fn recognizes_complete_images_and_dimensions() {
        for (bytes, extension, media_type) in [
            (PNG, "png", "image/png"),
            (jpeg().as_slice(), "jpg", "image/jpeg"),
            (GIF, "gif", "image/gif"),
            (WEBP, "webp", "image/webp"),
            (bmp().as_slice(), "bmp", "image/bmp"),
            (SVG, "svg", "image/svg+xml"),
        ] {
            assert_eq!(
                validate_image(bytes, MAX_UPLOAD_BYTES),
                Ok(ImageInfo { extension, media_type, width: Some(1), height: Some(1) })
            );
            assert_eq!(sniff(bytes), Some((extension, media_type)));
        }
        let mut top_down = bmp();
        top_down[22..26].copy_from_slice(&(-1_i32).to_le_bytes());
        assert_eq!(validate_image(&top_down, MAX_UPLOAD_BYTES).unwrap().height, Some(1));
    }

    #[test]
    fn validates_lossy_and_extended_webp_dimension_headers() {
        let mut lossy = b"RIFF\x16\x00\x00\x00WEBPVP8 \x0a\x00\x00\x00\
            \x00\x00\x00\x9d\x01\x2a\x02\x80\x03\x40".to_vec();
        let info = validate_image(&lossy, MAX_UPLOAD_BYTES).unwrap();
        assert_eq!((info.width, info.height), (Some(2), Some(3)));
        lossy[23] = 0;
        assert_invalid(&lossy);

        let mut extended = b"RIFF\x28\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\
            \x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
        extended.extend_from_slice(&WEBP[12..]);
        let info = validate_image(&extended, MAX_UPLOAD_BYTES).unwrap();
        assert_eq!((info.width, info.height), (Some(1), Some(1)));
        extended[25] = 0x40;
        assert_invalid(&extended);
    }

    fn assert_invalid(bytes: &[u8]) {
        assert!(
            matches!(validate_image(bytes, MAX_UPLOAD_BYTES), Err(ValidationError::Invalid(_))),
            "expected an invalid image: {:?}", bytes.get(..bytes.len().min(100))
        );
    }

    #[test]
    fn rejects_oversized_unsupported_and_truncated_uploads() {
        let huge = vec![0; MAX_UPLOAD_BYTES + 1];
        assert_eq!(
            validate_image(&huge, MAX_UPLOAD_BYTES),
            Err(ValidationError::TooLarge { bytes: huge.len(), max: MAX_UPLOAD_BYTES })
        );
        assert!(matches!(
            validate_image(PNG, PNG.len() - 1),
            Err(ValidationError::TooLarge { .. })
        ));
        for bytes in [b"".as_slice(), b"%PDF-1.4", b"\xff\xfe<\0s\0v\0g\0"] {
            assert!(matches!(validate_image(bytes, MAX_UPLOAD_BYTES), Err(ValidationError::Unsupported(_))));
        }
        let jpeg = jpeg();
        for bytes in [&PNG[..8], &PNG[..PNG.len() - 1], &jpeg[..4], &jpeg[..jpeg.len() - 3],
                      &GIF[..13], &GIF[..GIF.len() - 1], &WEBP[..WEBP.len() - 2], &bmp()[..54]] {
            assert_invalid(bytes);
        }
        let mut wrong_chunk = PNG.to_vec();
        wrong_chunk[12..16].copy_from_slice(b"IDAT");
        assert_invalid(&wrong_chunk);
        let mut trailing = PNG.to_vec();
        trailing.push(1);
        assert_invalid(&trailing);
        let mut wrong_riff = WEBP.to_vec();
        wrong_riff[4] = 2;
        assert_invalid(&wrong_riff);
        let mut wrong_offset = bmp();
        wrong_offset[10] = 53;
        assert_invalid(&wrong_offset);
        assert_invalid(b"<svg>\xff</svg>");
    }

    #[test]
    fn raster_containers_require_image_data_and_termination() {
        assert_invalid(&PNG[..PNG.len() - 12]);
        let mut empty_idat = PNG[..33].to_vec();
        empty_idat.extend_from_slice(b"\0\0\0\0IDAT\x35\xaf\x06\x1e");
        empty_idat.extend_from_slice(&PNG[PNG.len() - 12..]);
        assert_invalid(&empty_idat);

        let mut jpeg = jpeg();
        assert_invalid(&jpeg[..jpeg.len() - 2]);
        jpeg.extend([0xff, 0xff]);
        assert!(validate_image(&jpeg, MAX_UPLOAD_BYTES).is_ok());
        jpeg.push(0);
        assert_invalid(&jpeg);

        let mut extension_only_gif = GIF[..19].to_vec();
        extension_only_gif.extend_from_slice(b"\x21\xfe\x01x\x00\x3b");
        assert_invalid(&extension_only_gif);

        let mut extended_webp = b"RIFF\x16\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\
            \x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
        assert_invalid(&extended_webp);
        extended_webp[4] += 10;
        extended_webp.extend_from_slice(b"EXIF\x01\x00\x00\x00x\x00");
        assert_invalid(&extended_webp);

        let mut bmp = bmp();
        bmp.pop();
        bmp[2] = bmp.len() as u8;
        assert_invalid(&bmp);
        let mut bmp = self::bmp();
        bmp[2] = 53;
        assert_invalid(&bmp);
        bmp[2] = 54;
        assert_invalid(&bmp);
        bmp[2] = 57;
        assert_invalid(&bmp);
        bmp[2] = 59;
        assert_invalid(&bmp);
    }

    #[test]
    fn svg_validates_explicit_dimensions_and_view_box() {
        for width in ["abc", "-5", "0", "NaN", "999999px", "0%", "1e999em", "5vw", "1.px", "1.e2px"] {
            let svg = format!(r#"<svg width="{width}" viewBox="0 0 1 1"/>"#);
            assert_invalid(svg.as_bytes());
        }
        assert_invalid(br#"<svg height="abc"/>"#);
        for view_box in ["garbage", "0 0 -1 1", "0 0 1 0", "0 0 1", "NaN 0 1 1", "0,,0,1,1"] {
            let svg = format!(r#"<svg width="1" height="1" viewBox="{view_box}"/>"#);
            assert_invalid(svg.as_bytes());
        }
        for width in ["100%", "1.25em", "2ex"] {
            let svg = format!(r#"<svg width="{width}" height="1px"/>"#);
            let info = validate_image(svg.as_bytes(), MAX_UPLOAD_BYTES).unwrap();
            assert_eq!((info.width, info.height), (None, Some(1)));
        }
        let svg = br#"<svg viewBox="-1, -2 3, 4"/>"#;
        let info = validate_image(svg, MAX_UPLOAD_BYTES).unwrap();
        assert_eq!((info.width, info.height), (Some(3), Some(4)));
    }

    #[test]
    fn storage_errors_preserve_validation_error_types() {
        let root = tempfile::tempdir().unwrap();
        for (bytes, max, expected) in [
            (PNG, PNG.len() - 1, ValidationError::TooLarge { bytes: PNG.len(), max: PNG.len() - 1 }),
            (b"not an image".as_slice(), MAX_UPLOAD_BYTES, unsupported()),
            (&PNG[..8], MAX_UPLOAD_BYTES, invalid("invalid PNG chunk framing")),
        ] {
            let Err(error) = store_validated(root.path(), bytes, &local_source(), max) else {
                panic!("stored a rejected upload");
            };
            assert_eq!(error.downcast_ref::<ValidationError>(), Some(&expected));
        }
        assert!(!root.path().join("zt.artifacts.lock").exists());
    }

    #[test]
    fn rejects_zero_excessive_and_over_budget_dimensions() {
        for (width, height) in [(0_u32, 1_u32), (MAX_DIMENSION + 1, 1), (8192, 4096)] {
            let mut png = PNG.to_vec();
            png[16..20].copy_from_slice(&width.to_be_bytes());
            png[20..24].copy_from_slice(&height.to_be_bytes());
            assert_invalid(&png);
            let mut gif = GIF.to_vec();
            gif[6..8].copy_from_slice(&(width as u16).to_le_bytes());
            gif[8..10].copy_from_slice(&(height as u16).to_le_bytes());
            assert_invalid(&gif);
            let svg = format!(r#"<svg width="{width}" height="{height}"/>"#);
            assert_invalid(svg.as_bytes());
        }
        let mut bmp = bmp();
        bmp[22..26].copy_from_slice(&i32::MIN.to_le_bytes());
        assert_invalid(&bmp);
    }

    #[test]
    fn accepts_scientific_svg_constructs_and_css_fragments() {
        let matplotlib = r##"<?xml version="1.0" encoding="utf-8" standalone="no"?>
            <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
                width="460.8pt" height="345.6pt" viewBox="0 0 460.8 345.6">
              <metadata><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                  xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:cc="http://creativecommons.org/ns#">
                <cc:Work><dc:title>A &amp; B</dc:title></cc:Work>
              </rdf:RDF></metadata>
              <defs><style type="text/css">* {stroke-linejoin: round; stroke-linecap: butt}</style>
                <clipPath id="clip1"><rect width="10" height="10"/></clipPath>
                <path id="glyph1" d="M 0 0 L 2 2"/>
              </defs>
              <g clip-path="url(#clip1)"><use xlink:href="&#35;glyph1"/></g>
            </svg>"##;
        let graphviz = r#"<!-- Generated by graphviz -->
            <svg width="62pt" height="44pt" viewBox="0.00 0.00 62.00 44.00"
                 xmlns="http://www.w3.org/2000/svg">
                <g id="graph0" class="graph"><title>G</title>
                  <polygon fill="white" stroke="transparent" points="-4,4 -4,-40 58,-40 58,4"/>
                </g>
            </svg>"#;
        let inkscape = r##"<svg:svg xmlns:svg="http://www.w3.org/2000/svg"
              xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
              xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd"
              width="20mm" height="10mm">
              <sodipodi:namedview id="namedview1"/>
              <svg:g inkscape:label="Layer 1">
                <svg:style><![CDATA[path { fill: url( '\23 grad1' ) }]]></svg:style>
                <svg:path style="fill:url(#grad1)" marker-end="url(#arrow)"/>
              </svg:g>
            </svg:svg>"##;
        let tikz = "\u{feff}<!-- dvisvgm -->\n\
            <svg xmlns='http://www.w3.org/2000/svg' width='20.25pt' viewBox='-72 -72 20.25 10'>\
            <defs><path id='g0' d='M0 0'/></defs><use href='#g0'/></svg>";
        for (svg, width, height) in [
            (matplotlib, 615, 461), (graphviz, 83, 59), (inkscape, 76, 38), (tikz, 27, 10),
        ] {
            let info = validate_image(svg.as_bytes(), MAX_UPLOAD_BYTES).unwrap();
            assert_eq!((info.extension, info.width, info.height), ("svg", Some(width), Some(height)));
        }
        assert_eq!(validate_image(b"<svg/>", MAX_UPLOAD_BYTES).unwrap().width, None);
    }

    #[test]
    fn refuses_nonsvg_xml_active_elements_external_resources_and_malformed_xml() {
        for svg in [
            r#"<html><body><svg/></body></html>"#,
            r#"<!DOCTYPE svg SYSTEM "https://example.org/svg.dtd"><svg/>"#,
            r#"<!DOCTYPE svg [<!ENTITY x "text">]><svg>&x;</svg>"#,
            r#"<!--comment--><?xml-stylesheet href="remote.css"?><svg/>"#,
            r#"<svg:svg xmlns:svg="https://example.org/not-svg"/>"#,
            r#"<svg><s:ScRiPt xmlns:s="http://www.w3.org/2000/svg"/></svg>"#,
            r#"<svg onload="alert(1)"/>"#,
            r#"<svg><g fake:OnClick="alert(1)"/></svg>"#,
            r#"<svg><foreignObject/></svg>"#,
            r#"<svg><animate/></svg>"#,
            r#"<svg><animateMotion/></svg>"#,
            r#"<svg><set/></svg>"#,
            r#"<svg><use href="java&#x73;cript:alert(1)"/></svg>"#,
            r#"<svg><use href="https://example.org/a.svg#x"/></svg>"#,
            r#"<svg><use xlink:href="&#xA0;#glyph"/></svg>"#,
            r#"<svg><image src="data:image/png;base64,AAAA"/></svg>"#,
            r#"<svg><g action="//example.org/"/></svg>"#,
            r##"<svg xml:base="https://example.org/"><use href="#x"/></svg>"##,
            r#"<svg><style>g { fill: url(https://example.org/x) }</style></svg>"#,
            r#"<svg><path fill="u\72l(https://example.org/x)"/></svg>"#,
            r#"<svg><path fill="url(&#x68;ttps://example.org/x)"/></svg>"#,
            r#"<svg style="f: url(\68 ttps://example.org/)"/>"#,
            r#"<svg style="f: url(\\server)"/>"#,
            r##"<svg style="f: url(\22#glyph\22)"/>"##,
            r##"<svg style="f: url(/**/#glyph)"/>"##,
            r#"<svg style="f: expression(alert(1))"/>"#,
            r#"<svg style="behavior : url(#local)"/>"#,
            r#"<svg style="-moz-binding: none"/>"#,
            r#"<svg style="x: vbs\63 ript:thing"/>"#,
            r#"<svg><style>@im<!-- gap -->port "external.css";</style></svg>"#,
            r#"<svg><style>@im/**/port "external.css";</style></svg>"#,
            r#"<svg><style>p { background: image-set("remote.png" 1x) }</style></svg>"#,
            r#"<svg><g></svg>"#,
            r#"<svg><g></G></svg>"#,
            r#"<svg/><svg/>"#,
            r#"<svg a="1" a="2"/>"#,
            r#"<svg a="1"b="2"/>"#,
            r#"<svg a="unterminated/>"#,
            r#"<svg>&unknown;</svg>"#,
            r#"<svg>&#0;</svg>"#,
            r#"<svg><!-- missing end</svg>"#,
            r#"<svg><![CDATA[ missing end</svg>"#,
            r#"<?xml version="1.0"encoding="UTF-8"?><svg/>"#,
            r#"<?xml version="1.0" encoding="UTF-8"standalone="yes"?><svg/>"#,
        ] {
            assert_invalid(svg.as_bytes());
        }
        let deeply_nested = format!("<svg>{}{}</svg>", "<g>".repeat(128), "</g>".repeat(128));
        assert_invalid(deeply_nested.as_bytes());
        let many_nodes = format!("<svg>{}</svg>", "<g/>".repeat(50_000));
        assert_invalid(many_nodes.as_bytes());
    }

    #[test]
    fn verifies_and_repairs_blobs_and_rejects_extension_conflicts() {
        use ArtifactStatus::*;
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let digest = sha256_hex(PNG);
        assert_eq!(inspect_stored(root, &digest), (Missing, None, None));
        assert_eq!(verify(root, "../secret"), Missing);
        let stored = store_validated(root, PNG, &local_source(), MAX_UPLOAD_BYTES).unwrap();
        assert_eq!((stored.sha256.as_str(), stored.extension, stored.media_type), (digest.as_str(), "png", "image/png"));
        assert_eq!((stored.bytes, stored.width, stored.height, stored.deduplicated), (PNG.len(), Some(1), Some(1), false));
        let (status, info, len) = inspect_stored(root, &digest);
        assert_eq!((status, info.unwrap().extension, len), (Present, "png", Some(PNG.len() as u64)));
        let image = path(root, &digest).unwrap();
        assert!(image.ends_with(format!("{digest}.png")));
        for damaged in [SECOND_PNG, &PNG[..8]] {
            fs::write(&image, damaged).unwrap();
            assert_eq!(verify(root, &digest), Corrupt);
            assert_eq!(read(root, &digest), None);
            assert!(!store_validated(root, PNG, &local_source(), MAX_UPLOAD_BYTES).unwrap().deduplicated);
        }
        let sibling = folder(root).join(format!("{digest}.jpg"));
        fs::write(&sibling, jpeg()).unwrap();
        assert_eq!(verify(root, &digest), Corrupt);
        assert_eq!(read(root, &digest), None);
        assert!(store_validated(root, PNG, &local_source(), MAX_UPLOAD_BYTES).unwrap().deduplicated);
        assert!(!sibling.exists());
        assert_eq!(read(root, &digest).unwrap(), (PNG.to_vec(), "image/png"));

        let wrong_extension = folder(root).join(format!("{}.jpg", sha256_hex(SECOND_PNG)));
        fs::write(&wrong_extension, SECOND_PNG).unwrap();
        assert_eq!(verify(root, &sha256_hex(SECOND_PNG)), Corrupt);

        let jpeg = jpeg();
        let jpeg_digest = store(root, &jpeg, &local_source()).unwrap();
        let png_sibling = folder(root).join(format!("{jpeg_digest}.png"));
        fs::write(&png_sibling, &PNG[..8]).unwrap();
        assert_eq!(verify(root, &jpeg_digest), Corrupt);
        assert_eq!(read(root, &jpeg_digest), None);
        store(root, &jpeg, &local_source()).unwrap();
        assert_eq!(read(root, &jpeg_digest), Some((jpeg, "image/jpeg")));

        let header_only = &PNG[..8];
        fs::write(folder(root).join(format!("{}.png", sha256_hex(header_only))), header_only).unwrap();
        assert_eq!(verify(root, &sha256_hex(header_only)), Corrupt);
    }

    #[test]
    fn sidecar_merge_preserves_provenance_and_duplicate_uploads_refresh_mtime() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let local = local_source();
        let scholar = json!({ "scholar_archive": "scholar", "file_id": 7, "path": "first.png", "caption": "One" });
        let newer = json!({ "file_id": 8, "path": "second.png", "caption": "Two" });
        assert!(is_scholar_source(&scholar));
        assert!(!is_scholar_source(&json!({ "file_id": 7, "path": "" })));
        assert!(!is_scholar_source(&json!({ "file_id": "7", "path": "first.png" })));
        let digest = store(root, PNG, &local).unwrap();
        let blob = path(root, &digest).unwrap();
        let sidecar = folder(root).join(format!("{digest}.json"));
        let valid_record = |source: &Value| json!({
            "sha256": digest, "bytes": PNG.len(), "file": format!("{digest}.png"), "source": source
        });
        let read_record = || serde_json::from_slice::<Value>(&fs::read(&sidecar).unwrap()).unwrap();
        assert_eq!(read_record(), valid_record(&local));

        for (existing, expected) in [(&local, &local), (&scholar, &scholar)] {
            let record = serde_json::to_vec(&valid_record(existing)).unwrap();
            fs::write(&sidecar, &record).unwrap();
            let old = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
            fs::OpenOptions::new().write(true).open(&blob).unwrap().set_modified(old).unwrap();
            fs::OpenOptions::new().write(true).open(&sidecar).unwrap().set_modified(old).unwrap();
            let sidecar_mtime = fs::metadata(&sidecar).unwrap().modified().unwrap();
            assert!(store_validated(root, PNG, &local, MAX_UPLOAD_BYTES).unwrap().deduplicated);
            assert_eq!(source(root, &digest).as_ref(), Some(expected));
            assert_eq!(fs::read(&sidecar).unwrap(), record);
            assert_eq!(fs::metadata(&sidecar).unwrap().modified().unwrap(), sidecar_mtime);
            assert!(fs::metadata(&blob).unwrap().modified().unwrap() > old);
            if existing == &local {
                store(root, PNG, &scholar).unwrap();
                assert_eq!(read_record(), valid_record(&scholar));
            }
        }

        store(root, PNG, &newer).unwrap();
        assert_eq!(read_record(), valid_record(&newer));
        for incoming in [&local, &scholar] {
            let damaged = json!({ "sha256": "broken", "file": "wrong.png", "bytes": 0, "source": newer });
            fs::write(&sidecar, serde_json::to_vec(&damaged).unwrap()).unwrap();
            store(root, PNG, incoming).unwrap();
            assert_eq!(read_record(), valid_record(&newer));
        }
        fs::write(&sidecar, "{broken").unwrap();
        store(root, PNG, &local).unwrap();
        assert_eq!(read_record(), valid_record(&local));
        fs::write(&sidecar, r#"{"source":{"kind":"local"},"bytes":0}"#).unwrap();
        store(root, PNG, &local).unwrap();
        assert_eq!(read_record(), valid_record(&local));
    }

    #[test]
    fn validates_sidecar_fields_and_repairs_invalid_records_on_duplicate_store() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let digest = store(root, PNG, &local_source())?;
        let filename = format!("{digest}.png");
        let path = folder(root).join(format!("{digest}.json"));
        let valid = fs::read(&path)?;
        let length = PNG.len() as u64;
        assert!(validate_sidecar(&valid, &digest, None, None).is_some());
        assert!(validate_sidecar(&valid, &digest, Some("other.png"), Some(length)).is_none());
        assert!(validate_sidecar(&valid, &digest, Some(&filename), Some(length + 1)).is_none());
        let missing_source = serde_json::to_vec(&json!({
            "sha256": digest, "file": filename, "bytes": length,
        }))?;
        let bad_source = serde_json::to_vec(&json!({
            "sha256": digest, "file": filename, "bytes": length, "source": { "kind": "other" },
        }))?;
        for raw in [b"{".as_slice(), b"17", &missing_source, &bad_source] {
            assert!(validate_sidecar(raw, &digest, Some(&filename), Some(length)).is_none());
            fs::write(&path, raw)?;
            assert!(store_validated(root, PNG, &local_source(), MAX_UPLOAD_BYTES)?.deduplicated);
            assert_eq!(fs::read(&path)?, valid);
        }
        Ok(())
    }

    #[test]
    fn chart_adjacent_images_keep_source_order_and_reachability() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let first = sha256_hex(PNG);
        let second = store(root, SECOND_PNG, &local_source())?;
        let adjacent = format!("<div>Chart!</div>\n![Figure](artifact:{first})");
        assert!(markdown_images::occurrences(&adjacent).is_empty());
        assert_eq!(references(&adjacent), [first.clone()]);
        assert!(require_present(root, &adjacent).unwrap_err().to_string().contains(&first));
        store(root, PNG, &local_source())?;
        require_present(root, &adjacent)?;

        let text = format!("{adjacent}\n\n![Second](artifact:{second}) ![Again](artifact:{first})");
        let (ordered, counts) = image_artifact_occurrences(&text);
        assert_eq!(ordered, [first.clone(), second.clone()]);
        assert_eq!(counts, BTreeMap::from([(first.clone(), 2), (second.clone(), 1)]));

        let text = format!("<div>\n\n![Raw](artifact:{second})\n\n</div>\n![Fenced](artifact:{first})");
        assert_eq!(references(&text), [second, first]);
        Ok(())
    }

    #[test]
    fn footnote_artifact_is_discovered_and_required() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let digest = sha256_hex(PNG);
        let body = format!("Result[^1]\n\n[^1]: ![plot](artifact:{digest})");
        assert_eq!(references(&body), [digest.clone()]);
        let error = require_present(root, &body).unwrap_err().to_string();
        assert!(error.contains(&format!("artifact:{digest}, which this archive does not hold")));
        store(root, PNG, &local_source())?;
        require_present(root, &body)
    }

    #[test]
    fn math_interval_captions_are_discovered_and_required() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let digest = sha256_hex(PNG);
        for body in [
            format!("![Domain $[0,1)$](artifact:{digest})"),
            format!(r"![Domain \([0,1)\)](artifact:{digest})"),
        ] {
            assert_eq!(references(&body), [digest.clone()], "{body}");
            let error = require_present(root, &body).unwrap_err().to_string();
            assert!(error.contains(&format!("artifact:{digest}, which this archive does not hold")));
        }
        store(root, PNG, &local_source())?;
        for body in [
            format!("![Domain $[0,1)$](artifact:{digest})"),
            format!(r"![Domain \([0,1)\)](artifact:{digest})"),
        ] {
            require_present(root, &body)?;
        }
        Ok(())
    }

    #[test]
    fn chart_parses_count_distinct_positions_of_the_same_missing_artifact() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let digest = "a".repeat(64);
        let before = format!("<div>Chart</div>\n![Fenced](artifact:{digest})");
        let proposed = format!("<div>\n\n![Raw](artifact:{digest})\n\n</div>\n![Fenced](artifact:{digest})");
        let raw = markdown_images::occurrences(&proposed);
        let fenced = markdown_images::occurrences(&crate::gui::fence_html_charts(&proposed));
        assert_eq!(raw.len(), 1);
        assert_eq!(raw[0].caption, "Raw");
        assert_eq!(fenced.len(), 1);
        assert_eq!(fenced[0].caption, "Fenced");
        let (ordered, counts) = image_artifact_occurrences(&proposed);
        assert_eq!(ordered, [digest.clone()]);
        assert_eq!(counts, BTreeMap::from([(digest, 2)]));
        require_present_with_ratchet(root, Some(&before), &before, None)?;
        let error = require_present_with_ratchet(root, Some(&before), &proposed, None).unwrap_err();
        assert!(error.to_string().contains("which this archive does not hold"));
        Ok(())
    }

    #[test]
    fn archive_validation_refuses_entity_encoded_artifact_destinations() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let conn = rusqlite::Connection::open(crate::db_path(root))?;
        let image = "![x](artif&#97;ct:short)";
        let text = format!("# Card\n\n{image}");
        let error = crate::archive::require_artifacts_tx(&conn, None, &text, None).unwrap_err();
        assert!(error.to_string().contains("artifact:short, which must use exactly 64 lowercase ASCII hex digits"));
        let title = "![x][figure]";
        let text = format!("# {title}\n\n[figure]: artif&#97;ct:short");
        assert!(crate::archive::refuse_new_card_title_artifacts(None, title, &text).is_err());
        Ok(())
    }

    #[test]
    fn legacy_missing_image_can_be_kept_or_removed_but_not_repeated() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let digest = "a".repeat(64);
        let before = format!("<div>Chart</div>\n![Figure](artifact:{digest})");
        require_present_with_ratchet(root, Some(&before), &before, None)?;
        require_present_with_ratchet(root, Some(&before), "", None)?;
        let repeated = format!("{before}\n\n![Second](artifact:{digest})");
        let error = require_present_with_ratchet(root, Some(&before), &repeated, None).unwrap_err();
        assert!(error.to_string().contains("which this archive does not hold"));
        require_present_with_ratchet(root, Some(&repeated), &before, None)?;
        Ok(())
    }

    #[test]
    fn reference_ratchet_allows_legacy_damage_and_checks_new_digests() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let held = store(root, PNG, &local_source()).unwrap();
        let broken = store(root, SECOND_PNG, &local_source()).unwrap();
        let absent = "a".repeat(64);
        let new_absent = "b".repeat(64);
        fs::write(path(root, &broken).unwrap(), &PNG[..8]).unwrap();
        let image = |digest: &str| format!("![Figure](artifact:{digest})");
        let before = format!("{} {}", image(&broken), image(&absent));
        let proposed = format!("{before} {} {}", image(&held), image(&held));
        let mut cache = BTreeMap::new();
        require_present_with_ratchet(root, Some(&before), &proposed, Some(&mut cache)).unwrap();
        assert_eq!(cache.get(&held), Some(&ArtifactStatus::Present));
        assert_eq!(references(&proposed), [broken.clone(), absent.clone(), held.clone()]);
        assert_eq!(missing(root, &proposed), [broken.clone(), absent.clone()]);
        require_present_with_ratchet(root, Some(&before), &image(&held), None).unwrap();
        require_present_with_ratchet(root, Some(&before), "", None).unwrap();
        require_present_with_ratchet(root, Some(&before), &image(&new_absent), None).unwrap_err();
        assert_eq!(
            require_present(root, &image(&absent)).unwrap_err().to_string(),
            "the Card shows artifact:".to_owned() + &absent
                + ", which this archive does not hold; upload a local image, run `zt artifact add`, call `store_artifact`, or take it from Scholar Archive first"
        );
        assert_eq!(
            require_present(root, &image(&broken)).unwrap_err().to_string(),
            format!("the Card shows artifact:{broken}, which is corrupt on disk in this archive; re-upload or replace the image first")
        );
        for malformed in ["short".to_owned(), "A".repeat(64), "a".repeat(65)] {
            let text = image(&malformed);
            let err = require_present_with_ratchet(root, Some(&text), &text, None).unwrap_err();
            assert!(err.to_string().contains("exactly 64 lowercase ASCII hex digits"));
        }
    }

    #[test]
    fn scans_only_authored_images_and_ratchets_legacy_titles() {
        let digest = "a".repeat(64);
        let markdown = figure_markdown("[[glyph]] & \\", &digest).unwrap();
        assert_eq!(markdown, format!("![&#91;&#91;glyph&#93;&#93; &amp; \\\\](artifact:{digest})"));
        assert!(encode_caption(&"字".repeat(1025)).is_err());
        let marker = crate::card::REVERSE_MARKER;
        let text = format!(
            "Prose artifact:short and [ordinary](artifact:short) and `![code](artifact:short)`.\n\n\
             This paragraph mentions {marker} inline.\n\n# {markdown}\n\n  {marker} \n\n\
             ![generated](artifact:short)"
        );
        assert_eq!(references(&text), [digest]);
        assert!(!has_title_artifact_image("Heading with [a link](artifact:short)"));
        assert!(has_title_artifact_image("![malformed](artifact:short)"));
        assert!(refuse_new_title_artifact_images(None, &markdown).is_err());
        assert!(refuse_new_title_artifact_images(Some("Old title"), &markdown).is_err());
        assert!(refuse_new_title_artifact_images(Some(&markdown), &format!("New {markdown}")).is_err());
        refuse_new_title_artifact_images(Some(&markdown), &markdown).unwrap();
        refuse_new_title_artifact_images(Some(&markdown), "Clean title").unwrap();
    }

    #[test]
    fn artifact_lock_supports_concurrent_readers_and_excludes_writers() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("archive");
        let first = lock_shared(&directory).unwrap();
        let second = lock_shared(&directory).unwrap();
        let probe = open_lock_file(&directory).unwrap();
        assert!(probe.try_lock().is_err());
        drop((first, second));

        let writer = lock_exclusive(&directory).unwrap();
        assert!(probe.try_lock_shared().is_err());
        assert!(probe.try_lock().is_err());
        drop(writer);
        probe.try_lock().unwrap();
    }
}
