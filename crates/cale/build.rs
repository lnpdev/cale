use std::{env, path::Path};

const WEB_BUILD: &str = "../../web/build";

fn main() {
    // Bundle filenames are hashed, so a new frontend build must trigger a recompile.
    println!("cargo::rerun-if-changed={WEB_BUILD}");
    // Migrations are embedded at compile time too.
    println!("cargo::rerun-if-changed=migrations");

    // Debug builds read the frontend from disk, release builds embed it.
    let is_release = env::var("PROFILE").is_ok_and(|profile| profile == "release");
    if is_release && !Path::new(WEB_BUILD).join("200.html").exists() {
        println!("cargo::error=web/build is missing, run `bun run build` in web/ first");
    }
}
