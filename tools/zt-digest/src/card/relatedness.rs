//! The port of `scripts/book-digest/relatedness.ps1`: a small TF-IDF over Chinese character
//! bigrams and Latin words, to rank the Cards most likely related to one Card.
//!
//! PowerShell enumerated hashtables in a per-process random order, so it broke ties (equal
//! weights at the `keep` cut, equal scores) at random. This port breaks them by first
//! appearance: terms in text order, documents in input order.

use crate::ps::{lower_invariant, ps_sort};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

static CLEAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$[^$]*\$|\[\[[^\]]*\]\]|`[^`]*`").unwrap());
static HAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x{3400}-\x{9FFF}]+").unwrap());
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-z][a-z\-]{3,}").unwrap());

/// `Get-Terms`: term -> count, in order of first appearance.
fn terms(text: &str) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut add = |term: String| match at.get(&term) {
        Some(&i) => out[i].1 += 1,
        None => {
            at.insert(term.clone(), out.len());
            out.push((term, 1));
        }
    };
    let clean = CLEAN.replace_all(text, " ");
    for run in HAN.find_iter(&clean) {
        let chars: Vec<char> = run.as_str().chars().collect();
        for pair in chars.windows(2) {
            add(pair.iter().collect());
        }
    }
    for word in WORD.find_iter(&lower_invariant(&clean)) {
        add(word.as_str().to_string());
    }
    out
}

/// Pre-tokenized document ready for fast subset weighting when dynamic excludes vary per query.
#[derive(Clone, Debug)]
pub struct TokenizedDoc {
    pub id: String,
    pub terms: Vec<(String, u32)>,
}

/// Tokenize `(id, text)` pairs once so repeated `Relatedness` builds can exclude IDs dynamically
/// without re-running `terms(text)`.
pub fn pretokenize(documents: &[(String, String)]) -> Vec<TokenizedDoc> {
    documents
        .iter()
        .map(|(id, text)| TokenizedDoc {
            id: id.clone(),
            terms: terms(text),
        })
        .collect()
}

pub struct Relatedness {
    ids: Vec<String>,
    vectors: HashMap<String, Vec<(String, f64)>>,
    lookup: HashMap<String, HashMap<String, f64>>,
    postings: HashMap<String, Vec<String>>,
    /// The document frequency of every term of the corpus, and the corpus size: a query that is not
    /// one of the documents is weighted by the same rule, so the query never changes the weights.
    df: HashMap<String, usize>,
    count: f64,
    keep: usize,
    /// Every term of every document, weighting aside: the raw sets the overlap fallback needs when
    /// a shared term was universal and carries no weight.
    termsets: HashMap<String, Vec<String>>,
}

impl Relatedness {
    /// `New-Relatedness`: weighted vectors for documents (id, text), the `keep` heaviest terms each.
    pub fn new(documents: &[(String, String)], keep: usize) -> Self {
        let tokenized: Vec<(String, Vec<(String, u32)>)> = documents
            .iter()
            .map(|(id, text)| (id.clone(), terms(text)))
            .collect();
        let (model, _) = Self::build_from_terms(
            tokenized.iter().map(|(id, t)| (id.as_str(), t.as_slice())),
            keep,
        );
        model
    }

    /// Build `Relatedness` from pre-tokenized documents matching `include(&doc.id)`, returning
    /// `(model, included_document_count)` with bit-for-bit identical DF/TF-IDF weights to `new`.
    pub fn from_pretokenized(
        documents: &[TokenizedDoc],
        keep: usize,
        include: impl Fn(&str) -> bool,
    ) -> (Self, usize) {
        Self::build_from_terms(
            documents
                .iter()
                .filter(|doc| include(&doc.id))
                .map(|doc| (doc.id.as_str(), doc.terms.as_slice())),
            keep,
        )
    }

    fn build_from_terms<'a>(
        documents: impl IntoIterator<Item = (&'a str, &'a [(String, u32)])>,
        keep: usize,
    ) -> (Self, usize) {
        let mut df: HashMap<String, usize> = HashMap::new();
        let mut raw: Vec<(String, Vec<(String, u32)>)> = Vec::new();
        let mut pos_by_id: HashMap<String, usize> = HashMap::new();
        let mut total = 0usize;
        for (id, t) in documents {
            total += 1;
            for (term, _) in t {
                *df.entry(term.clone()).or_default() += 1;
            }
            if let Some(&idx) = pos_by_id.get(id) {
                raw[idx].1 = t.to_vec();
            } else {
                pos_by_id.insert(id.to_string(), raw.len());
                raw.push((id.to_string(), t.to_vec()));
            }
        }
        let count = total.max(1) as f64;
        let mut model = Self {
            ids: Vec::new(),
            vectors: HashMap::new(),
            lookup: HashMap::new(),
            postings: HashMap::new(),
            df: df.clone(),
            count,
            keep,
            termsets: HashMap::new(),
        };
        for (id, t) in raw {
            let mut weights: Vec<(String, f64)> = Vec::new();
            for (term, tf) in &t {
                let d = df[term] as f64;
                if d >= count {
                    continue;
                }
                weights.push((term.clone(), (1.0 + (*tf as f64).ln()) * (count / d).ln()));
            }
            ps_sort(&mut weights, |a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            weights.truncate(keep);
            let mut norm = weights.iter().map(|(_, w)| w * w).sum::<f64>().sqrt();
            if norm == 0.0 {
                norm = 1.0;
            }
            let vector: Vec<(String, f64)> = weights.into_iter().map(|(t, w)| (t, w / norm)).collect();
            for (term, _) in &vector {
                model.postings.entry(term.clone()).or_default().push(id.clone());
            }
            model.lookup.insert(id.clone(), vector.iter().cloned().collect());
            model.vectors.insert(id.clone(), vector);
            model.termsets.insert(id.clone(), t.into_iter().map(|(term, _)| term).collect());
            model.ids.push(id);
        }
        (model, total)
    }

    /// One weighted vector scored against every other document, with each score.
    fn score_scored(&self, vector: &[(String, f64)], top: usize, exclude: impl Fn(&str) -> bool) -> Vec<(String, f64)> {
        let mut scores: Vec<(&str, f64, usize)> = Vec::new();
        let mut at: HashMap<&str, Option<usize>> = HashMap::new();
        for (term, weight) in vector {
            for other in self.postings.get(term).into_iter().flatten() {
                let add = weight * self.lookup.get(other).and_then(|lookup| lookup.get(term)).copied().unwrap_or(0.0);
                if add == 0.0 {
                    continue;
                }
                let position = at.entry(other.as_str()).or_insert_with(|| {
                    if exclude(other) {
                        return None;
                    }
                    let order = scores.len();
                    scores.push((other.as_str(), 0.0, order));
                    Some(order)
                });
                if let Some(i) = *position {
                    scores[i].1 += add;
                }
            }
        }
        // Carry the original stable sort's encounter order through partial selection.
        let compare = |a: &(&str, f64, usize), b: &(&str, f64, usize)| {
            b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.2.cmp(&b.2))
        };
        if top < scores.len() {
            scores.select_nth_unstable_by(top, compare);
            scores.truncate(top);
        }
        scores.sort_unstable_by(compare);
        scores.into_iter().map(|(id, score, _)| (id.to_owned(), score)).collect()
    }

    /// The documents most similar to one text that is not itself a document: the same weighted
    /// terms and cosine scoring, so a caller may rank a question, a section or a whole group
    /// against the corpus without adding the text to it (S05, #98).
    pub fn rank_text(&self, text: &str, top: usize, exclude: impl Fn(&str) -> bool) -> Vec<String> {
        self.rank_text_scored(text, top, exclude).into_iter().map(|(id, _)| id).collect()
    }

    /// `rank_text` with the cosine score of each document, so a caller can keep only a meaningful
    /// match instead of every card that shares one common bigram.
    pub fn rank_text_scored(&self, text: &str, top: usize, exclude: impl Fn(&str) -> bool) -> Vec<(String, f64)> {
        let mut weights: Vec<(String, f64)> = Vec::new();
        for (term, tf) in terms(text) {
            // A term no document uses matches nothing, and one every document uses carries no
            // weight; neither enters the query vector, exactly as for a document.
            let Some(&d) = self.df.get(&term) else { continue };
            if (d as f64) >= self.count {
                continue;
            }
            weights.push((term, (1.0 + (tf as f64).ln()) * (self.count / d as f64).ln()));
        }
        ps_sort(&mut weights, |a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        weights.truncate(self.keep);
        let mut norm = weights.iter().map(|(_, w)| w * w).sum::<f64>().sqrt();
        if norm == 0.0 {
            norm = 1.0;
        }
        let vector: Vec<(String, f64)> = weights.into_iter().map(|(t, w)| (t, w / norm)).collect();
        self.score_scored(&vector, top, exclude)
    }

    /// `Find-Related`: the `top` ids most similar to `id`, without those `exclude` refuses.
    pub fn find(&self, id: &str, top: usize, exclude: impl Fn(&str) -> bool) -> Vec<String> {
        let Some(vector) = self.vectors.get(id) else { return Vec::new() };
        // The original take loop returned the first eligible match even for a zero limit.
        self.score_scored(vector, top.max(1), |other| other == id || exclude(other))
            .into_iter().map(|(other, _)| other).collect()
    }

    /// The documents that share at least one term with `text`, most shared terms first. A corpus
    /// that is too uniform for the weighted ranking - a term every document uses carries no weight
    /// and is dropped - still answers by raw overlap, so a small or homogeneous archive offers its
    /// matching Cards instead of nothing (S05, #98).
    pub fn overlap(&self, text: &str, top: usize, exclude: impl Fn(&str) -> bool) -> Vec<String> {
        let wanted: HashMap<String, ()> = terms(text).into_iter().map(|(term, _)| (term, ())).collect();
        let mut scores: Vec<(String, usize)> = Vec::new();
        for id in &self.ids {
            if exclude(id) {
                continue;
            }
            let shared = self
                .termsets
                .get(id)
                .map(|terms| terms.iter().filter(|term| wanted.contains_key(*term)).count())
                .unwrap_or(0);
            if shared > 0 {
                scores.push((id.clone(), shared));
            }
        }
        // OrderByDescending: stable, so equal overlaps keep the corpus order.
        scores.sort_by(|a, b| b.1.cmp(&a.1));
        scores.into_iter().take(top).map(|(id, _)| id).collect()
    }

    #[allow(dead_code)]
    pub fn ids(&self) -> &[String] {
        &self.ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn related_cards_share_rare_terms() {
        let docs: Vec<(String, String)> = [
            ("a", "所有权决定剩余控制权 ownership"),
            ("b", "剩余控制权给所有者谈判地位 ownership"),
            ("c", "债务把控制权交给债权人"),
            ("d", "通用汽车收购费雪车身公司"),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        let model = Relatedness::new(&docs, 80);
        let found = model.find("a", 5, |_| false);
        assert_eq!(found.first().map(String::as_str), Some("b"));
        assert!(!found.contains(&"d".to_string()));
        assert_eq!(model.find("a", 5, |id| id == "b").first().map(String::as_str), Some("c"));
        assert_eq!(terms("[[3/1]] 控制权 $x$ Ownership"), vec![("控制".into(), 1), ("制权".into(), 1), ("ownership".into(), 1)]);
    }

    #[test]
    fn a_query_outside_the_corpus_ranks_without_changing_the_weights() {
        let docs: Vec<(String, String)> = [
            ("a", "所有权决定剩余控制权"),
            ("b", "剩余控制权带来谈判地位"),
            ("c", "债务与债权人"),
            ("d", "通用汽车收购费雪车身公司"),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        let model = Relatedness::new(&docs, 80);
        let ranked = model.rank_text("剩余控制权的谈判地位", 5, |_| false);
        assert_eq!(ranked, vec!["b".to_string(), "a".to_string()]);
        // A term every document shares cannot separate them, and an unused term matches nothing.
        let same: Vec<(String, String)> = (0..3).map(|i| (i.to_string(), "同一个词".to_string())).collect();
        let flat = Relatedness::new(&same, 80);
        assert!(flat.rank_text("同一个词", 5, |_| false).is_empty());
        assert!(model.rank_text("无关的词", 5, |_| false).is_empty());
        // The exclude rule is the caller's: an address already offered is never repeated.
        assert_eq!(model.rank_text("剩余控制权", 5, |id| id == "a"), vec!["b".to_string()]);
    }

    #[test]
    fn pretokenized_matches_new_bit_for_bit_under_dynamic_excludes() {
        let docs: Vec<(String, String)> = [
            ("1/1", "所有权决定剩余控制权 ownership"),
            ("1/2", "剩余控制权给所有者谈判地位"),
            ("1/3", "剩余控制权与债务契约"),
            ("1/4", "通用汽车收购费雪车身公司"),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        let tokenized = pretokenize(&docs);
        for excluded in ["", "1/1", "1/4", "1/2"] {
            let filtered: Vec<(String, String)> = docs
                .iter()
                .filter(|(id, _)| id != excluded)
                .cloned()
                .collect();
            let direct = Relatedness::new(&filtered, 80);
            let (pre, count) = Relatedness::from_pretokenized(&tokenized, 80, |id| id != excluded);
            assert_eq!(count, filtered.len());
            assert_eq!(
                pre.rank_text("剩余控制权 ownership", 10, |_| false),
                direct.rank_text("剩余控制权 ownership", 10, |_| false)
            );
            assert_eq!(
                pre.overlap("剩余控制权 ownership", 10, |_| false),
                direct.overlap("剩余控制权 ownership", 10, |_| false)
            );
        }
    }
}
