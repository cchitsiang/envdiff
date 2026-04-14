# envdiff — Environment Variable Drift Detector

## Overview

`envdiff` is a CLI tool that scans a project and builds a unified picture of every environment variable — where it's defined, where it's used, and where it's missing. It cross-references env files, docker-compose, CI configs, Dockerfiles, and application source code to surface mismatches.

## Problem

Every team has been burned by a missing env var in production. Existing tools are basic `.env` linters that check syntax. Nothing cross-references actual code usage against env file definitions, docker-compose configs, and CI pipelines together. Drift between environments goes unnoticed until something breaks.

## Target Audience

Open source tool for any developer working on projects that use environment variables across multiple configuration sources.

## Core Concept

### Sources (where vars are defined)

- `.env`, `.env.example`, `.env.production`, `.env.local`, etc.
- `docker-compose.yml` / `docker-compose.*.yml` (environment blocks)
- CI configs (`.github/workflows/*.yml`, `.gitlab-ci.yml`)
- Dockerfile `ENV` directives
- Kubernetes manifests (future consideration, not v1)

### Sinks (where vars are consumed)

- Application code patterns:
  - JavaScript/TypeScript: `process.env.X`
  - Python: `os.getenv("X")`, `os.environ["X"]`
  - Rust: `std::env::var("X")`
  - Ruby: `ENV["X"]`
  - Go: `os.Getenv("X")`
  - Shell: `$X`, `${X}`

### Issue Types

- **Missing:** var used in code but not defined in any source
- **Unused:** var defined in `.env` but never referenced in code
- **Drift:** var exists in some configuration sources but not others (e.g. in `.env.example` but not in `docker-compose.yml`)
- **No default:** var used in code with no fallback value and missing from `.env.example`

## Architecture

Three-stage pipeline with clean separation:

```
Discover → Extract → Analyze → Report
```

### 1. Discover

Walk the project tree and classify files by type (env file, docker-compose, CI config, source code, Dockerfile). Uses glob patterns and known filenames. Respects `.gitignore` via the `ignore` crate.

### 2. Extract

Each file type has its own parser that produces a uniform data structure:

```rust
struct EnvReference {
    name: String,           // e.g. "DATABASE_URL"
    kind: RefKind,          // Defined | Used
    source: SourceLocation, // file path + line number
    context: Context,       // EnvFile | DockerCompose | CI | AppCode | Dockerfile
    default: Option<String>,
}
```

Parsers are line-oriented. Regex-based pattern matching for code sinks. YAML parsing via `serde_yaml` for docker-compose and CI files.

### 3. Analyze

Groups all `EnvReference`s by variable name, then applies rules:

- Missing: has `Used` refs but no `Defined` refs
- Unused: has `Defined` refs but no `Used` refs
- Drift: defined in some contexts but not others
- No default: used in code without a fallback, missing from `.env.example`

### 4. Report

Takes analysis results and formats output (table, JSON, or CI mode).

Each stage is a separate module. No shared mutable state — data flows forward through the pipeline.

## CLI Interface

Using `clap` for argument parsing:

```
envdiff                                    # scan current directory, table output
envdiff --path ./my-project                # scan a specific directory
envdiff --json                             # JSON output
envdiff --ci                               # exit code 1 if any missing/drift issues
envdiff --ignore "SECRET_KEY,*_TOKEN"      # ignore specific vars or patterns
envdiff --severity missing,drift           # only report certain issue types
```

No subcommands for v1. Config file support (`.envdiff.toml`) deferred to a future version.

### Exit Codes

- `0` — no issues (or only warnings like unused vars)
- `1` — errors found (missing, drift, no default)
- `2` — envdiff itself failed (bad args, can't read files)

## Error Handling & Edge Cases

### Graceful Degradation

- Unparseable files are skipped with a warning, not a hard failure.
- Binary files detected and skipped automatically.
- Symlinks followed but cycles detected and broken.

### Edge Cases

- **Dynamic env access** (e.g. `process.env[someVariable]`) — can't statically resolve. Skipped silently.
- **Interpolated vars in docker-compose** (`${VAR:-default}`) — extracted correctly, default value captured.
- **Multi-var Dockerfile lines** (`ENV VAR1=foo VAR2=bar`) — handled as multiple definitions.
- **`.env` file format** — comments, blank lines, quoted values, multiline values all parsed correctly.
- **Large monorepos** — file discovery parallelized with `rayon`. Only text files under 1MB scanned.

### Explicitly Out of Scope for v1

- No secret detection.
- No auto-fixing or generating missing entries.
- No remote source scanning (AWS SSM, Vault, etc.).
- No watch mode.
- No config file (`.envdiff.toml`).

## Testing Strategy

### Unit Tests

One test module per parser. Feed in file content strings, assert extracted `EnvReference`s are correct.

### Integration Tests

Fixture directories — small fake projects with known env var configurations:

- `fixtures/missing_var/` — var in code but not in any env file
- `fixtures/unused_var/` — var in `.env` but never referenced
- `fixtures/drift/` — var in `.env.example` but missing from docker-compose
- `fixtures/clean/` — no issues, expect exit code 0

Run `envdiff` against each fixture, assert output and exit code.

### No Mocks

Parsers operate on strings, the analyzer operates on `Vec<EnvReference>`. Pure data in, data out.

## Dependencies

- `clap` — CLI parsing
- `serde` + `serde_yaml` — YAML parsing
- `regex` — code pattern matching
- `rayon` — parallel file scanning
- `ignore` — `.gitignore`-aware directory walking
- `tabled` — table output formatting
