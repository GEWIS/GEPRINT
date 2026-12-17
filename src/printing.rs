//! CUPS access: listing printers and submitting jobs through `lp`/`lpstat`.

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
                    "sides must be one-sided, two-sided-long-edge or two-sided-short-edge".into(),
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

pub async fn printer_names() -> Result<Vec<String>, String> {
    let out = Command::new("lpstat")
        .arg("-a")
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
        .filter(|l| !l.starts_with(char::is_whitespace))
        .filter_map(|l| l.split_whitespace().next().map(str::to_string))
        .collect())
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

/// Read a request body (upload or machine API) of at most 32 MiB; the
/// limit is enforced while reading. The caller checks the content.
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
        if bytes.len() + chunk.len() > crate::api::MAX_FILE_BYTES {
            return Err(format!(
                "file too large; the limit is {} MB",
                crate::api::MAX_FILE_MB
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
