use exbooster_core::cleaner::{default_targets, scan};

fn main() {
    let targets = default_targets();
    for entry in scan(&targets) {
        let mb = entry.bytes as f64 / (1024.0 * 1024.0);
        println!("{:<15} {:>8.2} MB ({} files)", entry.id, mb, entry.files);
    }
}
