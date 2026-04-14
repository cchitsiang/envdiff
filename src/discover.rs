use std::path::{Path, PathBuf};
use ignore::WalkBuilder;
use crate::types::FileKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredFile {
    pub path: PathBuf,
    pub kind: FileKind,
}

pub fn classify(root: &Path, path: &Path) -> Option<FileKind> {
    let file_name = path.file_name()?.to_str()?;

    // .env and .env.* variants
    if file_name == ".env" {
        return Some(FileKind::EnvFile);
    }
    if file_name.starts_with(".env.") {
        return Some(FileKind::EnvFile);
    }

    // Dockerfile and Dockerfile.*
    if file_name == "Dockerfile" || file_name.starts_with("Dockerfile.") {
        return Some(FileKind::Dockerfile);
    }

    // docker-compose.yml and docker-compose.*.yml/yaml
    if file_name == "docker-compose.yml" || file_name == "docker-compose.yaml" {
        return Some(FileKind::DockerCompose);
    }
    if file_name.starts_with("docker-compose.") && (file_name.ends_with(".yml") || file_name.ends_with(".yaml")) {
        return Some(FileKind::DockerCompose);
    }

    // .gitlab-ci.yml
    if file_name == ".gitlab-ci.yml" {
        return Some(FileKind::CIConfig);
    }

    // .github/workflows/*.yml or .yaml
    if file_name.ends_with(".yml") || file_name.ends_with(".yaml") {
        if let Ok(rel) = path.strip_prefix(root) {
            let components: Vec<_> = rel.components().collect();
            if components.len() == 3 {
                let p0 = components[0].as_os_str().to_str().unwrap_or("");
                let p1 = components[1].as_os_str().to_str().unwrap_or("");
                if p0 == ".github" && p1 == "workflows" {
                    return Some(FileKind::CIConfig);
                }
            }
        }
    }

    // Source code by extension
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    match ext {
        "js" | "ts" | "jsx" | "tsx" | "py" | "rs" | "rb" | "go" | "sh" | "bash" | "zsh" => {
            return Some(FileKind::SourceCode);
        }
        _ => {}
    }

    None
}

pub fn discover(root: &Path) -> Result<Vec<DiscoveredFile>, String> {
    const MAX_SIZE: u64 = 1024 * 1024; // 1 MB

    let mut files = Vec::new();

    let walker = WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(false)
        .require_git(false)
        .build();

    for entry in walker {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().to_path_buf();

        if !path.is_file() {
            continue;
        }

        // Skip files over 1 MB
        if let Ok(metadata) = path.metadata() {
            if metadata.len() > MAX_SIZE {
                continue;
            }
        }

        if let Some(kind) = classify(root, &path) {
            files.push(DiscoveredFile { path, kind });
        }
    }

    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn find_kind(files: &[DiscoveredFile], name: &str) -> Option<FileKind> {
        files.iter().find(|f| f.path.file_name().and_then(|n| n.to_str()) == Some(name))
            .map(|f| f.kind.clone())
    }

    #[test]
    fn discovers_env_file() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".env"), "KEY=value").unwrap();

        let files = discover(dir.path()).unwrap();
        assert_eq!(find_kind(&files, ".env"), Some(FileKind::EnvFile));
    }

    #[test]
    fn discovers_docker_compose() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("docker-compose.yml"), "version: '3'").unwrap();

        let files = discover(dir.path()).unwrap();
        assert_eq!(find_kind(&files, "docker-compose.yml"), Some(FileKind::DockerCompose));
    }

    #[test]
    fn discovers_github_actions() {
        let dir = TempDir::new().unwrap();
        let workflows = dir.path().join(".github").join("workflows");
        fs::create_dir_all(&workflows).unwrap();
        fs::write(workflows.join("ci.yml"), "name: CI").unwrap();

        let files = discover(dir.path()).unwrap();
        assert_eq!(find_kind(&files, "ci.yml"), Some(FileKind::CIConfig));
    }

    #[test]
    fn discovers_dockerfile() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("Dockerfile"), "FROM ubuntu").unwrap();

        let files = discover(dir.path()).unwrap();
        assert_eq!(find_kind(&files, "Dockerfile"), Some(FileKind::Dockerfile));
    }

    #[test]
    fn discovers_source_code() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("app.js"), "console.log('hello')").unwrap();

        let files = discover(dir.path()).unwrap();
        assert_eq!(find_kind(&files, "app.js"), Some(FileKind::SourceCode));
    }

    #[test]
    fn skips_gitignored_files() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".gitignore"), "ignored.js\n").unwrap();
        fs::write(dir.path().join("ignored.js"), "// ignored").unwrap();
        fs::write(dir.path().join("kept.js"), "// kept").unwrap();

        let files = discover(dir.path()).unwrap();
        let names: Vec<&str> = files.iter()
            .filter_map(|f| f.path.file_name()?.to_str())
            .collect();
        assert!(!names.contains(&"ignored.js"), "ignored.js should be skipped");
        assert!(names.contains(&"kept.js"), "kept.js should be discovered");
    }

    #[test]
    fn discovers_env_variants() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".env.example"), "KEY=").unwrap();
        fs::write(dir.path().join(".env.production"), "KEY=prod").unwrap();
        fs::write(dir.path().join(".env.local"), "KEY=local").unwrap();

        let files = discover(dir.path()).unwrap();
        assert_eq!(find_kind(&files, ".env.example"), Some(FileKind::EnvFile));
        assert_eq!(find_kind(&files, ".env.production"), Some(FileKind::EnvFile));
        assert_eq!(find_kind(&files, ".env.local"), Some(FileKind::EnvFile));
    }

    #[test]
    fn discovers_gitlab_ci() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".gitlab-ci.yml"), "stages: [test]").unwrap();

        let files = discover(dir.path()).unwrap();
        assert_eq!(find_kind(&files, ".gitlab-ci.yml"), Some(FileKind::CIConfig));
    }
}
