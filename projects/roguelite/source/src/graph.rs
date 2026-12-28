//! Bounded deterministic item graph. No user-item collaborative edges are invented.

use crate::model::Game;
use crate::recommender::FeatureSpace;
use crate::semantic::SemanticMap;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_DEGREE: usize = 8;
const MAX_POSTING_SIZE: usize = 48;
const MIN_EDGE: f64 = 0.20;

#[derive(Clone, Debug)]
pub struct Edge {
    pub other: usize,
    pub similarity: f64,
}

#[derive(Default)]
pub struct ItemGraph {
    adjacency: Vec<Vec<Edge>>,
}

impl ItemGraph {
    pub(crate) fn build(
        games: &[Game],
        features: &FeatureSpace,
        semantic: &SemanticMap,
        enabled: bool,
        use_semantic: bool,
    ) -> Self {
        if !enabled || games.is_empty() {
            return Self {
                adjacency: vec![Vec::new(); games.len()],
            };
        }
        let ids = games
            .iter()
            .map(|game| game.id.as_str())
            .collect::<Vec<_>>();
        let index = ids
            .iter()
            .enumerate()
            .map(|(index, id)| (*id, index))
            .collect::<BTreeMap<_, _>>();
        let mut pairs = BTreeSet::<(usize, usize)>::new();
        let mut postings = BTreeMap::<&'static str, Vec<usize>>::new();
        for position in 0..games.len() {
            for feature in features.of(position) {
                postings.entry(feature).or_default().push(position);
            }
        }
        // Broad common features still affect cosine, but cannot alone generate
        // a dense quadratic candidate matrix in the browser.
        for posting in postings
            .values()
            .filter(|posting| posting.len() <= MAX_POSTING_SIZE)
        {
            for (offset, left) in posting.iter().enumerate() {
                for right in &posting[offset + 1..] {
                    pairs.insert((*left.min(right), *left.max(right)));
                }
            }
        }
        if use_semantic {
            for (left, id) in ids.iter().enumerate() {
                for neighbour in semantic.neighbours(id) {
                    if let Some(right) = index.get(neighbour.as_str()).copied() {
                        if left != right {
                            pairs.insert((left.min(right), left.max(right)));
                        }
                    }
                }
            }
        }

        let mut candidates = Vec::new();
        for (left, right) in pairs {
            let mut similarity = features.similarity(left, right);
            if use_semantic {
                let semantic_similarity = semantic
                    .cosine(ids[left], ids[right])
                    .unwrap_or(0.0)
                    .max(0.0);
                // Semantics refine mechanics; on their own they are deliberately
                // too weak to become a high-confidence mechanical relationship.
                similarity = if similarity > 0.0 {
                    0.90 * similarity + 0.10 * semantic_similarity
                } else {
                    0.04 * semantic_similarity
                };
            }
            let shared = features.shared(left, right);
            let distinctive = shared
                .iter()
                .any(|feature| features.is_distinctive(feature));
            let curated = features.has_curated(games, left, right);
            if similarity >= MIN_EDGE && (curated || distinctive || shared.len() >= 2) {
                candidates.push((left, right, similarity));
            }
        }
        candidates.sort_by(|(left_a, right_a, score_a), (left_b, right_b, score_b)| {
            score_b
                .total_cmp(score_a)
                .then_with(|| ids[*left_a].cmp(ids[*left_b]))
                .then_with(|| ids[*right_a].cmp(ids[*right_b]))
        });
        let mut adjacency = vec![Vec::new(); games.len()];
        for (left, right, similarity) in candidates {
            if adjacency[left].len() >= MAX_DEGREE || adjacency[right].len() >= MAX_DEGREE {
                continue;
            }
            adjacency[left].push(Edge {
                other: right,
                similarity,
            });
            adjacency[right].push(Edge {
                other: left,
                similarity,
            });
        }
        for edges in &mut adjacency {
            edges.sort_by(|left, right| {
                right
                    .similarity
                    .total_cmp(&left.similarity)
                    .then_with(|| ids[left.other].cmp(ids[right.other]))
            });
        }
        Self { adjacency }
    }

    pub fn neighbours(&self, index: usize) -> &[Edge] {
        self.adjacency.get(index).map_or(&[], Vec::as_slice)
    }

    pub fn edge(&self, left: usize, right: usize) -> Option<f64> {
        self.neighbours(left)
            .iter()
            .find(|edge| edge.other == right)
            .map(|edge| edge.similarity)
    }

    /// Best two-edge path. The result is attenuated and can never exceed a
    /// modest direct match; no recursive or unbounded graph walk is performed.
    pub fn two_hop(
        &self,
        anchor: usize,
        candidate: usize,
        curiosity: &str,
    ) -> Option<(f64, usize)> {
        if anchor == candidate || curiosity == "familiar" {
            return None;
        }
        let (attenuation, cap) = if curiosity == "surprising" {
            (0.60, 0.42)
        } else {
            (0.45, 0.32)
        };
        let mut best: Option<(f64, usize)> = None;
        for first in self.neighbours(anchor) {
            if first.other == candidate {
                continue;
            }
            let Some(second) = self.edge(first.other, candidate) else {
                continue;
            };
            let score = (first.similarity * second * attenuation).min(cap);
            if score < 0.08 {
                continue;
            }
            if best.is_none_or(|(best_score, best_bridge)| {
                score > best_score || (score == best_score && first.other < best_bridge)
            }) {
                best = Some((score, first.other));
            }
        }
        best
    }

    #[allow(dead_code)]
    pub fn edge_count(&self) -> usize {
        self.adjacency.iter().map(Vec::len).sum::<usize>() / 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_is_bounded_symmetric_and_repeatable() {
        let games: Vec<Game> =
            serde_json::from_str(include_str!("../data/catalogue.json")).unwrap();
        let features = FeatureSpace::new(&games, true);
        let semantic = crate::semantic::production();
        let graph = ItemGraph::build(&games, &features, semantic, true, true);
        let repeat = ItemGraph::build(&games, &features, semantic, true, true);
        assert!(graph.edge_count() > 40);
        assert!(graph.edge_count() <= games.len() * MAX_DEGREE / 2);
        for left in 0..games.len() {
            assert!(graph.neighbours(left).len() <= MAX_DEGREE);
            assert_eq!(graph.neighbours(left).len(), repeat.neighbours(left).len());
            for edge in graph.neighbours(left) {
                assert_ne!(edge.other, left);
                assert_eq!(graph.edge(edge.other, left), Some(edge.similarity));
                let duplicate = repeat.edge(left, edge.other).unwrap();
                assert_eq!(duplicate, edge.similarity);
                if let Some((score, bridge)) = graph.two_hop(left, edge.other, "balanced") {
                    assert!((0.08..=0.32).contains(&score));
                    assert_ne!(bridge, left);
                    assert_ne!(bridge, edge.other);
                }
                assert_eq!(graph.two_hop(left, edge.other, "familiar"), None);
            }
        }
    }
}
