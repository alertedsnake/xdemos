use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Args {
    /// timeout
    #[arg(short, long, default_value = "60")]
    pub timeout: u64,

    /// geometry
    #[arg(long, default_value = "1280x720")]
    pub geometry: String,

    /// load hacks from a file
    #[arg(long)]
    pub hacks: Option<String>,

    /// randomize hacks
    #[arg(long)]
    pub randomize: bool,

    /// run a specific hack
    pub hack: Vec<String>,
}
