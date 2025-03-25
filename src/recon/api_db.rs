use std::collections::HashMap;

use anyhow::Result;
use futures::{stream::StreamExt, TryStreamExt};
use mongodb::{bson::doc, Client};

use super::{GameCollection, GameDataCollection};

pub struct ApiDB(Client);

impl ApiDB {
    pub async fn new() -> Result<Self> {
        Ok(Self(
            Client::with_uri_str("mongodb://localhost:27017").await?,
        ))
    }

    pub async fn query_games(&self, date: &str) -> Result<HashMap<i32, GameDataCollection>> {
        let year = &date[0..4];
        let coll_games_data = self
            .0
            .database("mlb_games_data")
            .collection::<GameDataCollection>(year);

        self.0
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
}
