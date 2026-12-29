// `sqlx::migrate!` embeds src/store/migrations at compile time, but cargo does
// not track that directory on its own: without this, adding a migration file
// with no other source change could ship a binary missing it.
fn main() {
    println!("cargo:rerun-if-changed=src/store/migrations");
}
