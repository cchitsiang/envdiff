use std::path::Path;

use once_cell::sync::Lazy;
use regex::Regex;
use serde_yaml::Value;

use crate::types::{Context, EnvReference, RefKind, SourceLocation};

static INTERPOLATION_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^\$\{([A-Z_][A-Z0-9_]*)(?::-(.*))?\}$").unwrap()
});

pub fn parse(content: &str, path: &Path) -> Vec<EnvReference> {
    let root: Value = match serde_yaml::from_str(content) {
        Ok(v) => v,
        Err(_) => return vec![],
    };

    let mut refs = Vec::new();

    let services = match root.get("services").and_then(|s| s.as_mapping()) {
        Some(m) => m,
        None => return vec![],
    };

    for (_service_name, service_value) in services {
        let environment = match service_value.get("environment") {
            Some(e) => e,
            None => continue,
        };

        match environment {
            // List format: - KEY=VALUE or - KEY
            Value::Sequence(seq) => {
                for item in seq {
                    if let Some(entry) = item.as_str() {
                        if let Some(env_ref) = parse_list_entry(entry, path) {
                            refs.push(env_ref);
                        }
                    }
                }
            }
            // Map format: KEY: VALUE
            Value::Mapping(map) => {
                for (k, v) in map {
                    if let Some(key) = k.as_str() {
                        let default = match v {
                            Value::String(s) => Some(s.clone()),
                            Value::Null => None,
                            other => Some(serde_yaml::to_string(other).unwrap_or_default().trim().to_string()),
                        };
                        refs.push(make_ref(key.to_string(), default, path));
                    }
                }
            }
            _ => {}
        }
    }

    refs
}

fn parse_list_entry(entry: &str, path: &Path) -> Option<EnvReference> {
    // Check if this is an interpolation expression like ${VAR:-default}
    if let Some(caps) = INTERPOLATION_RE.captures(entry) {
        let name = caps.get(1).unwrap().as_str().to_string();
        let default = caps.get(2).map(|m| m.as_str().to_string());
        return Some(make_ref(name, default, path));
    }

    if let Some(eq_pos) = entry.find('=') {
        let key = entry[..eq_pos].trim().to_string();
        let value = &entry[eq_pos + 1..];

        if key.is_empty() {
            return None;
        }

        // Value might itself be an interpolation expression
        let default = if value.is_empty() {
            None
        } else if let Some(caps) = INTERPOLATION_RE.captures(value) {
            // The value is ${VAR:-default} — use the default from interpolation
            caps.get(2).map(|m| m.as_str().to_string())
        } else {
            Some(value.to_string())
        };

        Some(make_ref(key, default, path))
    } else {
        // KEY with no value: - SECRET_KEY
        let key = entry.trim().to_string();
        if key.is_empty() {
            return None;
        }
        Some(make_ref(key, None, path))
    }
}

fn make_ref(name: String, default: Option<String>, path: &Path) -> EnvReference {
    EnvReference {
        name,
        kind: RefKind::Defined,
        source: SourceLocation {
            path: path.to_path_buf(),
            line: 0,
        },
        context: Context::DockerCompose,
        default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn path() -> PathBuf {
        PathBuf::from("docker-compose.yml")
    }

    #[test]
    fn parses_environment_list_format() {
        let content = r#"
services:
  web:
    environment:
      - DATABASE_URL=postgres://localhost/mydb
      - REDIS_URL=redis://localhost:6379
"#;
        let refs = parse(content, &path());
        assert_eq!(refs.len(), 2);

        let db = refs.iter().find(|r| r.name == "DATABASE_URL").unwrap();
        assert_eq!(db.kind, RefKind::Defined);
        assert_eq!(db.context, Context::DockerCompose);
        assert_eq!(db.default, Some("postgres://localhost/mydb".to_string()));

        let redis = refs.iter().find(|r| r.name == "REDIS_URL").unwrap();
        assert_eq!(redis.default, Some("redis://localhost:6379".to_string()));
    }

    #[test]
    fn parses_environment_map_format() {
        let content = r#"
services:
  web:
    environment:
      DATABASE_URL: postgres://localhost/mydb
      SECRET_KEY: supersecret
"#;
        let refs = parse(content, &path());
        assert_eq!(refs.len(), 2);

        let db = refs.iter().find(|r| r.name == "DATABASE_URL").unwrap();
        assert_eq!(db.kind, RefKind::Defined);
        assert_eq!(db.context, Context::DockerCompose);
        assert_eq!(db.default, Some("postgres://localhost/mydb".to_string()));

        let sk = refs.iter().find(|r| r.name == "SECRET_KEY").unwrap();
        assert_eq!(sk.default, Some("supersecret".to_string()));
    }

    #[test]
    fn parses_interpolation_with_default() {
        let content = r#"
services:
  web:
    environment:
      - PORT=${PORT:-3000}
"#;
        let refs = parse(content, &path());
        assert_eq!(refs.len(), 1);

        let r = &refs[0];
        assert_eq!(r.name, "PORT");
        assert_eq!(r.kind, RefKind::Defined);
        assert_eq!(r.context, Context::DockerCompose);
        assert_eq!(r.default, Some("3000".to_string()));
    }

    #[test]
    fn parses_variable_only_reference() {
        let content = r#"
services:
  web:
    environment:
      - SECRET_KEY
"#;
        let refs = parse(content, &path());
        assert_eq!(refs.len(), 1);

        let r = &refs[0];
        assert_eq!(r.name, "SECRET_KEY");
        assert_eq!(r.kind, RefKind::Defined);
        assert_eq!(r.context, Context::DockerCompose);
        assert_eq!(r.default, None);
    }

    #[test]
    fn parses_multiple_services() {
        let content = r#"
services:
  web:
    environment:
      - DATABASE_URL=postgres://localhost/mydb
      - SECRET_KEY
  worker:
    environment:
      - REDIS_URL=redis://localhost:6379
      - WORKER_CONCURRENCY=4
"#;
        let refs = parse(content, &path());
        assert_eq!(refs.len(), 4);

        let names: Vec<&str> = refs.iter().map(|r| r.name.as_str()).collect();
        assert!(names.contains(&"DATABASE_URL"));
        assert!(names.contains(&"SECRET_KEY"));
        assert!(names.contains(&"REDIS_URL"));
        assert!(names.contains(&"WORKER_CONCURRENCY"));

        for r in &refs {
            assert_eq!(r.kind, RefKind::Defined);
            assert_eq!(r.context, Context::DockerCompose);
        }
    }

    #[test]
    fn returns_empty_on_invalid_yaml() {
        let content = "this: is: not: valid: yaml: :::";
        let refs = parse(content, &path());
        assert_eq!(refs.len(), 0);
    }

    #[test]
    fn returns_empty_when_no_services() {
        let content = r#"
version: "3"
networks:
  default:
"#;
        let refs = parse(content, &path());
        assert_eq!(refs.len(), 0);
    }
}
