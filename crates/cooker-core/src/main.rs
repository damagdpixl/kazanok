use std::io::Write;
use std::path::Path;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| {
        r"C:/Users/Admin/Documents/Obsidian/Default/00 Cooking/Книга рецептів".into()
    });
    let vault = cooker_core::parse_vault(Path::new(&dir));
    let json = match serde_json::to_string_pretty(&vault) {
        Ok(json) => json,
        Err(e) => {
            eprintln!("cannot serialise vault: {e}");
            std::process::exit(1);
        }
    };
    // Ignore a closed pipe (`| head`) instead of panicking on it.
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(json.as_bytes());
    let _ = out.write_all(b"\n");
}
