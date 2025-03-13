use anyhow::Result;
use bigdecimal::{BigDecimal, ToPrimitive};
use chrono::{DateTime, FixedOffset, NaiveDate, NaiveTime, Utc, Datelike};
use futures::stream::StreamExt;
use mongodb::{
    bson::{doc, Bson, Document},
    Client,
};
use polars::prelude::*;
use std::fs::File;
use sqlx::{postgres::PgPoolOptions, Row};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use strsim::jaro_winkler;
use regex::Regex;

// Strip accents from a string.
fn strip_accents(s: &str) -> String {
    s.nfd().filter(|c| !is_combining_mark(*c)).collect()
}

// Normalize a name by lowercasing and removing punctuation and extra spaces.
fn normalize_name(name: &str) -> String {
    // Lowercase the name.
    let lower = name.to_lowercase();

    // Remove punctuation and extra spaces.
    let re = Regex::new(r"[.-]").unwrap();
    let no_punct = re.replace_all(&lower, " ");
    //Trim and collapse whitespace.
    no_punct.split_whitespace().collect::<Vec<&str>>().join(" ")
}

// Returns true if two names are similar enough.
fn names_match(name1: &str, name2: &str) -> bool {
    let norm1 = normalize_name(name1);
    let norm2 = normalize_name(name2);
    let similarity = jaro_winkler(&norm1, &norm2);
    // threshold to be adjusted as needed
    similarity >= 0.9
}


// Hash a string to a u64 value.
fn hash_string(s: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    s.hash(&mut hasher);
    hasher.finish()
}

#[derive(Debug)]
struct Update {
    full_name: String,
    time_string: String, // formatted as "HH:MM:SS"
    points: f64,
}

/// Given the full DataFrame, the target day, and a list of update instructions for that day,
/// filter the day's slice, apply the updates, and then merge the updated slice back into the full DF.
fn update_day_slice(df: DataFrame, target_date: NaiveDate, updates: &[Update]) -> Result<DataFrame> {
    // Convert the target date into the same string format as stored in your DF.
    // (Assuming your DF's "dates" column casts to a string in "YYYY-MM-DD" format.)
    let date_string = format!("{:04}-{:02}-{:02}", target_date.year(), target_date.month(), target_date.day());
    
    // Build a mask to select rows for the target day.
    let mask = col("dates").cast(DataType::String).eq(lit(date_string.clone()));
    // Extract the day's slice.
    let df_day = df.clone().lazy().filter(mask.clone()).collect()?;
    
    // Process each update for that day.
    // For each update, update the day's DataFrame using a lazy conditional update.
    let mut updated_day = df_day;
    for upd in updates {
        let filter_key = format!("{}_{}_{}", upd.full_name, date_string, upd.time_string);
        let filter_hash = hash_string(&filter_key);
        let hash_mask = col("hashed_index").eq(lit(filter_hash.clone()));
        updated_day = updated_day.lazy()
            .with_columns(vec![
                when(hash_mask.clone())
                    .then(lit(upd.points))
                    .otherwise(col("checkfp"))
                    .alias("checkfp"),
                when(hash_mask.clone())
                    .then(lit(true))
                    .otherwise(col("checked"))
                    .alias("checked"),
            ])
            .collect()?;
    }
    // Remove the original day's rows from the full DF.
    let remaining = df.lazy().filter(not(mask)).collect()?;
    // Merge the updated day's slice with the remaining rows.
    let merged = remaining.vstack(&updated_day)?;
    println!("Updated Date: {}", date_string);
    Ok(merged)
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
    let mut hashed_index: Vec<u64> = Vec::with_capacity(rows.len());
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
        let hi: u64 = hash_string(&format!("{}_{}_{}", pn, date, gt));
        hashed_index.push(hi);
        dates.push(date);
        game_time.push(gt);
        player_name.push(pn);
        actual_fp.push(afp);
        checkfp.push(0.0);
        checked.push(false);
    }

    // Build polars dataframe
    let df = DataFrame::new(vec![
        Column::from(Series::new("hashed_index".into(), hashed_index)),
        Column::from(Series::new("dates".into(), dates)),
        Column::from(Series::new("game_time".into(), game_time)),
        Column::from(Series::new("player_name".into(), player_name)),
        Column::from(Series::new("actual_fp".into(), actual_fp)),
        Column::from(Series::new("checkfp".into(), checkfp)),
        Column::from(Series::new("checked".into(), checked)),
    ])?;

    Ok(df)
}

async fn follow_up_recon() -> Result<DataFrame>{
    // For now, we'll grab the CSV file we just wrote and read it back in.
    // In your actual code, you'd use the DataFrame passed in as an argument.
    // This is just to skip the previous steps for the sake of development time.
    let mut df = CsvReadOptions::default()
        .with_has_header(true)
        .with_parse_options(CsvParseOptions::default().with_try_parse_dates(true))
        .try_into_reader_with_file_path(Some("backtest_files.csv".into()))?
        .finish()?;

    // Get the player_name column as a Series
    let player_names = df.column("player_name")?;
    let dates = df.column("dates")?;
    let game_time = df.column("game_time")?;
    
    // Create a Vec to hold normalized names
    let mut normalized_names: Vec<String> = Vec::with_capacity(player_names.len());
    let mut hashed_index: Vec<u64> = Vec::with_capacity(player_names.len());
    
    // Loop through each name and normalize it
    for i in 0..df.height() {
        let player_name = player_names.get(i).unwrap().to_string();
        let player_name = player_name.trim_matches('"').to_string();
        let game_time = game_time.get(i).unwrap().to_string();
        let dates = dates.get(i).unwrap().to_string();
        let normalized_name = normalize_name(&player_name);
        normalized_names.push(normalized_name.clone());
        hashed_index.push(hash_string(&format!("{}_{}_{}", normalized_name, dates, game_time)));
    }
    
    // Create a new Series from the normalized names
    let normalized_series = Column::from(Series::new("normalized_name".into(), normalized_names));
    let hashed_series = Column::from(Series::new("hashed_index".into(), hashed_index));
    
    df.hstack_mut(&[normalized_series, hashed_series])?;

    Ok(df)
}


async fn recon_db() -> Result<()> {
    // --- Step 1: Connect to PostgreSQL and get Backtest Files ---
    // let pool = PgPoolOptions::new()
    //    .max_connections(5)
    //    .connect("postgres://postgres:password@localhost:5432/apollo")
    //    .await?;
    // let mut df_backtest_files = fetch_backtest_files(&pool).await?;
    // (fetch_backtest_files builds the DF and also strips accents from player_name.)

    let mut df_backtest_files = follow_up_recon().await?;

    // --- Step 2: Connect to MongoDB ---
    let client = Client::with_uri_str("mongodb://localhost:27017").await?;

    let years = vec!["2018", "2019", "2020", "2021", "2022", "2023", "2024"];
    for year in &years {
        let coll_games = client.database("mlb_games").collection(year);
        let mut cursor = coll_games.find(doc!{}).await?;
        let coll_games_data = client.database("mlb_games_data").collection(year);

        // --- Step 3: Process Each Game Document with Day Slicing ---
        // We'll accumulate updates for each day.
        let mut current_date: Option<NaiveDate> = None;
        let mut updates: Vec<Update> = Vec::new();

        while let Some(document) = cursor.next().await {
            let document: Document = document?;
            if let Some(Bson::Array(games)) = document.get("games") {
                for game_bson in games {
                    if let Bson::Document(game_doc) = game_bson {
                        let game_pk = game_doc.get_i32("gamePk")?;
                        let filter = doc! { "gamePk": game_pk };
                        let document_games_data: Document = match coll_games_data.find_one(filter).await? {
                            Some(doc) => doc,
                            None => {
                                eprintln!("Could not find game data for gamePk: {}", game_pk);
                                continue;
                            }
                        };

                        let game_data = document_games_data.get_document("gameData")?;
                        let datetime_str = game_data.get_document("datetime")?.get_str("dateTime")?;
                        let dt_utc: DateTime<Utc> = DateTime::parse_from_rfc3339(datetime_str)?.with_timezone(&Utc);
                        let eastern_offset = FixedOffset::west_opt(4 * 3600).unwrap();
                        let dt_eastern = dt_utc.with_timezone(&eastern_offset);
                        let game_date = dt_eastern.date_naive();  // current game’s day

                        // Check if we're still processing the same day.
                        if let Some(prev_date) = current_date {
                            if prev_date != game_date {
                                // The day changed. Process updates for the previous day.
                                df_backtest_files = update_day_slice(df_backtest_files, prev_date, &updates)?;
                                updates.clear();
                                current_date = Some(game_date);
                            }
                        } else {
                            current_date = Some(game_date);
                        }

                        // Process players for this game.
                        let players_doc = game_data.get_document("players")?;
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

                        let live_data = document_games_data.get_document("liveData")?;
                        let boxscore = live_data.get_document("boxscore")?;
                        let teams = boxscore.get_document("teams")?;
                        let teams_home = teams.get_document("home")?.get_document("players")?;
                        let teams_away = teams.get_document("away")?.get_document("players")?;

                        for (player_id, _) in players.iter() {
                            let player_key = player_id; // already a &str
                            let player_game = if teams_home.contains_key(&player_key) {
                                teams_home.get_document(&player_key)?
                            } else if teams_away.contains_key(&player_key) {
                                teams_away.get_document(&player_key)?
                            } else {
                                continue;
                            };

                            let full_name_raw = player_game.get_document("person")?.get_str("fullName")?;
                            let full_name_stripped = strip_accents(full_name_raw);
                            let full_name = normalize_name(&full_name_stripped);

                            // Check if player exists in our backtest DF. Using normalized name
                            let lazy_df = df_backtest_files.clone().lazy();
                            let filtered_df = lazy_df.filter(col("normalized_name").eq(lit(full_name.clone()))).collect()?;
                            if filtered_df.height() == 0 {
                                continue;
                            }

                            // Compute points based on stats (simplified here; use your logic).
                            let points: f64;
                            let position_code = player_game.get_document("position")?.get_str("code")?;
                            let stats_doc = player_game.get_document("stats")?;
                            if position_code == "1" {
                                // Pitching stats.
                                match stats_doc.get_document("pitching") {
                                    Ok(stats) if stats.is_empty() => points = 0.0,
                                    Ok(stats) => {
                                        let innings_pitched: &str = stats.get_str("inningsPitched")?;
                                        let innings: f64 = innings_pitched.parse().unwrap_or(0.0);
                                        let full_innings = innings.trunc() as i32;
                                        let partial_innings = ((innings - full_innings as f64) * 10.0).round() as i32;
                                        let hits_allowed = stats.get_i32("hits")? as f64;
                                        let earned_runs = stats.get_i32("earnedRuns")? as f64;
                                        let walks_allowed = stats.get_i32("baseOnBalls")? as f64;
                                        let complete_game = stats.get_i32("completeGames")? as f64;
                                        let shutout = stats.get_i32("shutouts")? as f64;
                                        let wins = stats.get_i32("wins")? as f64;
                                        let strikeouts = stats.get_i32("strikeOuts")? as f64;
                                        let batters_hit = stats.get_i32("hitBatsmen")? as f64;
                                        points = 2.25 * full_innings as f64
                                            + 0.75 * partial_innings as f64
                                            - 0.6 * hits_allowed
                                            - 2.0 * earned_runs
                                            - 0.6 * walks_allowed
                                            + 2.5 * complete_game
                                            + 2.5 * shutout
                                            + 4.0 * wins
                                            + 2.0 * strikeouts
                                            - 0.6 * batters_hit;
                                    },
                                    Err(_) => points = 0.0,
                                }
                            } else {
                                // Batting stats.
                                match stats_doc.get_document("batting") {
                                    Ok(stats) if stats.is_empty() => points = 0.0,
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
                                    },
                                    Err(_) => points = 0.0,
                                }
                            }

                            // Accumulate an update instruction for this player.
                            let upd = Update {
                                full_name: full_name.clone(),
                                time_string: dt_eastern.time().format("%H:%M:%S").to_string(),
                                points,
                            };
                            updates.push(upd);
                        } // end for each player
                    } // end if game_doc
                } // end for each game in the document
            }
        } // end while cursor
        // After processing all games, process any remaining updates.
        if let Some(last_date) = current_date {
            df_backtest_files = update_day_slice(df_backtest_files, last_date, &updates)?;
        }
    }

    // Write the final updated DataFrame to CSV.
    println!("Final DataFrame (first 5 rows):\n{:?}", df_backtest_files.head(Some(5)));
    let mut file = File::create("backtest_files_normalized.csv")?;
    CsvWriter::new(&mut file).finish(&mut df_backtest_files).unwrap();
    
    Ok(())
}


#[tokio::main]
async fn main() -> Result<()> {
    recon_db().await?;
    Ok(())
}
