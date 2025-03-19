use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub batting: BattingStats,
    pub pitching: PitchingStats,
    pub fielding: FieldingStats,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BattingStats {
    pub games_played: usize,
    pub fly_outs: usize,
    pub ground_outs: usize,
    pub air_outs: usize,
    pub runs: usize,
    pub doubles: usize,
    pub triples: usize,
    pub home_runs: usize,
    pub strike_outs: usize,
    pub base_on_balls: usize,
    pub intentional_walks: usize,
    pub hits: usize,
    pub hit_by_pitch: usize,
    pub at_bats: usize,
    pub caught_stealing: usize,
    pub stolen_bases: usize,
    pub stolen_base_percentage: String,
    pub ground_into_double_play: usize,
    pub ground_into_triple_play: usize,
    pub plate_appearances: usize,
    pub total_bases: usize,
    pub rbi: usize,
    pub left_on_base: usize,
    pub sac_bunts: usize,
    pub sac_flies: usize,
    pub catchers_interference: usize,
    pub pickoffs: usize,
    pub at_bats_per_home_run: String,
    pub pop_outs: String,
    pub line_outs: String,
}

impl BattingStats {
    pub fn points(&self) -> f64 {
        2.0 * (self.runs + self.rbi + self.base_on_balls + self.intentional_walks) as f64
            + 3.0 * (self.hits - self.doubles - self.triples - self.home_runs) as f64
            + 5.0 * self.doubles as f64
            + 8.0 * self.triples as f64
            + 10.0 * self.home_runs as f64
            + 5.0 * self.stolen_bases as f64
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PitchingStats {
    pub games_played: usize,
    pub games_started: usize,
    pub fly_outs: usize,
    pub ground_outs: usize,
    pub air_outs: usize,
    pub runs: usize,
    pub doubles: usize,
    pub triples: usize,
    pub home_runs: usize,
    pub strike_outs: usize,
    pub base_on_balls: usize,
    pub intentional_walks: usize,
    pub hits: usize,
    pub hit_by_pitch: usize,
    pub at_bats: usize,
    pub caught_stealing: usize,
    pub stolen_bases: usize,
    pub stolen_base_percentage: String,
    pub number_of_pitches: usize,
    pub innings_pitched: String,
    pub wins: usize,
    pub losses: usize,
    pub saves: usize,
    pub save_opportunities: usize,
    pub holds: usize,
    pub blown_saves: usize,
    pub earned_runs: usize,
    pub batters_faced: usize,
    pub outs: usize,
    pub games_pitched: usize,
    pub complete_games: usize,
    pub shutouts: usize,
    pub pitches_thrown: usize,
    pub balls: usize,
    pub strikes: usize,
    pub strike_percentage: String,
    pub hit_batsmen: usize,
    pub balks: usize,
    pub wild_pitches: usize,
    pub pickoffs: usize,
    pub rbi: usize,
    pub games_finished: usize,
    pub runs_scored_per9: String,
    pub home_runs_per9: String,
    pub inherited_runners: usize,
    pub inherited_runners_scored: usize,
    pub catchers_interference: usize,
    pub sac_bunts: usize,
    pub sac_flies: usize,
    pub passed_ball: usize,
    pub pop_outs: usize,
    pub line_outs: usize,
}

impl PitchingStats {
    pub fn points(&self) -> f64 {
        let innings: f64 = self.innings_pitched.parse().unwrap_or(0.0);
        let full_innings = innings.trunc();
        let partial_innings = ((innings - full_innings) * 10.0).round();
        2.25 * full_innings + 0.75 * partial_innings
            - 0.6 * self.hits as f64
            - 2.0 * self.earned_runs as f64
            - 0.6 * self.base_on_balls as f64
            + 2.5 * self.complete_games as f64
            + 2.5 * self.shutouts as f64
            + 4.0 * self.wins as f64
            + 2.0 * self.strike_outs as f64
            - 0.6 * self.hit_batsmen as f64
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FieldingStats {
    pub games_started: usize,
    pub caught_stealing: usize,
    pub stolen_bases: usize,
    pub stolen_base_percentage: String,
    pub assists: usize,
    pub put_outs: usize,
    pub errors: usize,
    pub chances: usize,
    pub fielding: String,
    pub passed_ball: usize,
    pub pickoffs: usize,
}
