use anyhow::{Context, Result};
use chrono::NaiveDate;
use sqlx::{postgres::PgPoolOptions, PgPool};

use super::{BacktestItem, BacktestItems, QueryBacktestFile, QueryDate};

pub struct BacktestDB(PgPool);

impl BacktestDB {
    pub async fn new() -> Result<Self> {
        let db_url = std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
        Ok(Self(
            PgPoolOptions::new()
                .max_connections(50)
                .acquire_timeout(std::time::Duration::from_secs(30))
                .connect(&db_url)
                .await?,
        ))
    }

    pub async fn query_bt_items(&self, date: &NaiveDate) -> Result<BacktestItems> {
        let query = r#"
        SELECT
            backtest_files.actual_fp,
            players.player_name,
            dates.dates,
            games.game_time,
            teams.teams
        FROM backtest_files
        JOIN slates on backtest_files.slate_id = slates.id
        JOIN dates on slates.date_id = dates.id
        JOIN players ON backtest_files.player_id = players.player_id
        JOIN games ON backtest_files.game_id = games.game_id
        JOIN teams ON backtest_files.team_id = teams.id
        WHERE dates.dates = $1
    "#;
        Ok(BacktestItems(
            sqlx::query_as::<_, QueryBacktestFile>(query)
                .bind(date)
                .fetch_all(&self.0)
                .await?
                .into_iter()
                .map(<(u64, BacktestItem)>::from)
                .collect(),
        ))
    }

    // Execute the query to fetch all rows.
    pub async fn query_dates(&self) -> Result<Vec<QueryDate>> {
        Ok(
            sqlx::query_as::<_, QueryDate>("SELECT dates.dates FROM dates")
                .fetch_all(&self.0)
                .await?,
        )
    }
}
