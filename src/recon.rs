use anyhow::{Context, Result};
use chrono::{DateTime, FixedOffset, NaiveDate};
use futures::stream::{StreamExt, TryStreamExt};

use super::{types::*, utils::*};

mod api_db;
use api_db::ApiDB;
mod backtest_db;
use backtest_db::BacktestDB;

pub struct Recon {
    api_db: ApiDB,
    bt_db: BacktestDB,
}

impl Recon {
    pub async fn connect() -> Result<Self> {
        Ok(Self {
            api_db: ApiDB::new().await?,
            bt_db: BacktestDB::new().await?,
        })
    }

    pub async fn run(&self) -> Result<Vec<BacktestItems>> {
        self.scan(self.dates().await?).await
    }

    pub async fn dates(&self) -> Result<Vec<QueryDate>> {
        self.bt_db.query_dates().await
    }

    pub async fn scan(&self, dates: Vec<QueryDate>) -> Result<Vec<BacktestItems>> {
        futures::stream::iter(dates)
            .map(|qd| async move { self.recon_db(qd.date).await })
            .buffered(500)
            .try_collect()
            .await
    }

    /// Fetch and update data of all games (and its players) on a specific date.
    async fn recon_db(&self, date: NaiveDate) -> Result<BacktestItems> {
        let mut bt_items = self.bt_db.query_bt_items(&date).await?;

        let mut updates: Vec<Update> = Vec::new();
        let games = self
            .api_db
            .query_games(&date.format("%Y-%m-%d").to_string())
            .await?;

        for (_, coll) in games.into_iter() {
            let datetime = DateTime::parse_from_rfc3339(
                coll.game_data
                    .datetime
                    .date_time
                    .as_ref()
                    .context(anyhow::anyhow!("Failed to get date_time"))?,
            )?
            .with_timezone(&FixedOffset::west_opt(4 * 3600).unwrap());

            // Process players for this game.
            for (player, team) in coll
                .game_data
                .players
                .iter()
                .filter_map(|p| coll.live_data.player(p.1.id))
                .map(|p| (p, coll.game_data.team(coll.live_data.team_id(p.person.id))))
            {
                let normalized_name = normalize_name(&strip_accents(&player.person.full_name));
                let hash = hash_string(&format!(
                    "{}_{}_{}",
                    normalized_name,
                    datetime.time().format("%H:%M:%S"),
                    team.abbreviation
                ));

                // Check if player exists in backtest items using normalized name
                if bt_items.get(hash).is_none() {
                    continue;
                }

                // Compute points based on stats (simplified here; use your logic).
                // Accumulate an update instruction for this player.
                updates.push(Update {
                    hash,
                    normalized_name,
                    team: team.abbreviation.clone(),
                    points: player.points(),
                });
            }
        }

        println!("Processed date: {}", date);
        bt_items.update_day_slice(updates)?;
        Ok(bt_items)
    }
}
