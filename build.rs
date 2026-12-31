//! Puts the weights and the labels of `.nemalite` where the program can include them.

use std::{env, fs, path::Path};

fn main() {
    // Cargo doesn't notice the first frozen weights without this.
    println!("cargo::rerun-if-changed=.nemalite");

    // `sito learn` starts from the weights in the program and the labels they come from. Their files are
    // named after the declaration of the network, so there is only one of each.
    let out = env::var("OUT_DIR").expect("Cargo sets it");
    for (folder, extension, name) in [
        (".nemalite/labels", "csv", "labels.csv"),
        (".nemalite/artifacts", "bin", "weights.bin"),
    ] {
        let files = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut files = files.map(|file| file.path());
        let file = files.find(|path| path.extension().is_some_and(|e| e == extension));
        // Before the first `cargo nemalite freeze` there is none.
        let bytes = file.map_or_else(Vec::new, |file| {
            fs::read(file).expect("the file is readable")
        });
        fs::write(Path::new(&out).join(name), bytes).expect("OUT_DIR is writable");
    }
}
