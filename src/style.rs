//! Styles for the GEPRINT UI, injected into the app root.

pub const CSS: &str = r#"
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
