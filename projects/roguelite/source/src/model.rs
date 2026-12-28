use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagVote {
    pub name: String,
    pub votes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GeneralMetadata {
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub tag_votes: Vec<TagVote>,
    pub median_mins: Option<u32>,
    pub average_mins: Option<u32>,
    pub positive_reviews: Option<u64>,
    pub negative_reviews: Option<u64>,
    pub series: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub mins: u32,
    pub group: String,
    pub why: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub score: Option<u8>,
    pub positive: Option<u8>,
    pub reviews: Option<u64>,
    pub release: Option<String>,
    #[serde(default)]
    pub general: Option<GeneralMetadata>,
}

impl Game {
    pub fn hours(&self) -> f64 {
        f64::from(self.mins) / 60.0
    }

    pub fn playtime(&self) -> String {
        if self.mins == 0 {
            "Unplayed".to_owned()
        } else if self.mins < 60 {
            format!("{} min played", self.mins)
        } else {
            format!("{:.1} h played", self.hours())
        }
    }

    pub fn steam_url(&self) -> String {
        format!("https://store.steampowered.com/app/{}/", self.id)
    }

    pub fn launch_url(&self) -> String {
        format!("steam://run/{}", self.id)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Preferences {
    #[serde(default)]
    pub shortlist: BTreeSet<String>,
    #[serde(default)]
    pub dismissed: BTreeSet<String>,
    #[serde(default)]
    pub completed: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct Library {
    pub games: Vec<Game>,
    pub entries: usize,
    pub label: String,
}

fn default_cap() -> f64 {
    10.0
}

fn default_curiosity() -> String {
    "balanced".to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Filters {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub mood: String,
    #[serde(default)]
    pub play: String,
    #[serde(default)]
    pub sort: String,
    #[serde(default = "default_cap")]
    pub cap: f64,
    /// URL-local roguelite exploration intent; absent v5 URLs mean Balanced.
    #[serde(default = "default_curiosity")]
    pub curiosity: String,
    /// Optional session-only positive reference; never persisted as a preference.
    #[serde(default)]
    pub reference: String,
    /// Optional session-only negative reference; unlike Dismiss, this is temporary.
    #[serde(default)]
    pub avoid: String,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            q: String::new(),
            mood: "all".to_owned(),
            play: "all".to_owned(),
            sort: "match".to_owned(),
            cap: 10.0,
            curiosity: default_curiosity(),
            reference: String::new(),
            avoid: String::new(),
        }
    }
}

impl Filters {
    pub fn sanitised(mut self) -> Self {
        self.q = self.q.trim().chars().take(100).collect();
        if ![
            "all",
            "action",
            "deckbuilder",
            "tactical",
            "quick",
            "coop",
            "adventure",
            "rpg",
            "strategy",
            "puzzle",
            "shooter",
            "cozy",
            "horror",
            "platformer",
            "simulation",
            "story rich",
            "open world",
            "short",
            "deckbuilding",
            "co-op",
            "online co-op",
        ]
        .contains(&self.mood.as_str())
        {
            self.mood = "all".to_owned();
        }
        if !["all", "unplayed", "started", "queue"].contains(&self.play.as_str()) {
            self.play = "all".to_owned();
        }
        if !["match", "rating", "least", "name"].contains(&self.sort.as_str()) {
            self.sort = "match".to_owned();
        }
        if ![2.0, 5.0, 10.0].contains(&self.cap) {
            self.cap = 10.0;
        }
        if !["familiar", "balanced", "surprising"].contains(&self.curiosity.as_str()) {
            self.curiosity = default_curiosity();
        }
        self.reference = self.reference.trim().chars().take(64).collect();
        self.avoid = self.avoid.trim().chars().take(64).collect();
        self
    }

    pub fn base(&self) -> Self {
        Self {
            q: String::new(),
            play: "all".to_owned(),
            sort: "match".to_owned(),
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Evidence {
    pub level: String,
    pub summary: String,
    pub shared: Vec<String>,
    /// Direct, two-hop or semantic-only support; absent when there is no anchor.
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recommendation {
    pub game: Game,
    pub score: u8,
    pub reason: String,
    pub traits: Vec<&'static str>,
    pub anchor_ids: Vec<String>,
    /// Empirical percentile in the eligible, unfiltered result set, not a probability.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percentile: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Evidence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tradeoff: Option<String>,
    #[serde(skip)]
    pub raw_score: f64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize)]
pub struct Neighbour {
    pub id: String,
    pub name: String,
    pub shared: Vec<String>,
    pub semantic: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize)]
pub struct Neighbourhood {
    pub anchor_id: String,
    pub anchor_name: String,
    pub tier: String,
    pub neighbours: Vec<Neighbour>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tier {
    pub name: String,
    pub color: String,
    pub games: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierSnapshot {
    pub version: u8,
    pub tiers: Vec<Tier>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RankedGame {
    pub game: Game,
    pub tier: String,
    pub weight: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Profile {
    pub anchors: Vec<RankedGame>,
    pub leanings: Vec<(String, u8)>,
}
