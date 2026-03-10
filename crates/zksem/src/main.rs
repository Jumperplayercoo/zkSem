mod adapters;
mod cli;
mod experiments;
mod inputgen;
mod logging;
mod minimize;
mod oracles;
mod paths;
mod transforms;

use clap::Parser;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = cli::Args::parse();
    experiments::runner::run(args).await
}
