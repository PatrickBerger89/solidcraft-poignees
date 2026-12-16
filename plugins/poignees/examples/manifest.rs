//! Écrit le plugin.json du plugin : `cargo run --quiet -p poignees --example poignees-manifest`.

fn main() {
    print!("{}", poignees::plugin_json());
}
