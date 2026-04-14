use assert_cmd::Command;
use predicates::prelude::*;

fn fixture_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn clean_project_no_issues() {
    let path = fixture_path("clean");
    Command::cargo_bin("envdiff")
        .unwrap()
        .arg("--path")
        .arg(&path)
        .assert()
        .success()
        .stdout(predicate::str::contains("No issues found"));
}

#[test]
fn missing_var_detected() {
    let path = fixture_path("missing_var");
    Command::cargo_bin("envdiff")
        .unwrap()
        .arg("--path")
        .arg(&path)
        .assert()
        .stdout(
            predicate::str::contains("DATABASE_URL")
                .and(predicate::str::contains("missing")),
        );
}

#[test]
fn unused_var_detected() {
    let path = fixture_path("unused_var");
    Command::cargo_bin("envdiff")
        .unwrap()
        .arg("--path")
        .arg(&path)
        .assert()
        .stdout(
            predicate::str::contains("OLD_KEY")
                .and(predicate::str::contains("unused")),
        );
}

#[test]
fn drift_detected() {
    let path = fixture_path("drift");
    Command::cargo_bin("envdiff")
        .unwrap()
        .arg("--path")
        .arg(&path)
        .assert()
        .stdout(
            predicate::str::contains("DATABASE_URL")
                .and(predicate::str::contains("drift")),
        );
}

#[test]
fn ci_mode_exits_1_on_errors() {
    let path = fixture_path("missing_var");
    Command::cargo_bin("envdiff")
        .unwrap()
        .arg("--path")
        .arg(&path)
        .arg("--ci")
        .assert()
        .failure()
        .code(1);
}

#[test]
fn ci_mode_exits_0_on_clean() {
    let path = fixture_path("clean");
    Command::cargo_bin("envdiff")
        .unwrap()
        .arg("--path")
        .arg(&path)
        .arg("--ci")
        .assert()
        .success();
}

#[test]
fn json_output_is_valid() {
    let path = fixture_path("missing_var");
    let output = Command::cargo_bin("envdiff")
        .unwrap()
        .arg("--path")
        .arg(&path)
        .arg("--json")
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("output should be valid JSON");
    assert!(parsed.is_array(), "JSON output should be an array");
}

#[test]
fn ignore_flag_filters_vars() {
    let path = fixture_path("missing_var");
    Command::cargo_bin("envdiff")
        .unwrap()
        .arg("--path")
        .arg(&path)
        .arg("--ignore")
        .arg("DATABASE_URL")
        .assert()
        .success()
        .stdout(predicate::str::contains("No issues found"));
}

#[test]
fn severity_filter_works() {
    let path = fixture_path("unused_var");
    Command::cargo_bin("envdiff")
        .unwrap()
        .arg("--path")
        .arg(&path)
        .arg("--severity")
        .arg("unused")
        .assert()
        .stdout(predicate::str::contains("OLD_KEY"));
}
