//! The pure parts of `zt-digest math`: a Card body with one
//! section replaced (`Set-Section`), the dependency map (`Get-Map`), the Folgezettel order key
//! (`Get-OrderKey`), and PowerShell's array slice `$lines[a..b]`.

use crate::ps::{self, CiMap, field, s};
use anyhow::{Result, bail};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

static IS_LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(\*\*([^*]+)\*\*|#{1,6}\s*(\S+))").unwrap());
static BOLD_LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*\*\*([^*]+)\*\*").unwrap());
static HEAD_LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*#{1,6}\s*(.+)$").unwrap());
static SOURCE_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*来源[：:]").unwrap());
static BLANKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n{3,}").unwrap());
static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\d+$").unwrap());
static MAP_DROP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[<>&"]"#).unwrap());

pub const RESULTS: &[&str] = &["theorem", "proposition", "lemma", "corollary"];

/// `$FormZh`: the Chinese word of a form ('' for an unknown form).
pub fn form_zh(form: &str) -> &'static str {
    match form.to_lowercase().as_str() {
        "theory" => "理论",
        "definition" => "定义",
        "axiom" => "公理",
        "theorem" => "定理",
        "proposition" => "命题",
        "lemma" => "引理",
        "corollary" => "推论",
        _ => "",
    }
}

/// `$lines[($a)..($b)]`: the range runs down when b < a; a negative index counts from the end;
/// an index out of range gives nothing.
pub fn ps_slice(lines: &[String], a: i64, b: i64) -> Vec<String> {
    let n = lines.len() as i64;
    let step = if b >= a { 1 } else { -1 };
    let mut out = Vec::new();
    let mut i = a;
    loop {
        let at = if i < 0 { n + i } else { i };
        if (0..n).contains(&at) {
            out.push(lines[at as usize].clone());
        }
        if i == b {
            break;
        }
        i += step;
    }
    out
}

/// `Get-Section` on lines already read: lines `from` to `to` (1-based), at most `max` of them, joined by `\n`.
pub fn section_of(lines: &[String], from: i64, to: i64, max: i64) -> String {
    let mut to = to.min(lines.len() as i64);
    let from = from.max(1);
    if to - from + 1 > max {
        to = from + max - 1;
    }
    ps_slice(lines, from - 1, to - 1).join("\n")
}

/// `Set-Section`: a Card body with one section (a bold label or heading such as **结构**) replaced,
/// removed (empty `text`), or added before 来源.
/// The current text of one labelled section of a Card body, found exactly as
/// `Set-Section` finds it: the label line through the line before the next label or
/// source line. The ledger's `theory` check re-reads the membership and dependency
/// summary a Theory Card holds (R241).
pub fn section_text(body: &str, name: &str) -> String {
    let lines: Vec<&str> = body.split('\n').collect();
    let label_of = |l: &str| -> String {
        let cut = |t: &str| t.trim().trim_end_matches(['：', ':']).to_string();
        if let Some(m) = BOLD_LABEL.captures(l) {
            cut(&m[1])
        } else if let Some(m) = HEAD_LABEL.captures(l) {
            cut(&m[1])
        } else {
            String::new()
        }
    };
    let Some(start) = lines
        .iter()
        .position(|l| IS_LABEL.is_match(l) && ps::eq(&label_of(l), name))
    else {
        return String::new();
    };
    let mut end = lines.len();
    for (j, l) in lines.iter().enumerate().skip(start + 1) {
        if IS_LABEL.is_match(l) || SOURCE_LINE.is_match(l) {
            end = j;
            break;
        }
    }
    lines[start..end].join("\n").trim().to_string()
}

/// `Set-Section`: the body with one labelled section replaced or inserted before its source
/// line. `name` of the new section is `text`'s own first label.
pub fn set_section(body: &str, name: &str, text: &str) -> String {
    let mut lines: Vec<String> = body.split('\n').map(str::to_string).collect();
    let is_label = |l: &str| IS_LABEL.is_match(l);
    let label_of = |l: &str| -> String {
        let cut = |t: &str| t.trim().trim_end_matches(['：', ':']).to_string();
        if let Some(m) = BOLD_LABEL.captures(l) {
            cut(&m[1])
        } else if let Some(m) = HEAD_LABEL.captures(l) {
            cut(&m[1])
        } else {
            String::new()
        }
    };
    let start = lines.iter().position(|l| is_label(l) && ps::eq(&label_of(l), name));
    if let Some(start) = start {
        let mut end = lines.len();
        for (j, l) in lines.iter().enumerate().skip(start + 1) {
            if is_label(l) || SOURCE_LINE.is_match(l) {
                end = j;
                break;
            }
        }
        lines.drain(start..end);
        if !text.is_empty() {
            lines.insert(start, format!("{}\n", text.trim_end()));
        }
    } else if !text.is_empty() {
        let at = lines.iter().position(|l| SOURCE_LINE.is_match(l)).unwrap_or(lines.len());
        lines.insert(at, format!("{}\n", text.trim_end()));
    }
    BLANKS.replace_all(&lines.join("\n"), "\n\n").trim().to_string()
}

/// `Get-OrderKey`: Folgezettel order as a sortable key: numbers by value, side letters by length
/// then alphabet.
pub fn order_key(address: &str) -> String {
    address
        .split(['/', '|'])
        .map(|part| {
            if DIGITS.is_match(part) {
                format!("N{:08}", part.parse::<i64>().unwrap_or(0))
            } else {
                format!("L{:03}{part}", ps::len16(part))
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// `Get-Map`: the dependency map, svg only: one band per depth, each unit a box that opens its Card.
pub fn dependency_map(order: &[&Value]) -> Result<String> {
    if order.is_empty() {
        return Ok(String::new());
    }
    let mut depth: CiMap<i64> = CiMap::new();
    for u in order {
        let mut d = 0;
        for c in ps::pipe(&u["cites"]) {
            if c.is_null() {
                bail!("Exception calling \"ContainsKey\" with \"1\" argument(s): \"Value cannot be null. (Parameter 'key')\"");
            }
            if let Some(x) = depth.get(&s(c)) {
                d = d.max(x + 1);
            }
        }
        depth.insert(&field(u, "address"), d);
    }
    // Svg only (the chart kit's rule): one band per depth, top to bottom, the units of a band in rows of four
    // boxes; every cite kept as a hidden zk-edge for the hover trace and for the kit's redraw
    // (zt-model-illustrate scripts/chapter-map.mjs), not drawn, so a chapter of a hundred units stays readable.
    const PER: i64 = 4;
    const W: i64 = 720;
    const GUT: i64 = 30;
    const GAP: i64 = 8;
    const BW: i64 = 166;
    const BH: i64 = 58;
    const LINE: usize = 24;
    let mut canon: CiMap<String> = CiMap::new();
    for u in order {
        canon.insert(&field(u, "address"), field(u, "address"));
    }
    let mut depths: Vec<i64> = order.iter().map(|u| *depth.get(&field(u, "address")).unwrap_or(&0)).collect();
    depths.sort();
    depths.dedup();
    let mut body = String::new();
    let mut y: i64 = 2;
    for (bi, d) in depths.iter().enumerate() {
        let band: Vec<&&Value> = order.iter().filter(|u| depth.get(&field(u, "address")) == Some(d)).collect();
        body.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" style=\"fill:var(--zt-ink-soft);font-weight:600;font-size:11px\">{}</text>",
            GUT / 2 - 3,
            y + 14,
            bi + 1
        ));
        for (i, u) in band.iter().enumerate() {
            let (col, row) = (i as i64 % PER, i as i64 / PER);
            let (x, by) = (GUT + col * (BW + GAP), y + row * (BH + GAP));
            let weight = field(u, "weight");
            let form = field(u, "form");
            let series = match form.to_lowercase().as_str() {
                "definition" => 2,
                "theorem" => 1,
                "proposition" => 3,
                "lemma" => 4,
                "corollary" => 5,
                "axiom" => 6,
                _ => 0,
            };
            let tag_fill = if series > 0 { format!("var(--zt-series-{series})") } else { "var(--zt-ink-soft)".into() };
            let focus = ps::eq(&weight, "focus");
            let rect = format!(
                "fill:var(--zt-paper);stroke:{};stroke-width:{};stroke-opacity:{}",
                if focus { "var(--zt-ink-soft)" } else { "var(--zt-ink-faint)" },
                if focus { "1.4" } else { "1" },
                if ps::eq(&weight, "support") || focus { ".8" } else { ".45" }
            );
            // the title in two lines of about twelve CJK characters, cut with … beyond
            let title = MAP_DROP.replace_all(&field(u, "title"), "").into_owned();
            let (mut lines, mut cur, mut cw) = (Vec::<String>::new(), String::new(), 0usize);
            for ch in title.chars() {
                let w = if ch.is_ascii() { 1 } else { 2 };
                if cw + w > LINE {
                    lines.push(std::mem::take(&mut cur));
                    cw = 0;
                }
                cur.push(ch);
                cw += w;
            }
            if !cur.is_empty() {
                lines.push(cur);
            }
            if lines.len() > 2 {
                lines.truncate(2);
                let last = lines[1].chars().collect::<Vec<_>>();
                lines[1] = format!("{}…", last[..last.len().saturating_sub(1)].iter().collect::<String>());
            }
            let addr = field(u, "address");
            body.push_str(&format!(
                "<g class=\"zk-node\" data-k=\"{addr}\" data-zt=\"{addr}\" data-form=\"{}\" data-weight=\"{weight}\" data-depth=\"{d}\"{}><rect x=\"{x}\" y=\"{by}\" width=\"{BW}\" height=\"{BH}\" rx=\"5\" style=\"{rect}\"/><text x=\"{}\" y=\"{}\" style=\"fill:{tag_fill};font-weight:600;font-size:11px\">{}</text>",
                form_zh(&form),
                if focus || ps::eq(&weight, "support") { "" } else { " opacity=\".78\"" },
                x + 7,
                by + 16,
                form_zh(&form)
            ));
            for (k, l) in lines.iter().enumerate() {
                body.push_str(&format!(
                    "<text x=\"{}\" y=\"{}\" style=\"fill:var(--zt-ink);font-size:12px{}\">{l}</text>",
                    x + 7,
                    by + 33 + k as i64 * 16,
                    if focus { ";font-weight:600" } else { "" }
                ));
            }
            body.push_str("</g>");
        }
        let rows = (band.len() as i64 + PER - 1) / PER;
        y += rows * (BH + GAP);
        if bi + 1 < depths.len() {
            y += 2;
            body.push_str(&format!(
                "<line x1=\"0\" y1=\"{0}\" x2=\"{W}\" y2=\"{0}\" style=\"stroke:var(--zt-ink-soft);stroke-opacity:.25;stroke-dasharray:3 3\"/>",
                y - GAP / 2 - 1
            ));
        }
    }
    for u in order {
        for c in ps::pipe(&u["cites"]) {
            let Some(from) = canon.get(&s(c)) else { continue };
            body.push_str(&format!(
                "<path class=\"zk-edge\" data-from=\"{from}\" data-to=\"{}\" d=\"M0 0\" style=\"display:none\"/>",
                field(u, "address")
            ));
        }
    }
    let h = y - GAP + 3;
    Ok(format!(
        "```chart\n<svg data-zk-map=\"1\" class=\"zk-graph zk-trace\" viewBox=\"0 0 {W} {h}\" width=\"{}\" height=\"{}\" style=\"max-width:100%;height:auto;font-family:var(--zt-sans)\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"本章依赖图\">{body}</svg>\n<p class=\"zk-cap\">依赖图：从上到下分层，每一层的单元只用到它上面各层的单元；点一个单元打开它。</p>\n```",
        W * 6 / 5,
        h * 6 / 5
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn slices_as_powershell() {
        let l: Vec<String> = ["a", "b", "c"].iter().map(|x| x.to_string()).collect();
        assert_eq!(ps_slice(&l, 0, -1), ["a", "c"]);
        assert_eq!(ps_slice(&l, 4, 2), ["c"]);
        assert_eq!(ps_slice(&l, 1, 2), ["b", "c"]);
        assert_eq!(section_of(&l, 2, 9, 80), "b\nc");
        assert_eq!(section_of(&l, 1, 9, 2), "a\nb");
        assert_eq!(section_of(&[], 1, 5, 6), "");
    }

    #[test]
    fn a_section_is_replaced_removed_or_added_before_the_source() {
        let body = "**问题**：待写。\n\n**结构**：\n- a\n\n来源：[[K]] 第 1 章";
        assert_eq!(set_section(body, "问题", "**问题**：为何？"), "**问题**：为何？\n\n**结构**：\n- a\n\n来源：[[K]] 第 1 章");
        assert_eq!(set_section(body, "结构", ""), "**问题**：待写。\n\n来源：[[K]] 第 1 章");
        assert_eq!(set_section(body, "图", "**图**：\n\nx"), "**问题**：待写。\n\n**结构**：\n- a\n\n**图**：\n\nx\n\n来源：[[K]] 第 1 章");
        assert_eq!(set_section("# 结构：\nold\n## 后续\nz", "结构", "**结构**（依赖顺序）：\n- b"), "**结构**（依赖顺序）：\n- b\n\n## 后续\nz");
    }

    #[test]
    fn order_keys_sort_side_successors_last_first() {
        assert_eq!(order_key("K/2|a"), "L001K/N00000002/L001a");
        assert_eq!(order_key("3/10|ab"), "N00000003/N00000010/L002ab");
    }

    #[test]
    fn the_map_puts_each_unit_below_what_it_cites() {
        let order = [
            json!({ "address": "K/1|a", "form": "definition", "title": "连续<x>", "cites": [], "weight": "focus" }),
            json!({ "address": "K/1|b", "form": "theorem", "title": "介值定理：连续函数取遍中间值", "cites": ["k/1|A"] }),
        ];
        let refs: Vec<&Value> = order.iter().collect();
        let map = dependency_map(&refs).unwrap();
        assert!(map.starts_with("```chart\n<svg data-zk-map=\"1\" class=\"zk-graph zk-trace\" viewBox=\"0 0 720 131\""));
        // two bands: K/1|a on top, K/1|b below it; the cite is a hidden edge with the canonical address
        assert!(map.contains("<g class=\"zk-node\" data-k=\"K/1|a\" data-zt=\"K/1|a\" data-form=\"定义\" data-weight=\"focus\" data-depth=\"0\"><rect x=\"30\" y=\"2\""));
        assert!(map.contains("data-k=\"K/1|b\" data-zt=\"K/1|b\" data-form=\"定理\" data-weight=\"\" data-depth=\"1\" opacity=\".78\"><rect x=\"30\" y=\"70\""));
        assert!(map.contains(">连续x</text>"));
        assert!(map.contains(">介值定理：连续函数取遍中</text>") && map.contains(">间值</text>"));
        assert!(map.contains("<path class=\"zk-edge\" data-from=\"K/1|a\" data-to=\"K/1|b\""));
        assert!(!map.contains("<figure") && map.contains("<p class=\"zk-cap\">"));
        assert_eq!(dependency_map(&[]).unwrap(), "");
    }
}

