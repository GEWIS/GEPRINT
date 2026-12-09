//! Dioxus server functions: the UI endpoints, which double as the API for
//! server-to-server callers such as the Nextcloud print app. Auth is handled
//! by the reverse proxy in front of GEPRINT.

use dioxus::prelude::*;
use dioxus_fullstack::payloads::FileStream;

/// Upload limit, enforced while streaming (see `printing::collect_body`).
pub const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_FILE_MB: usize = MAX_FILE_BYTES / (1024 * 1024);

/// List all CUPS printer names (`lpstat -e`).
#[server]
#[get("/api/printers")]
pub async fn list_printers() -> ServerFnResult<Vec<String>> {
    crate::printing::printer_names()
        .await
        .map_err(ServerFnError::new)
}

/// The CUPS default destination, if one is set. Server-to-server callers use
/// it to pick a printer without hardcoding one.
#[server]
#[get("/api/printers/default")]
pub async fn default_printer() -> ServerFnResult<Option<String>> {
    crate::printing::default_printer()
        .await
        .map_err(ServerFnError::new)
}

/// Print an uploaded file on `printer` with the given options (see
/// `crate::printing::JobOptions`). The file is streamed as the raw request body;
/// everything else travels in the query string. Returns the CUPS job id.
#[post("/api/print_file?printer&filename&copies&collate&sides&pages&number_up&orientation")]
#[allow(clippy::too_many_arguments)]
pub async fn print_file(
    printer: String,
    filename: String,
    copies: u32,
    collate: bool,
    sides: String,
    pages: String,
    number_up: u32,
    orientation: String,
    upload: FileStream,
) -> ServerFnResult<String> {
    let options =
        crate::printing::JobOptions::new(copies, collate, &sides, &pages, number_up, &orientation)
            .map_err(ServerFnError::new)?;
    crate::printing::check_printer(&printer).map_err(ServerFnError::new)?;
    let bytes = crate::printing::collect_body(upload)
        .await
        .map_err(ServerFnError::new)?;
    crate::printing::allowed_kind(&bytes).map_err(ServerFnError::new)?;
    crate::printing::submit(&printer, &filename, &options, &bytes)
        .await
        .map_err(ServerFnError::new)
}
