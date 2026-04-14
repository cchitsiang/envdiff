use serde::Serialize;
use tabled::{Table, Tabled};

use crate::types::Issue;

pub enum OutputFormat {
    Table,
    Json,
}

// Internal struct for tabled rendering
#[derive(Tabled)]
struct IssueRow {
    #[tabled(rename = "Variable")]
    variable: String,
    #[tabled(rename = "Severity")]
    severity: String,
    #[tabled(rename = "Message")]
    message: String,
    #[tabled(rename = "Locations")]
    locations: String,
}

// Internal structs for JSON serialization
#[derive(Serialize)]
struct JsonLocation {
    path: String,
    line: usize,
}

#[derive(Serialize)]
struct JsonIssue {
    var_name: String,
    severity: String,
    message: String,
    locations: Vec<JsonLocation>,
}

pub fn format(issues: &[Issue], format: &OutputFormat) -> String {
    match format {
        OutputFormat::Table => format_table(issues),
        OutputFormat::Json => format_json(issues),
    }
}

fn format_table(issues: &[Issue]) -> String {
    if issues.is_empty() {
        return "No issues found.".to_string();
    }

    let rows: Vec<IssueRow> = issues
        .iter()
        .map(|issue| {
            let locations = issue
                .locations
                .iter()
                .map(|loc| loc.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            IssueRow {
                variable: issue.var_name.clone(),
                severity: issue.severity.to_string(),
                message: issue.message.clone(),
                locations,
            }
        })
        .collect();

    Table::new(rows).to_string()
}

fn format_json(issues: &[Issue]) -> String {
    if issues.is_empty() {
        return "[]".to_string();
    }

    let json_issues: Vec<JsonIssue> = issues
        .iter()
        .map(|issue| JsonIssue {
            var_name: issue.var_name.clone(),
            severity: issue.severity.to_string(),
            message: issue.message.clone(),
            locations: issue
                .locations
                .iter()
                .map(|loc| JsonLocation {
                    path: loc.path.to_string_lossy().to_string(),
                    line: loc.line,
                })
                .collect(),
        })
        .collect();

    serde_json::to_string_pretty(&json_issues).unwrap_or_else(|_| "[]".to_string())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::types::{Issue, Severity, SourceLocation};

    fn sample_issues() -> Vec<Issue> {
        vec![
            Issue {
                var_name: "DATABASE_URL".to_string(),
                severity: Severity::Missing,
                message: "DATABASE_URL is used in code but not defined".to_string(),
                locations: vec![SourceLocation {
                    path: PathBuf::from("app.js"),
                    line: 5,
                }],
            },
            Issue {
                var_name: "OLD_KEY".to_string(),
                severity: Severity::Unused,
                message: "OLD_KEY is defined but never referenced".to_string(),
                locations: vec![SourceLocation {
                    path: PathBuf::from(".env"),
                    line: 3,
                }],
            },
        ]
    }

    #[test]
    fn table_format_contains_var_names() {
        let issues = sample_issues();
        let output = format(&issues, &OutputFormat::Table);
        assert!(
            output.contains("DATABASE_URL"),
            "output should contain DATABASE_URL, got: {}",
            output
        );
        assert!(
            output.contains("OLD_KEY"),
            "output should contain OLD_KEY, got: {}",
            output
        );
    }

    #[test]
    fn table_format_contains_severity() {
        let issues = sample_issues();
        let output = format(&issues, &OutputFormat::Table);
        assert!(
            output.contains("missing"),
            "output should contain 'missing', got: {}",
            output
        );
        assert!(
            output.contains("unused"),
            "output should contain 'unused', got: {}",
            output
        );
    }

    #[test]
    fn table_format_contains_locations() {
        let issues = sample_issues();
        let output = format(&issues, &OutputFormat::Table);
        assert!(
            output.contains("app.js:5"),
            "output should contain 'app.js:5', got: {}",
            output
        );
        assert!(
            output.contains(".env:3"),
            "output should contain '.env:3', got: {}",
            output
        );
    }

    #[test]
    fn json_format_is_valid() {
        let issues = sample_issues();
        let output = format(&issues, &OutputFormat::Json);
        let parsed: serde_json::Value =
            serde_json::from_str(&output).expect("output should be valid JSON");
        assert!(parsed.is_array(), "JSON output should be an array");
        assert_eq!(
            parsed.as_array().unwrap().len(),
            2,
            "JSON array should have 2 elements"
        );
    }

    #[test]
    fn json_format_has_fields() {
        let issues = sample_issues();
        let output = format(&issues, &OutputFormat::Json);
        let parsed: serde_json::Value =
            serde_json::from_str(&output).expect("output should be valid JSON");
        let first = &parsed[0];
        assert_eq!(first["var_name"], "DATABASE_URL");
        assert!(first["severity"].is_string(), "severity should be a string");
        assert!(
            first["locations"].is_array(),
            "locations should be an array"
        );
        assert_eq!(first["locations"][0]["path"], "app.js");
        assert_eq!(first["locations"][0]["line"], 5);
    }

    #[test]
    fn empty_issues_table() {
        let output = format(&[], &OutputFormat::Table);
        assert!(
            output.contains("No issues found"),
            "empty table should say 'No issues found', got: {}",
            output
        );
    }

    #[test]
    fn empty_issues_json() {
        let output = format(&[], &OutputFormat::Json);
        assert_eq!(output.trim(), "[]", "empty JSON should be '[]'");
    }
}
