use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(FromRow, Debug, Clone, Serialize, Deserialize)]
pub struct BacktestContestList {
    pub id: i32,
    pub contest_serial: i32,
    pub slate_id: i32,
    pub contest_id: String,
}

#[derive(FromRow, Debug, Clone, Serialize, Deserialize)]
pub struct BacktestContestSummaries {
    pub id: i32,
    pub backtest_id: i32,
    pub strategy_id: i32,
    pub slate_id: i32,
    pub contest_id: String,
    pub slate: String,
    pub number_of_games: i32,
    pub max_entries: i32,
    pub total_entries: i32,
    pub entry_fee: f64,
    pub total_prizes: i32,
    pub total_cost: i32,
    pub profit: i32,
    pub roi_percent: f64,
    pub profit_marging_percent: f64,
    pub num_placed_lineups: i32,
    pub our_top_score: f64,
    pub our_top_rank: i32,
    pub total_first_places: i32,
    pub total_top_5: i32,
    pub total_top_10: i32,
    pub total_top_25: i32,
    pub total_top_50: i32,
    pub total_top_100: i32,
}

#[derive(FromRow, Debug, Clone, Serialize, Deserialize)]
pub struct BacktestFiles {
    pub id: i32,
    pub slate_id: i32,
    pub run: i32,
    pub scratched: i32,
    pub duplicate: i32,
    pub game_id: i32,
    pub player_id: i32,
    pub team_id: i32,
    pub opp_id: i32,
    pub pos: String,
    pub salary: i32,
    pub locked: i32,
    pub actual_fp: f64,
}

#[derive(FromRow, Debug, Clone, Serialize, Deserialize)]
pub struct BacktestLineups {
    pub id: i32,
    pub backtest_id: i32,
    pub slate_id: i32,
    pub p1: String,
    pub p2: String,
    pub c: String,
    pub first: String,
    pub second: String,
    pub third: String,
    pub ss: String,
    pub of1: String,
    pub of2: String,
    pub of3: String,
    pub p1_fp: f64,
    pub p2_fp: f64,
    pub c_fp: f64,
    pub first_fp: f64,
    pub second_fp: f64,
    pub third_fp: f64,
    pub ss_fp: f64,
    pub of1_fp: f64,
    pub of2_fp: f64,
    pub of3_fp: f64,
    pub total_fp: f64,
}

#[derive(FromRow, Debug, Clone, Serialize, Deserialize)]
pub struct BacktestLogs {
    pub id: i32,
    pub backtest_id: i32,
    pub slate_id: i32,
    pub log_timestamp: NaiveTime,
    pub error_message: String,
}
