use std::path::Path;

use serde_yaml::{Mapping, Value};

use crate::types::{Context, EnvReference, RefKind, SourceLocation};

pub fn parse(content: &str, path: &Path) -> Vec<EnvReference> {
    let root: Value = match serde_yaml::from_str(content) {
        Ok(v) => v,
        Err(_) => return vec![],
    };

    let mut refs = Vec::new();

    let path_str = path.to_string_lossy();

    if path_str.contains(".github/workflows") {
        parse_github_actions(&root, &mut refs, path);
    } else if path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n == ".gitlab-ci.yml")
        .unwrap_or(false)
    {
        parse_gitlab_ci(&root, &mut refs, path);
    }

    refs
}

fn parse_github_actions(root: &Value, refs: &mut Vec<EnvReference>, path: &Path) {
    // Top-level env:
    if let Some(env_map) = root.get("env").and_then(|v| v.as_mapping()) {
        collect_env_mapping(env_map, refs, path);
    }

    // jobs.*.env and jobs.*.steps[].env
    if let Some(jobs) = root.get("jobs").and_then(|v| v.as_mapping()) {
        for (_job_name, job_value) in jobs {
            // Job-level env
            if let Some(env_map) = job_value.get("env").and_then(|v| v.as_mapping()) {
                collect_env_mapping(env_map, refs, path);
            }

            // Step-level env
            if let Some(steps) = job_value.get("steps").and_then(|v| v.as_sequence()) {
                for step in steps {
                    if let Some(env_map) = step.get("env").and_then(|v| v.as_mapping()) {
                        collect_env_mapping(env_map, refs, path);
                    }
                }
            }
        }
    }
}

fn parse_gitlab_ci(root: &Value, refs: &mut Vec<EnvReference>, path: &Path) {
    let mapping = match root.as_mapping() {
        Some(m) => m,
        None => return,
    };

    // Top-level variables:
    if let Some(vars_map) = root.get("variables").and_then(|v| v.as_mapping()) {
        collect_env_mapping(vars_map, refs, path);
    }

    // Job-level variables: any top-level key (except "variables" itself) that has a variables sub-key
    for (key, value) in mapping {
        let key_str = match key.as_str() {
            Some(s) => s,
            None => continue,
        };

        if key_str == "variables" {
            continue;
        }

        if let Some(vars_map) = value.get("variables").and_then(|v| v.as_mapping()) {
            collect_env_mapping(vars_map, refs, path);
        }
    }
}

fn collect_env_mapping(mapping: &Mapping, refs: &mut Vec<EnvReference>, path: &Path) {
    for (k, v) in mapping {
        if let Some(key) = k.as_str() {
            let default = value_to_string(v);
            refs.push(EnvReference {
                name: key.to_string(),
                kind: RefKind::Defined,
                source: SourceLocation {
                    path: path.to_path_buf(),
                    line: 0,
                },
                context: Context::CI,
                default,
            });
        }
    }
}

fn value_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null => None,
        other => Some(serde_yaml::to_string(other).unwrap_or_default().trim().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn gha_path() -> PathBuf {
        PathBuf::from(".github/workflows/ci.yml")
    }

    fn gitlab_path() -> PathBuf {
        PathBuf::from(".gitlab-ci.yml")
    }

    #[test]
    fn parses_github_actions_env() {
        let content = r#"
name: CI
jobs:
  build:
    runs-on: ubuntu-latest
    env:
      DATABASE_URL: postgres://localhost/mydb
      NODE_ENV: test
    steps:
      - name: Run tests
        run: npm test
"#;
        let refs = parse(content, &gha_path());

        let names: Vec<&str> = refs.iter().map(|r| r.name.as_str()).collect();
        assert!(names.contains(&"DATABASE_URL"), "missing DATABASE_URL");
        assert!(names.contains(&"NODE_ENV"), "missing NODE_ENV");

        for r in &refs {
            assert_eq!(r.kind, RefKind::Defined);
            assert_eq!(r.context, Context::CI);
            assert_eq!(r.source.line, 0);
        }

        let db = refs.iter().find(|r| r.name == "DATABASE_URL").unwrap();
        assert_eq!(db.default, Some("postgres://localhost/mydb".to_string()));

        let node = refs.iter().find(|r| r.name == "NODE_ENV").unwrap();
        assert_eq!(node.default, Some("test".to_string()));
    }

    #[test]
    fn parses_top_level_env() {
        let content = r#"
name: CI
env:
  APP_ENV: production
  LOG_LEVEL: info
jobs:
  deploy:
    runs-on: ubuntu-latest
    steps:
      - run: echo hello
"#;
        let refs = parse(content, &gha_path());

        let names: Vec<&str> = refs.iter().map(|r| r.name.as_str()).collect();
        assert!(names.contains(&"APP_ENV"), "missing APP_ENV");
        assert!(names.contains(&"LOG_LEVEL"), "missing LOG_LEVEL");

        let app = refs.iter().find(|r| r.name == "APP_ENV").unwrap();
        assert_eq!(app.default, Some("production".to_string()));
        assert_eq!(app.context, Context::CI);

        let log = refs.iter().find(|r| r.name == "LOG_LEVEL").unwrap();
        assert_eq!(log.default, Some("info".to_string()));
    }

    #[test]
    fn parses_step_level_env() {
        let content = r#"
name: CI
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - name: Run tests
        run: npm test
        env:
          API_KEY: secret123
          TIMEOUT: "30"
"#;
        let refs = parse(content, &gha_path());

        let names: Vec<&str> = refs.iter().map(|r| r.name.as_str()).collect();
        assert!(names.contains(&"API_KEY"), "missing API_KEY");
        assert!(names.contains(&"TIMEOUT"), "missing TIMEOUT");

        let api = refs.iter().find(|r| r.name == "API_KEY").unwrap();
        assert_eq!(api.default, Some("secret123".to_string()));
        assert_eq!(api.context, Context::CI);
        assert_eq!(api.kind, RefKind::Defined);
    }

    #[test]
    fn parses_gitlab_ci_variables() {
        let content = r#"
variables:
  GLOBAL_VAR: global_value
  BASE_URL: https://example.com

deploy:
  stage: deploy
  variables:
    DEPLOY_ENV: staging
    IMAGE_TAG: latest
  script:
    - echo deploy
"#;
        let refs = parse(content, &gitlab_path());

        let names: Vec<&str> = refs.iter().map(|r| r.name.as_str()).collect();
        assert!(names.contains(&"GLOBAL_VAR"), "missing GLOBAL_VAR");
        assert!(names.contains(&"BASE_URL"), "missing BASE_URL");
        assert!(names.contains(&"DEPLOY_ENV"), "missing DEPLOY_ENV");
        assert!(names.contains(&"IMAGE_TAG"), "missing IMAGE_TAG");

        for r in &refs {
            assert_eq!(r.kind, RefKind::Defined);
            assert_eq!(r.context, Context::CI);
            assert_eq!(r.source.line, 0);
        }

        let global = refs.iter().find(|r| r.name == "GLOBAL_VAR").unwrap();
        assert_eq!(global.default, Some("global_value".to_string()));

        let deploy_env = refs.iter().find(|r| r.name == "DEPLOY_ENV").unwrap();
        assert_eq!(deploy_env.default, Some("staging".to_string()));
    }

    #[test]
    fn gracefully_handles_invalid_yaml() {
        let content = "this: is: not: valid: yaml: :::";
        let refs = parse(content, &gha_path());
        assert_eq!(refs.len(), 0);
    }
}
