use envdiff::types;

fn main() {
    println!("envdiff v{}", env!("CARGO_PKG_VERSION"));
    // Ensure types module is referenced
    let _ = types::Severity::Missing;
}
