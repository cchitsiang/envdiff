use std::path::Path;

use once_cell::sync::Lazy;
use regex::Regex;

use crate::types::{Context, EnvReference, RefKind, SourceLocation};

struct EnvPattern {
    regex: Regex,
    name_group: usize,
    default_group: Option<usize>,
}

static PATTERNS: Lazy<Vec<EnvPattern>> = Lazy::new(|| {
    vec![
        // JS/TS: process.env.VAR_NAME
        EnvPattern {
            regex: Regex::new(r"process\.env\.([A-Z_][A-Z0-9_]*)").unwrap(),
            name_group: 1,
            default_group: None,
        },
        // Python os.getenv("VAR") or os.getenv("VAR", "default")
        EnvPattern {
            regex: Regex::new(
                r#"os\.getenv\(\s*["']([A-Z_][A-Z0-9_]*)["'](?:\s*,\s*["']([^"']*)["'])?\s*\)"#,
            )
            .unwrap(),
            name_group: 1,
            default_group: Some(2),
        },
        // Python os.environ["VAR"]
        EnvPattern {
            regex: Regex::new(r#"os\.environ\[\s*["']([A-Z_][A-Z0-9_]*)["']\s*\]"#).unwrap(),
            name_group: 1,
            default_group: None,
        },
        // Rust std::env::var("VAR") or env::var("VAR")
        EnvPattern {
            regex: Regex::new(r#"(?:std::)?env::var\(\s*"([A-Z_][A-Z0-9_]*)"\s*\)"#).unwrap(),
            name_group: 1,
            default_group: None,
        },
        // Ruby ENV["VAR"]
        EnvPattern {
            regex: Regex::new(r#"ENV\[\s*["']([A-Z_][A-Z0-9_]*)["']\s*\]"#).unwrap(),
            name_group: 1,
            default_group: None,
        },
        // Go os.Getenv("VAR")
        EnvPattern {
            regex: Regex::new(r#"os\.Getenv\(\s*"([A-Z_][A-Z0-9_]*)"\s*\)"#).unwrap(),
            name_group: 1,
            default_group: None,
        },
        // Shell braced: ${VAR}
        EnvPattern {
            regex: Regex::new(r"\$\{([A-Z_][A-Z0-9_]*)\}").unwrap(),
            name_group: 1,
            default_group: None,
        },
        // Shell unbraced: $VAR (not preceded by \, $, or {)
        // Match an optional leading non-special char or start, then $VAR.
        // We use name_group=2: group 1 is the optional safe preceding char.
        EnvPattern {
            regex: Regex::new(r"(?:^|[^\\$\{])\$([A-Z_][A-Z0-9_]*)").unwrap(),
            name_group: 1,
            default_group: None,
        },
    ]
});

pub fn parse(content: &str, path: &Path) -> Vec<EnvReference> {
    let mut refs = Vec::new();

    for (idx, line) in content.lines().enumerate() {
        let line_number = idx + 1;

        for pattern in PATTERNS.iter() {
            for caps in pattern.regex.captures_iter(line) {
                let name = caps
                    .get(pattern.name_group)
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_default();

                if name.is_empty() {
                    continue;
                }

                let default = pattern
                    .default_group
                    .and_then(|g| caps.get(g))
                    .map(|m| m.as_str().to_string());

                refs.push(EnvReference {
                    name,
                    kind: RefKind::Used,
                    source: SourceLocation {
                        path: path.to_path_buf(),
                        line: line_number,
                    },
                    context: Context::AppCode,
                    default,
                });
            }
        }
    }

    refs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn path() -> PathBuf {
        PathBuf::from("app.js")
    }

    #[test]
    fn parses_process_env_dot() {
        let refs = parse("const url = process.env.DATABASE_URL;", &path());
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "DATABASE_URL");
        assert_eq!(refs[0].kind, RefKind::Used);
        assert_eq!(refs[0].context, Context::AppCode);
        assert_eq!(refs[0].default, None);
    }

    #[test]
    fn parses_python_os_getenv() {
        let refs = parse(r#"url = os.getenv("DATABASE_URL")"#, &path());
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "DATABASE_URL");
        assert_eq!(refs[0].default, None);
    }

    #[test]
    fn parses_python_os_getenv_with_default() {
        let refs = parse(r#"port = os.getenv("PORT", "3000")"#, &path());
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "PORT");
        assert_eq!(refs[0].default, Some("3000".to_string()));
    }

    #[test]
    fn parses_python_os_environ() {
        let refs = parse(r#"url = os.environ["DATABASE_URL"]"#, &path());
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "DATABASE_URL");
        assert_eq!(refs[0].default, None);
    }

    #[test]
    fn parses_rust_env_var() {
        let refs = parse(r#"let url = std::env::var("DATABASE_URL").unwrap();"#, &path());
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "DATABASE_URL");
    }

    #[test]
    fn parses_ruby_env() {
        let refs = parse(r#"url = ENV["DATABASE_URL"]"#, &path());
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "DATABASE_URL");
    }

    #[test]
    fn parses_go_os_getenv() {
        let refs = parse(r#"url := os.Getenv("DATABASE_URL")"#, &path());
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "DATABASE_URL");
    }

    #[test]
    fn parses_multiple_on_one_line() {
        let refs = parse("process.env.FOO + process.env.BAR", &path());
        assert_eq!(refs.len(), 2);
        let names: Vec<&str> = refs.iter().map(|r| r.name.as_str()).collect();
        assert!(names.contains(&"FOO"));
        assert!(names.contains(&"BAR"));
    }

    #[test]
    fn ignores_dynamic_access() {
        let refs = parse("process.env[dynamicKey]", &path());
        assert_eq!(refs.len(), 0);
    }

    #[test]
    fn parses_shell_vars() {
        let refs = parse("echo $DATABASE_URL ${PORT}", &path());
        // Should find DATABASE_URL (unbraced) and PORT (braced)
        assert_eq!(refs.len(), 2);
        let names: Vec<&str> = refs.iter().map(|r| r.name.as_str()).collect();
        assert!(names.contains(&"DATABASE_URL"));
        assert!(names.contains(&"PORT"));
    }

    #[test]
    fn tracks_line_numbers() {
        let content = "// line 1\nprocess.env.FOO\n// line 3\nprocess.env.BAR\n";
        let refs = parse(content, &path());
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].source.line, 2);
        assert_eq!(refs[1].source.line, 4);
    }
}
