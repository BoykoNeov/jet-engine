//! The COMMITTED sandbox page is its template + the browser build it embeds.
//!
//! A program of its own because it fails whenever the page was not rebuilt after a template change:
//! GitHub runs it in the job `committed-page`, beside `sandbox-page-current`
//! (`rust/sandbox-wasm/check.ps1 -Part current`), so a stale page never reddens a shard of real checks.

use turbojet::sandbox::{splice_page, unbase64};

fn read(rel: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel);
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
}

#[test]
fn the_built_page_is_the_splice_of_its_template() {
    let page = read("docs/sandbox/turbojet-sandbox.html");
    let coded: Vec<&str> = page.split("const WASM_B64 = \"").skip(1)
        .map(|rest| rest.split_once("\";").expect("unclosed build").0).collect();
    assert_eq!(coded.len(), 1, "the page must embed exactly one browser build");
    assert!(coded[0].len() > 100_000, "the embedded build is implausibly small: {} chars", coded[0].len());
    assert!(splice_page(&read("docs/sandbox/template.html"), &unbase64(coded[0])) == page,
               "docs/sandbox/turbojet-sandbox.html is not its template + its build: a hand edit, or a template \
                change without `rust/sandbox-wasm/build.ps1`");
}
