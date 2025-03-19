use std::fs::File;

use anyhow::Result;
use polars::prelude::*;

mod recon;
mod types;
mod utils;

use recon::Recon;

#[tokio::main(flavor = "multi_thread", worker_threads = 30)]
async fn main() -> Result<()> {
    let mut df = Recon::connect().await?.run().await?;
    println!("Final DataFrame (first 5 rows):\n{:?}", df.head(Some(5)));

    let mut file = File::create("backtest_files_normalized.csv")?;
    Ok(CsvWriter::new(&mut file).finish(&mut df)?)
}
