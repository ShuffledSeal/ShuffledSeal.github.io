//! Frozen public-text item embeddings and their precomputed top-five neighbours.
//! No model, tokenizer, network, or runtime training is included in WASM.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Asset {
    schema: String,
    revision: String,
    dimensions: usize,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    scale: f64,
    norm: f64,
    values: Vec<i8>,
}

#[derive(Deserialize)]
struct Audit {
    games: Vec<AuditGame>,
}

#[derive(Deserialize)]
struct AuditGame {
    id: String,
    nearest: Vec<AuditNeighbour>,
}

#[derive(Deserialize)]
struct AuditNeighbour {
    id: String,
}

#[derive(Clone)]
struct Vector {
    scale: f64,
    norm: f64,
    values: Vec<i8>,
}

/// A per-call view can hold either production or entirely synthetic vectors.
#[derive(Clone, Default)]
pub struct SemanticMap {
    vectors: BTreeMap<String, Vector>,
    neighbours: BTreeMap<String, Vec<String>>,
}

impl SemanticMap {
    pub fn from_json(asset: &str, audit: &str) -> Result<Self, String> {
        let asset: Asset = serde_json::from_str(asset).map_err(|error| error.to_string())?;
        if asset.schema != "roguelite-public-semantic-v1"
            || asset.revision != "d8c86521100d3556476a063fc2342036d45c106f"
            || asset.dimensions != 384
        {
            return Err("unsupported semantic asset revision".to_owned());
        }
        let audit: Audit = serde_json::from_str(audit).map_err(|error| error.to_string())?;
        let mut vectors = BTreeMap::new();
        for item in asset.items {
            if item.values.len() != asset.dimensions
                || !item.scale.is_finite()
                || !item.norm.is_finite()
                || item.scale <= 0.0
                || item.norm <= 0.0
                || vectors.contains_key(&item.id)
            {
                return Err("invalid or duplicate semantic vector".to_owned());
            }
            vectors.insert(
                item.id,
                Vector {
                    scale: item.scale,
                    norm: item.norm,
                    values: item.values,
                },
            );
        }
        let neighbours = audit
            .games
            .into_iter()
            .map(|game| {
                (
                    game.id,
                    game.nearest
                        .into_iter()
                        .take(5)
                        .filter(|neighbour| vectors.contains_key(&neighbour.id))
                        .map(|neighbour| neighbour.id)
                        .collect(),
                )
            })
            .collect();
        Ok(Self {
            vectors,
            neighbours,
        })
    }

    pub fn cosine(&self, left: &str, right: &str) -> Option<f64> {
        if left == right {
            return None;
        }
        let (left_id, right_id) = if left <= right {
            (left, right)
        } else {
            (right, left)
        };
        let left = self.vectors.get(left_id)?;
        let right = self.vectors.get(right_id)?;
        let dot = left
            .values
            .iter()
            .zip(&right.values)
            .map(|(a, b)| f64::from(*a) * f64::from(*b))
            .sum::<f64>();
        let cosine = dot * left.scale * right.scale / (left.norm * right.norm);
        cosine.is_finite().then(|| cosine.clamp(-1.0, 1.0))
    }

    pub fn neighbours(&self, id: &str) -> &[String] {
        self.neighbours.get(id).map_or(&[], Vec::as_slice)
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.vectors.len()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.vectors.is_empty()
    }
}

static PRODUCTION: OnceLock<SemanticMap> = OnceLock::new();

pub fn production() -> &'static SemanticMap {
    PRODUCTION.get_or_init(|| {
        SemanticMap::from_json(
            include_str!("../data/semantic-embeddings.json"),
            include_str!("../evaluation/semantic-neighbours.json"),
        )
        .expect("checked-in public semantic assets must be valid")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_vectors_are_quantized_finite_and_have_no_self_neighbours() {
        let map = production();
        assert_eq!(map.len(), 170);
        for game in &map.vectors {
            assert_eq!(game.1.values.len(), 384);
            assert!(game.1.values.iter().all(|value| *value != i8::MIN));
            assert!(!map.neighbours(game.0).contains(game.0));
            assert_eq!(map.cosine(game.0, game.0), None);
        }
        assert!(map.cosine("646570", "2868840").unwrap() > 0.70);
        assert!(map.cosine("646570", "missing").is_none());
    }

    #[test]
    fn cosine_is_symmetric_and_deterministic() {
        let map = production();
        for (left, right) in [("646570", "2868840"), ("250900", "1794680")] {
            assert_eq!(map.cosine(left, right), map.cosine(right, left));
            assert_eq!(map.cosine(left, right), map.cosine(left, right));
        }
    }
}
