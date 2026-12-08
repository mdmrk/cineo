#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Context;
use clap::Parser;
use mimalloc::MiMalloc;

#[global_allocator]
static ALLOCATOR: MiMalloc = MiMalloc;

#[derive(Debug, Parser)]
#[command(name = "cineo", version, about = "Cineo media center")]
struct Cli {
    #[arg(short, long, action = clap::ArgAction::Count)]
    verbose: u8,
    #[arg(long)]
    allow_private_network: bool,
    #[arg(long)]
    portable: bool,
    #[arg(long, value_name = "DIR")]
    data_dir: Option<PathBuf>,
    #[arg(long, value_name = "DIR")]
    cache_dir: Option<PathBuf>,
    #[arg(long = "after-update", hide = true)]
    after_update: bool,
    #[arg(value_name = "LINK")]
    link: Option<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let portable = std::env::current_dir()
        .ok()
        .filter(|cwd| cineo_desktop::dirs::is_portable(cli.portable, cwd));
    let installed = if portable.is_some() {
        None
    } else {
        cineo_desktop::dirs::installed()
    };
    let data_dir = cli
        .data_dir
        .clone()
        .or(portable)
        .or_else(|| installed.as_ref().map(|dirs| dirs.state.clone()));
    if let Some(dir) = &data_dir {
        cineo_desktop::panic_log::record_panics(dir);
        if cli.after_update {
            cineo_desktop::instance::wait_until_closed(dir, std::time::Duration::from_secs(10));
        }
        if let Ok(exe) = std::env::current_exe() {
            cineo_desktop::self_update::remove_leftover(&exe);
        }
        if cineo_desktop::instance::forward(dir, cli.link.as_deref()) {
            return ExitCode::SUCCESS;
        }
    }
    cineo_desktop::logging::init(cli.verbose, data_dir.as_deref());
    let cache_dir = installed.map(|dirs| dirs.cache);
    match start(cli, data_dir, cache_dir) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!("{err:#}");
            ExitCode::FAILURE
        }
    }
}

fn start(cli: Cli, data_dir: Option<PathBuf>, cache_dir: Option<PathBuf>) -> anyhow::Result<()> {
    let data_dir = data_dir.context("no home directory; pass --data-dir")?;
    let cache_dir = cli
        .cache_dir
        .or(cache_dir)
        .unwrap_or_else(|| data_dir.join("cache"));
    // Windows releases up to v1.12.10 unpacked libmpv here.
    let _ = std::fs::remove_dir_all(cache_dir.join("libmpv"));
    cineo_desktop::run(cineo_desktop::Options {
        data_dir,
        cache_dir,
        allow_private_network: cli.allow_private_network,
        link: cli.link,
    })
}
