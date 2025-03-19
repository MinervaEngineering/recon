use std::collections::HashMap;

use anyhow::{Context, Result};
use bigdecimal::{BigDecimal, ToPrimitive};
use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, NaiveTime};
use futures::{stream::StreamExt, TryStreamExt};
use mongodb::{bson::doc, Client};
use polars::prelude::*;
use sqlx::{postgres::PgPoolOptions, PgPool, Row};

use super::{types::*, utils::*};

pub struct Recon {
    pool: PgPool,
    client: Client,
}

impl Recon {
    pub async fn connect() -> Result<Self> {
        let db_url = std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
        Ok(Self {
            pool: PgPoolOptions::new()
                .max_connections(50)
                .acquire_timeout(std::time::Duration::from_secs(30))
                .connect(&db_url)
                .await?,
            client: Client::with_uri_str("mongodb://localhost:27017").await?,
        })
    }

    pub async fn dates(&self) -> Result<Vec<NaiveDate>> {
        get_dates(&self.pool).await
    }

    pub async fn scan(&self, dates: Vec<NaiveDate>) -> Vec<Result<DataFrame>> {
        futures::stream::iter(dates)
            .map(|date| async move { recon_db(&self.pool, &self.client, date).await })
            .buffered(500)
            .collect::<Vec<_>>()
            .await
    }

    pub async fn run(&self) -> Result<DataFrame> {
        let recon_df = self.scan(self.dates().await?).await;

        let lazy_frames = recon_df
            .into_iter()
            .map(|df| df.map(|d| d.lazy()))
            .collect::<Result<Vec<_>>>()?;
        Ok(concat(lazy_frames, UnionArgs::default())?.collect()?)
    }
}

async fn update_day_slice(mut df: DataFrame, updates: &[Update]) -> Result<DataFrame> {
    let mut unchecked: Vec<Update> = Vec::new();
    for upd in updates {
        let filter_key = format!("{}_{}_{}", upd.full_name, upd.time_string, upd.team);
        let filter_hash = hash_string(&filter_key);
        let hash_mask = col("hashed_index").eq(lit(filter_hash.clone()));
        let matching_df = df.clone().lazy().filter(hash_mask.clone()).collect()?;
        if matching_df.height() == 0 {
            unchecked.push(upd.clone());
        }
        df = df.lazy()
            .with_columns(vec![
                when(hash_mask.clone())
                    .then(lit(upd.points))
                    .otherwise(col("checkfp"))
                    .alias("checkfp"),
                when(hash_mask.clone())
                    .then(lit(true))
                    .otherwise(col("checked"))
                    .alias("checked"),
                when(hash_mask.clone())
                    .then(lit(1.0))
                    .otherwise(col("jaro"))
                    .alias("jaro"),
            ])
            .collect()?;
    }
    let df_checked = df
        .clone()
        .lazy()
        .filter(
            col("checked").eq(lit(true))
        )
        .collect()?;
    let mut df_unchecked = df
        .clone()
        .lazy()
        .filter(
            col("checked").eq(lit(false))
        )
        .collect()?;

    let threshold = 0.7;
    for unc in unchecked {
        // println!("Processing unchecked: {:?}", unc);
        let full_name = unc.full_name.to_owned();
        df_unchecked = df_unchecked.lazy()
            .with_column(
                when(col("team").eq(lit(unc.team)))
                    .then(
                        col("normalized_name")
                            .map(
                                move |s: Column| {
                                    // Convert the Series into a Utf8Chunked so we can iterate over &str values.
                                    let utf8 = s.str()?;
                                    // Compute the Jaro-Winkler score for each string.
                                    let scores: Vec<f32> = utf8
                                        .into_iter()
                                        .map(|opt_name| {
                                            // If the value is None, we default to 0.0; otherwise, compute the score.
                                            opt_name.map_or(0.0, |name| strsim::jaro_winkler(name, &full_name) as f32)
                                        })
                                        .collect();
                                    // Return a new Series with the computed scores.
                                    Ok(Some(Column::from(Series::new("jaro".into(), scores))))
                                },
                                GetOutput::from_type(DataType::Float32),
                            )
                            .alias("jaro"),
                    )
                    .otherwise(lit(0.0))
                    .alias("jaro"),
            )
            .with_columns(vec![
                when(col("jaro").gt(lit(threshold)))
                    .then(lit(unc.points))
                    .otherwise(col("checkfp"))
                    .alias("checkfp"),
                when(col("jaro").gt(lit(threshold)))
                    .then(lit(true))
                    .otherwise(col("checked"))
                    .alias("checked"),
            ])
            .collect()?;
    }
    println!("Unchecked: {:?}", df_unchecked.head(Some(10)));
    let combined_df = df_checked.vstack(&df_unchecked)?;
    Ok(combined_df)
}

async fn fetch_backtest_files(pool: &PgPool, date: &NaiveDate) -> Result<DataFrame> {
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
    // Execute the query to fetch all rows.
    let rows = sqlx::query(query).bind(date).fetch_all(pool).await?;

    // Pre-allocate vectors for each column.
    let mut hashed_index: Vec<u64> = Vec::with_capacity(rows.len());
    let mut player_name: Vec<String> = Vec::with_capacity(rows.len());
    let mut teams: Vec<String> = Vec::with_capacity(rows.len());
    let mut dates: Vec<NaiveDate> = Vec::with_capacity(rows.len());
    let mut game_time: Vec<NaiveTime> = Vec::with_capacity(rows.len());
    let mut actual_fp: Vec<f64> = Vec::with_capacity(rows.len());
    let mut checkfp: Vec<f64> = Vec::with_capacity(rows.len());
    let mut checked: Vec<bool> = Vec::with_capacity(rows.len());
    let mut normalized_name: Vec<String> = Vec::with_capacity(rows.len());
    let mut jaro: Vec<f32> = Vec::with_capacity(rows.len());

    for row in rows {
        let date: NaiveDate = row.try_get("dates")?;
        let gt: NaiveTime = row.try_get("game_time")?;
        let pn: String = row.try_get("player_name")?;
        let team: String = row.try_get("teams")?;
        let afp_decimal: BigDecimal = row.try_get("actual_fp")?;
        let afp: f64 = afp_decimal.to_f64().ok_or_else(|| anyhow::anyhow!("Could not convert Numeric to f64"))?;
        let nn = normalize_name(&pn);
        let hi: u64 = hash_string(&format!("{}_{}_{}", nn, gt, team));
        let jaro_score: f32 = 0.0;
        hashed_index.push(hi);
        dates.push(date);
        game_time.push(gt);
        player_name.push(pn);
        teams.push(team);
        actual_fp.push(afp);
        checkfp.push(0.0);
        checked.push(false);
        normalized_name.push(nn);
        jaro.push(jaro_score);
    }

    // Build polars dataframe
    let df = DataFrame::new(vec![
        Column::from(Series::new("hashed_index".into(), hashed_index)),
        Column::from(Series::new("dates".into(), dates)),
        Column::from(Series::new("game_time".into(), game_time)),
        Column::from(Series::new("player_name".into(), player_name)),
        Column::from(Series::new("teams".into(), teams)),
        Column::from(Series::new("normalized_name".into(), normalized_name)),
        Column::from(Series::new("actual_fp".into(), actual_fp)),
        Column::from(Series::new("checkfp".into(), checkfp)),
        Column::from(Series::new("checked".into(), checked)),
        Column::from(Series::new("jaro".into(), jaro)),
    ])?;

    Ok(df)
}

// Execute the query to fetch all rows.
async fn get_dates(pool: &PgPool) -> Result<Vec<NaiveDate>> {
    let query = r#"
        SELECT dates.dates
        FROM dates
    "#;
    Ok(sqlx::query(query)
        .fetch_all(pool)
        .await?
        .iter()
        .map(|r| r.get("dates"))
        .collect())
}

async fn get_games(client: &Client, date: &str) -> Result<HashMap<i32, GameDataCollection>> {
    let year = &date[0..4];
    let coll_games_data = client
        .database("mlb_games_data")
        .collection::<GameDataCollection>(year);

    client
        .database("mlb_games")
        .collection::<GameCollection>(year)
        .find(doc! { "date": date })
        .await?
        .map_ok(|gc| futures::stream::iter(gc.games.into_iter().map(Ok)))
        .try_flatten() // Flattens into a Stream<Item = Result<Game, Error>>
        .and_then(|game| {
            let games_data = coll_games_data.clone();
            async move {
                // Return only if Some(game_data), otherwise filter it out
                Ok(games_data
                    .find_one(doc! { "gamePk": game.game_pk })
                    .await?
                    .map(|doc| (game.game_pk, doc)))
            }
        })
        .filter_map(|res| async { res.transpose() })
        .try_collect::<HashMap<i32, GameDataCollection>>() // Collect into HashMap
        .await
}

async fn recon_db(pool: &PgPool, client: &Client, date: NaiveDate) -> Result<DataFrame> {
    // --- Step 1: Connect to PostgreSQL and get Backtest Files ---
    let mut df_backtest_files = fetch_backtest_files(pool, &date).await?;

    let date_str = format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day());
    let games = get_games(client, &date_str).await?;

    // --- Step 3: Process Each Game Document with Day Slicing ---
    // We'll accumulate updates for each day.
    let mut updates: Vec<Update> = Vec::new();

    for (_, coll) in games.iter() {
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
            .filter_map(|p| coll.live_data.player(p.id))
            .map(|p| (p, coll.game_data.team(coll.live_data.team_id(p.person.id))))
        {
            let full_name = normalize_name(&strip_accents(&player.person.full_name));

            // Check if player exists in our backtest DF. Using normalized name
            let filtered_df = df_backtest_files
                .clone()
                .lazy()
                .filter(col("normalized_name").eq(lit(full_name.clone())))
                .collect()?;
            if filtered_df.height() == 0 {
                continue;
            }

            // Compute points based on stats (simplified here; use your logic).
            // Accumulate an update instruction for this player.
            updates.push(Update {
                full_name,
                team: team.abbreviation.clone(),
                time_string: datetime.time().format("%H:%M:%S").to_string(),
                points: player.points(),
            });
        } // end for each player
    } // end while cursor

    df_backtest_files = update_day_slice(df_backtest_files, &updates).await?;
    println!("Processed date: {}", date);
    Ok(df_backtest_files)
}
