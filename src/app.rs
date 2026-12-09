use crate::api::{list_printers, print_file, MAX_FILE_BYTES, MAX_FILE_MB};
use crate::style::CSS;
use dioxus::html::FileData;
use dioxus::prelude::*;
use dioxus_fullstack::payloads::FileStream;

/// The message a server function failed with, without the framework's wrapping.
fn error_text(e: &ServerFnError) -> String {
    match e {
        ServerFnError::ServerError { message, .. } => message.clone(),
        e => e.to_string(),
    }
}

#[component]
pub fn App() -> Element {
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
