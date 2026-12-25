//! Puts the weights and the labels of `.seams` where the program can include them.

use std::{env, fs, path::Path};

fn main() {
    // Cargo doesn't notice the first frozen weights without this.
    println!("cargo::rerun-if-changed=.seams");

    // `sito learn` starts from the weights in the program and the labels they come from. Their files are
    // named after the declaration of the network, so there is only one of each.
    let out = env::var("OUT_DIR").expect("Cargo sets it");
    for (folder, extension, name) in [
        (".seams/labels", "csv", "labels.csv"),
        (".seams/artifacts", "bin", "weights.bin"),
    ] {
        let files = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut files = files.map(|file| file.path());
        let file = files.find(|path| path.extension().is_some_and(|e| e == extension));
        // Before the first `cargo kintsugi freeze` there is none.
        let bytes = file.map_or_else(Vec::new, |file| {
            fs::read(file).expect("the file is readable")
        });
        fs::write(Path::new(&out).join(name), bytes).expect("OUT_DIR is writable");
    }
}
