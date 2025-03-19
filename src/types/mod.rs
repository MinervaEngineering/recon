use std::collections::HashMap;

use serde::{Deserialize, Serialize};

mod player;
mod stats;
mod teams;
pub use player::*;
pub use teams::*;

#[derive(Debug, Clone)]
pub struct Update {
    pub full_name: String,
    pub team: String,
    pub time_string: String, // formatted as "HH:MM:SS"
    pub points: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameCollection {
    pub date: String,
    pub total_items: i32,
    pub total_events: i32,
    pub total_games: i32,
    pub total_games_in_progress: i32,
    pub games: Vec<Game>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub game_pk: i32,
    pub game_type: String,
    pub game_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameDataCollection {
    pub live_data: LiveData,
    pub game_data: GameData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameData {
    pub datetime: Datetime,
    pub players: HashMap<String, Player>,
    pub teams: Teams,
}

impl GameData {
    pub fn team(&self, id: usize) -> &TeamsData {
        if self.teams.away.id == id {
            &self.teams.away
        } else {
            &self.teams.home
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Teams {
    pub away: TeamsData,
    pub home: TeamsData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamsData {
    pub id: usize,
    pub name: String,
    pub season: usize,
    pub abbreviation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Datetime {
    pub date_time: Option<String>, // iso time format
    pub original_date: String,     // yyyy-mm-dd
    pub official_date: String,     // yyyy-mm-dd
    pub day_night: Option<String>,
    pub time: Option<String>,
    pub ampm: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveData {
    pub linescore: Linescore,
    pub boxscore: Boxscore,
}

impl LiveData {
    pub fn player(&self, id: usize) -> Option<&BoxscorePlayer> {
        let id = format!("ID{}", id);
        match self.boxscore.teams.home.players.get(&id) {
            Some(p) => Some(p),
            None => self.boxscore.teams.away.players.get(&id),
        }
    }

    pub fn team_id(&self, id: usize) -> usize {
        let id = format!("ID{}", id);
        match self.boxscore.teams.home.players.get(&id) {
            Some(_) => self.boxscore.teams.home.team.id,
            None => self.boxscore.teams.away.team.id,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Linescore {
    pub current_inning: Option<usize>,
    pub current_inning_ordinal: Option<String>,
    pub inning_state: Option<String>,
    pub inning_half: Option<String>,
    pub defense: Option<Defense>,
    pub offense: Option<Offense>,
    pub teams: LinescoreTeams,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Boxscore {
    pub teams: BoxscoreTeams,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dexterity {
    pub code: String,
    pub description: String,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Position {
    pub code: String,
    pub name: String,
    #[serde(rename = "type")]
    pub position_type: String,
    pub abbreviation: String,
}
