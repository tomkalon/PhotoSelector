//! Prawdziwe odbieranie bez okna programu, dla `tests/phone.cjs`: `odbior <folder> <nazwa sesji>`, a potem polecenia po jednym w wierszu.
use photoselector_phone::inbox::{Home, Inbox};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let (place, name) = (PathBuf::from(args.next().expect("folder")), args.next().expect("nazwa"));
    let inbox = Inbox::default();
    for line in std::io::stdin().lines().map_while(Result::ok) {
        match line.trim() {
            "open" => inbox.open(|t| eprintln!("{t}")).expect("serwer"),
            "aim" => {
                let root = place.join(&name);
                inbox.aim(Some(Home { name: name.clone(), dir: root.clone(), fresh: !root.exists(), root }))
            }
            "code" => inbox.code(),
            "end" => inbox.end(),
            "clear" => inbox.clear(),
            _ => {}
        }
        println!("{}", serde_json::to_string(&inbox.view(true)).expect("stan"));
    }
    inbox.end();
}
