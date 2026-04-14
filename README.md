# envdiff

Detect environment variable drift across your project.

`envdiff` scans your codebase and cross-references `.env` files, `docker-compose.yml`, CI configs, Dockerfiles, and application source code to find:

- **Missing** — variable used in code but not defined anywhere
- **Unused** — variable defined but never referenced in code
- **Drift** — variable exists in some config sources but not others
- **No default** — variable used without a fallback and missing from `.env.example`

## Install

```bash
cargo install envdiff
```

## Usage

```bash
# Scan current directory
envdiff

# Scan a specific project
envdiff --path ./my-project

# JSON output
envdiff --json

# CI mode (exit code 1 on errors)
envdiff --ci

# Ignore specific variables
envdiff --ignore "SECRET_KEY,*_TOKEN"

# Only report specific severities
envdiff --severity missing,drift
```

## Supported Sources

| Source | What's extracted |
|--------|-----------------|
| `.env`, `.env.*` | Variable definitions |
| `docker-compose.yml` | `environment` blocks (list and map format) |
| `.github/workflows/*.yml` | `env` blocks at all levels |
| `.gitlab-ci.yml` | `variables` blocks |
| `Dockerfile` | `ENV` directives |
| JS/TS, Python, Rust, Ruby, Go, Shell | `process.env.X`, `os.getenv()`, `std::env::var()`, etc. |

## License

MIT
