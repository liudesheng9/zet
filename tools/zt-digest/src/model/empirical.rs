//! The empirical path of the model compiler (docs/empirical-models-proposal.md §8): the plan
//! schema of an empirical model, the role skeletons whose numbers come from the source's tables
//! (`tables.json`), the setting file every job of the model opens with, the Model Card's
//! script-written sections, and the evidence check: the role faults of the build report, the EM
//! card rules, and number fidelity (every number of an estimate, parameter, test or table part
//! stands in the source or in its tables).
//!
//! The formal path's machine is kept: the plan has the same parts (`id`, `line`, `of`, `facet`,
//! `title`, `spec`, `src`, `rests`), the compiler files them the same way, the writer fills them
//! in the model's own conversation. What differs is the role of each part, read from its facet
//! prefix (`zt_check::empirical::role_of`), and the fields a role needs.

use super::text::{derives, line_of, ref_of};
use super::{source_review, tables};
use crate::ps::{list, pipe, s, truthy};
use anyhow::Result;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use zt_check::empirical::{DESIGNS, EmpiricalRole, allowed_derivation, role_of, symbols, table_names};

/// What a specification variant may change against its base (proposal §5.1).
pub(crate) const CHANGE_KINDS: [&str; 9] = [
    "controls",
    "fixed-effects",
    "sample",
    "estimator",
    "outcome",
    "interaction",
    "functional-form",
    "standard-errors",
    "instrument",
];

/// A plan of level `empirical`.
pub(crate) fn is_empirical(plan: &Value) -> bool {
    s(&plan["level"]).eq_ignore_ascii_case("empirical")
}

/// The role of a plan part, read from its facet.
pub(crate) fn role(part: &Value) -> Option<EmpiricalRole> {
    role_of(&s(&part["facet"]))
}

/// The design ids a plan names: a string (`did + iv`) or a list.
pub(crate) fn designs(plan: &Value) -> Vec<String> {
    let text = match &plan["design"] {
        Value::Array(items) => items.iter().map(s).collect::<Vec<_>>().join(" "),
        other => s(other),
    };
    text.to_lowercase()
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn id_of(parts: &[Value], id: &str) -> Option<Value> {
    parts.iter().find(|p| s(&p["id"]).eq_ignore_ascii_case(id)).cloned()
}

/// One Markdown table cell: a bare `|` is escaped so it does not split the row, and a Link keeps
/// its address whole (`[[key/5|a]]`): zt reads the Link before the row's cells, as `head_sections`'
/// estimate table already relies on. furceri2026divide 7|a (2026-11-14): `5\|a` was refused as a Link target.
pub(crate) fn table_cell(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("[[") {
        let Some(close) = rest[open..].find("]]") else { break };
        out.push_str(&rest[..open].replace('|', "\\|"));
        out.push_str(&rest[open..open + close + 2]);
        rest = &rest[open + close + 2..];
    }
    out.push_str(&rest.replace('|', "\\|"));
    out
}

/// The symbols the plan's `variables` define (their first column).
fn defined(plan: &Value) -> BTreeSet<String> {
    let mut rows = String::from("| 变量 |\n| --- |\n");
    for row in list(&plan["variables"]) {
        let first = pipe(row).first().map(|v| s(v)).unwrap_or_default();
        rows.push_str(&format!("| {} |\n", table_cell(&first)));
    }
    table_names(&rows)
}

/// The empirical plan faults (proposal §8.3). `tables` is the model's `tables.json`, when the
/// brief wrote one; a cell is then checked against it.
pub(crate) fn plan_faults(plan: &Value, tables: Option<&Value>) -> Vec<String> {
    let mut faults = super::formal::plan_control_char_faults(plan);
    let named = designs(plan);
    if named.is_empty() {
        faults.push(format!("design is missing: one of {}", DESIGNS.join(", ")));
    }
    for d in &named {
        if !DESIGNS.contains(&d.as_str()) {
            faults.push(format!("design '{d}' is not a design type: {}", DESIGNS.join(", ")));
        }
    }
    if s(&plan["estimand"]).trim().is_empty() {
        faults.push("estimand is missing: what the model estimates, in words (the effect of what on what, for whom)".into());
    }
    if list(&plan["variables"]).is_empty() {
        faults.push("variables is missing: one row [symbol, meaning, measure, source, first part id] per variable and symbol of every specification".into());
    }
    let parts: Vec<Value> = list(&plan["parts"]).into_iter().cloned().collect();
    let role_of_id = |id: &str| id_of(&parts, id).and_then(|p| role(&p));
    for p in &parts {
        let id = s(&p["id"]);
        if truthy(&p["take"]) {
            faults.push(format!(
                "{id}: an empirical model takes no part of another model while it is built (model-compiler v2, D2); name the theory part it tests in a hypothesis part's tests, and the import pass brings it in"
            ));
            continue;
        }
        if ref_of(p) != "new" && !truthy(&p["facet"]) {
            continue;
        }
        let Some(r) = role(p) else {
            faults.push(format!(
                "{id}: facet '{}' names no empirical role (数据, 变量表, 样本, 测量, 描述, 假说, 设计, 背景, 假设 k, 规格, 第 k 章, 估计, 表 n, 图 n, 检验, 换算, 参数, 反事实, 推导：估计式, 局限, 外部有效性)",
                s(&p["facet"])
            ));
            continue;
        };
        let line = line_of(p);
        if r == EmpiricalRole::Spec {
            if truthy(&p["no_equation"]) {
                faults.push(format!("{id}: every empirical specification requires a formal equation (its TeX). Remove no_equation."));
            } else if p["equation"].as_str().is_none_or(|equation| equation.trim().is_empty()) {
                faults.push(format!("{id}: every empirical specification requires a formal equation (its TeX)"));
            }
        }
        match r {
            EmpiricalRole::Spec if line == "main" => {
                for term in ["outcome", "regressor", "se"] {
                    if s(&p["terms"][term]).trim().is_empty() && !p["terms"][term].is_array() {
                        faults.push(format!("{id}: terms.{term} is missing (outcome, regressor, fe, controls, sample, estimator, se)"));
                    }
                }
            }
            EmpiricalRole::Spec => {
                let base = s(&p["base"]);
                if role_of_id(&base) != Some(EmpiricalRole::Spec) {
                    faults.push(format!("{id}: a specification variant needs base (the id of the specification it changes)"));
                }
                let kind = s(&p["change"]["kind"]);
                if !CHANGE_KINDS.contains(&kind.as_str()) {
                    faults.push(format!("{id}: change.kind '{kind}' is not one of {}", CHANGE_KINDS.join(", ")));
                }
                if s(&p["change"]["text"]).trim().is_empty() {
                    faults.push(format!("{id}: change.text is missing (the one change, in one or two lines)"));
                }
            }
            EmpiricalRole::Estimate | EmpiricalRole::Parameter => {
                if role_of_id(&s(&p["specification"])) != Some(EmpiricalRole::Spec) {
                    faults.push(format!("{id}: an estimate needs specification (the id of the specification that produced it)"));
                }
                let has_cell = p["cell"].is_object();
                if !has_cell && !truthy(&p["figure"]) && !truthy(&p["text"]) {
                    faults.push(format!(
                        "{id}: an estimate needs cell {{table,row,col}}, or figure (the figure it is read from), or text: true for a number the source states only in prose"
                    ));
                }
                if has_cell && let Some(tables) = tables {
                    let c = &p["cell"];
                    match evidence_cell(tables, c) {
                        Err(error) => faults.push(format!(
                            "{id}: cell {} / {} / {} is not in tables.json as a unique match ({error})",
                            s(&c["table"]),
                            s(&c["row"]),
                            s(&c["col"])
                        )),
                        Ok(found) if found["unresolved"] == true => faults.push(format!(
                            "{id}: cell {} / {} / {} at {} holds '{}' (unresolved cell); verify the value and uncertainty in the source table",
                            s(&c["table"]),
                            s(&c["row"]),
                            s(&c["col"]),
                            cell_source(&found, "source"), s(&found["text"])
                        )),
                        Ok(_) => {}
                    }
                }
                if line != "side" {
                    faults.push(format!("{id}: an estimate stands on a Side branch of its chapter (line side, of the chapter)"));
                }
            }
            EmpiricalRole::Test => {
                if !matches!(role_of_id(&s(&p["assumption"])), Some(EmpiricalRole::Assumption | EmpiricalRole::Parameter)) {
                    faults.push(format!("{id}: a test needs assumption (the id of the identifying assumption it tests)"));
                }
            }
            EmpiricalRole::Table => {
                if let Some(tables) = tables
                    && let Err(error) = tables::locate(tables, &table_locator(p))
                {
                    faults.push(format!("{id}: {error}"));
                }
                if let Some(columns) = p["columns"].as_object() {
                    for (col, spec) in columns {
                        if role_of_id(&s(spec)) != Some(EmpiricalRole::Spec) {
                            faults.push(format!("{id}: column {col} maps to '{}', which is no specification of the plan", s(spec)));
                        }
                    }
                }
            }
            EmpiricalRole::Derivation if !allowed_derivation(&s(&p["facet"])) => {
                faults.push(format!(
                    "{id}: an empirical model derives only an estimating equation or an estimator (推导：估计式, 推导：估计量); a magnitude is a 换算 part, a reported number an 估计 part"
                ));
            }
            _ => {}
        }
        if derives(p) && r != EmpiricalRole::Derivation {
            faults.push(format!("{id}: a part with derive: true needs a 推导：估计式 or 推导：估计量 facet"));
        }
    }
    let main: Vec<&Value> = parts.iter().filter(|p| line_of(p) == "main" && !truthy(&p["take"])).collect();
    if main.first().and_then(|p| role(p)) != Some(EmpiricalRole::Data) && !main.first().is_some_and(|p| truthy(&p["existing"]) && !truthy(&p["facet"])) {
        faults.push("the first main-line part is the data (facet 数据)".into());
    }
    if !main.iter().any(|p| role(p) == Some(EmpiricalRole::Design)) {
        faults.push("the main line needs a design part (facet 设计)".into());
    }
    if !main.iter().any(|p| role(p) == Some(EmpiricalRole::Spec)) {
        faults.push("the main line needs the baseline specification (facet 规格：…)".into());
    }
    if !parts.iter().any(|p| matches!(role(p), Some(EmpiricalRole::Estimate | EmpiricalRole::Parameter))) {
        faults.push("the plan reports no estimate (facet 估计：…, or 参数：… for a structural parameter)".into());
    }
    for chapter in parts.iter().filter(|p| role(p) == Some(EmpiricalRole::Chapter)) {
        let id = s(&chapter["id"]);
        let holds = parts.iter().any(|p| {
            s(&p["of"]).eq_ignore_ascii_case(&id)
                && matches!(
                    role(p),
                    Some(EmpiricalRole::Estimate | EmpiricalRole::Test | EmpiricalRole::Table | EmpiricalRole::Figure | EmpiricalRole::Parameter | EmpiricalRole::Counterfactual)
                )
        });
        if !holds {
            faults.push(format!("{id}: a chapter holds at least one estimate or test (leave out a chapter the source does not have)"));
        }
    }
    if parts.iter().any(|p| role(p) == Some(EmpiricalRole::Spec)) && !parts.iter().any(|p| role(p) == Some(EmpiricalRole::Variables)) {
        faults.push("the plan has no 变量表 part (the first Side successor of the data part)".into());
    }
    // Every symbol of every equation has a variables row.
    let names = defined(plan);
    let mut missing: Vec<String> = Vec::new();
    for p in &parts {
        for symbol in symbols(&s(&p["equation"])) {
            if !names.contains(&symbol) && !missing.contains(&symbol) {
                missing.push(symbol);
            }
        }
    }
    if !missing.is_empty() {
        faults.push(format!("variables has no row for: {} (every symbol of every equation)", missing.join(", ")));
    }
    faults
}

/// The rests-on Links the compiler adds for a role (proposal §5.2): an estimate rests on its
/// specification, a variant on its base, a test on its assumption and its specification.
pub(crate) fn role_rests(part: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut add = |field: &str, why: &str| {
        let id = s(&part[field]);
        if !id.is_empty() {
            out.push((id, why.to_string()));
        }
    };
    match role(part) {
        Some(EmpiricalRole::Estimate | EmpiricalRole::Parameter) => add("specification", "这个估计由该规格得出"),
        Some(EmpiricalRole::Spec) => add("base", "本规格是它的变体"),
        Some(EmpiricalRole::Test) => {
            add("assumption", "检验这条识别假设");
            add("specification", "检验所用的规格");
        }
        _ => {}
    }
    out
}

/// What a cell's parenthesized number is, in the card's words.
fn paren_label(cell: &Value) -> &'static str {
    match s(&cell["uncertainty_kind"]).as_str() {
        "t" => "t 统计量",
        "z" => "z 统计量",
        "ci" => "置信区间",
        "se" => "标准误",
        "p" => "p 值",
        _ => "不确定性",
    }
}

fn table_locator(reference: &Value) -> String {
    let label = s(&reference["table"]);
    let file = s(&reference["file"]);
    if label.is_empty() || file.is_empty() {
        label
    } else if let Some(line) = reference["table_line"].as_u64() {
        format!("{file}:{line}#{label}")
    } else {
        format!("{file}#{label}")
    }
}

fn evidence_cell(tables: &Value, reference: &Value) -> Result<Value, String> {
    tables::resolve_cell(tables, &table_locator(reference), &s(&reference["row"]), &s(&reference["col"]))
}

fn cell_source(cell: &Value, field: &str) -> String {
    let source = &cell[field];
    if !source.is_object() {
        return format!("{}:{}", s(&cell["file"]), cell["line"]);
    }
    let path = list(&source["header_path"]).into_iter().map(s).collect::<Vec<_>>().join(" / ");
    format!("{}:{} [row_index={}, col_index={}] {path}", s(&source["file"]),
        source["table_line"], source["row_index"], source["col_index"])
}

/// The number lines of an estimate: the script writes them from the cell, so the writer never
/// types a number a cell holds. Every line is one list item (R3 forbids a semicolon).
pub(crate) fn estimate_lines(part: &Value, tables: Option<&Value>, spec: &str) -> String {
    let regressor = s(&part["regressor"]);
    let of = if regressor.is_empty() { String::new() } else { format!(" 中 {regressor}") };
    let c = &part["cell"];
    let found = tables.filter(|_| c.is_object()).map(|t| evidence_cell(t, c));
    match found {
        Some(Ok(cell)) if cell["unresolved"] != true && truthy(&cell["value"]) => {
            let mut lines = vec![format!(
                "- 估计量：[[{spec}]]{of}，{} {}（{} 行）。",
                s(&cell["table"]),
                s(&cell["col"]),
                s(&cell["row"])
            )];
            lines.push(format!("- 值：{}。", s(&cell["value"])));
            if cell["uncertainty_kind"] == "absent" {
                lines.push("- 不确定性：原书未写明。".into());
            } else if cell["uncertainty_kind"] == "unknown" {
                lines.push(format!("- 不确定性：{}（原书未写明类型）。", s(&cell["se"])));
            } else {
                lines.push(format!("- {}：{}。", paren_label(&cell), s(&cell["se"])));
            }
            let stars = cell["stars"].as_u64().unwrap_or(0);
            let mark = s(&cell["mark"]);
            if stars == 0 && !mark.is_empty() {
                // A dagger is a mark of its own (ebrill2001modern Table 16.2: † is 10 %).
                if truthy(&cell["significance"]) {
                    lines.push(format!("- 显著性：{}（表中标 {mark}）。", s(&cell["significance"])));
                } else {
                    lines.push(format!("- 显著性：表中标 {mark}，表注未说明显著性水平。"));
                }
            } else if truthy(&cell["significance"]) {
                lines.push(format!("- 显著性：{}（表中标 {stars} 颗星）。", s(&cell["significance"])));
            } else if stars > 0 {
                lines.push(format!("- 显著性：表中标 {stars} 颗星，表注未说明显著性水平。"));
            } else {
                lines.push("- 显著性：表中没有标星。".into());
            }
            if truthy(&cell["n"]) {
                lines.push(format!("- 样本量：N = {}。", s(&cell["n"])));
            }
            lines.join("\n")
        }
        Some(Ok(cell)) => format!(
            "- 估计量：[[{spec}]]{of}，{} {}（{} 行）。\n- 值：待写（原单元格「{}」未能解析，请核对原表 `{}`）。\n- 不确定性：待写（标准误、t 值、置信区间或显著性，原书未写明时写 原书未写明）。",
            s(&cell["table"]),
            s(&cell["col"]),
            s(&cell["row"]),
            s(&cell["text"]), cell_source(&cell, "source")
        ),
        Some(Err(error)) => format!(
            "- 估计量：[[{spec}]]{of}，{}。\n- 值：待写（请核对原表：{error}）。\n- 不确定性：待写。",
            table_locator(c)
        ),
        None if truthy(&part["figure"]) => format!(
            "- 估计量：[[{spec}]]{of}，{}。\n- 值：待写（从图和原文抄录）。\n- 不确定性：待写（置信区间或标准误，原书未写明时写 原书未写明）。",
            s(&part["figure"])
        ),
        None => format!(
            "- 估计量：[[{spec}]]{of}，原书正文。\n- 值：待写（从原文抄录）。\n- 不确定性：待写（标准误、t 值、置信区间或显著性，原书未写明时写 原书未写明）。"
        ),
    }
}

fn terms_lines(terms: &Value) -> String {
    let join = |v: &Value| match v {
        Value::Array(items) => items.iter().map(s).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("、"),
        other => s(other),
    };
    let rows = [
        ("因变量", "outcome"),
        ("关注的回归元", "regressor"),
        ("固定效应", "fe"),
        ("控制变量", "controls"),
        ("样本与权重", "sample"),
        ("估计方法", "estimator"),
        ("标准误", "se"),
    ];
    rows.iter()
        .enumerate()
        .map(|(k, (label, field))| {
            let value = join(&terms[*field]);
            format!("{}. {label}：{}。", k + 1, if value.trim().is_empty() { "无".to_string() } else { value })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The provenance marker for an estimating equation the accepted plan supplies.
pub(crate) fn supplied_spec_marker(plan: &Value, part_id: &str) -> Option<&'static str> {
    let entry = plan["source_review"].as_array()?.iter().find(|entry| entry["part"] == part_id)?;
    if entry["outcome"] != "supplied" {
        return None;
    }
    let note = entry["note"].as_str().unwrap_or_default();
    let omitted = ["略去", "省略"].into_iter().any(|word| {
        note.match_indices(word).any(|(at, _)| {
            let prefix = note[..at].trim_end();
            !["未", "没有", "不", "无"].into_iter().any(|negation| prefix.ends_with(negation))
        })
    });
    Some(if omitted { source_review::MARKERS[1] } else { source_review::MARKERS[0] })
}

/// Return a reason when a receipt still reports a defect outside the reviewer's edit scope.
pub(crate) fn unresolved_receipt_note(notes: &str) -> Option<&'static str> {
    static CONTRAST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"[，,]\s*(?:但是?|不过|然而)").expect("receipt contrast boundary")
    });
    static DEFECT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i:OCR|open)|数字|表格|脚本|结构|分面").expect("receipt defect terms")
    });
    static MISSING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"缺卡|缺原文|缺少(?:卡片|原文)|(?:卡片|原文)缺失").expect("missing receipt evidence")
    });
    static UNRESOLVED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"未(?:能)?(?:修复|修正)|未能修?改|无法(?:修正|修改|修复)|(?:需要?|待)脚本处理|仍不一致|仍不符|仍有.*错误|(?:不符|不一致).*未")
            .expect("unresolved receipt terms")
    });
    static MISMATCH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"不一致|不符|错误|错位|有误|问题|缺失|冲突").expect("receipt mismatch terms")
    });
    const RESOLVED: [&str; 7] = ["已修正", "已修改", "已更正", "已修复", "已改为", "已更新", "已解决"];

    // Preserve 仍 as part of the second clause, so it can qualify its own status or subject.
    let notes = notes.replace("，仍", "，但仍").replace(",仍", ",但仍");
    for sentence in notes.split(['。', '；', ';', '\r', '\n', '！', '!', '？', '?']) {
        let mut preceding_defect = false;
        for clause in CONTRAST.split(sentence).map(str::trim) {
            if clause.to_ascii_uppercase().contains("[OPEN:") {
                return Some("notes contain an explicit open defect");
            }
            let missing = MISSING.find_iter(clause).any(|item| {
                let prefix = clause[..item.start()].trim_end();
                !["不", "无", "没有", "未发现"].into_iter().any(|word| prefix.ends_with(word))
            });
            let has_defect = DEFECT.is_match(clause) || missing;
            let resolved = RESOLVED.into_iter().any(|status| clause.contains(status));
            let continued = preceding_defect && matches!(clause, "仍不一致" | "仍不符" | "仍未修正" | "仍未修复");
            // A reviewer can leave verified compiler-owned numbers unchanged.
            let unchanged_mismatch = clause.contains("未改") && MISMATCH.is_match(clause);
            let unresolved = UNRESOLVED.is_match(clause) || unchanged_mismatch;
            if continued || (has_defect && unresolved) || (missing && !resolved) {
                return Some("notes report an unresolved defect outside empirical review scope");
            }
            preceding_defect = has_defect;
        }
    }
    None
}

/// The skeleton of one part of an empirical model: its Links (written by the caller), then the
/// sections of its role, with the script-written content filled and `待写` where the writer
/// writes. A skeleton meets the EM rules, so the write gate accepts it.
pub(crate) fn skeleton(
    part: &Value,
    plan: &Value,
    links: &[String],
    resolve: &dyn Fn(&str) -> Result<String>,
    tables: Option<&Value>,
) -> Result<String> {
    let lead = links.join("\n");
    let parts: Vec<Value> = list(&plan["parts"]).into_iter().cloned().collect();
    let find_role_addr = |want: EmpiricalRole| -> Option<String> {
        parts
            .iter()
            .find(|p| role(p) == Some(want))
            .and_then(|p| resolve(&s(&p["id"])).ok())
            .filter(|a| !a.is_empty())
    };
    let body = match role(part) {
        Some(EmpiricalRole::Data) => {
            let start = if links.is_empty() {
                "- 原始设定：不依赖其他设定。".to_string()
            } else {
                links.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n")
            };
            format!("待写\n\n**起点**\n{start}\n\n**直觉**\n待写\n\n**内容**\n待写")
        }
        Some(EmpiricalRole::Sample | EmpiricalRole::Measure | EmpiricalRole::Descriptive) => {
            let start = if !links.is_empty() {
                links.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n")
            } else if let Some(data_addr) = find_role_addr(EmpiricalRole::Data) {
                format!("- 依赖 [[{data_addr}]]：基于本模型数据。")
            } else {
                "- 待写".to_string()
            };
            format!("待写\n\n**起点**\n{start}\n\n待写")
        }
        Some(EmpiricalRole::Variables) => {
            let mut rows = vec![
                "本表列出本模型各规格用到的每个变量和符号。".to_string(),
                String::new(),
                "| 变量 | 含义 | 度量 | 来源 | 首次出现 |".into(),
                "| --- | --- | --- | --- | --- |".into(),
            ];
            for row in list(&plan["variables"]) {
                let cells = pipe(row).into_iter().map(s).collect::<Vec<_>>();
                let first = cells.get(4).and_then(|id| id_of(&parts, id)).map(|p| s(&p["facet"])).unwrap_or_default();
                let cell = |k: usize| table_cell(&cells.get(k).cloned().unwrap_or_default());
                rows.push(format!("| {} | {} | {} | {} | {} |", cell(0), cell(1), cell(2), cell(3), table_cell(&first)));
            }
            format!("{}\n\n{lead}", rows.join("\n"))
        }
        Some(EmpiricalRole::Design) => {
            let assumptions = list(&plan["parts"])
                .into_iter()
                .filter(|p| role(p) == Some(EmpiricalRole::Assumption) && s(&p["of"]).eq_ignore_ascii_case(&s(&part["id"])))
                .map(|p| Ok(format!("- [[{}]] {}", resolve(&s(&p["id"]))?, s(&p["title"]))))
                .collect::<Result<Vec<_>>>()?;
            let assumptions = if assumptions.is_empty() { "待写".to_string() } else { assumptions.join("\n") };
            format!("{lead}\n\n**直觉**\n待写\n\n**变异来源**\n待写\n\n**比较**\n待写\n\n**识别假设**\n{assumptions}\n\n**威胁**\n待写")
        }
        Some(EmpiricalRole::Spec) => {
            let equation = s(&part["equation"]);
            let equation = if equation.trim().is_empty() {
                "书中没有写出估计式。".to_string()
            } else {
                let mut display = format!("本规格的估计式是\n$$ {} $$", equation.trim());
                if let Some(marker) = supplied_spec_marker(plan, &s(&part["id"])) {
                    display.push('\n');
                    display.push_str(marker);
                }
                display
            };
            let is_baseline = line_of(part) == "main" && !truthy(&part["change"]);
            let opening = if is_baseline { "**直觉**\n待写" } else { "待写" };
            let change = if truthy(&part["change"]) {
                format!("\n\n**相对基准的改动**\n{}", s(&part["change"]["text"]))
            } else {
                String::new()
            };
            format!("{lead}\n\n{opening}\n\n**估计式**\n{equation}\n\n**各项**\n{}{change}", terms_lines(&part["terms"]))
        }
        Some(EmpiricalRole::Estimate | EmpiricalRole::Parameter) => {
            let spec = resolve(&s(&part["specification"]))?;
            let mut supports = Vec::new();
            for h in pipe(&part["supports"]) {
                let items = pipe(h);
                let id = items.first().map(|v| s(v)).unwrap_or_default();
                if id.is_empty() {
                    continue;
                }
                let word = items.get(1).map(|v| s(v)).filter(|w| !w.is_empty()).unwrap_or_else(|| "印证".into());
                supports.push(format!("{word} [[{}]]：待写。", resolve(&id)?));
            }
            let supports = if supports.is_empty() { String::new() } else { format!("\n\n**对应**\n{}", supports.join("\n")) };
            format!(
                "待写\n\n**估计**\n{}\n\n**量级**\n待写\n\n**为什么**\n待写\n\n**依据**\n{lead}{supports}",
                estimate_lines(part, tables, &spec)
            )
        }
        Some(EmpiricalRole::Test) => format!("待写\n\n**检验什么**\n{lead}\n\n**做法**\n待写\n\n**结果**\n待写\n\n**结论**\n待写"),
        Some(EmpiricalRole::Hypothesis) => {
            let mut lines = Vec::new();
            if !lead.is_empty() {
                lines.push(lead);
            }
            for at in pipe(&part["tests"]).into_iter().map(s).filter(|a| !a.is_empty()) {
                lines.push(format!("参照 [[{at}]]：本假说来自它的预测。"));
            }
            lines.push(String::new());
            lines.push("**直觉**\n待写".into());
            lines.join("\n")
        }
        Some(EmpiricalRole::Table) => {
            let mut heads = Vec::new();
            if let Some(columns) = part["columns"].as_object() {
                for (col, spec) in columns {
                    heads.push(format!("- 第 {col} 列：[[{}]]", resolve(&s(spec))?));
                }
            }
            let heads = if heads.is_empty() { String::new() } else { format!("\n\n**各列**\n{}", heads.join("\n")) };
            format!("{lead}\n\n待写{heads}")
        }
        Some(EmpiricalRole::Limits) => {
            let plain_anchor = if let Some(design_addr) = find_role_addr(EmpiricalRole::Design) {
                Some((design_addr.clone(), format!("见设计 [[{design_addr}]]：本局限针对该实证设计。")))
            } else if let Some(data_addr) = find_role_addr(EmpiricalRole::Data) {
                Some((data_addr.clone(), format!("见数据 [[{data_addr}]]：本局限针对本模型数据。")))
            } else {
                None
            };
            let anchor = match (lead.is_empty(), plain_anchor) {
                (true, Some((_, line))) => line,
                (true, None) => String::new(),
                (false, Some((target, line))) if !lead.contains(&format!("[[{target}]]")) => {
                    format!("{lead}\n{line}")
                }
                (false, _) => lead,
            };
            format!("{anchor}\n\n待写")
        }
        _ => format!("{lead}\n\n待写"),
    };
    Ok(body.trim().to_string())
}

/// `setting.md` of an empirical model: what every job of the model reads after the shared
/// instructions: the question, the estimand, the design, the data part, the variables and the
/// source tables the model uses.
pub(crate) fn setting_text(plan: &Value, model: &str, resolve: &dyn Fn(&str) -> Result<String>, tables: Option<&Value>) -> Result<String> {
    let parts: Vec<Value> = list(&plan["parts"]).into_iter().cloned().collect();
    let data = parts.iter().find(|p| role(p) == Some(EmpiricalRole::Data));
    let mut out = format!(
        "# 本模型（实证模型）：[[{model}]]\n\n- 设计：{}\n- 估计对象：{}\n- 模型卡：{}\n",
        designs(plan).join(" + "),
        s(&plan["estimand"]),
        s(&plan["card"])
    );
    if let Some(data) = data {
        out += &format!("- 数据：[[{}]] {}：{}\n", resolve(&s(&data["id"]))?, s(&data["title"]), s(&data["spec"]));
    }
    out += "\n## 变量表（脚本写好，各卡的符号都用这里的写法）\n\n| 变量 | 含义 | 度量 | 来源 |\n| --- | --- | --- | --- |\n";
    for row in list(&plan["variables"]) {
        let cells = pipe(row).into_iter().map(s).collect::<Vec<_>>();
        let cell = |k: usize| table_cell(&cells.get(k).cloned().unwrap_or_default());
        out += &format!("| {} | {} | {} | {} |\n", cell(0), cell(1), cell(2), cell(3));
    }
    // The tables the plan uses, as the script read them.
    let mut used: Vec<String> = Vec::new();
    for p in &parts {
        for label in [table_locator(&p["cell"]), table_locator(p)] {
            if !label.is_empty() && !used.iter().any(|u| u.eq_ignore_ascii_case(&label)) {
                used.push(label);
            }
        }
    }
    if let Some(tables) = tables {
        let mut shown = BTreeSet::new();
        for label in used {
            let t = match tables::locate(tables, &label) {
                Ok(table) => table,
                Err(error) => {
                    out += &format!("\n- [unresolved] {error}\n");
                    continue;
                }
            };
            if !shown.insert((s(&t["file"]), t["line"].as_u64())) {
                continue;
            }
            out += &format!("\n## 原书{}（{} 第 {} 行，脚本读出）\n\n", s(&t["label"]), s(&t["file"]), s(&t["line"]));
            if !s(&t["caption"]).is_empty() {
                out += &format!("{}\n\n", s(&t["caption"]));
            }
            if let Some(first) = t["pre_notes_line"].as_u64() {
                let last = t["pre_notes_end_line"].as_u64().unwrap_or(first);
                out += &format!("表前说明（`{}:{first}-{last}`）\n\n{}\n\n", s(&t["file"]), s(&t["pre_notes"]));
            }
            for title in list(&t["titles"]) {
                out += &format!("{}\n\n", s(title));
            }
            let header = if let Some(paths) = t["header_paths"].as_array() {
                paths.iter().map(|path| list(path).into_iter().map(s).collect::<Vec<_>>().join(" / ")).collect()
            } else {
                pipe(&t["header"]).into_iter().map(s).collect::<Vec<_>>()
            };
            out += &format!("| 行 | {} |\n|{}\n", header.join(" | "), " --- |".repeat(header.len() + 1));
            for row in list(&t["rows"]) {
                let cells = pipe(&row["cells"]).into_iter().map(|c| table_cell(&s(c))).collect::<Vec<_>>();
                out += &format!("| {} | {} |\n", table_cell(&s(&row["label"])), cells.join(" | "));
            }
            if !s(&t["notes"]).is_empty() {
                if let Some(first) = t["notes_line"].as_u64() {
                    let file = s(&t["file"]);
                    let range = match t["notes_end_line"].as_u64() {
                        Some(last) if last > first => format!("{first}-{last}"),
                        _ => first.to_string(),
                    };
                    out += &format!("\n表注来源：`{file}:{range}`\n");
                }
                out += &format!("\n{}\n", s(&t["notes"]));
            }
        }
        for part in parts.iter().filter(|part| part["cell"].is_object()) {
            let reference = &part["cell"];
            match evidence_cell(tables, reference) {
                Ok(cell) => {
                    let status = if cell["unresolved"] == true { " [unresolved]" } else { "" };
                    out += &format!("\n- {}{status}：`{}`，uncertainty_kind=`{}`", s(&part["id"]),
                        cell_source(&cell, "source"), s(&cell["uncertainty_kind"]));
                    if cell["uncertainty_source"].is_object() && cell["uncertainty_source"] != cell["source"] {
                        out += &format!("，不确定性来源 `{}`", cell_source(&cell, "uncertainty_source"));
                    }
                    out += "\n";
                }
                Err(error) => out += &format!("\n- {} [unresolved]：{error}\n", s(&part["id"])),
            }
        }
    }
    Ok(out)
}

/// The Model Card's script-written sections: `**估计对象**`, `**设计**` (its first line names the
/// design ids, which EM5 reads) and `**主要估计**` (the core estimates with their cells).
pub(crate) fn head_sections(plan: &Value, resolve: &dyn Fn(&str) -> Result<String>, tables: Option<&Value>) -> Result<Vec<(String, String)>> {
    let mut out = vec![
        ("估计对象".to_string(), s(&plan["estimand"])),
        ("设计".to_string(), format!("{}：待写", designs(plan).join(" + "))),
    ];
    let parts: Vec<Value> = list(&plan["parts"]).into_iter().cloned().collect();
    let mut core: Vec<&Value> = parts
        .iter()
        .filter(|p| matches!(role(p), Some(EmpiricalRole::Estimate | EmpiricalRole::Parameter)) && s(&p["emphasis"]).eq_ignore_ascii_case("core"))
        .collect();
    if core.is_empty() {
        core = parts.iter().filter(|p| matches!(role(p), Some(EmpiricalRole::Estimate | EmpiricalRole::Parameter))).collect();
    }
    let mut rows = vec!["| 估计 | 值 | 不确定性 | 规格 |".to_string(), "| --- | --- | --- | --- |".to_string()];
    for p in core.into_iter().take(5) {
        let at = resolve(&s(&p["id"]))?;
        let spec = resolve(&s(&p["specification"]))?;
        let c = &p["cell"];
        let found = tables.and_then(|t| evidence_cell(t, c).ok());
        let (value, uncertainty, place) = match &found {
            Some(cell) if cell["unresolved"] != true && truthy(&cell["value"]) => (
                s(&cell["value"]),
                if cell["uncertainty_kind"] == "absent" {
                    "表中没有给出".into()
                } else if cell["uncertainty_kind"] == "unknown" {
                    format!("{}（原书未写明类型）", s(&cell["se"]))
                } else {
                    format!("{} {}", paren_label(cell), s(&cell["se"]))
                },
                format!("{} {}", s(&cell["table"]), s(&cell["col"])),
            ),
            _ => ("见估计卡".into(), "见估计卡".into(), if truthy(&p["figure"]) { s(&p["figure"]) } else { "原书正文".into() }),
        };
        let title = table_cell(&s(&p["title"]));
        rows.push(format!("| [[{at}]] {title} | {value} | {uncertainty} | [[{spec}]] {place} |"));
    }
    out.push(("主要估计".to_string(), rows.join("\n")));
    Ok(out)
}

/// The writer's lines for the script-written part of one card: the numbers it must keep
/// character for character.
pub(crate) fn kept_lines(part: &Value, tables: Option<&Value>, spec: &str) -> Option<String> {
    match role(part) {
        Some(EmpiricalRole::Estimate | EmpiricalRole::Parameter) if part["cell"].is_object() => Some(estimate_lines(part, tables, spec)),
        _ => None,
    }
}

/// A table-owned estimate's numeric lines must agree with its selected cell, even when
/// the same number occurs elsewhere in the book.
pub(crate) fn table_evidence_issue(part: &Value, tables: &Value, estimate: &str) -> Option<String> {
    let reference = &part["cell"];
    let cell = match evidence_cell(tables, reference) {
        Ok(cell) if cell["unresolved"] != true => cell,
        Ok(cell) => return Some(format!("原表单元格未能解析，请核对 `{}`。", cell_source(&cell, "source"))),
        Err(error) => return Some(format!("原表单元格未能定位：{error}")),
    };
    let expected = estimate_lines(part, Some(tables), "");
    let mut required = expected.lines().skip(1).collect::<Vec<_>>();
    let mut unexpected = Vec::new();
    for line in estimate.lines().map(str::trim) {
        let field = line.trim_start_matches(['-', '*', '+']).trim_start()
            .split_once(['：', ':']).map(|(label, _)| label.trim_matches(['*', ' ']));
        if matches!(field, Some("值" | "不确定性" | "标准误" | "t 统计量" | "z 统计量"
            | "置信区间" | "p 值" | "显著性" | "样本量"))
        {
            if let Some(i) = required.iter().position(|&expected| expected == line) {
                required.remove(i);
            } else {
                unexpected.push(line);
            }
        }
    }
    if required.is_empty() && unexpected.is_empty() {
        return None;
    }
    Some(format!("原表单元格 `{}`（uncertainty_kind=`{}`）的数字行须与原表一致。缺少：{}。重复或不符：{}。",
        cell_source(&cell, "source"), s(&cell["uncertainty_kind"]),
        if required.is_empty() { "无".into() } else { required.join(" ") },
        if unexpected.is_empty() { "无".into() } else { unexpected.join(" ") }))
}

/// Number fidelity (proposal §8.2 step 6): the numbers of an estimate, parameter, test or table
/// card that stand neither in its source lines nor in the model's tables. Numbers inside Links,
/// on the source line, after a reference word (表, 图, 式, 第, 列, 章, §, 假设, 规格) and integers up
/// to 12 are not read.
pub(crate) fn unfaithful(facet: &str, body: &str, source: &BTreeSet<String>) -> Vec<String> {
    if !matches!(
        role_of(facet),
        Some(EmpiricalRole::Estimate | EmpiricalRole::Parameter | EmpiricalRole::Test | EmpiricalRole::Table)
    ) {
        return Vec::new();
    }
    static LINK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"\[\[[^\]]*\]\]").unwrap());
    static REFERENCE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(表|图|式|第|列|章|§|假设|规格|Table|Figure|tag\{)\s*[\(（]?\s*[A-Za-z]?\d+(?:[.\-]\d+)*|\(\d+\)|（\d+）|\d+\s*(颗星|列|章|节|行)").unwrap()
    });
    let mut out = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("来源：") || trimmed.starts_with("来源:") {
            continue;
        }
        let plain = LINK.replace_all(line, " ");
        let plain = REFERENCE.replace_all(&plain, " ");
        for number in tables::numbers(&plain) {
            let small = number.parse::<f64>().is_ok_and(|v| v.fract() == 0.0 && v.abs() <= 12.0);
            if small || source.contains(&number) || out.contains(&number) {
                continue;
            }
            out.push(number);
        }
    }
    out
}

/// The evidence check's 修正 notes for one model: number fidelity and the EM card rules of its
/// own parts, one note per card. `cards` are `(address, facet, body)` of the model's own parts.
pub(crate) fn evidence_entries(
    model: &str,
    cards: &[(String, String, String)],
    designs: &[String],
    source: &BTreeSet<String>,
) -> Vec<(String, String)> {
    let keep = "不要增删其余内容，不要移动卡片。改完照常运行 CHECK。";
    let mut out = Vec::new();
    for (address, facet, body) in cards {
        let mut lines = Vec::new();
        let wrong = unfaithful(facet, body, source);
        if !wrong.is_empty() {
            lines.push(format!(
                "数字核对：这张卡的数字 {} 不在它的原文行里，也不在本模型的原书表格里。每个数字都从原文或表格抄录；脚本写好的数字行原样保留。抄错的改对，原文没有的删去。",
                wrong.join("、")
            ));
        }
        let entry = json!({ "address": address, "type": "model", "category": "part", "facet": facet,
            "level": "empirical", "design": designs.join(","), "title": "", "body": body });
        let em = zt_check::core::Check::new(zt_check::core::Limits::default(), false, "")
            .run(&[entry])
            .into_iter()
            .filter(|line| line.contains(" EM"))
            .collect::<Vec<_>>();
        for line in em {
            let text = line.split_once(' ').map(|(_, rest)| rest).unwrap_or(&line);
            lines.push(format!("卡片格式：{text}"));
        }
        if !lines.is_empty() {
            out.push((
                address.clone(),
                format!("## 修正：[[{address}]]\n\n实证检查（模型 [[{model}]]）：\n{}\n{keep}\n", lines.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n")),
            ));
        }
    }
    out
}

/// The build report's empirical role faults as 修正 notes (`close`), one per faulty card.
pub(crate) fn role_entries(model: &str, build: &Value) -> Vec<(String, String)> {
    let keep = "不要增删其余内容，不要移动卡片。改完照常运行 CHECK。";
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in ["estimate_unbound", "spec_unbound", "test_unbound", "variable_uncovered"] {
        for f in list(&build[name]) {
            out.entry(s(&f["address"])).or_default().push(s(&f["fix"]));
        }
    }
    if s(&build["level"]) == "empirical" {
        for f in list(&build["beyond_level"]) {
            out.entry(s(&f["address"])).or_default().push(s(&f["fix"]));
        }
    }
    out.into_iter()
        .map(|(at, fixes)| {
            (
                at.clone(),
                format!(
                    "## 修正：[[{at}]]\n\n构建检查（实证模型 [[{model}]]）：\n{}\n{keep}\n",
                    fixes.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")
                ),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn scoped_estimates_preserve_unknown_and_absent_uncertainty_in_review_context() {
        let a = "表 1\n| Variable | A |\n| --- | --- |\n| X | 0.42 |";
        let b = "表 1\n| Variable | A |\n| --- | --- |\n| X | 0.84 (0.19) |";
        let tables = json!({"tables": [
            tables::extract(a, "sections/s01.md")[0],
            tables::extract(b, "sections/s02.md")[0],
        ]});
        let mut part = json!({"id":"E", "facet":"估计：X", "title":"X", "specification":"S",
            "cell": {"table":"表 1", "row":"X", "col":"A", "file":"sections/s02.md", "table_line":2}});
        let unknown = estimate_lines(&part, Some(&tables), "K/5|c|s");
        assert!(unknown.contains("- 值：0.84。") && unknown.contains("0.19（原书未写明类型）"), "{unknown}");
        assert!(table_evidence_issue(&part, &tables, &unknown).is_none());
        let wrong = unknown.replace("- 值：0.84。", "- 值：0.42。");
        assert!(table_evidence_issue(&part, &tables, &wrong).unwrap().contains("sections/s02.md:2"));
        for extra in ["- 值：0.42。", "- 值：0.84。", "- 标准误：0.19。", "- 显著性：5% 水平。"] {
            let contradictory = format!("{unknown}\n{extra}");
            let issue = table_evidence_issue(&part, &tables, &contradictory).unwrap();
            assert!(issue.contains("sections/s02.md:2") && issue.contains(extra), "{issue}");
        }
        let missing = unknown.replace("- 值：0.84。\n", "");
        assert!(table_evidence_issue(&part, &tables, &missing).unwrap().contains("缺少：- 值：0.84。"));
        let context = setting_text(&json!({"parts": [part.clone()]}), "K/5|c",
            &|id| Ok(id.into()), Some(&tables)).unwrap();
        assert!(context.contains("sections/s02.md:2") && context.contains("unknown"), "{context}");
        assert!(!context.contains("0.42"), "{context}");

        part["cell"]["file"] = json!("sections/s01.md");
        let absent = estimate_lines(&part, Some(&tables), "K/5|c|s");
        assert!(absent.contains("- 值：0.42。") && absent.contains("不确定性：原书未写明"), "{absent}");
        part["cell"].as_object_mut().unwrap().remove("file");
        let ambiguous = estimate_lines(&part, Some(&tables), "K/5|c|s");
        assert!(ambiguous.contains("ambiguous") && ambiguous.contains("sections/s02.md:2"), "{ambiguous}");
    }
    use super::*;
    use crate::model::compiler;

    fn tables() -> Value {
        let text = "表 2：社交集群与企业特征\n\n<table><tr><td></td><td>(1)</td><td>(2)</td></tr><tr><td>Log(Employment)</td><td>0.014***(0.003)</td><td>0.012***(0.003)</td></tr><tr><td>MNE</td><td></td><td>0.047***(0.017)</td></tr><tr><td>Observations</td><td>4,618</td><td>4,618</td></tr></table>\n\n注：\\* p<0.1，\\*\\* p<0.05，\\*\\*\\* p<0.01。";
        json!({ "tables": tables::extract(text, "sections/s12.md") })
    }

    fn plan() -> Value {
        json!({
            "model": "K/5|c", "level": "empirical", "design": "cross-section", "estimand": "企业规模与社交技能要求的关联",
            "title": "社交技能需求的横截面估计", "card": "问题与主要估计。",
            "variables": [["$Social_{ft}$", "社交集群", "0/1", "职位描述", "S0"], ["$X_{ft}$", "企业特征", "对数就业", "Orbis", "S0"], ["$\\beta$", "系数", "", "", "S0"], ["$\\varepsilon$", "误差", "", "", "S0"], ["$\\Phi$", "标准正态分布函数", "", "", "S1"]],
            "parts": [
                {"id": "D", "line": "main", "facet": "数据", "title": "数据：4,618 个高管搜寻", "spec": "单位与样本", "src": ["sections/s12.md:1-3"]},
                {"id": "V", "line": "side", "of": "D", "facet": "变量表", "title": "变量表", "spec": "变量", "rests": [["D", "变量来自数据"]]},
                {"id": "G", "line": "main", "facet": "设计", "title": "设计：横截面比较", "spec": "比较", "rests": [["D", "用到样本"]]},
                {"id": "A1", "line": "side", "of": "G", "facet": "假设 1", "title": "假设 1：特征先于职位描述", "spec": "时序", "rests": [["G", "设计的假设"]]},
                {"id": "S0", "line": "main", "facet": "规格：基准", "title": "规格：基准 (7)", "spec": "式 (7)", "rests": [["D", "样本"], ["G", "设计"]],
                 "equation": "Social_{ft} = \\beta X_{ft} + \\varepsilon_{ft}", "terms": {"outcome": "社交集群虚拟变量", "regressor": "企业特征", "fe": ["职位", "行业"], "se": "按企业聚类", "estimator": "OLS"}},
                {"id": "S1", "line": "side", "of": "S0", "facet": "规格：Probit", "title": "规格：Probit", "spec": "Probit", "base": "S0", "change": {"kind": "estimator", "text": "Probit 代替 OLS"}, "equation": "\\Pr(Social_{ft}=1\\mid X_{ft}) = \\Phi(\\beta X_{ft})"},
                {"id": "C1", "line": "main", "facet": "第 1 章：主要估计", "title": "第 1 章：大企业更要社交技能", "spec": "主要估计", "rests": [["S0", "估计"]]},
                {"id": "E1", "line": "side", "of": "C1", "facet": "估计：企业规模", "title": "估计：规模大一个标准差，概率高 3.5 个百分点", "spec": "规模系数", "emphasis": "core",
                 "specification": "S0", "regressor": "$\\beta$（对数就业）", "cell": {"table": "表 2", "row": "Log(Employment)", "col": "1"}},
                {"id": "K1", "line": "side", "of": "E1", "facet": "检验：时序", "title": "检验：特征先于描述", "spec": "时序", "assumption": "A1", "specification": "S0"}
            ]
        })
    }

    #[test]
    fn a_well_formed_empirical_plan_has_no_fault() {
        assert_eq!(plan_faults(&plan(), Some(&tables())), Vec::<String>::new());
    }

    #[test]
    fn specification_skeleton_marks_supplied_equations_outside_display_math() {
        let mut plan = plan();
        let parts = plan["parts"].as_array_mut().unwrap();
        parts[5]["facet"] = json!("规格：稳健");
        parts[5]["title"] = json!("规格：稳健性 Probit");
        parts[5]["equation"] = json!(r"\Pr(Social_{ft}=1\mid X_{ft}) = \Phi(\beta X_{ft})");
        let mut supported = parts[5].clone();
        supported["id"] = json!("S2");
        supported["facet"] = json!("规格：对数就业");
        supported["title"] = json!("规格：对数就业");
        supported["equation"] = json!(r"Social_{ft} = \beta \log X_{ft} + \varepsilon_{ft}");
        supported["change"] = json!({"kind": "functional-form", "text": "改用对数就业"});
        parts.push(supported);
        plan["source_review"] = json!([
            {"part": "S0", "outcome": "supplied", "note": "根据表注补写基准估计式。"},
            {"part": "S1", "outcome": "supplied", "note": "书中略去稳健性规格的估计式。"},
            {"part": "S2", "outcome": "supported"}
        ]);

        let resolve = |id: &str| -> Result<String> { Ok(format!("K/5|c|{}", id.to_lowercase())) };
        let tables = tables();
        let mut unmarked = Vec::new();
        for (id, marker) in [
            ("S0", Some("（补：书中未写）")),
            ("S1", Some("（补：书中略去）")),
            ("S2", None),
        ] {
            let part = plan["parts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|part| part["id"] == id)
                .unwrap();
            let body = skeleton(part, &plan, &[], &resolve, Some(&tables)).unwrap();
            assert!(source_review::markers_ok(&body), "{id}: {body}");
            let section = zt_check::empirical::section(&body, "估计式").unwrap();
            let display: Vec<_> = section.split("$$").collect();
            assert_eq!(display.len(), 3, "{id}: {section}");
            assert_eq!(display[1].trim(), part["equation"].as_str().unwrap(), "{id}");

            if let Some(marker) = marker {
                let adjacent = display[0]
                    .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '：' | '。'))
                    .ends_with(marker)
                    || display[2].trim_start().starts_with(marker);
                if !adjacent || !source_review::supplied_marked(&body) {
                    unmarked.push(format!("{id}: expected {marker} next to the equation:\n{section}"));
                }
            } else {
                assert!(!source_review::supplied_marked(&body), "{id}: {body}");
            }
        }
        assert!(unmarked.is_empty(), "{}", unmarked.join("\n"));
    }

    #[test]
    fn empirical_plan_requires_an_equation_for_baseline_and_variant() {
        let mut plan = plan();
        let tables = tables();
        let faults = plan_faults(&plan, Some(&tables));
        assert!(faults.is_empty(), "{faults:?}");

        plan["parts"][4]["equation"] = json!("");
        plan["parts"][4]["no_equation"] = json!(true);
        plan["parts"][5]["equation"] = json!("");
        let faults = plan_faults(&plan, Some(&tables));
        let missing: Vec<_> = ["S0:", "S1:"]
            .into_iter()
            .filter(|id| {
                !faults.iter().any(|fault| fault.starts_with(*id) && fault.contains("equation"))
            })
            .collect();
        assert!(missing.is_empty(), "expected equation faults for {missing:?}, got {faults:?}");
    }

    #[test]
    fn review_audit_refuses_zero_open_for_an_unresolved_empirical_receipt_note() {
        let work = tempfile::tempdir().unwrap();
        let receipt = work.path().join("job-e01.json");
        let model = "K/5|c";
        let state = json!({
            "order": [model],
            "models": { (model): {"level": "empirical", "status": "built"} },
            "reviews": [],
            "pending_reviews": [{
                "id": "e01", "model": model, "review_kind": "empirical",
                "output": receipt.to_str().unwrap(), "addresses": ["K/5|c|a"], "ids": ["E1"]
            }]
        });
        let argv = ["-Step", "review-audit", "-Work", work.path().to_str().unwrap()].map(str::to_string);
        let mut accepted = Vec::new();
        for (notes, expected) in [
            ("OCR错误已修正", 0),
            ("标题已改，但OCR数字仍不一致", 1),
            ("OCR 数字不一致，未修复", 1),
            ("脚本数字行与表2不符，未改", 1),
        ] {
            let content = json!({"checked": 1, "fixed": 1, "open": 0, "notes": notes});
            std::fs::write(&receipt, content.to_string()).unwrap();
            let (code, report) =
                compiler::run_silent_with_zt_and_state(&argv, None, Some(state.clone())).unwrap();
            if expected == 0 {
                assert_eq!(code, 0, "{notes}: {report}");
            } else if code != expected || report["audit_errors"].as_array().is_none_or(Vec::is_empty) {
                accepted.push(format!("{notes}: exit {code}, {report}"));
            }
        }
        assert!(accepted.is_empty(), "{}", accepted.join("\n"));
    }

    #[test]
    fn empirical_review_note_checks_resolution_per_clause() {
        for notes in [
            "OCR错误已修正",
            "已修正标题中的因果动词；OCR错误已修正",
            "不缺卡，也不缺原文",
            "脚本数字行未改，已核对无误",
            "E1 的显著性改为 1% 水平",
            "OCR错误已修正，但标题仍有错误",
        ] {
            assert_eq!(unresolved_receipt_note(notes), None, "{notes}");
        }
        for notes in [
            "表2数字行与原书OCR数字不一致，未修复",
            "标题已改，但脚本数字行仍有OCR错误未修正",
            "原文缺失",
            "缺少卡片",
            "OCR数字，仍不一致",
            "脚本数字仍不符",
            "OCR数字无法修改",
            "[OPEN: K/1|a] 表格OCR错位",
            "标题已改，但OCR数字仍不一致",
            "OCR数字已修正，仍不一致",
            "OCR错误已修正；脚本数字行与表2不符，未改",
            "脚本数字行错位，未改",
            "OCR数字无法修复",
            "脚本数字行与原书不一致，需要脚本处理。",
        ] {
            assert!(unresolved_receipt_note(notes).is_some(), "{notes}");
        }
    }

    #[test]
    fn empirical_plan_reports_each_decoded_tex_control_as_an_equation_fault() {
        let equation = r"Social_{ft} = \frac{\beta}{2} \times X_{ft} + \theta + \varepsilon_{ft} \text{ if } X_{ft} > 0 \tag{1}";
        let mut clean = plan();
        clean["variables"]
            .as_array_mut()
            .unwrap()
            .push(json!([r"$\theta$", "阈值", "", "", "S0"]));
        clean["parts"][4]["equation"] = json!(equation);
        let tables = tables();
        assert_eq!(plan_faults(&clean, Some(&tables)), Vec::<String>::new());

        let mut missed = Vec::new();
        for (command, decoded) in [
            (r"\beta", "\u{0008}eta"),
            (r"\frac", "\u{000C}rac"),
            (r"\text", "\u{0009}ext"),
            (r"\tag", "\u{0009}ag"),
            (r"\theta", "\u{0009}heta"),
            (r"\times", "\u{0009}imes"),
        ] {
            let mut damaged = clean.clone();
            damaged["parts"][4]["equation"] = json!(equation.replace(command, decoded));
            let faults = plan_faults(&damaged, Some(&tables));
            if !faults
                .iter()
                .any(|fault| fault.contains("S0") && fault.contains("equation"))
            {
                missed.push(format!("{command} decoded to {decoded:?}: {faults:?}"));
            }
        }
        assert!(missed.is_empty(), "{}", missed.join("\n"));
    }

    #[test]
    fn each_empirical_plan_fault_is_named() {
        let mut p = plan();
        p["design"] = json!("regression");
        p["estimand"] = json!("");
        p["parts"][5]["change"] = json!({"kind": "luck", "text": ""});
        p["parts"][7]["specification"] = json!("");
        p["parts"][7]["cell"]["row"] = json!("Exports");
        p["parts"][8]["assumption"] = json!("");
        p["parts"][4]["equation"] = json!("Social_{ft} = \\beta X_{ft} + \\gamma Z_{ft} + \\varepsilon_{ft}");
        p["parts"].as_array_mut().unwrap().push(json!({"id": "T", "line": "side", "of": "E1", "facet": "推导：系数换算", "title": "推导", "derive": true}));
        p["parts"].as_array_mut().unwrap().push(json!({"id": "X", "line": "side", "of": "D", "facet": "设定", "title": "设定", "spec": "x"}));
        p["parts"].as_array_mut().unwrap().push(json!({"id": "Y", "take": "Other/1|a"}));
        let faults = plan_faults(&p, Some(&tables())).join("\n");
        for wanted in [
            "design 'regression' is not a design type",
            "estimand is missing",
            "change.kind 'luck'",
            "change.text is missing",
            "E1: an estimate needs specification",
            "E1: cell 表 2 / Exports / 1 is not in tables.json",
            "K1: a test needs assumption",
            "variables has no row for: \\gamma, Z",
            "T: an empirical model derives only an estimating equation",
            "X: facet '设定' names no empirical role",
            "Y: an empirical model takes no part of another model",
        ] {
            assert!(faults.contains(wanted), "missing `{wanted}` in:\n{faults}");
        }
        let mut bare = plan();
        bare["parts"] = json!([{ "id": "S0", "line": "main", "facet": "规格：基准", "title": "规格", "spec": "x", "equation": "Social_{ft} = X_{ft}",
            "terms": {"outcome": "y", "regressor": "x", "se": "稳健"} }]);
        let faults = plan_faults(&bare, None).join("\n");
        for wanted in ["the first main-line part is the data", "the main line needs a design part", "the plan reports no estimate", "no 变量表 part"] {
            assert!(faults.contains(wanted), "missing `{wanted}` in:\n{faults}");
        }
    }

    /// ebrill2001modern Table 16.2 (live backfill 2026-11-09): 「0.096†(1.81)」 with t statistics in the
    /// parentheses and † for 10 %; the card wrote 「标准误：表中没有给出」 and 「表中没有标星」.
    #[test]
    fn a_dagger_cell_writes_its_t_statistic_and_its_level() {
        let text = "表16.2. 规模与增值税绩效\n\n<table><tr><td></td><td>A</td><td>B</td></tr><tr><td>1POP</td><td></td><td>0.096†(1.81)</td></tr><tr><td>N</td><td>89</td><td>90</td></tr></table>\n\n注：括号内为$t$统计量（基于White标准误构造）；\\*表示在5%水平上显著，†表示在10%水平上显著。";
        let tables = json!({ "tables": super::super::tables::extract(text, "sections/s66.md") });
        let part = json!({"id": "E3", "role": "estimate", "regressor": "人口倒数", "cell": {"table": "表 16.2", "row": "1POP", "col": "B"}});
        let lines = estimate_lines(&part, Some(&tables), "K/17|c|m|a|3|a");
        assert!(lines.contains("- t 统计量：1.81。"), "{lines}");
        assert!(lines.contains("- 显著性：10% 水平（表中标 †）。"), "{lines}");
        assert!(lines.contains("- 样本量：N = 90。"), "{lines}");
    }

    #[test]
    fn negative_parentheticals_render_as_unconfirmed_uncertainty() {
        let p = plan();
        let mut mislabeled = Vec::new();
        for note in ["", "注：括号内为标准误。"] {
            let source = format!(
                "表 2：企业特征\n\n| 变量 | (1) |\n| --- | --- |\n| Log(Employment) | -0.042 (-3.128) |\n\n{note}"
            );
            let tables = json!({"tables": tables::extract(&source, "sections/s12.md")});
            let c = tables::cell(&tables, "表 2", "Log(Employment)", "1").unwrap();
            assert_eq!(c["unresolved"], false, "{c}");
            let lines = estimate_lines(&p["parts"][7], Some(&tables), "K/5|c|s0");
            assert!(lines.contains("- 值：-0.042。"), "{lines}");
            let unconfirmed = lines.lines().any(|line| {
                line.starts_with("- 不确定性：") && ["未注明", "未说明", "未写明", "未确认", "无法确认", "未知", "不明"]
                    .iter().any(|marker| line.contains(*marker))
            });
            if !unconfirmed || lines.contains("- 标准误：-3.128。") {
                mislabeled.push((note, lines));
            }
        }
        assert!(mislabeled.is_empty(), "expected unconfirmed uncertainty: {mislabeled:?}");
    }

    #[test]
    fn estimate_lines_render_confidence_interval_bounds() {
        let p = plan();
        let source = "表 2：企业特征\n\n| 变量 | (1) |\n| --- | --- |\n| Log(Employment) | 0.03 |\n| | [0.01, 0.05] |\n\n括号内为 95% 置信区间。";
        let tables = json!({"tables": tables::extract(source, "sections/s12.md")});
        let lines = estimate_lines(&p["parts"][7], Some(&tables), "K/5|c|s0");
        assert!(lines.lines().any(|line| {
            line.starts_with("- 置信区间：") && line.contains("0.01") && line.contains("0.05")
        }), "{lines}");
    }

    #[test]
    fn unannotated_stars_and_daggers_report_unresolved_significance() {
        let p = plan();
        let mut unresolved = Vec::new();
        for mark in ["*", "†"] {
            let source = format!(
                "表 2：企业特征\n\n| 变量 | (1) |\n| --- | --- |\n| Log(Employment) | 0.014{mark} |"
            );
            let tables = json!({"tables": tables::extract(&source, "sections/s12.md")});
            let c = tables::cell(&tables, "表 2", "Log(Employment)", "1").unwrap();
            assert_eq!(tables["tables"][0]["notes"], "");
            assert!(c["significance"].is_null(), "{c}");
            assert!(c["stars"].as_u64().unwrap() > 0 || c["mark"] == mark, "{c}");
            let lines = estimate_lines(&p["parts"][7], Some(&tables), "K/5|c|s0");
            let significance = lines.lines().find(|line| line.starts_with("- 显著性：")).unwrap_or_default();
            if significance.contains("见表注") || !["未注明", "未说明", "未写明", "未给出", "未确认", "未知", "不明"]
                .iter().any(|marker| significance.contains(*marker))
            {
                unresolved.push((mark, lines));
            }
        }
        assert!(unresolved.is_empty(), "expected an unresolved significance marker: {unresolved:?}");
    }

    #[test]
    fn setting_text_gives_captured_table_notes_their_own_source_range() {
        let caption = "表 2：社交集群与企业特征";
        let note = "注：括号内为稳健标准误。";
        let continuation = "各列均以 OLS 估计。";
        let mut tables = tables();
        let table = &mut tables["tables"][0];
        table["caption"] = json!(caption);
        table["notes"] = json!(format!("{note}\n{continuation}"));
        table["notes_line"] = json!(5);
        table["notes_end_line"] = json!(6);
        let resolve = |id: &str| -> Result<String> { Ok(format!("K/5|c|{}", id.to_lowercase())) };
        let text = setting_text(&plan(), "K/5|c", &resolve, Some(&tables)).unwrap();
        for expected in [caption, note, continuation, "sections/s12.md:5-6"] {
            assert!(text.contains(expected), "missing {expected}: {text}");
        }
    }

    #[test]
    fn an_estimate_skeleton_writes_its_numbers_from_the_cell_and_meets_the_em_rules() {
        let resolve = |id: &str| -> Result<String> { Ok(format!("K/5|c|{}", id.to_lowercase())) };
        let p = plan();
        let estimate = &p["parts"][7];
        let body = skeleton(estimate, &p, &["依赖 [[K/5|c|s0]]：这个估计由该规格得出。".into()], &resolve, Some(&tables())).unwrap();
        assert!(body.contains("- 值：0.014。"), "{body}");
        assert!(body.contains("- 不确定性：0.003（原书未写明类型）。"), "{body}");
        assert!(body.contains("- 显著性：p < 0.01（表中标 3 颗星）。"), "{body}");
        assert!(body.contains("- 样本量：N = 4,618。"), "{body}");
        assert!(body.contains("表 2 (1)（Log(Employment) 行）"), "{body}");
        let entry = json!({ "address": "K/5|c|e1", "type": "model", "category": "part", "facet": "估计：企业规模",
            "level": "empirical", "title": "估计", "body": body });
        let em = zt_check::core::Check::new(zt_check::core::Limits::default(), false, "").run(&[entry]);
        assert!(!em.iter().any(|l| l.contains(" EM")), "{em:?}");
        let spec = skeleton(&p["parts"][4], &p, &[], &resolve, None).unwrap();
        assert!(spec.contains("**估计式**\n本规格的估计式是\n$$ Social_{ft}"), "{spec}");
        assert!(spec.contains("7. 标准误：按企业聚类。"), "{spec}");
        let design = skeleton(&p["parts"][2], &p, &[], &resolve, None).unwrap();
        assert!(design.contains("**识别假设**\n- [[K/5|c|a1]] 假设 1：特征先于职位描述"), "{design}");
    }

    /// furceri2026divide 7|a, 8|a, 9|a (batch B, 2026-11-14): a 变量表 row's 来源 cell is the Link
    /// [[furceri2026divide/5|a]]; escaping every `|` of the cell wrote `5\|a`, which zt refuses as a Link target,
    /// so the fill never wrote the model. A Link keeps its `|`; a bare `|` in a cell is still escaped.
    #[test]
    fn a_link_in_a_variable_table_cell_keeps_its_address() {
        let resolve = |id: &str| -> Result<String> { Ok(format!("K/5|c|{}", id.to_lowercase())) };
        let mut p = plan();
        p["variables"].as_array_mut().unwrap().push(json!(["$\\text{shock}_{t}$", "第二部分面板 SVAR 识别的对所有国家共同的碎片化结构冲击", "一个标准差", "[[furceri2026divide/5|a]]", "S0"]));
        p["variables"].as_array_mut().unwrap().push(json!(["$g$", "a|b 两类", "", "", "S0"]));
        let body = skeleton(&p["parts"][1], &p, &[], &resolve, None).unwrap();
        assert!(body.contains("| 一个标准差 | [[furceri2026divide/5|a]] |"), "{body}");
        assert!(!body.contains("5\\|a"), "{body}");
        assert!(body.contains("a\\|b 两类"), "{body}");
        let setting = setting_text(&p, "K/5|c", &resolve, None).unwrap();
        assert!(setting.contains("| [[furceri2026divide/5|a]] |"), "{setting}");
        assert!(!setting.contains("5\\|a"), "{setting}");
    }

    #[test]
    fn number_fidelity_reads_only_numbers_the_source_does_not_hold() {
        let mut source: BTreeSet<String> = tables::table_numbers(&tables()).into_iter().collect();
        source.extend(tables::numbers("对数就业的一个标准差变化与概率上升 3.5 个百分点相关。"));
        let body = "规模大的企业更要社交技能。\n\n**估计**\n- 估计量：[[K/5|c|s0]] 中 β，表 2 第 (1) 列。\n- 值：0.014。\n- 标准误：0.004。\n\n**量级**\n概率高 3.5 个百分点，约 25%。\n\n来源：[[K]] §5.2";
        assert_eq!(unfaithful("估计：规模", body, &source), [".004", "25"]);
        assert!(unfaithful("数据", body, &source).is_empty());
    }

    #[test]
    fn an_unresolved_cell_is_a_plan_fault() {
        let text = "表 2：奇异单元格\n\n<table><tr><td></td><td>(1)</td></tr><tr><td>Log(Employment)</td><td>0.12 to 0.34</td></tr></table>";
        let weird_tables = json!({ "tables": tables::extract(text, "sections/s12.md") });
        let faults = plan_faults(&plan(), Some(&weird_tables)).join("\n");
        assert!(faults.contains("unresolved cell"), "{faults}");
    }

    #[test]
    fn s7_empirical_skeletons_include_intuition_leads_data_start_and_limits_anchor() {
        let resolve = |id: &str| -> Result<String> { Ok(format!("K/5|c|{}", id.to_lowercase())) };
        let mut p = plan();
        p["parts"].as_array_mut().unwrap().extend([
            json!({"id": "SM", "line": "side", "of": "D", "facet": "样本：核心样本", "title": "样本：高管样本", "spec": "筛选规则"}),
            json!({"id": "MS", "line": "side", "of": "D", "facet": "测量：社交技能", "title": "测量：指标构造", "spec": "构造"}),
            json!({"id": "DS", "line": "side", "of": "D", "facet": "描述：统计特征", "title": "描述：均值与方差", "spec": "描述"}),
            json!({"id": "H1", "line": "main", "facet": "假说：规模效应", "title": "假说：大企业更需社交技能", "spec": "预测", "tests": ["K/2|a|a|1|a"]}),
            json!({"id": "LM", "line": "off", "facet": "局限", "title": "局限：样本覆盖范围", "spec": "局限"}),
        ]);
        let parts = p["parts"].as_array().unwrap();

        // Main-line blocks Data, Hypothesis, Design, and baseline Spec must carry **直觉**.
        let data_skel = skeleton(&parts[0], &p, &[], &resolve, None).unwrap();
        assert!(data_skel.contains("**直觉**\n待写"), "数据 skeleton must include **直觉**: {data_skel}");
        assert!(data_skel.contains("**起点**"), "数据 skeleton should include **起点**: {data_skel}");

        let design_skel = skeleton(&parts[2], &p, &[], &resolve, None).unwrap();
        assert!(design_skel.contains("**直觉**\n待写"), "设计 skeleton must include **直觉**: {design_skel}");

        let base_spec_skel = skeleton(&parts[4], &p, &[], &resolve, None).unwrap();
        assert!(base_spec_skel.contains("**直觉**\n待写"), "规格：基准 skeleton must include **直觉**: {base_spec_skel}");

        let var_spec_skel = skeleton(&parts[5], &p, &[], &resolve, None).unwrap();
        assert!(!var_spec_skel.contains("**直觉**"), "variant spec does not need **直觉**: {var_spec_skel}");

        let hyp_skel = skeleton(&parts[12], &p, &[], &resolve, None).unwrap();
        assert!(hyp_skel.contains("**直觉**\n待写"), "假说 skeleton must include **直觉**: {hyp_skel}");

        // Data-tree children (样本, 测量, 描述) must carry **起点** with a dependency link.
        for idx in [9, 10, 11] {
            let sk = skeleton(&parts[idx], &p, &[], &resolve, None).unwrap();
            assert!(sk.contains("**起点**\n- 依赖 [[K/5|c|d]]"), "data child {} must include **起点**: {sk}", parts[idx]["facet"]);
        }

        // Off-spine 局限 must carry a plain refers anchor (not 依赖) so loose == 0.
        let lim_skel = skeleton(&parts[13], &p, &[], &resolve, None).unwrap();
        assert!(lim_skel.contains("见设计 [[K/5|c|g]]"), "empirical 局限 must pre-populate plain design anchor: {lim_skel}");
        assert!(!lim_skel.contains("依赖"), "局限 anchor must be plain refers, not rests-on: {lim_skel}");
    }
}
