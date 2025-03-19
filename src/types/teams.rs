use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::{BoxscorePlayer, PersonGeneric};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinescoreTeams {
    pub away: TeamLinescoreData,
    pub home: TeamLinescoreData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxscoreTeams {
    pub away: TeamBoxscoreData,
    pub home: TeamBoxscoreData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamLinescoreData {
    pub runs: usize,
    pub hits: usize,
    pub errors: usize,
    pub left_on_base: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamBoxscoreData {
    pub team: TeamGeneric,
    pub players: HashMap<String, BoxscorePlayer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Defense {
    pub pitcher: Option<PersonGeneric>,
    pub catcher: Option<PersonGeneric>,
    pub first: Option<PersonGeneric>,
    pub second: Option<PersonGeneric>,
    pub third: Option<PersonGeneric>,
    pub shortstop: Option<PersonGeneric>,
    pub left: Option<PersonGeneric>,
    pub center: Option<PersonGeneric>,
    pub right: Option<PersonGeneric>,
    pub batter: Option<PersonGeneric>,
    pub on_deck: Option<PersonGeneric>,
    pub in_hole: Option<PersonGeneric>,
    pub batting_order: Option<usize>,
    pub team: Option<TeamGeneric>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offense {
    pub batter: Option<PersonGeneric>,
    pub on_deck: Option<PersonGeneric>,
    pub in_hole: Option<PersonGeneric>,
    pub pitcher: Option<PersonGeneric>,
    pub batting_order: Option<usize>,
    pub team: Option<TeamGeneric>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamGeneric {
    pub id: usize,
    pub name: String,
}
