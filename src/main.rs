//! GEPRINT: upload a file and print it on a CUPS queue.

mod api;
mod app;
mod style;

#[cfg(feature = "server")]
mod printing;

use app::App;

fn main() {
    // With both the `web` and `server` features on, `launch` would pick the
    // web platform and panic natively, so the server gets its own entry that
    // serves the app and its server functions.
    #[cfg(not(feature = "server"))]
    dioxus::launch(App);

    #[cfg(feature = "server")]
    dioxus::serve(|| async move { Ok(dioxus::server::router(App)) });
}
