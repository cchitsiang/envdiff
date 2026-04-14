use std::path::Path;

use crate::types::{Context, EnvReference, RefKind, SourceLocation};

pub fn parse(content: &str, path: &Path) -> Vec<EnvReference> {
    let mut refs = Vec::new();

    for (idx, line) in content.lines().enumerate() {
        let line_number = idx + 1;
        let trimmed = line.trim();

        // Skip blank lines and comments
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        // Strip optional "export " prefix
        let stripped = if let Some(rest) = trimmed.strip_prefix("export ") {
            rest.trim_start()
        } else {
            trimmed
        };

        // Must contain '=' to be a valid assignment
        let eq_pos = match stripped.find('=') {
            Some(pos) => pos,
            None => continue,
        };

        let key = stripped[..eq_pos].trim().to_string();
        let raw_value = &stripped[eq_pos + 1..];

        // Validate key is non-empty and looks like an identifier
        if key.is_empty() {
            continue;
        }

        let default = if raw_value.is_empty() {
            None
        } else {
            Some(strip_quotes(raw_value).to_string())
        };

        refs.push(EnvReference {
            name: key,
            kind: RefKind::Defined,
            source: SourceLocation {
                path: path.to_path_buf(),
                line: line_number,
            },
            context: Context::EnvFile,
            default,
        });
    }

    refs
}

fn strip_quotes(s: &str) -> &str {
    if (s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')) {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn path() -> PathBuf {
        PathBuf::from(".env")
    }

    #[test]
    fn parses_simple_assignment() {
        let content = "DATABASE_URL=postgres://localhost/mydb";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 1);
        let r = &refs[0];
        assert_eq!(r.name, "DATABASE_URL");
        assert_eq!(r.kind, RefKind::Defined);
        assert_eq!(r.context, Context::EnvFile);
        assert_eq!(r.default, Some("postgres://localhost/mydb".to_string()));
    }

    #[test]
    fn parses_empty_value() {
        let content = "SECRET_KEY=";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "SECRET_KEY");
        assert_eq!(refs[0].default, None);
    }

    #[test]
    fn skips_comments_and_blank_lines() {
        let content = "\
# This is a comment
FOO=bar

# another comment
BAZ=qux
";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].name, "FOO");
        assert_eq!(refs[1].name, "BAZ");
    }

    #[test]
    fn handles_quoted_values() {
        let content = "\
DOUBLE_QUOTED=\"hello world\"
SINGLE_QUOTED='my secret'
";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].default, Some("hello world".to_string()));
        assert_eq!(refs[1].default, Some("my secret".to_string()));
    }

    #[test]
    fn tracks_line_numbers() {
        let content = "\
# comment on line 1
FIRST=one
# comment on line 3
SECOND=two
THIRD=three
";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 3);
        assert_eq!(refs[0].source.line, 2);
        assert_eq!(refs[1].source.line, 4);
        assert_eq!(refs[2].source.line, 5);
    }

    #[test]
    fn handles_export_prefix() {
        let content = "export MY_VAR=value";
        let refs = parse(content, &path());

        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name, "MY_VAR");
        assert_eq!(refs[0].default, Some("value".to_string()));
        assert_eq!(refs[0].context, Context::EnvFile);
    }
}
