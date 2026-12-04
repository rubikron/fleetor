//! Does a Tauri 2 window on macOS (WKWebView) get its own localStorage from
//! `data_store_identifier` or `data_directory`? See docs/notes/test-mode-notes.md.
//!
//! Usage: test-mode-webview --write <value> [--store <any text>] [--dir <path>]
//! Prints one JSON line: what `localStorage["probe"]` held before this run wrote.

use std::time::Duration;

use tauri::{WebviewUrl, WebviewWindowBuilder};

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == name).and_then(|at| args.get(at + 1).cloned())
}

/// 16 bytes from any text, so a run names a store by a readable word.
fn store_id(text: &str) -> [u8; 16] {
    let mut id = [0u8; 16];
    for (at, byte) in text.bytes().enumerate() {
        id[at % 16] ^= byte.wrapping_add(at as u8);
    }
    id
}

fn main() {
    let write = arg("--write").expect("--write <value>");
    let store = arg("--store");
    let dir = arg("--dir");
    tauri::Builder::default()
        .setup(move |app| {
            let url = WebviewUrl::App(format!("index.html?write={write}").into());
            let mut builder = WebviewWindowBuilder::new(app, "probe", url)
                .visible(false)
                .on_navigation(|url| {
                    if url.scheme() != "spike" {
                        return true;
                    }
                    let json = url.query().unwrap_or_default();
                    let decoded = percent_decode(json);
                    println!("{decoded}");
                    std::process::exit(0);
                });
            if let Some(store) = &store {
                builder = builder.data_store_identifier(store_id(store));
            }
            if let Some(dir) = &dir {
                builder = builder.data_directory(dir.into());
            }
            builder.build()?;
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(15));
                eprintln!("timed out: the page never reported");
                std::process::exit(3);
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run the spike");
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' && at + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&text[at + 1..at + 3], 16) {
                out.push(byte);
                at += 3;
                continue;
            }
        }
        out.push(bytes[at]);
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
