use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefKind {
    Defined,
    Used,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Context {
    EnvFile,
    DockerCompose,
    CI,
    AppCode,
    Dockerfile,
}

impl fmt::Display for Context {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Context::EnvFile => write!(f, "EnvFile"),
            Context::DockerCompose => write!(f, "DockerCompose"),
            Context::CI => write!(f, "CI"),
            Context::AppCode => write!(f, "AppCode"),
            Context::Dockerfile => write!(f, "Dockerfile"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLocation {
    pub path: PathBuf,
    pub line: usize,
}

impl fmt::Display for SourceLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.path.display(), self.line)
    }
}

#[derive(Debug, Clone)]
pub struct EnvReference {
    pub name: String,
    pub kind: RefKind,
    pub source: SourceLocation,
    pub context: Context,
    pub default: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Severity {
    Missing,
    Unused,
    Drift,
    NoDefault,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Severity::Missing => write!(f, "missing"),
            Severity::Unused => write!(f, "unused"),
            Severity::Drift => write!(f, "drift"),
            Severity::NoDefault => write!(f, "no-default"),
        }
    }
}

impl FromStr for Severity {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "missing" => Ok(Severity::Missing),
            "unused" => Ok(Severity::Unused),
            "drift" => Ok(Severity::Drift),
            "no-default" => Ok(Severity::NoDefault),
            _ => Err(format!("unknown severity: {}", s)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Issue {
    pub var_name: String,
    pub severity: Severity,
    pub message: String,
    pub locations: Vec<SourceLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileKind {
    EnvFile,
    DockerCompose,
    CIConfig,
    Dockerfile,
    SourceCode,
}
