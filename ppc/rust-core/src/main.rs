use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum, ValueHint};
use env_logger;
use log::{error, info};

use ppc_core::{decompress_stream, compress_stream, CodecOptions};

#[derive(Copy, Clone, Debug, ValueEnum)]
enum ForceCodec {
    Auto,
    Static,
    Middle,
}

#[derive(Parser, Debug)]
#[command(name = "ppc")] 
#[command(about = "Hybrid lossless compressor with optional perceptual add-on", long_about = None)]
struct Cli {
    /// Increase verbosity (-v, -vv)
    #[arg(short = 'v', long = "verbose", action = clap::ArgAction::Count)]
    verbose: u8,

    /// Target chunk size in bytes (default 262144)
    #[arg(long = "chunk-target", default_value_t = 262144)]
    chunk_target: usize,

    /// Choose codec: auto|static|middle
    #[arg(long = "force-codec", value_enum, default_value_t = ForceCodec::Auto)]
    force_codec: ForceCodec,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Compress input to output
    C(IoArgs),
    /// Decompress input to output
    D(IoArgs),
}

#[derive(Args, Debug)]
struct IoArgs {
    /// Input file path, or '-' for stdin
    #[arg(value_hint = ValueHint::FilePath)]
    input: String,
    /// Output file path, or '-' for stdout
    #[arg(value_hint = ValueHint::FilePath)]
    output: String,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    init_logging(cli.verbose);

    match &cli.command {
        Commands::C(args) => run_compress(args, &cli),
        Commands::D(args) => run_decompress(args, &cli),
    }
}

fn init_logging(verbosity: u8) {
    let level = match verbosity {
        0 => "info",
        1 => "debug",
        _ => "trace",
    };
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(level)).init();
}

fn run_compress(args: &IoArgs, cli: &Cli) -> Result<()> {
    let mut reader: Box<dyn Read> = if args.input == "-" {
        Box::new(io::stdin())
    } else {
        Box::new(File::open(PathBuf::from(&args.input)).with_context(|| "failed to open input file")?)
    };

    let mut writer: Box<dyn Write> = if args.output == "-" {
        Box::new(io::stdout())
    } else {
        Box::new(File::create(PathBuf::from(&args.output)).with_context(|| "failed to create output file")?)
    };

    let options = CodecOptions {
        chunk_size_target: cli.chunk_target,
    };
    info!("starting compression");
    compress_stream(&mut reader, &mut writer, &options).map_err(|e| {
        error!("compression error: {e}");
        e
    })
}

fn run_decompress(args: &IoArgs, _cli: &Cli) -> Result<()> {
    let mut reader: Box<dyn Read> = if args.input == "-" {
        Box::new(io::stdin())
    } else {
        Box::new(File::open(PathBuf::from(&args.input)).with_context(|| "failed to open input file")?)
    };

    let mut writer: Box<dyn Write> = if args.output == "-" {
        Box::new(io::stdout())
    } else {
        Box::new(File::create(PathBuf::from(&args.output)).with_context(|| "failed to create output file")?)
    };

    let options = CodecOptions::default();
    info!("starting decompression");
    decompress_stream(&mut reader, &mut writer, &options).map_err(|e| {
        error!("decompression error: {e}");
        e
    })
}
