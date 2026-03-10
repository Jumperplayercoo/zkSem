use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser, Debug)]
#[command(
    name = "zksem",
    version,
    about = "zkSem: semantic fuzzing for zero-knowledge circuits"
)]
pub struct Args {
    #[command(subcommand)]
    pub cmd: Command,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
#[value(rename_all = "snake_case")]
pub enum MetamorphicScope {
    PassFail,
    PublicIo,
    FullWitness,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Run fuzzing on a single circuit
    Fuzz {
        /// Path to .circom file
        #[arg(long)]
        circuit: String,

        /// Time budget in seconds
        #[arg(long = "budget_sec", default_value_t = 60)]
        budget_sec: u64,

        /// RNG seed
        #[arg(long, default_value_t = 1)]
        seed: u64,

        /// Enable metamorphic testing
        #[arg(long, default_value_t = false)]
        metamorphic: bool,

        /// Metamorphic comparison scope
        #[arg(long = "metamorphic_scope", default_value = "full_witness")]
        metamorphic_scope: MetamorphicScope,

        /// Maximum number of test cases
        #[arg(long = "max_tests", default_value_t = 1000)]
        max_tests: u64,

        /// Timeout per pipeline stage (compile/witness/check), in milliseconds
        #[arg(long = "timeout_ms", default_value_t = 30000)]
        timeout_ms: u64,

        /// Enable DDMin-style failing input minimization for unique dynamic failures
        #[arg(long, default_value_t = false)]
        minimize: bool,

        /// Optional path to an input template JSON file (will be mutated later)
        #[arg(long)]
        input: Option<String>,
    },

    /// Re-run a saved reproducer folder
    Reproduce {
        /// Path to reproducer directory
        #[arg(long)]
        dir: String,
    },

    /// Validate detection expectations from a manifest + expected specs
    Validate {
        /// Path to validation manifest CSV
        #[arg(long)]
        manifest: String,

        /// Directory containing expected JSON specs
        #[arg(
            long = "expected_dir",
            default_value = "benchmarks/bug_tracker/expected"
        )]
        expected_dir: String,

        /// Time budget in seconds per case
        #[arg(long = "budget_sec", default_value_t = 2)]
        budget_sec: u64,

        /// RNG seed per case
        #[arg(long, default_value_t = 1)]
        seed: u64,

        /// Maximum tests per case
        #[arg(long = "max_tests", default_value_t = 64)]
        max_tests: u64,

        /// Timeout per stage in milliseconds
        #[arg(long = "timeout_ms", default_value_t = 30000)]
        timeout_ms: u64,

        /// Enable metamorphic checking during validate
        #[arg(long, default_value_t = false)]
        metamorphic: bool,

        /// Metamorphic comparison scope for validate
        #[arg(long = "metamorphic_scope", default_value = "full_witness")]
        metamorphic_scope: MetamorphicScope,

        /// Enable minimization during validate
        #[arg(long, default_value_t = false)]
        minimize: bool,

        /// Restrict validate token matching to metamorphic findings only
        #[arg(long = "metamorphic_only", default_value_t = false)]
        metamorphic_only: bool,
    },
}
