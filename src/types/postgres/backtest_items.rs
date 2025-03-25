use std::collections::HashMap;

use anyhow::Result;
use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};

use super::{utils, QueryBacktestFile, Update};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestItems(pub HashMap<u64, BacktestItem>);

impl BacktestItems {
    const JARO_THRESHOLD: f64 = 0.7;

    pub fn get(&self, hash: u64) -> Option<&BacktestItem> {
        self.0.get(&hash)
    }

    /// Updates day of games with a list of currated updates.
    pub fn update_day_slice(&mut self, updates: Vec<Update>) -> Result<()> {
        let unchecked: Vec<Update> = updates
            .into_iter()
            .flat_map(|upd| {
                if let Some(bi) = self.0.get_mut(&upd.hash) {
                    bi.checkfp.get_or_insert(upd.points);
                    bi.jaro.get_or_insert(1.0);
                    None
                } else {
                    Some(upd)
                }
            })
            .collect();

        for upd in unchecked {
            self.0
                .iter_mut()
                .filter(|(_, i)| i.checkfp.is_none())
                .filter(|(_, i)| i.team == upd.team)
                .filter(|(_, i)| i.jaro.is_some_and(|j| j > Self::JARO_THRESHOLD))
                .for_each(|(_, i)| {
                    i.jaro = Some(strsim::jaro_winkler(
                        &i.normalized_name,
                        &upd.normalized_name,
                    ));
                    i.checkfp = Some(upd.points);
                });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestItem {
    pub player_name: String,
    pub team: String,
    pub date: NaiveDate,
    pub game_time: NaiveTime,
    pub normalized_name: String,
    pub actual_fp: f64,
    pub checkfp: Option<f64>,
    pub jaro: Option<f64>,
}

impl From<QueryBacktestFile> for (u64, BacktestItem) {
    fn from(value: QueryBacktestFile) -> Self {
        let nn = utils::normalize_name(&value.player_name);
        (
            utils::hash_string(&format!("{}_{}_{}", nn, value.game_time, value.team)),
            BacktestItem {
                date: value.date,
                game_time: value.game_time,
                player_name: value.player_name,
                team: value.team,
                actual_fp: value.actual_fp,
                normalized_name: nn,
                checkfp: None,
                jaro: None,
            },
        )
    }
}
