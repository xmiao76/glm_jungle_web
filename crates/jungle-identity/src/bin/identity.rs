//! Prints the identity as JSON so the Node build tooling reads the same constants as Rust.
//! Usage: `cargo run -q -p jungle-identity`
fn main() {
    let identity = jungle_identity::json();
    if let Err(problem) = jungle_identity::validate() {
        eprintln!("Invalid identity: {problem}");
        std::process::exit(1);
    }
    print!("{identity}");
}
