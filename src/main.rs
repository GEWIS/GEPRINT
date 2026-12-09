use dioxus::html::FileData;
use dioxus::prelude::*;
use dioxus_fullstack::payloads::FileStream;

const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;
const MAX_FILE_MB: usize = MAX_FILE_BYTES / (1024 * 1024);

fn main() {
    dioxus::launch(App);
}

/// The message a server function failed with, without the framework's wrapping.
fn error_text(e: &ServerFnError) -> String {
    match e {
        ServerFnError::ServerError { message, .. } => message.clone(),
        e => e.to_string(),
    }
}

#[component]
fn App() -> Element {
    let mut printers = use_resource(list_printers);
    let mut selected = use_signal(String::new);
    let mut filename = use_signal(String::new);
    let mut file = use_signal(|| None::<FileData>);
    let mut status = use_signal(String::new);
    let mut copies = use_signal(|| 1u32);
    let mut collate = use_signal(|| true);
    let mut sides = use_signal(|| "two-sided-long-edge".to_string());
    let mut pages = use_signal(String::new);
    let mut number_up = use_signal(|| 1u32);
    let mut orientation = use_signal(|| "auto".to_string());
    let mut preview_url = use_signal(String::new);
    let mut preview_kind = use_signal(String::new); // "image" | "pdf" | ""
    let mut theme = use_signal(|| "dark".to_string());
    // Initialise theme once from the saved choice or the OS preference.
    use_effect(move || {
        spawn(async move {
            if let Ok(v) = document::eval(
                "return localStorage.getItem('gp-theme') || \
                 (window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark');",
            )
            .await
            {
                if let Some(t) = v.as_str() {
                    if t == "light" || t == "dark" {
                        theme.set(t.to_string());
                    }
                }
            }
        });
    });

    rsx! {
        document::Title { "GEPRINT" }
        style { {CSS} }
        main { "data-theme": "{theme}",
            div { class: "topbar",
                h1 { title: "GEWIS Ervaart Papier Rijk In Nieuwe Teksten", "GEPRINT" }
                button {
                    r#type: "button",
                    class: "ghost theme-toggle",
                    title: "Toggle light / dark mode",
                    onclick: move |_| {
                        let next = if theme() == "light" { "dark" } else { "light" };
                        theme.set(next.to_string());
                        document::eval(&format!("localStorage.setItem('gp-theme','{next}');"));
                    },
                    if theme() == "light" { "🌙" } else { "☀" }
                }
            }
            p { class: "sub", "Upload a file and send it to a printer." }

            section {
                label { "Printer" }
                match &*printers.read() {
                    Some(Ok(list)) if !list.is_empty() => rsx! {
                        select {
                            value: "{selected}",
                            onchange: move |e| selected.set(e.value()),
                            option { value: "", disabled: true, selected: selected.read().is_empty(), "Select a printer…" }
                            for p in list.clone() {
                                option { value: "{p}", "{p}" }
                            }
                        }
                    },
                    Some(Ok(_)) => rsx! { p { class: "warn", "No printers found." } },
                    Some(Err(e)) => rsx! { p { class: "err", "Failed to list printers: {e}" } },
                    None => rsx! { p { "Loading printers…" } },
                }
                button { class: "ghost", onclick: move |_| printers.restart(), "↻ Refresh" }
            }

            section {
                label { "File" }
                div { class: "file-row",
                    label { class: "browse", r#for: "file-input", "Choose file" }
                    input {
                        id: "file-input",
                        class: "file-hidden",
                        r#type: "file",
                        accept: "application/pdf,image/png,image/jpeg,image/gif,image/bmp,image/tiff,image/webp,text/plain,.pdf,.png,.jpg,.jpeg,.gif,.bmp,.tif,.tiff,.webp,.txt",
                        onchange: move |e: FormEvent| async move {
                            let Some(f) = e.files().into_iter().next() else {
                                return;
                            };
                            if f.size() > MAX_FILE_BYTES as u64 {
                                status
                                    .set(
                                        format!(
                                            "✗ {} is {:.1} MB — the limit is {MAX_FILE_MB} MB.",
                                            f.name(),
                                            f.size() as f64 / (1024.0 * 1024.0),
                                        ),
                                    );
                                return;
                            }
                            status.set(String::new());
                            filename.set(f.name());
                            // Build a preview object-URL in the browser from the picked
                            // file, so we never ship the bytes back down just to show them.
                            let mime = f.content_type().unwrap_or_default();
                            file.set(Some(f));
                            let kind = if mime.starts_with("image/") {
                                "image"
                            } else if mime == "application/pdf" {
                                "pdf"
                            } else {
                                ""
                            };
                            if kind.is_empty() {
                                preview_url.set(String::new());
                                preview_kind.set(String::new());
                                return;
                            }
                            if let Ok(url) = document::eval(
                                "const el = document.getElementById('file-input');\
                                 const f = el && el.files && el.files[0];\
                                 if (!f) return '';\
                                 if (window.__gp_url) URL.revokeObjectURL(window.__gp_url);\
                                 window.__gp_url = URL.createObjectURL(f);\
                                 return window.__gp_url;",
                            )
                            .await
                            {
                                preview_url.set(url.as_str().unwrap_or("").to_string());
                                preview_kind.set(kind.to_string());
                            }
                        },
                    }
                    if !filename.read().is_empty() {
                        span { class: "fname", "{filename}" }
                        button {
                            r#type: "button",
                            class: "clear",
                            title: "Remove file",
                            onclick: move |_| {
                                filename.set(String::new());
                                file.set(None);
                                preview_url.set(String::new());
                                preview_kind.set(String::new());
                                // Reset the native input (so re-selecting the same file fires
                                // onchange) and release the preview object-URL.
                                document::eval(
                                    "document.getElementById('file-input').value = '';\
                                     if (window.__gp_url) { URL.revokeObjectURL(window.__gp_url); window.__gp_url = null; }",
                                );
                            },
                            "✕"
                        }
                    }
                }
            }

            section {
                label { "Copies" }
                input {
                    class: "num",
                    r#type: "number",
                    min: "1",
                    max: "999",
                    value: "{copies}",
                    onchange: move |e| {
                        let n = e.value().parse::<u32>().unwrap_or(1).clamp(1, 999);
                        copies.set(n);
                    },
                }
            }

            section {
                label { r#for: "collate", "Collate" }
                input {
                    id: "collate",
                    r#type: "checkbox",
                    title: "Print each copy as a complete set (1, 2, 3, 1, 2, 3) instead of page by page (1, 1, 2, 2, 3, 3)",
                    checked: collate(),
                    onchange: move |e| collate.set(e.checked()),
                }
            }

            section {
                label { "Sides" }
                select {
                    class: "sides",
                    value: "{sides}",
                    onchange: move |e| sides.set(e.value()),
                    option { value: "one-sided", selected: sides() == "one-sided", "Single-sided" }
                    option {
                        value: "two-sided-long-edge",
                        selected: sides() == "two-sided-long-edge",
                        "Double-sided — flip on long edge"
                    }
                    option {
                        value: "two-sided-short-edge",
                        selected: sides() == "two-sided-short-edge",
                        "Double-sided — flip on short edge"
                    }
                }
            }

            section {
                label { r#for: "pages", "Pages" }
                input {
                    id: "pages",
                    class: "pages",
                    r#type: "text",
                    placeholder: "All, or e.g. 1-3, 5",
                    value: "{pages}",
                    oninput: move |e| pages.set(e.value()),
                }
            }

            section {
                label { "Pages per sheet" }
                select {
                    value: "{number_up}",
                    onchange: move |e| number_up.set(e.value().parse().unwrap_or(1)),
                    for n in [1u32, 2, 4] {
                        option { value: "{n}", selected: number_up() == n, "{n}" }
                    }
                }
            }

            section {
                label { "Orientation" }
                select {
                    value: "{orientation}",
                    onchange: move |e| orientation.set(e.value()),
                    option { value: "auto", selected: orientation() == "auto", "Automatic" }
                    option { value: "portrait", selected: orientation() == "portrait", "Portrait" }
                    option { value: "landscape", selected: orientation() == "landscape", "Landscape" }
                }
            }

            if !preview_url.read().is_empty() {
                section { class: "preview-sec",
                    label { "Preview" }
                    div { class: "preview",
                        if preview_kind() == "image" {
                            img { src: "{preview_url}", alt: "Preview of the selected file" }
                        } else {
                            iframe { class: "pdf", src: "{preview_url}", title: "Preview of the selected file" }
                        }
                    }
                }
            }

            button {
                class: "primary",
                disabled: selected.read().is_empty() || file.read().is_none(),
                onclick: move |_| async move {
                    let Some(data) = file.read().clone() else {
                        return;
                    };
                    status.set("Printing…".into());
                    let res = print_file(
                            selected.read().clone(),
                            filename.read().clone(),
                            copies(),
                            collate(),
                            sides.read().clone(),
                            pages.read().clone(),
                            number_up(),
                            orientation.read().clone(),
                            FileStream::from(data),
                        )
                        .await;
                    match res {
                        Ok(job) => status.set(format!("✓ Submitted: {job}")),
                        Err(e) => status.set(format!("✗ {}", error_text(&e))),
                    }
                },
                "Print"
            }

            if !status.read().is_empty() {
                p { class: "status", "{status}" }
            }
        }
    }
}

/// List all CUPS printer names (`lpstat -e`).
#[server]
#[get("/api/printers")]
async fn list_printers() -> ServerFnResult<Vec<String>> {
    server::printer_names().await.map_err(ServerFnError::new)
}

/// The CUPS default destination, if one is set. Server-to-server callers use
/// it to pick a printer without hardcoding one.
#[server]
#[get("/api/printers/default")]
async fn default_printer() -> ServerFnResult<Option<String>> {
    server::default_printer().await.map_err(ServerFnError::new)
}

/// Print an uploaded file on `printer` with the given options (see
/// `server::JobOptions`). The file is streamed as the raw request body;
/// everything else travels in the query string. Returns the CUPS job id.
#[post("/api/print_file?printer&filename&copies&collate&sides&pages&number_up&orientation")]
#[allow(clippy::too_many_arguments)]
async fn print_file(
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
    let options = server::JobOptions::new(copies, collate, &sides, &pages, number_up, &orientation)
        .map_err(ServerFnError::new)?;
    server::check_printer(&printer).map_err(ServerFnError::new)?;
    let bytes = server::collect_body(upload)
        .await
        .map_err(ServerFnError::new)?;
    server::allowed_kind(&bytes).map_err(ServerFnError::new)?;
    server::submit(&printer, &filename, &options, &bytes)
        .await
        .map_err(ServerFnError::new)
}

#[cfg(feature = "server")]
mod server {
    use futures::{Stream, StreamExt};
    use tokio::process::Command;

    /// Reject anything that isn't a plausible CUPS queue name so it can never be
    /// smuggled into the `lp -d` argument as flags/paths.
    pub fn check_printer(name: &str) -> Result<(), String> {
        let valid = !name.is_empty()
            && name.len() <= 127
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
        if !valid {
            return Err("invalid printer name".into());
        }
        Ok(())
    }

    /// How `lp` should print a job. Built only through [`JobOptions::new`],
    /// which validates every value before it gets near the `lp` command line.
    pub struct JobOptions {
        copies: u32,
        /// Complete sets (1, 2, 3, 1, 2, 3) rather than page by page.
        collate: bool,
        sides: &'static str,
        /// Normalised page ranges (`1-3,5`); empty prints everything.
        pages: String,
        number_up: u32,
        /// IPP `orientation-requested` value; `None` lets the printer decide.
        orientation: Option<&'static str>,
    }

    impl JobOptions {
        pub fn new(
            copies: u32,
            collate: bool,
            sides: &str,
            pages: &str,
            number_up: u32,
            orientation: &str,
        ) -> Result<Self, String> {
            if !(1..=999).contains(&copies) {
                return Err("copies must be between 1 and 999".into());
            }
            let sides = match sides {
                "one-sided" => "one-sided",
                "two-sided-long-edge" => "two-sided-long-edge",
                "two-sided-short-edge" => "two-sided-short-edge",
                _ => {
                    return Err(
                        "sides must be one-sided, two-sided-long-edge or two-sided-short-edge"
                            .into(),
                    )
                }
            };
            if !matches!(number_up, 1 | 2 | 4) {
                return Err("pages per sheet must be 1, 2 or 4".into());
            }
            let orientation = match orientation {
                "auto" => None,
                "portrait" => Some("3"),
                "landscape" => Some("4"),
                _ => return Err("orientation must be auto, portrait or landscape".into()),
            };
            Ok(Self {
                copies,
                collate,
                sides,
                pages: parse_pages(pages)?,
                number_up,
                orientation,
            })
        }
    }

    /// Page selection: empty for all pages, else comma-separated `N` or `N-M`
    /// with 1 ≤ N ≤ M ≤ 99999, at most 32 of them. Returns it normalised
    /// (no whitespace, no leading zeros) for `-o page-ranges=`.
    fn parse_pages(pages: &str) -> Result<String, String> {
        if pages.trim().is_empty() {
            return Ok(String::new());
        }
        let invalid = || {
            "invalid pages: use page numbers and ranges like 1-3,5 \
             (pages 1–99999, at most 32 ranges)"
                .to_string()
        };
        let number = |n: &str| {
            let n = n.trim();
            (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                .then(|| n.parse::<u32>().ok())
                .flatten()
                .filter(|n| (1..=99999).contains(n))
        };
        let mut ranges = Vec::new();
        for range in pages.split(',') {
            if ranges.len() == 32 {
                return Err(invalid());
            }
            let normalised = match range.split_once('-') {
                Some((start, end)) => match (number(start), number(end)) {
                    (Some(start), Some(end)) if start <= end => format!("{start}-{end}"),
                    _ => return Err(invalid()),
                },
                None => number(range).ok_or_else(invalid)?.to_string(),
            };
            ranges.push(normalised);
        }
        Ok(ranges.join(","))
    }

    /// The CUPS default destination (`lpstat -d`), if one is set.
    pub async fn default_printer() -> Result<Option<String>, String> {
        let out = Command::new("lpstat")
            .arg("-d")
            .output()
            .await
            .map_err(|e| format!("failed to run lpstat: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "lpstat exited {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        // "system default destination: Office", or "no system default destination".
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .find_map(|l| l.split_once("system default destination:"))
            .map(|(_, name)| name.trim().to_string())
            .filter(|name| !name.is_empty()))
    }

    pub async fn printer_names() -> Result<Vec<String>, String> {
        let out = Command::new("lpstat")
            .arg("-e")
            .output()
            .await
            .map_err(|e| format!("failed to run lpstat: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "lpstat exited {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect())
    }

    /// Sniff the file's real type from its leading bytes and reject anything we
    /// don't want to hand to the printer (executables, archives, office blobs, …).
    /// This is the security boundary: the browser-sent MIME is untrusted, so we
    /// decide purely from content. Returns a human label on success.
    pub fn allowed_kind(bytes: &[u8]) -> Result<&'static str, String> {
        let b = bytes;
        let starts = |sig: &[u8]| b.len() >= sig.len() && &b[..sig.len()] == sig;

        if starts(b"%PDF-") {
            return Ok("PDF");
        }
        if starts(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
            return Ok("PNG image");
        }
        if starts(&[0xFF, 0xD8, 0xFF]) {
            return Ok("JPEG image");
        }
        if starts(b"GIF87a") || starts(b"GIF89a") {
            return Ok("GIF image");
        }
        if starts(b"BM") {
            return Ok("BMP image");
        }
        if starts(&[0x49, 0x49, 0x2A, 0x00]) || starts(&[0x4D, 0x4D, 0x00, 0x2A]) {
            return Ok("TIFF image");
        }
        if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
            return Ok("WEBP image");
        }
        // Plain text: valid UTF-8 with no control chars other than tab/newline/CR.
        if std::str::from_utf8(b).is_ok()
            && !b
                .iter()
                .any(|&c| c < 0x09 || (c > 0x0D && c < 0x20) || c == 0x7F)
        {
            return Ok("text");
        }
        Err("Unsupported file type. Allowed: PDF, images (PNG, JPEG, GIF, BMP, TIFF, WEBP) and plain text.".into())
    }

    /// Read a request body of at most 32 MiB; the limit is enforced while
    /// reading. The caller checks the content.
    pub async fn collect_body<S, B, E>(mut body: S) -> Result<Vec<u8>, String>
    where
        S: Stream<Item = Result<B, E>> + Unpin,
        B: AsRef<[u8]>,
        E: std::fmt::Display,
    {
        let mut bytes = Vec::new();
        while let Some(chunk) = body.next().await {
            let chunk = chunk.map_err(|e| format!("upload failed: {e}"))?;
            let chunk = chunk.as_ref();
            if bytes.len() + chunk.len() > crate::MAX_FILE_BYTES {
                return Err(format!(
                    "file too large; the limit is {} MB",
                    crate::MAX_FILE_MB
                ));
            }
            bytes.extend_from_slice(chunk);
        }
        if bytes.is_empty() {
            return Err("empty file".into());
        }
        Ok(bytes)
    }

    /// Hand `bytes` to `lp`. The printer name must have passed [`check_printer`].
    pub async fn submit(
        printer: &str,
        filename: &str,
        options: &JobOptions,
        bytes: &[u8],
    ) -> Result<String, String> {
        let title = if filename.is_empty() {
            "geprint"
        } else {
            filename
        };

        // Pipe the bytes straight into `lp` via stdin: no temp file to race on
        // deletion, no filename-extension format sniffing. `lp` with no file
        // argument reads the job from stdin.
        // Duplex is expressed two ways because drivers disagree: `sides=` is the
        // IPP name, while many PPD-based drivers only honour `Duplex=`. Sending
        // both means whichever the queue understands wins; the other is ignored.
        let duplex = match options.sides {
            "two-sided-long-edge" => "DuplexNoTumble",
            "two-sided-short-edge" => "DuplexTumble",
            _ => "None",
        };
        let mut lp = Command::new("lp");
        lp.arg("-d")
            .arg(printer)
            .arg("-t")
            .arg(title)
            .arg("-n")
            .arg(options.copies.to_string())
            .arg("-o")
            .arg(format!("collate={}", options.collate))
            .arg("-o")
            .arg(format!("sides={}", options.sides))
            .arg("-o")
            .arg(format!("Duplex={duplex}"));
        if !options.pages.is_empty() {
            lp.arg("-o").arg(format!("page-ranges={}", options.pages));
        }
        if options.number_up != 1 {
            lp.arg("-o").arg(format!("number-up={}", options.number_up));
        }
        if let Some(orientation) = options.orientation {
            lp.arg("-o")
                .arg(format!("orientation-requested={orientation}"));
        }
        let mut child = lp
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("failed to run lp: {e}"))?;

        {
            use tokio::io::AsyncWriteExt;
            let mut stdin = child.stdin.take().ok_or("failed to open lp stdin")?;
            stdin
                .write_all(bytes)
                .await
                .map_err(|e| format!("failed to write to lp: {e}"))?;
            stdin.shutdown().await.ok();
        }

        let out = child
            .wait_with_output()
            .await
            .map_err(|e| format!("failed to wait for lp: {e}"))?;

        if !out.status.success() {
            return Err(format!(
                "lp exited {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        // lp prints e.g. "request id is Office-42 (1 file(s))".
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

const CSS: &str = r#"
* { box-sizing: border-box; }
main {
  --bg: #0f1115; --fg: #e6e6e6; --muted: #9aa0aa; --field: #171a21;
  --border: #2a2f3a; --browse: #2a2f3a; --browse-bd: #3a4150; --browse-fg: #fff;
  --fname: #c7ccd6; --preview-bg: #0b0d11; --accent: #d8232a;
  max-width: 34rem; margin: 3rem auto; padding: 0 1.25rem; color: var(--fg);
}
main[data-theme="light"] {
  --bg: #f6f7f9; --fg: #1a1d23; --muted: #5b6270; --field: #fff;
  --border: #d3d7de; --browse: #e9ebef; --browse-bd: #c7ccd6; --browse-fg: #1a1d23;
  --fname: #333a45; --preview-bg: #eceef1; --accent: #d8232a;
}
body { margin: 0; font: 16px/1.5 system-ui, sans-serif; }
/* Paint the page background from the active theme. */
body:has(main[data-theme="light"]) { background: #f6f7f9; }
body:has(main[data-theme="dark"]) { background: #0f1115; }
.topbar { display: flex; align-items: center; justify-content: space-between; gap: .6rem; }
h1 { margin: 0 0 .25rem; font-size: 2rem; letter-spacing: -.02em; }
h1[title] { cursor: help; }
.theme-toggle { font-size: 1.1rem; line-height: 1; padding: .4rem .6rem; }
.sub { color: var(--muted); margin: .25rem 0 1.5rem; }
section { margin: 1.25rem 0; display: flex; flex-wrap: wrap; align-items: center; gap: .6rem; }
label { min-width: 4rem; font-weight: 600; }
.file-row { flex: 1; min-width: 12rem; display: flex; align-items: center; gap: .6rem;
  padding: .4rem .5rem; border-radius: .5rem; border: 1px solid var(--border); background: var(--field); }
.file-hidden { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px;
  overflow: hidden; clip: rect(0 0 0 0); border: 0; }
.browse { flex: 1; text-align: center; padding: .4rem .85rem; border-radius: .4rem; cursor: pointer;
  font-weight: 600; color: var(--browse-fg); background: var(--browse); border: 1px solid var(--browse-bd); transition: background .15s; }
.browse:hover { filter: brightness(1.12); }
.file-row:has(.fname) .browse { flex: 0 0 auto; text-align: left; }
.fname { flex: 1; min-width: 0; color: var(--fname); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.clear { flex: 0 0 auto; width: 2rem; height: 2rem; display: inline-flex; align-items: center;
  justify-content: center; padding: 0; border-radius: .4rem; line-height: 1; font-size: 1rem;
  color: var(--muted); background: transparent; border: 1px solid var(--border); }
.clear:hover { color: #fff; background: var(--accent); border-color: var(--accent); }
select, .num, .pages { padding: .5rem .6rem; border-radius: .5rem; border: 1px solid var(--border);
  background: var(--field); color: var(--fg); }
select, .pages { flex: 1; min-width: 12rem; }
.num { width: 5rem; }
button { padding: .55rem 1rem; border-radius: .5rem; border: 0; cursor: pointer; font-weight: 600; }
button:disabled { opacity: .45; cursor: not-allowed; }
.primary { background: var(--accent); color: #fff; width: 100%; margin-top: .5rem; padding: .7rem; font-size: 1.05rem; }
.ghost { background: transparent; color: var(--muted); border: 1px solid var(--border); }
.status { margin-top: 1rem; padding: .7rem .9rem; border-radius: .5rem; background: var(--field); border: 1px solid var(--border); }
.preview-sec { flex-direction: column; align-items: stretch; }
.preview { border: 1px solid var(--border); border-radius: .5rem; overflow: hidden; background: var(--preview-bg); }
.preview img { display: block; max-width: 100%; max-height: 26rem; margin: 0 auto; }
.preview .pdf { display: block; width: 100%; height: 26rem; border: 0; }
.warn { color: #e6b800; } .err, .status:has(+ *) { color: #ff6b6b; }
"#;
