//! Zbiera licencje bibliotek wbudowanych w program: `cargo run --release -p photoselector-core --example licenses`.
//! Wynik trafia do `LICENSE-LIBRARIES.txt`. Uruchomić przed wydaniem, gdy zmienił się `Cargo.lock`.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;

fn main() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = std::process::Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let meta: Value = serde_json::from_slice(&out.stdout).unwrap();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let packages: BTreeMap<String, &Value> = meta["packages"].as_array().unwrap().iter().map(|p| (text(&p["id"]), p)).collect();
    let nodes: BTreeMap<String, &Value> = meta["resolve"]["nodes"].as_array().unwrap().iter().map(|n| (text(&n["id"]), n)).collect();
    // tylko to, co trafia do programu, bez narzędzi do budowania i testów
    let mut todo: Vec<String> = packages.iter().filter(|(_, p)| p["name"] == "photoselector").map(|(id, _)| id.clone()).collect();
    let mut used = BTreeSet::new();
    while let Some(id) = todo.pop() {
        if used.insert(id.clone()) {
            let normal = |d: &&Value| d["dep_kinds"].as_array().unwrap().iter().any(|k| k["kind"].is_null());
            todo.extend(nodes[&id]["deps"].as_array().unwrap().iter().filter(normal).map(|d| text(&d["pkg"])));
        }
    }
    // ten sam tekst wypisujemy raz, z listą bibliotek
    let mut texts: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut list = String::new();
    let mut without = Vec::new();
    for p in used.iter().map(|id| packages[id]).filter(|p| !p["source"].is_null()) {
        let name = format!("{} {}", text(&p["name"]), text(&p["version"]));
        writeln!(list, "{name}: {} {}", text(&p["license"]), text(&p["repository"])).unwrap();
        let manifest = text(&p["manifest_path"]);
        let mut found = false;
        // biblioteki w C mają własną licencję w `vendor`
        let dir = Path::new(&manifest).parent().unwrap();
        for f in [dir.to_path_buf(), dir.join("vendor")].iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
            let file = f.file_name().to_string_lossy().to_lowercase();
            if ["license", "licence", "copying", "notice", "copyright", "unlicense"].iter().any(|n| file.starts_with(n)) && f.path().is_file() {
                let t = String::from_utf8_lossy(&std::fs::read(f.path()).unwrap()).replace("\r\n", "\n");
                texts.entry(t.trim().to_string()).or_default().insert(name.clone());
                found = true;
            }
        }
        if !found {
            without.push(name);
        }
    }
    let mut s = format!("Biblioteki wbudowane w PhotoSelector i ich licencje.\nPlik tworzy narzędzie core/examples/licenses.rs.\n\n{list}");
    if !without.is_empty() {
        write!(s, "\nBez osobnego pliku licencji w paczce (obowiązuje licencja podana wyżej): {}\n", without.join(", ")).unwrap();
    }
    for (t, names) in &texts {
        write!(s, "\n{}\n{}\n\n{t}\n", "=".repeat(80), names.iter().cloned().collect::<Vec<_>>().join(", ")).unwrap();
    }
    std::fs::write("LICENSE-LIBRARIES.txt", &s).unwrap();
    println!("bibliotek {}, różnych tekstów {}, bez pliku licencji {}, {} kB", list.lines().count(), texts.len(), without.len(), s.len() / 1000);
}
