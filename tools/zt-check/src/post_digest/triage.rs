//! Step 7a gate reports from a single archive snapshot.
//! Owner: Xingtong Chen

use super::{bounded_read, network, premises, settings, stage};
use crate::check::{Served, skip_shared_snapshot};
use crate::mcp::Zt;
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Supplemental reads shared by all heads in one run. The closing identified read
/// also fences tools whose replies omit an archive identity.
pub(super) struct SnapshotReads<'a> {
    zt: &'a mut Zt,
    revision: u64,
    identity: Value,
    cards: HashMap<String, Option<Value>>,
    parents: HashMap<String, HashMap<String, String>>,
}

impl<'a> SnapshotReads<'a> {
    fn new(zt: &'a mut Zt, revision: u64, identity: Value) -> Self {
        Self { zt, revision, identity, cards: HashMap::new(), parents: HashMap::new() }
    }

    pub(super) fn open(zt: &'a mut Zt) -> Result<Self> {
        let (view, identity) = zt.cards_with_identity(&[], "text")?;
        Ok(Self::new(zt, view.archive_revision, identity.unwrap_or_default()))
    }

    pub(super) fn model(&mut self, head: &str) -> Result<Value> {
        let model = self.zt.call("get_model", json!({"at": head}))?;
        if model.get("archive_revision").is_some() || model.get("archive_identity").is_some() {
            self.verify_reply(&model, "get_model")?;
        }
        let got_head = model_address(&model).with_context(|| format!("{head} is not a Model Card"))?;
        if got_head != head {
            bail!("{head} is not a Model Card: it belongs to the model {got_head}; give that address");
        }
        Ok(model)
    }

    fn verify(&self, revision: u64, identity: Option<&Value>, tool: &str) -> Result<()> {
        if revision != self.revision || identity.is_some_and(|id| id != &self.identity) {
            bail!("incomplete checker inputs: changing read view ({tool})");
        }
        Ok(())
    }

    fn verify_reply(&self, reply: &Value, tool: &str) -> Result<()> {
        let revision = reply["archive_revision"].as_u64()
            .with_context(|| format!("{tool} answer lacks archive_revision"))?;
        self.verify(revision, reply.get("archive_identity"), tool)
    }

    pub(super) fn finish(&mut self) -> Result<()> {
        let (view, identity) = self.zt.cards_with_identity(&[], "text")?;
        self.verify(view.archive_revision, identity.as_ref(), "closing archive view")
    }

    fn remember_model(&mut self, model: &Value) {
        for card in std::iter::once(&model["head"]).chain(model["parts"].as_array().into_iter().flatten()) {
            if let Some(address) = card["address"].as_str()
                && card["body"].is_string()
                && card["title"].is_string()
            {
                self.cards.entry(address.to_owned()).or_insert_with(|| Some(card.clone()));
            }
        }
    }

    pub(super) fn cards(&mut self, addresses: &[String], required: bool) -> Result<Vec<(String, Value)>> {
        let mut seen = HashSet::new();
        let pending = addresses.iter()
            .filter(|at| !self.cards.contains_key(*at) && seen.insert(at.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        if !pending.is_empty() {
            let resolved = if required {
                let (view, identity) = self.zt.cards_with_identity(&pending, "text")?;
                self.verify(view.archive_revision, identity.as_ref(), "get_cards")?;
                pending.into_iter().zip(view.cards).collect()
            } else {
                let view = self.zt.cards_optional(&pending, "text")?;
                self.verify(view.archive_revision, None, "get_cards")?;
                self.cards.extend(view.missing.into_iter().map(|at| (at, None)));
                view.resolved
            };
            for (requested, card) in resolved {
                if let Some(canonical) = card["address"].as_str()
                    && canonical != requested
                {
                    self.cards.entry(canonical.to_owned()).or_insert_with(|| Some(card.clone()));
                }
                self.cards.insert(requested, Some(card));
            }
        }
        let mut cards = Vec::new();
        for address in addresses {
            if let Some(Some(card)) = self.cards.get(address) {
                cards.push((address.clone(), card.clone()));
            } else if required {
                bail!("incomplete checker inputs: missing Card `{address}`");
            }
        }
        Ok(cards)
    }

    fn card(&mut self, address: &str, required: bool) -> Result<Option<Value>> {
        Ok(self.cards(&[address.to_owned()], required)?.into_iter().next().map(|(_, card)| card))
    }

    pub(super) fn tree_parents(&mut self, tree: &str) -> Result<&HashMap<String, String>> {
        if !self.parents.contains_key(tree) {
            let reply = self.zt.call("get_tree", json!({"tree": tree}))?;
            self.verify_reply(&reply, "get_tree")?;
            let cards = reply["cards"].as_array().context("get_tree answer lacks `cards` array")?;
            if reply["complete"] != true || reply["tree"] != tree {
                bail!("incomplete get_tree view for `{tree}`");
            }
            let mut parents = HashMap::new();
            for card in cards {
                let address = card["address"].as_str().filter(|at| !at.is_empty())
                    .with_context(|| format!("get_tree answer for `{tree}` lacks a Card address"))?;
                if let Some(parent) = card["parent"].as_str() {
                    parents.insert(address.to_owned(), parent.to_owned());
                }
            }
            self.parents.insert(tree.to_owned(), parents);
        }
        Ok(&self.parents[tree])
    }

    fn read_models(&mut self, tree: &str, heads: &[String]) -> Result<Option<Vec<Value>>> {
        let mut args = json!({"tree": tree, "expected_archive_revision": self.revision});
        if !heads.is_empty() {
            args["heads"] = json!(heads);
        }
        let Some(mut reply) = bounded_read(self.zt, "get_tree_models", args)? else {
            return Ok(None);
        };
        self.verify_reply(&reply, "get_tree_models")?;
        if reply["archive_identity"].is_null()
            || reply["tree"] != tree
            || reply["complete"] != true
            || !reply["missing"].as_array().is_some_and(Vec::is_empty)
        {
            bail!("incomplete get_tree_models view for `{tree}`");
        }
        let models = reply["models"].take();
        let Value::Array(models) = models else {
            bail!("get_tree_models answer lacks models");
        };
        let returned = models.iter().map(model_address).collect::<Result<BTreeSet<_>>>()?;
        if returned.len() != models.len()
            || reply["count"].as_u64() != Some(models.len() as u64)
            || (!heads.is_empty()
                && (heads.len() != models.len() || !heads.iter().all(|head| returned.contains(head.as_str()))))
        {
            bail!("get_tree_models returned unexpected heads for `{tree}`");
        }
        Ok(Some(models))
    }

    fn tree_models(&mut self, tree: &str) -> Result<Vec<Value>> {
        if let Some(models) = self.read_models(tree, &[])? {
            return Ok(models);
        }
        // Discover head addresses without bodies, then shrink requests to fit the reply cap.
        let titles = self.zt.call("export_titles", json!({"tree": tree}))?;
        self.verify_reply(&titles, "export_titles")?;
        let rows = titles["titles"].as_array().context("scoped export_titles answer lacks titles")?;
        if titles["complete"] != true || titles["count"].as_u64() != Some(rows.len() as u64) {
            bail!("incomplete model head list for `{tree}`");
        }
        let mut heads = Vec::new();
        let mut seen = HashSet::new();
        for row in rows {
            if row["tree"] != tree {
                bail!("scoped export_titles returned a Card outside `{tree}`");
            }
            if row["type"] == "model" && row["facet"].is_null() {
                let address = row["address"].as_str().context("model title row lacks address")?;
                // Model reads exclude permanent Connection handles.
                if !address.contains('~') || address.contains('/') {
                    if !seen.insert(address) {
                        bail!("scoped export_titles repeated model head `{address}`");
                    }
                    heads.push(address.to_owned());
                }
            }
        }
        if heads.is_empty() {
            bail!("get_tree_models exceeded its read limit but no heads were found for `{tree}`");
        }
        let mut models = Vec::new();
        let mut start = 0;
        let mut width = heads.len().div_ceil(2);
        while start < heads.len() {
            let chunk = &heads[start..(start + width).min(heads.len())];
            if let Some(batch) = self.read_models(tree, chunk)? {
                models.extend(batch);
                start += chunk.len();
            } else if chunk.len() > 1 {
                width = chunk.len() / 2;
            } else {
                bail!("get_tree_models read_limit for `{}`", chunk[0]);
            }
        }
        Ok(models)
    }
}

fn model_address(model: &Value) -> Result<&str> {
    model["head"]["address"].as_str().filter(|at| !at.is_empty())
        .context("model read lacks a head address")
}

pub(crate) fn run_live(
    zt: &mut Zt,
    served: &Served,
    tree: Option<&str>,
    head: Option<&str>,
    heads: Option<&[String]>,
    skip_concept: bool,
) -> Result<Value> {
    let mut reads = SnapshotReads::new(zt, served.revision, served.identity.clone());
    let (tree, models) = if let Some(tree) = tree {
        (tree.to_owned(), reads.tree_models(tree)?)
    } else {
        let head = head.context("post triage requires a tree or model head")?;
        let model = reads.model(head)?;
        (head.split('/').next().unwrap_or(head).to_owned(), vec![model])
    };
    let requested = heads.map(|heads| heads.iter().map(String::as_str).collect::<BTreeSet<_>>());
    let mut unmatched = requested.clone().unwrap_or_default();
    let mut skipped = Vec::new();
    let mut selected = Vec::new();
    for model in &models {
        let head = model_address(model)?;
        if requested.as_ref().is_some_and(|heads| !heads.contains(head)) {
            continue;
        }
        unmatched.remove(head);
        if skip_concept && model["level"] == "concept" {
            skipped.push(head);
        } else {
            selected.push((head, model));
        }
    }
    if !unmatched.is_empty() {
        bail!("unknown model heads in `{tree}`: {}", unmatched.into_iter().collect::<Vec<_>>().join(", "));
    }
    for model in &models {
        reads.remember_model(model);
    }
    let mut reports = Map::new();
    for (head, model) in selected {
        let settings = settings::evaluate_snapshot(&mut reads, head, model)?;
        let network = network_json(model, head)?;
        let premises = premises::report_json(head, &premises::scan_snapshot(&mut reads, head, model)?);
        stage::validate_model_payload(model, head)?;
        let restructure = stage::evaluate(model, stage::Stage::Restructure).to_json(head);
        let skip_shared = skip_shared_snapshot(model, head, served, |at, required| reads.card(at, required))?;
        reports.insert(head.to_owned(), json!({
            "level": model["level"],
            "settings": settings,
            "network": network,
            "premises": premises,
            "restructure": restructure,
            "skip_shared": skip_shared,
        }));
    }
    reads.finish()?;
    let mut report = json!({
        "ok": true,
        "tree": tree,
        "archive_revision": served.revision,
        "skipped_concept_heads": skipped,
        "heads": reports,
    });
    if !served.identity.is_null() {
        report["archive_identity"] = served.identity.clone();
    }
    Ok(report)
}

fn network_json(model: &Value, head: &str) -> Result<Value> {
    match network::validate_network_payload(model, head) {
        Ok(()) => Ok(network::analyse(model).to_json()),
        // The standalone gate refuses a model with fewer than two blocks. Step 7a
        // treats this as a failed per-head check, including for models without a main line.
        Err(error) if model["blocks"].as_array().is_some_and(|blocks| blocks.len() < 2) => {
            Ok(json!({"ok": false, "faults": [{"rule": "unknown", "line": format!("zt-check: {error:#}")}]}))
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::tests::triage_fixture;
    use crate::{contract::Contract, core::Limits};

    #[test]
    fn whole_tree_without_a_heads_filter_reports_every_head() {
        let served = Served {
            contract: Contract::built_in(&Limits::default()),
            revision: 7,
            identity: json!({"id": "archive"}),
        };
        for bulk_limit in [false, true] {
            let mut zt = triage_fixture(bulk_limit, false, |_, _| {});
            let report = run_live(&mut zt, &served, Some("K"), None, None, true).unwrap();
            let heads = report["heads"].as_object().unwrap();
            assert_eq!(heads.len(), 2);
            assert!(heads.contains_key("K/2") && heads.contains_key("K/3"));
            assert_eq!(report["skipped_concept_heads"], json!(["K/4"]));
            assert_eq!(report["archive_revision"], served.revision);
            assert_eq!(report["archive_identity"], served.identity);
        }
    }
}
