use std::path::PathBuf;
use std::process;
use clap::Parser;
use rayon::prelude::*;
use envdiff::analyze::analyze;
use envdiff::discover::discover;
use envdiff::extract::extract;
use envdiff::report::{format, OutputFormat};
use envdiff::types::Severity;

#[derive(Parser)]
#[command(name = "envdiff", version, about = "Detect environment variable drift across your project")]
struct Cli {
    #[arg(long, default_value = ".")]
    path: PathBuf,

    #[arg(long)]
    json: bool,

    #[arg(long)]
    ci: bool,

    #[arg(long, value_delimiter = ',')]
    ignore: Vec<String>,

    #[arg(long, value_delimiter = ',')]
    severity: Vec<Severity>,
}

fn glob_match(pattern: &str, name: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix('*') {
        name.starts_with(prefix)
    } else if let Some(suffix) = pattern.strip_prefix('*') {
        name.ends_with(suffix)
    } else {
        pattern == name
    }
}

fn main() {
    let cli = Cli::parse();

    // Step 1: Discover files
    let files = discover(&cli.path).unwrap_or_else(|e| {
        eprintln!("envdiff: error discovering files: {}", e);
        process::exit(2);
    });

    // Step 2: Extract env references in parallel
    let all_refs: Vec<_> = files
        .par_iter()
        .flat_map(|file| extract(file))
        .collect();

    // Step 3: Analyze references to find issues
    let mut issues = analyze(&all_refs);

    // Step 4: Filter by --ignore patterns
    if !cli.ignore.is_empty() {
        issues.retain(|issue| {
            !cli.ignore.iter().any(|pattern| glob_match(pattern, &issue.var_name))
        });
    }

    // Step 5: Filter by --severity if provided
    if !cli.severity.is_empty() {
        issues.retain(|issue| cli.severity.contains(&issue.severity));
    }

    // Step 6: Format and print output
    let output_format = if cli.json { OutputFormat::Json } else { OutputFormat::Table };
    let output = format(&issues, &output_format);
    println!("{}", output);

    // Step 7: Exit with code 1 in --ci mode if actionable issues exist
    if cli.ci {
        let has_errors = issues.iter().any(|issue| {
            matches!(issue.severity, Severity::Missing | Severity::Drift | Severity::NoDefault)
        });
        if has_errors {
            process::exit(1);
        }
    }
}
