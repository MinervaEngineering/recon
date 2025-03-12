use anyhow::Result;
use bigdecimal::BigDecimal;
use bigdecimal::ToPrimitive;
use chrono::{DateTime, FixedOffset, NaiveDate, NaiveTime, Utc, Datelike, Timelike};
use futures::stream::StreamExt;
use mongodb::{
    bson::{doc, Bson, Document},
    Client,
};
use polars::prelude::*;
use std::fs::File;
use sqlx::{postgres::PgPoolOptions, Row};
use std::borrow::Cow;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;


fn strip_accents(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

async fn fetch_backtest_files(pool: &sqlx::PgPool) -> Result<DataFrame> {
    let query = r#"
        SELECT
            backtest_files.actual_fp,
            players.player_name,
            dates.dates,
            games.game_time
        FROM backtest_files
        JOIN slates on backtest_files.slate_id = slates.id
        JOIN dates on slates.date_id = dates.id
        JOIN players ON backtest_files.player_id = players.player_id
        JOIN games ON backtest_files.game_id = games.game_id
    "#;
    // Execute the query to fetch all rows.
    let rows = sqlx::query(query).fetch_all(pool).await?;

    // Pre-allocate vectors for each column.
    let mut player_name: Vec<String> = Vec::with_capacity(rows.len());
    let mut dates: Vec<NaiveDate> = Vec::with_capacity(rows.len());
    let mut game_time: Vec<NaiveTime> = Vec::with_capacity(rows.len());
    let mut actual_fp: Vec<f64> = Vec::with_capacity(rows.len());
    let mut checkfp: Vec<f64> = Vec::with_capacity(rows.len());
    let mut checked: Vec<bool> = Vec::with_capacity(rows.len());

    for row in rows {
        let date: NaiveDate = row.try_get("dates")?;
        let gt: NaiveTime = row.try_get("game_time")?;
        let pn: String = row.try_get("player_name")?;
        let afp_decimal: BigDecimal = row.try_get("actual_fp")?;
        let afp: f64 = afp_decimal.to_f64().ok_or_else(|| anyhow::anyhow!("Could not convert Numeric to f64"))?;
        dates.push(date);
        game_time.push(gt);
        player_name.push(pn);
        actual_fp.push(afp);
        checkfp.push(0.0);
        checked.push(false);
    }

    // Build polars dataframe
    let mut df = DataFrame::new(vec![
        Column::from(Series::new("dates".into(), dates)),
        Column::from(Series::new("game_time".into(), game_time)),
        Column::from(Series::new("player_name".into(), player_name)),
        Column::from(Series::new("actual_fp".into(), actual_fp)),
        Column::from(Series::new("checkfp".into(), checkfp)),
        Column::from(Series::new("checked".into(), checked)),
    ])?;
    let updated_player_names = df
        .column("player_name")?
        .str()?
        .apply(|opt_name| opt_name.map(|name| Cow::Owned(strip_accents(name))))
        .clone();
    df.replace("player_name", updated_player_names.into_series())?;
    Ok(df)
}


#[tokio::main]
async fn main() -> Result<()> {
    // --- Step 1: Connect to PostgreSQL and get Backtest Files ---
    // Create a connection pool to the database.
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect("postgres://postgres:password@localhost:5432/apollo")
        .await?;

    // Fetch the backtest files from the database.
    let mut df_backtest_files = fetch_backtest_files(&pool).await?;

    // --- Step 2: Connect to MongoDB ---
    let client = Client::with_uri_str("mongodb://localhost:27017").await?;

    // Access the first database and collection (mlb_games.2021).
    let coll_games = client.database("mlb_games").collection("2018");

    let mut cursor = coll_games.find(doc!{}).await?;

    // Access the second database and collection (mlb_games_data.2021).
    let coll_games_data = client.database("mlb_games_data").collection("2018");

    // --- Step 3: Process Each Game Document ---
    while let Some(document) = cursor.next().await {
        let document: Document = document?;
        //The document should contain a "games" array
        if let Some(Bson::Array(games)) = document.get("games") {
            // Process each game in the array.
            for game_bson in games {
                // Get the gamePk value.
                if let Bson::Document(game_doc) = game_bson {
                    let game_pk = game_doc.get_i32("gamePk")?;
                    // Look up the corresponding game in the games_data collection.
                    let filter = doc! { "gamePk": game_pk };
                    let document_games_data: Document = match coll_games_data.find_one(filter).await? {
                        Some(doc) => doc,
                        None => {
                            eprintln!("Could not find game data for gamePk: {}", game_pk);
                            continue;
                        },
                    };

                    // Extract players from gameData.players
                    let game_data = document_games_data.get_document("gameData")?;
                    let players_doc = game_data.get_document("players")?;

                    // Convert players doc to a vector of (player_id, Document).
                    let players: Vec<(&str, Document)> = players_doc
                        .iter()
                        .filter_map(|(k, v)| {
                            if let Bson::Document(doc) = v {
                                Some((k.as_str(), doc.clone()))
                            } else {
                                None
                            }
                        })
                        .collect();

                    // Parse the game time from gameData.datetime.dateTime (RFC 3339)
                    let datetime_str = game_data
                        .get_document("datetime")?
                        .get_str("dateTime")?;
                    let dt_utc: DateTime<Utc> = DateTime::parse_from_rfc3339(datetime_str)?.with_timezone(&Utc);

                    // Convert to Eastern Time (using a fixed offset; adjust if needed).
                    let eastern_offset = FixedOffset::west_opt(4 * 3600).unwrap();
                    let dt_eastern = dt_utc.with_timezone(&eastern_offset);

                    // --- Step 5: Access Live Game Data for Players ---
                    let live_data = document_games_data.get_document("liveData")?;
                    let boxscore = live_data.get_document("boxscore")?;
                    let teams = boxscore.get_document("teams")?;
                    let teams_home = teams.get_document("home")?.get_document("players")?;
                    let teams_away = teams.get_document("away")?.get_document("players")?;

                    // Process each player in the game.
                    for (player_id, _) in players.iter() {
                        let player_key = player_id;
                        // Check the home team first, then the away team.
                        let player_game = if teams_home.contains_key(&player_key) {
                            teams_home.get_document(&player_key)?
                        } else if teams_away.contains_key(&player_key) {
                            teams_away.get_document(&player_key)?
                        } else {
                            eprintln!("Could not find player {} in gamePk: {}", player_id, game_pk);
                            continue;
                        };

                        let full_name_raw = player_game
                            .get_document("person")?
                            .get_str("fullName")?;

                        let full_name = strip_accents(full_name_raw);

                        // Check if the player's full name is in the DataFrame.
                        let lazy_df = df_backtest_files.clone().lazy();
                        let filtered_df = lazy_df
                            .filter(col("player_name").eq(lit(full_name.clone())))
                            .collect()?;
                        let name_found = filtered_df.height() > 0;

                        if name_found {
                            let points: f64;
                            let position_code = player_game
                                .get_document("position")?
                                .get_str("code")?;
                            let stats_doc = player_game.get_document("stats")?;
                            if position_code == "1" {
                                match stats_doc.get_document("pitching") {
                                    Ok(stats) if stats.is_empty() => {
                                        points = 0.0;
                                    }
                                    Ok(stats) => {
                                        if !stats.is_empty() {
                                        }
                                        let innings_pitched: &str = stats.get_str("inningsPitched")?;
                                        let innings: f64 = innings_pitched.parse().unwrap_or(0.0);
                                        let full_innings = innings.trunc() as i32;
                                        let partial_innings = ((innings - full_innings as f64) * 10.0).round() as i32;
                                        let hits_allowed = stats.get_i32("hits")? as f64;
                                        let eanred_runs = stats.get_i32("earnedRuns")? as f64;
                                        let walks_allowed = stats.get_i32("baseOnBalls")? as f64;
                                        let complete_game = stats.get_i32("completeGames")? as f64;
                                        let shutout = stats.get_i32("shutouts")? as f64;
                                        let wins = stats.get_i32("wins")? as f64;
                                        let strikeouts = stats.get_i32("strikeOuts")? as f64;
                                        let batters_hit = stats.get_i32("hitBatsmen")? as f64;
                                        points = 2.25 * full_innings as f64
                                            + 0.75 * partial_innings as f64
                                            - 0.6 * hits_allowed
                                            - 2.0 * eanred_runs
                                            - 0.6 * walks_allowed
                                            + 2.5 * complete_game
                                            + 2.5 * shutout
                                            + 4.0 * wins
                                            + 2.0 * strikeouts
                                            - 0.6 * batters_hit;
                                    }
                                    Err(_) => {
                                        points = 0.0;
                                    }
                                }
                            } else {
                                match stats_doc.get_document("batting") {
                                    Ok(stats) if stats.is_empty() => {
                                        points = 0.0;
                                    }
                                    Ok(stats) => {
                                        let runs = stats.get_i32("runs")? as f64;
                                        let doubles = stats.get_i32("doubles")? as f64;
                                        let triples = stats.get_i32("triples")? as f64;
                                        let home_runs = stats.get_i32("homeRuns")? as f64;
                                        let walks = stats.get_i32("baseOnBalls")? as f64;
                                        let intentional_walks = stats.get_i32("intentionalWalks")? as f64;
                                        let hits = stats.get_i32("hits")? as f64;
                                        let stolen_bases = stats.get_i32("stolenBases")? as f64;
                                        let rbi = stats.get_i32("rbi")? as f64;
                                        points = 2.0 * (runs + rbi + walks + intentional_walks)
                                            + 3.0 * (hits - doubles - triples - home_runs)
                                            + 5.0 * doubles
                                            + 8.0 * triples
                                            + 10.0 * home_runs
                                            + 5.0 * stolen_bases;

                                    }
                                    Err(_) => {
                                        points = 0.0;
                                    }
                                }
                            }

                            // --- Step 6: Update the DataFrame ---
                            // We update all rows (from the filtered indices) where the player name matches.
                            // mask
                            // Assuming dt_eastern is your DateTime<FixedOffset>
                            let year = dt_eastern.year();
                            let month = dt_eastern.month();
                            let day = dt_eastern.day();

                            // Format the date as a string just like in your dataframe
                            let date_string = format!("{:04}-{:02}-{:02}", year, month, day);

                            // For time
                            let hour = dt_eastern.hour();
                            let minute = dt_eastern.minute();
                            let second = dt_eastern.second();
                            let time_string = format!("{:02}:{:02}:{:02}", hour, minute, second);

                            // Try string comparison
                            let full_mask = col("player_name").eq(lit(full_name.clone()))
                                .and(col("dates").cast(DataType::String).eq(lit(date_string)))
                                .and(col("game_time").cast(DataType::String).eq(lit(time_string)));

                            let updated_df = df_backtest_files
                                .lazy()
                                .with_columns(vec![
                                    when(full_mask.clone())
                                        .then(lit(points))
                                        .otherwise(col("checkfp"))
                                        .alias("checkfp"),
                                    when(full_mask)
                                        .then(lit(true))
                                        .otherwise(col("checked"))
                                        .alias("checked"),
                                ])
                                .collect()?;
                            df_backtest_files = updated_df;
                            println!("Updated player {} ({})", dt_eastern, full_name.clone());
                        } else {
                            println!(
                                "Player {} ({}) not found in backtest files",
                                dt_eastern, full_name.clone()
                            );
                        }
                    } // end for each player
                }
            }
        }
    }

    // Print the first 5 rows of the dataframe.
    println!("{:?}", df_backtest_files.head(Some(5)));
    let mut file = File::create("backtest_files.csv").unwrap();
    CsvWriter::new(&mut file).finish(&mut df_backtest_files).unwrap();

    Ok(())
}
