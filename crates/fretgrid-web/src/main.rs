mod ai_client;
mod app;
mod audio;
mod canvas;
mod components;
mod state;
mod stem_client;
mod storage;

use app::App;
use leptos::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    // Clear boot fallback text immediately when WASM initializes
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("boot-fallback"))
    {
        el.remove();
    }
    mount_to_body(App);
}
