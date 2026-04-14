pub mod ci_config;
pub mod docker_compose;
pub mod dockerfile;
pub mod env_file;
pub mod source_code;

use crate::discover::DiscoveredFile;
use crate::types::{EnvReference, FileKind};
use std::fs;

pub fn extract(file: &DiscoveredFile) -> Vec<EnvReference> {
    let content = match fs::read_to_string(&file.path) {
        Ok(c) => c,
        Err(_) => {
            eprintln!("warning: could not read {}", file.path.display());
            return Vec::new();
        }
    };

    match file.kind {
        FileKind::EnvFile => env_file::parse(&content, &file.path),
        FileKind::DockerCompose => docker_compose::parse(&content, &file.path),
        FileKind::CIConfig => ci_config::parse(&content, &file.path),
        FileKind::Dockerfile => dockerfile::parse(&content, &file.path),
        FileKind::SourceCode => source_code::parse(&content, &file.path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discover::DiscoveredFile;
    use crate::types::FileKind;
    use std::fs::write;
    use tempfile::TempDir;

    #[test]
    fn dispatches_env_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join(".env");
        write(&path, "MY_VAR=hello\n").unwrap();

        let file = DiscoveredFile { path, kind: FileKind::EnvFile };
        let refs = extract(&file);
        assert!(!refs.is_empty(), "expected at least one EnvReference");
        assert!(refs.iter().any(|r| r.name == "MY_VAR"));
    }

    #[test]
    fn dispatches_docker_compose() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("docker-compose.yml");
        write(
            &path,
            "version: '3'\nservices:\n  app:\n    environment:\n      - DATABASE_URL\n",
        )
        .unwrap();

        let file = DiscoveredFile { path, kind: FileKind::DockerCompose };
        let refs = extract(&file);
        assert!(!refs.is_empty(), "expected at least one EnvReference");
        assert!(refs.iter().any(|r| r.name == "DATABASE_URL"));
    }

    #[test]
    fn dispatches_source_code() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("app.js");
        write(&path, "const x = process.env.MY_VAR;\n").unwrap();

        let file = DiscoveredFile { path, kind: FileKind::SourceCode };
        let refs = extract(&file);
        assert!(!refs.is_empty(), "expected at least one EnvReference");
        assert!(refs.iter().any(|r| r.name == "MY_VAR"));
    }

    #[test]
    fn returns_empty_for_unreadable_file() {
        let path = std::path::PathBuf::from("/nonexistent/path/to/file.env");
        let file = DiscoveredFile { path, kind: FileKind::EnvFile };
        let refs = extract(&file);
        assert!(refs.is_empty(), "expected empty vec for unreadable file");
    }
}
