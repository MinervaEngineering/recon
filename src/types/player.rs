use serde::{Deserialize, Serialize};

use super::{stats::*, Dexterity, Position};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxscorePlayer {
    pub person: Person,
    pub jersey_number: String,
    pub position: Position,
    pub status: Dexterity,
    pub parent_team_id: usize,
    pub batting_order: String,
    pub stats: Stats,
    pub season_stats: Stats,
    // pub all_positions: Vec<Position>,
}

impl BoxscorePlayer {
    pub fn points(&self) -> f64 {
        if self.position.code == "1" {
            self.stats.pitching.points()
        } else {
            self.stats.batting.points()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: usize,
    pub full_name: String,
    pub link: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonGeneric {
    pub id: usize,
    pub full_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: usize,
    pub full_name: String,
    pub link: String,
    pub first_name: String,
    pub last_name: String,
    pub primary_number: Option<String>,
    pub birth_date: String,
    pub death_date: Option<String>,
    pub current_age: usize,
    pub birth_city: String,
    pub birth_state_province: Option<String>,
    pub birth_country: String,
    pub death_city: Option<String>,
    pub death_state_province: Option<String>,
    pub death_country: Option<String>,
    pub height: String,
    pub weight: usize,
    pub active: Option<bool>,
    pub primary_position: Option<Position>,
    pub use_name: Option<String>,
    pub middle_name: Option<String>,
    pub boxscore_name: Option<String>,
    pub nick_name: Option<String>,
    pub gender: String,
    pub is_player: bool,
    pub is_verified: bool,
    pub draft_year: Option<usize>,
    pub pronunciation: String,
    pub mlb_debut_date: String,
    pub bat_side: Dexterity,
    pub pitch_hand: Dexterity,
    pub name_first_last: String,
    pub name_slug: String,
    pub first_last_name: String,
    pub last_first_name: String,
    pub last_init_name: String,
    pub init_last_name: String,
    #[serde(rename = "fullFMLName")]
    pub full_fml_name: String,
    #[serde(rename = "fullLFMName")]
    pub full_lfm_name: String,
    pub strike_zone_top: f64,
    pub strike_zone_bottom: f64,
}
