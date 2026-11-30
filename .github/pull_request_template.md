## What and why

<!-- What does this change, and why? Link the issue if there is one. -->

## How it was tested

<!-- Tests added, and how you checked the behaviour (app, CLI, Python, screenshots). -->

## Checklist

- [ ] One change per PR, small enough to review in one sitting.
- [ ] `cargo xtask ci` passes (fmt, clippy -D warnings, tests, assets, brands, layers, wasm).
- [ ] Tests for new behaviour, or a test that failed before the fix.
- [ ] Works on macOS, Windows, Linux and the web build (desktop-only code is behind `cfg`).
- [ ] No panics in shipped code: no `unwrap()`, `expect()`, `panic!` or unchecked indexing outside tests
      ([why and how](https://github.com/hertjo/splinx/blob/main/docs/development.md#robustness-splinx-never-crashes)).
- [ ] Docs updated where a reader should know about the change.
- [ ] Every new asset has a row in `ASSETS.md`; nothing copied from proprietary apps or GPL/AGPL code.
