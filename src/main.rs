use anyhow::Result;
use clap::{Parser, Subcommand};

mod archive;
mod crypto;
mod utils;

use archive::{PfsPacker, PfsUnpacker};

#[derive(Parser)]
#[command(author, version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 解包 PFS 档案
    Unpack { path: String },
    /// 打包文件夹到 PFS
    Pack { input: String, output: String },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Unpack { path } => PfsUnpacker::execute(&path),
        Commands::Pack { input, output } => PfsPacker::execute(&input, &output),
    }
}
