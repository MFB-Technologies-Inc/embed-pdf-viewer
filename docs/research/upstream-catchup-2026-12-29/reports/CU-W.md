# CU-W: the browser bridge

The Rust kernel now takes what upstream's `createKernel` takes: `platform`, `printer`, `fetch`, and the app's functions
among the `settings`. Everything upstream's framework packages and viewers import from `@embedpdf/core` and
`@embedpdf/plugin-*` has an answer through the redirects. `CU-W-D1` to `CU-W-D8` in `decisions-web.md` say where we
chose.

## The two suspected leaks

| Suspicion about `Memo` in `crates/epdf-web/src/exports.rs` | Verdict |
|---|---|
| closing a document drops the proxy of one reopened with its id | not real: the kernel opens the second only after the first one's close is over |
| a workspace view is kept for every id ever asked for | real: 52 entries where 2 were due, fixed in `16a2b720bc` |

## The strict policy

The Rust bundle passes all 11 of upstream's tests under the policy the viewer publishes, with nothing added:

```
default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; worker-src 'self'; img-src 'self' blob: data:;
connect-src 'self'; frame-src 'self' blob:; require-trusted-types-for 'script'; trusted-types embedpdf
```

`'wasm-unsafe-eval'` lets the page compile WebAssembly, which both PDFium and the kernel need. It doesn't allow
JavaScript's `eval`. From a CDN, its origin joins `script-src` and `connect-src`, and `worker-src` is `blob:`.

The first run failed two of the 11 on the missing signature font (`CU-W-D7`), with no violation reported.

## Tests

| Subject | Where, under `packages/core-wasm/test/` |
|---|---|
| functions, files, saving, messages, stacked adapters, printing, downloads | `platform.test.ts` |
| a changed id, a scope after close, an id used again | `document-scopes.test.ts` |
| freed views | `release.test.ts` |
| the imports and the tokens | `redirects.test.ts` |
| claims, half a surrogate pair, a key that builds its own CMS | `signature-claims.test.ts` |
| a typed mark's font | `stamp-fonts.test.ts` |

Tests of behaviour run on both kernels, so upstream's is the reference.

## Open

- `fonts` as a setting of the Rust stamp plugin, for native apps too (`CU-W-D7`).
- A saved document's bytes cross as base64, once in and once out. A `PERF:` note in `crates/epdf-web/src/platform.rs`
  says how to avoid it.
- `fontsPlugin` is still a stand-in, as before: no Rust plugin serves the document's fonts.
