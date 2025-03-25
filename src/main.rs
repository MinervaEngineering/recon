use anyhow::Result;

mod recon;
mod types;
mod utils;

use csv::Writer;
use recon::Recon;

#[tokio::main(flavor = "multi_thread", worker_threads = 30)]
async fn main() -> Result<()> {
    let bt_items = Recon::connect().await?.run().await?;

    let mut wtr = Writer::from_path("backtest_files_normalized.csv")?;
    wtr.serialize(bt_items)?;
    wtr.flush()?;
    Ok(())
}
