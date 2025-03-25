use chrono::{NaiveDate, NaiveTime};
use sqlx::FromRow;

#[derive(FromRow, Debug, Clone)]
pub struct QueryBacktestFile {
    pub actual_fp: f64,
    pub player_name: String,
    #[sqlx(rename = "dates")]
    pub date: NaiveDate,
    pub game_time: NaiveTime,
    #[sqlx(rename = "teams")]
    pub team: String,
}

#[derive(FromRow, Debug, Clone)]
pub struct QueryDate {
    #[sqlx(rename = "dates")]
    pub date: NaiveDate,
}
