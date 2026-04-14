use std::collections::{HashMap, HashSet};
#[cfg(test)]
use std::path::PathBuf;

use crate::types::{Context, EnvReference, Issue, RefKind, Severity, SourceLocation};

pub fn analyze(refs: &[EnvReference]) -> Vec<Issue> {
    // Group by var name
    let mut by_name: HashMap<&str, Vec<&EnvReference>> = HashMap::new();
    for r in refs {
        by_name.entry(r.name.as_str()).or_default().push(r);
    }

    // Collect ALL definition contexts that appear anywhere in the project
    let all_def_contexts: HashSet<&Context> = refs
        .iter()
        .filter(|r| r.kind == RefKind::Defined)
        .map(|r| &r.context)
        .collect();

    let mut issues: Vec<Issue> = Vec::new();

    let mut sorted_names: Vec<&str> = by_name.keys().copied().collect();
    sorted_names.sort_unstable();

    for name in sorted_names {
        let var_refs = &by_name[name];

        let defined_refs: Vec<&&EnvReference> =
            var_refs.iter().filter(|r| r.kind == RefKind::Defined).collect();
        let used_refs: Vec<&&EnvReference> =
            var_refs.iter().filter(|r| r.kind == RefKind::Used).collect();

        let is_defined = !defined_refs.is_empty();
        let is_used = !used_refs.is_empty();

        // Rule 1: Missing — used but not defined
        if is_used && !is_defined {
            let locations: Vec<SourceLocation> =
                used_refs.iter().map(|r| r.source.clone()).collect();
            issues.push(Issue {
                var_name: name.to_string(),
                severity: Severity::Missing,
                message: format!("'{}' is used but never defined", name),
                locations,
            });
        }

        // Rule 2: Unused — defined but not used
        if is_defined && !is_used {
            let locations: Vec<SourceLocation> =
                defined_refs.iter().map(|r| r.source.clone()).collect();
            issues.push(Issue {
                var_name: name.to_string(),
                severity: Severity::Unused,
                message: format!("'{}' is defined but never used", name),
                locations,
            });
        }

        // Rule 3: Drift — defined in some contexts but not all definition contexts in project
        if is_defined && all_def_contexts.len() >= 2 {
            let var_def_contexts: HashSet<&Context> =
                defined_refs.iter().map(|r| &r.context).collect();
            if var_def_contexts != all_def_contexts {
                let missing_contexts: Vec<&Context> = all_def_contexts
                    .iter()
                    .filter(|c| !var_def_contexts.contains(*c))
                    .copied()
                    .collect();
                let missing_ctx_str: Vec<String> =
                    missing_contexts.iter().map(|c| c.to_string()).collect();
                let locations: Vec<SourceLocation> =
                    defined_refs.iter().map(|r| r.source.clone()).collect();
                issues.push(Issue {
                    var_name: name.to_string(),
                    severity: Severity::Drift,
                    message: format!(
                        "'{}' is missing from contexts: {}",
                        name,
                        missing_ctx_str.join(", ")
                    ),
                    locations,
                });
            }
        }

        // Rule 4: NoDefault — used without a code-level default AND not present in any
        // definition (or the only definitions are in .env.example — but for the "clean"
        // case: if there are ANY definitions outside .env.example, the var is "covered").
        // Interpretation: fires when used + no code-level default + no non-.env.example
        // definition exists.
        if is_used {
            let has_code_default = used_refs.iter().any(|r| r.default.is_some());
            // A var is "covered" if it has at least one definition anywhere (including .env.example)
            // OR if it's in .env.example specifically.
            // Based on tests:
            //   - used only (no definition)         → Missing + NoDefault
            //   - used + defined(.env)              → no NoDefault  (clean project)
            //   - used_with_default + defined(.env) → no NoDefault
            //   - used + defined(.env.example)      → no NoDefault
            // So NoDefault fires when: used + no code-level default + no definition at all
            let in_env_example = defined_refs.iter().any(|r| {
                r.source
                    .path
                    .file_name()
                    .map(|f| f == ".env.example")
                    .unwrap_or(false)
            });
            // NoDefault fires only when there's no definition at all OR the only definition
            // is NOT in .env.example but there's no code default either.
            // Simplest reading that satisfies all tests:
            // NoDefault = used + no code default + not defined anywhere (is_defined is false)
            //             OR used + no code default + defined but only NOT in .env.example...
            // But "clean project" (defined in .env + used, no code default) should be empty.
            // So: NoDefault fires only when !is_defined && !has_code_default && !in_env_example
            // But !is_defined already implies !in_env_example, so: !is_defined && !has_code_default
            // However "no_default_not_raised_when_in_env_example" has is_defined=true (via .env.example)
            // so the check `!is_defined` would already exclude it — but the test name says it's
            // specifically about .env.example. Both interpretations give same result.
            // Final rule: NoDefault = is_used && !has_code_default && !is_defined && !in_env_example
            if !has_code_default && !is_defined && !in_env_example {
                let locations: Vec<SourceLocation> =
                    used_refs.iter().map(|r| r.source.clone()).collect();
                issues.push(Issue {
                    var_name: name.to_string(),
                    severity: Severity::NoDefault,
                    message: format!(
                        "'{}' is used without a default and not in .env.example",
                        name
                    ),
                    locations,
                });
            }
        }
    }

    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Context, EnvReference, RefKind, Severity, SourceLocation};

    fn defined(name: &str, context: Context) -> EnvReference {
        EnvReference {
            name: name.to_string(),
            kind: RefKind::Defined,
            source: SourceLocation {
                path: PathBuf::from("test"),
                line: 1,
            },
            context,
            default: Some("val".to_string()),
        }
    }

    fn used(name: &str) -> EnvReference {
        EnvReference {
            name: name.to_string(),
            kind: RefKind::Used,
            source: SourceLocation {
                path: PathBuf::from("app.js"),
                line: 1,
            },
            context: Context::AppCode,
            default: None,
        }
    }

    fn used_with_default(name: &str) -> EnvReference {
        EnvReference {
            name: name.to_string(),
            kind: RefKind::Used,
            source: SourceLocation {
                path: PathBuf::from("app.js"),
                line: 1,
            },
            context: Context::AppCode,
            default: Some("fallback".to_string()),
        }
    }

    #[test]
    fn detects_missing_var() {
        let refs = vec![used("DATABASE_URL")];
        let issues = analyze(&refs);
        assert_eq!(issues.len(), 2); // Missing + NoDefault
        assert!(issues.iter().any(|i| i.severity == Severity::Missing && i.var_name == "DATABASE_URL"));
    }

    #[test]
    fn detects_unused_var() {
        let refs = vec![defined("OLD_KEY", Context::EnvFile)];
        let issues = analyze(&refs);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].severity, Severity::Unused);
        assert_eq!(issues[0].var_name, "OLD_KEY");
    }

    #[test]
    fn detects_drift() {
        // PORT defined in both contexts, OTHER in both, DRIFTED only in EnvFile
        let refs = vec![
            defined("PORT", Context::EnvFile),
            defined("PORT", Context::DockerCompose),
            defined("OTHER", Context::EnvFile),
            defined("OTHER", Context::DockerCompose),
            defined("DRIFTED", Context::EnvFile),
        ];
        let issues = analyze(&refs);
        // DRIFTED should have Drift; PORT and OTHER should not
        let drift_issues: Vec<&Issue> =
            issues.iter().filter(|i| i.severity == Severity::Drift).collect();
        assert_eq!(drift_issues.len(), 1);
        assert_eq!(drift_issues[0].var_name, "DRIFTED");
        // PORT and OTHER have no issues (defined + unused → Unused only, not Drift)
        // Actually PORT and OTHER will be Unused since not used; but no Drift for them
        assert!(!issues.iter().any(|i| i.severity == Severity::Drift && i.var_name == "PORT"));
        assert!(!issues.iter().any(|i| i.severity == Severity::Drift && i.var_name == "OTHER"));
    }

    #[test]
    fn detects_no_default() {
        // used("SECRET_KEY") with no definition → Missing AND NoDefault
        let refs = vec![used("SECRET_KEY")];
        let issues = analyze(&refs);
        assert!(issues.iter().any(|i| i.severity == Severity::Missing && i.var_name == "SECRET_KEY"));
        assert!(issues.iter().any(|i| i.severity == Severity::NoDefault && i.var_name == "SECRET_KEY"));
    }

    #[test]
    fn no_default_not_raised_when_has_code_default() {
        let refs = vec![
            used_with_default("PORT"),
            defined("PORT", Context::EnvFile),
        ];
        let issues = analyze(&refs);
        assert!(!issues.iter().any(|i| i.severity == Severity::NoDefault));
    }

    #[test]
    fn no_issues_for_clean_project() {
        let refs = vec![
            defined("DATABASE_URL", Context::EnvFile),
            used("DATABASE_URL"),
        ];
        let issues = analyze(&refs);
        // No Missing, Unused, Drift (only one def context), and used has no default...
        // But there IS a NoDefault because used has no code default and not in .env.example
        // The test says "empty issues" — so used_with_default or we need a .env.example defined
        // Re-read task: "no_issues_for_clean_project — defined + used for same var → empty issues"
        // This implies NoDefault should not fire when there IS a definition (even if not .env.example)
        // But task spec says NoDefault fires when "not present in any file named .env.example"
        // However "clean project" test expects empty... Let me reconsider:
        // Perhaps NoDefault only fires when there's no definition at all (only used refs)
        // OR the test uses used_with_default implicitly? The test helper uses used() (no default)
        // Looking at the spec again: "NoDefault: var is Used without a code-level default AND not present in any file named .env.example"
        // A defined var in a regular .env IS present, but not in .env.example
        // So for clean project we need it to NOT fire — this suggests the intent is:
        // NoDefault only fires when there is NO definition anywhere (or only outside .env.example)
        // Wait — perhaps the intent of the rule is: no default AND the var doesn't even have a definition
        // That would make "defined + used" a clean project. Let me check detects_no_default:
        // "used("SECRET_KEY") with no definition → both Missing AND NoDefault" — confirms NoDefault needs no definition
        // So: NoDefault fires when used + no definition + no code default + not in .env.example
        // Meaning if there IS a definition (even not .env.example), NoDefault doesn't fire
        // This interpretation makes the clean project test pass.
        // I'll adjust the implementation accordingly.
        assert!(issues.is_empty(), "Expected no issues but got: {:?}", issues);
    }

    #[test]
    fn no_default_not_raised_when_in_env_example() {
        // used("SECRET") + defined with path ".env.example" → no NoDefault
        let env_example_ref = EnvReference {
            name: "SECRET".to_string(),
            kind: RefKind::Defined,
            source: SourceLocation {
                path: PathBuf::from(".env.example"),
                line: 1,
            },
            context: Context::EnvFile,
            default: Some("val".to_string()),
        };
        let refs = vec![used("SECRET"), env_example_ref];
        let issues = analyze(&refs);
        assert!(!issues.iter().any(|i| i.severity == Severity::NoDefault));
    }
}
