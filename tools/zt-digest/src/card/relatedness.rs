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
    #[allow(dead_code)]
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

#[derive(Clone, Copy)]
struct CompactPosting {
    doc: u32,
    weight: f64,
}

/// TF-IDF document vectors and posting lists in compressed sparse row order.
pub struct CompactRelatedness {
    addresses: Vec<String>,
    addr_to_doc: HashMap<String, u32>,
    doc_offsets: Vec<u32>,
    doc_terms: Vec<u32>,
    doc_weights: Vec<f64>,
    post_offsets: Vec<u32>,
    postings: Vec<CompactPosting>,
    text_queries: Option<TextQueries>,
}

struct TextQueries {
    term_to_id: HashMap<String, u32>,
    df: Vec<usize>,
    count: f64,
    keep: usize,
    raw_ranges: Vec<std::ops::Range<u32>>,
    raw_terms: Vec<u32>,
}

/// Collects document frequencies and flat term counts without keeping the input text.
#[derive(Default)]
pub struct CompactRelatednessBuilder {
    addresses: Vec<String>,
    addr_to_doc: HashMap<String, u32>,
    term_to_id: HashMap<String, u32>,
    df: Vec<usize>,
    total: usize,
    raw_ranges: Vec<std::ops::Range<u32>>,
    raw_terms: Vec<u32>,
    raw_counts: Vec<u32>,
}

impl CompactRelatednessBuilder {
    pub fn push_doc(&mut self, address: String, text: &str) {
        self.push_terms(address, terms(text).into_iter());
    }

    fn push_terms(&mut self, address: String, terms: impl Iterator<Item = (String, u32)>) {
        self.total += 1;
        let start = u32::try_from(self.raw_terms.len()).expect("compact term offset exceeds u32");
        for (term, tf) in terms {
            let tid = *self.term_to_id.entry(term).or_insert_with(|| {
                let id = u32::try_from(self.df.len()).expect("compact term ID exceeds u32");
                self.df.push(0);
                id
            });
            self.df[tid as usize] += 1;
            self.raw_terms.push(tid);
            self.raw_counts.push(tf);
        }
        let end = u32::try_from(self.raw_terms.len()).expect("compact term offset exceeds u32");
        if let Some(&doc) = self.addr_to_doc.get(&address) {
            // Every input row affects DF. The last row supplies the vector at the first row's position.
            self.raw_ranges[doc as usize] = start..end;
        } else {
            let doc = u32::try_from(self.addresses.len()).expect("compact document ID exceeds u32");
            self.addr_to_doc.insert(address.clone(), doc);
            self.addresses.push(address);
            self.raw_ranges.push(start..end);
        }
    }

    pub fn finish(self, keep: usize) -> CompactRelatedness {
        self.finish_inner(keep, false)
    }

    fn finish_inner(self, keep: usize, keep_text_queries: bool) -> CompactRelatedness {
        let Self { addresses, addr_to_doc, term_to_id, df, total, raw_ranges, raw_terms, raw_counts } = self;
        let term_to_id = keep_text_queries.then_some(term_to_id);
        let count = total.max(1) as f64;
        let capacity: usize = raw_ranges.iter().map(|range| ((range.end - range.start) as usize).min(keep)).sum();
        let mut doc_offsets = Vec::with_capacity(addresses.len() + 1);
        let mut doc_terms = Vec::with_capacity(capacity);
        let mut doc_weights = Vec::with_capacity(capacity);
        let mut weights = Vec::new();
        doc_offsets.push(0);
        for range in &raw_ranges {
            for i in range.start as usize..range.end as usize {
                let tid = raw_terms[i];
                let d = df[tid as usize] as f64;
                if d >= count {
                    continue;
                }
                let tf = raw_counts[i] as f64;
                weights.push((tid, (1.0 + tf.ln()) * (count / d).ln()));
            }
            ps_sort(&mut weights, |a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            weights.truncate(keep);
            let mut norm = weights.iter().map(|(_, w)| w * w).sum::<f64>().sqrt();
            if norm == 0.0 {
                norm = 1.0;
            }
            for (tid, weight) in weights.drain(..) {
                doc_terms.push(tid);
                doc_weights.push(weight / norm);
            }
            // The weighted entries are a subset of the raw entries, whose offsets fit in u32.
            doc_offsets.push(doc_terms.len() as u32);
        }
        drop(raw_counts);
        drop(weights);

        let term_count = df.len();
        let text_queries = term_to_id.map(|term_to_id| TextQueries { term_to_id, df, count, keep, raw_ranges, raw_terms });
        let mut post_offsets = vec![0u32; term_count + 1];
        for &tid in &doc_terms {
            post_offsets[tid as usize + 1] += 1;
        }
        let mut offset = 0;
        for len in &mut post_offsets {
            offset += *len;
            *len = offset;
        }
        let mut next = post_offsets[..post_offsets.len() - 1].to_vec();
        let mut postings = vec![CompactPosting { doc: 0, weight: 0.0 }; doc_terms.len()];
        for (doc, offsets) in doc_offsets.windows(2).enumerate() {
            for i in offsets[0] as usize..offsets[1] as usize {
                let position = &mut next[doc_terms[i] as usize];
                postings[*position as usize] = CompactPosting { doc: doc as u32, weight: doc_weights[i] };
                *position += 1;
            }
        }
        CompactRelatedness { addresses, addr_to_doc, doc_offsets, doc_terms, doc_weights, post_offsets, postings, text_queries }
    }
}

/// Reusable query storage. Scores and exclusions are valid for the current generation only.
#[derive(Default)]
pub struct CompactScratch {
    scores: Vec<f64>,
    seen_mark: Vec<u32>,
    generation: u32,
    touched: Vec<u32>,
    order: Vec<(u32, f64, usize)>,
}

impl CompactRelatedness {
    #[allow(dead_code)]
    pub fn new(documents: &[(String, String)], keep: usize) -> Self {
        let mut builder = CompactRelatednessBuilder::default();
        for (id, text) in documents {
            builder.push_doc(id.clone(), text);
        }
        builder.finish(keep)
    }

    pub fn from_pretokenized(
        documents: &[TokenizedDoc],
        keep: usize,
        include: impl Fn(&str) -> bool,
    ) -> (Self, usize) {
        let mut builder = CompactRelatednessBuilder::default();
        for doc in documents.iter().filter(|doc| include(&doc.id)) {
            builder.push_terms(doc.id.clone(), doc.terms.iter().cloned());
        }
        let count = builder.total;
        (builder.finish_inner(keep, true), count)
    }

    pub fn rank_text_scored(
        &self,
        text: &str,
        top: usize,
        scratch: &mut CompactScratch,
    ) -> Vec<(String, f64)> {
        let query = self.text_queries.as_ref().expect("text-query index");
        let mut weights = Vec::new();
        for (term, tf) in terms(text) {
            let Some(&tid) = query.term_to_id.get(&term) else { continue };
            let d = query.df[tid as usize] as f64;
            if d < query.count {
                weights.push((tid, (1.0 + (tf as f64).ln()) * (query.count / d).ln()));
            }
        }
        ps_sort(&mut weights, |a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        weights.truncate(query.keep);
        let norm = weights.iter().map(|(_, w)| w * w).sum::<f64>().sqrt();
        let norm = if norm == 0.0 { 1.0 } else { norm };
        self.score(weights.into_iter().map(|(term, weight)| (term, weight / norm)), top, |_| false, scratch)
            .iter().map(|&(doc, score, _)| (self.addresses[doc as usize].clone(), score)).collect()
    }

    pub fn overlap(&self, text: &str, top: usize) -> Vec<String> {
        let query = self.text_queries.as_ref().expect("text-query index");
        let wanted: std::collections::HashSet<_> = terms(text).into_iter()
            .filter_map(|(term, _)| query.term_to_id.get(&term).copied()).collect();
        let mut matches: Vec<_> = query.raw_ranges.iter().enumerate().filter_map(|(doc, range)| {
            let shared = query.raw_terms[range.start as usize..range.end as usize].iter()
                .filter(|term| wanted.contains(*term)).count();
            (shared > 0).then_some((doc, shared))
        }).collect();
        matches.sort_by(|a, b| b.1.cmp(&a.1));
        matches.into_iter().take(top).map(|(doc, _)| self.addresses[doc].clone()).collect()
    }

    #[allow(dead_code)]
    pub fn find(&self, id: &str, top: usize, exclude: impl Fn(&str) -> bool) -> Vec<String> {
        self.find_with_scratch(id, top, exclude, &mut CompactScratch::default())
    }

    pub fn find_with_scratch(
        &self,
        id: &str,
        top: usize,
        exclude: impl Fn(&str) -> bool,
        scratch: &mut CompactScratch,
    ) -> Vec<String> {
        self.rank_with_scratch(id, top, exclude, scratch).iter()
            .map(|&(doc, _, _)| self.addresses[doc as usize].clone()).collect()
    }

    #[cfg(test)]
    fn find_scored(&self, id: &str, top: usize, exclude: impl Fn(&str) -> bool) -> Vec<(String, f64)> {
        self.rank_with_scratch(id, top, exclude, &mut CompactScratch::default()).iter()
            .map(|&(doc, score, _)| (self.addresses[doc as usize].clone(), score)).collect()
    }

    fn rank_with_scratch<'a>(
        &self,
        id: &str,
        top: usize,
        exclude: impl Fn(&str) -> bool,
        scratch: &'a mut CompactScratch,
    ) -> &'a [(u32, f64, usize)] {
        let Some(&doc) = self.addr_to_doc.get(id) else { return &[] };
        let start = self.doc_offsets[doc as usize] as usize;
        let end = self.doc_offsets[doc as usize + 1] as usize;
        let weights = (start..end).map(|i| (self.doc_terms[i], self.doc_weights[i]));
        self.score(weights, top.max(1), |other| other == id || exclude(other), scratch)
    }

    fn score<'a>(
        &self,
        weights: impl Iterator<Item = (u32, f64)>,
        top: usize,
        exclude: impl Fn(&str) -> bool,
        scratch: &'a mut CompactScratch,
    ) -> &'a [(u32, f64, usize)] {
        scratch.scores.resize(self.addresses.len(), 0.0);
        scratch.seen_mark.resize(self.addresses.len(), 0);
        scratch.touched.clear();
        scratch.order.clear();
        // Each query uses an even mark for a scored doc and the preceding odd mark for an exclusion.
        scratch.generation = scratch.generation.wrapping_add(2);
        if scratch.generation == 0 {
            scratch.seen_mark.fill(0);
            scratch.generation = 2;
        }
        let generation = scratch.generation;
        let excluded_mark = generation - 1;

        for (term, weight) in weights {
            let term = term as usize;
            let start = self.post_offsets[term] as usize;
            let end = self.post_offsets[term + 1] as usize;
            for posting in &self.postings[start..end] {
                let add = weight * posting.weight;
                if add == 0.0 {
                    continue;
                }
                let other = posting.doc as usize;
                if scratch.seen_mark[other] != generation {
                    if scratch.seen_mark[other] == excluded_mark {
                        continue;
                    }
                    if exclude(&self.addresses[other]) {
                        scratch.seen_mark[other] = excluded_mark;
                        continue;
                    }
                    scratch.seen_mark[other] = generation;
                    scratch.scores[other] = 0.0;
                    scratch.touched.push(posting.doc);
                }
                scratch.scores[other] += add;
            }
        }

        let scores = &scratch.scores;
        scratch.order.extend(scratch.touched.iter().enumerate().map(|(order, &doc)| {
            (doc, scores[doc as usize], order)
        }));
        let compare = |a: &(u32, f64, usize), b: &(u32, f64, usize)| {
            b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.2.cmp(&b.2))
        };
        if top < scratch.order.len() {
            scratch.order.select_nth_unstable_by(top, compare);
            scratch.order.truncate(top);
        }
        scratch.order.sort_unstable_by(compare);
        &scratch.order
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_matches_legacy_ranking() {
        let mut docs: Vec<(String, String)> = [
            ("search", "universal Ownership OWNERSHIP 剩余控制权 $hidden$ `ignored` [[removed]]"),
            ("revised", "universal ownership obsolete"),
            ("idea", "universal ownership 剩余控制权"),
            ("other", "universal hidden ignored removed"),
            ("revised", "universal control 债务契约"),
            ("debt", "universal control 债务契约"),
            ("common", "universal"),
            ("tie-query", "universal zebra mango"),
            ("input-first", "universal mango"),
            ("encounter-first", "universal zebra"),
            ("duplicate-query", "universal duplicates"),
            ("duplicate-first", "universal discarded"),
            ("duplicate-second", "universal duplicates"),
            ("duplicate-first", "universal duplicates"),
            ("df-query", "universal magnesium lithium"),
            ("df-input-first", "universal magnesium"),
            ("df-rank-first", "universal lithium"),
            ("df-revised", "universal magnesium"),
            ("df-revised", "universal synthetic"),
        ]
        .into_iter()
        .map(|(id, text)| (id.to_owned(), text.to_owned()))
        .collect();
        let tied_words = (0u8..96).map(|i| format!("word{}{}", char::from(b'a' + i / 26), char::from(b'a' + i % 26)));
        docs.push(("cut-query".into(), format!("universal {}", tied_words.clone().collect::<Vec<_>>().join(" "))));
        docs.extend(tied_words.map(|word| (word.clone(), format!("universal {word}"))));

        let compact = CompactRelatedness::new(&docs, 80);
        let legacy = Relatedness::new(&docs, 80);
        let excludes: [fn(&str) -> bool; 3] = [
            |_| false,
            |id| matches!(id, "idea" | "encounter-first" | "revised"),
            |_| true,
        ];
        for id in docs.iter().map(|(id, _)| id.as_str()).chain(["missing"]) {
            for top in [0, 1, 5, 100] {
                for exclude in excludes {
                    assert_eq!(compact.find(id, top, &exclude), legacy.find(id, top, &exclude), "{id} top={top}");
                    let actual = compact.find_scored(id, top, &exclude);
                    let expected = legacy.vectors.get(id).map(|vector| {
                        legacy.score_scored(vector, top.max(1), |other| other == id || exclude(other))
                    }).unwrap_or_default();
                    let bits = |scores: Vec<(String, f64)>| {
                        scores.into_iter().map(|(candidate, score)| (candidate, score.to_bits())).collect::<Vec<_>>()
                    };
                    assert_eq!(bits(actual), bits(expected), "{id} top={top}");
                }
            }
        }
        assert_eq!(compact.find("tie-query", 2, |_| false), vec!["encounter-first", "input-first"]);
        assert_eq!(compact.find("duplicate-query", 2, |_| false), vec!["duplicate-first", "duplicate-second"]);
        assert_eq!(compact.find("df-query", 2, |_| false), vec!["df-rank-first", "df-input-first"]);
        assert_eq!(compact.find("cut-query", 100, |_| false).len(), 80);
        assert!(compact.find("common", 5, |_| false).is_empty());
    }

    #[test]
    fn compact_streams_thousands_of_docs_and_reuses_query_scratch() {
        let mut builder = CompactRelatednessBuilder::default();
        let docs: Vec<_> = (0..5_000).map(|i| {
            let id = format!("book/1|{i:04}");
            let topic = char::from(b'a' + (i % 26) as u8);
            let section = char::from(b'a' + (i % 7) as u8);
            let text = format!("universal topic{topic} section{section} topic{topic}");
            builder.push_doc(id.clone(), &text);
            (id, text)
        }).collect();
        let compact = builder.finish(80);
        let legacy = Relatedness::new(&docs, 80);
        let mut scratch = CompactScratch::default();
        let queries: Vec<_> = docs.iter().step_by(23).take(200).collect();
        let mut first = Vec::with_capacity(queries.len());
        for (i, (id, _)) in queries.iter().copied().enumerate() {
            let exclude = |other: &str| other.ends_with(if i % 2 == 0 { '0' } else { '1' });
            let found = compact.find_with_scratch(id, 5, &exclude, &mut scratch);
            assert_eq!(found.len(), 5, "{id}");
            if i % 13 == 0 {
                assert_eq!(found, legacy.find(id, 5, &exclude), "{id}");
            }
            first.push(found);
        }
        for (i, (id, _)) in queries.iter().copied().enumerate().rev() {
            let exclude = |other: &str| other.ends_with(if i % 2 == 0 { '0' } else { '1' });
            assert_eq!(compact.find_with_scratch(id, 5, exclude, &mut scratch), first[i], "{id}");
        }
    }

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
