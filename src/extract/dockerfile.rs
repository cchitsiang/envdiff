use std::path::Path;

use once_cell::sync::Lazy;
use regex::Regex;

use crate::types::{Context, EnvReference, RefKind, SourceLocation};

static MULTI_VAR_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"([A-Z_][A-Z0-9_]*)=(\S+)").unwrap());

pub fn parse(content: &str, path: &Path) -> Vec<EnvReference> {
    let mut refs = Vec::new();

    for (idx, line) in content.lines().enumerate() {
        let line_number = idx + 1;

        let rest = match line.strip_prefix("ENV ") {
            Some(r) => r.trim(),
            None => continue,
        };

        if rest.is_empty() {
            continue;
        }

        if rest.contains('=') {
            // Multi-var format: ENV FOO=bar BAZ=qux
            for caps in MULTI_VAR_RE.captures_iter(rest) {
                let name = caps.get(1).unwrap().as_str().to_string();
                let value = caps.get(2).unwrap().as_str().to_string();
                refs.push(EnvReference {
                    name,
                    kind: RefKind::Defined,
                    source: SourceLocation {
                        path: path.to_path_buf(),
                        line: line_number,
                    },
                    context: Context::Dockerfile,
                    default: Some(value),
                });
            }
        } else {
            // Space-separated format: ENV MY_VAR my_value
            let mut parts = rest.splitn(2, ' ');
            let name = match parts.next() {
                Some(n) if !n.is_empty() => n.to_string(),
                _ => continue,
            };
            let default = parts.next().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
            refs.push(EnvReference {
                name,
                kind: RefKind::Defined,
                source: SourceLocation {
                    path: path.to_path_buf(),
                    line: line_number,
                },
                context: Context::Dockerfile,
                default,
            });
        }
    }

    refs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn path() -> PathBuf {
        PathBuf::from("Dockerfile")
    }

    #[test]
    fn parses_env_with_equals() {
        let content = "ENV DATABASE_URL=postgres://localhost/db";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 1);
        let r = &refs[0];
        assert_eq!(r.name, "DATABASE_URL");
        assert_eq!(r.kind, RefKind::Defined);
        assert_eq!(r.context, Context::Dockerfile);
        assert_eq!(r.default, Some("postgres://localhost/db".to_string()));
    }

    #[test]
    fn parses_multiple_vars_on_one_line() {
        let content = "ENV FOO=bar BAZ=qux";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 2);
        let foo = refs.iter().find(|r| r.name == "FOO").unwrap();
        assert_eq!(foo.default, Some("bar".to_string()));
        let baz = refs.iter().find(|r| r.name == "BAZ").unwrap();
        assert_eq!(baz.default, Some("qux".to_string()));
    }

    #[test]
    fn parses_env_space_format() {
        let content = "ENV MY_VAR my_value";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 1);
        let r = &refs[0];
        assert_eq!(r.name, "MY_VAR");
        assert_eq!(r.kind, RefKind::Defined);
        assert_eq!(r.context, Context::Dockerfile);
        assert_eq!(r.default, Some("my_value".to_string()));
    }

    #[test]
    fn skips_non_env_lines() {
        let content = "\
FROM ubuntu:22.04
RUN apt-get update
COPY . /app
ENV DATABASE_URL=postgres://localhost/db
CMD [\"./app\"]
";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "DATABASE_URL");
    }

    #[test]
    fn tracks_line_numbers() {
        let content = "\
FROM ubuntu:22.04
ENV FIRST=one
RUN echo hello
ENV SECOND=two
ENV THIRD three
";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 3);
        assert_eq!(refs[0].name, "FIRST");
        assert_eq!(refs[0].source.line, 2);
        assert_eq!(refs[1].name, "SECOND");
        assert_eq!(refs[1].source.line, 4);
        assert_eq!(refs[2].name, "THIRD");
        assert_eq!(refs[2].source.line, 5);
    }
}
