+++
schema_version = 1
id = "structure-017"
key = "gitignore"
area = "structure"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = []
+++
# Replace the generated .gitignore with a short one

## Outcome

`.gitignore` lists only what this repository produces, and no source path is ignored by accident.

## Context

The root `.gitignore` is a 317-line Python/mkdocs template. Its line 243, `/site`, ignores every new file under the Astro site directory `site/`, so `git check-ignore -v site/newfile.md` matches, and it also ignores `lib/`, `build/`, `instance/`, `*.log`, `*.spec` and `*.manifest` anywhere. Find what must stay ignored with `git status --ignored`. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] `git check-ignore site/x.md crates/x/instance/a.txt crates/x/lib/a.rs` matches nothing.
- [x] `git check-ignore` matches each of `target/x`, `.venv/x`, `.pytest_cache/x`, `.ruff_cache/x`, `site/node_modules/x`, `site/dist/x`, `bindings/python/campion/_campion.abi3.so` and a `__pycache__/x.pyc` path.
- [x] `git ls-files -ci --exclude-standard` is empty.

## Validation

- Run the three git commands above.

## Result

Replaced the 317-line Python/mkdocs .gitignore template with a 16-line file that ignores only Rust/CMake build output, Python build and tool caches, the built extension module, and editor/OS files; site/, lib/ and instance/ paths are no longer ignored.

Validation:

- git check-ignore -v site/x.md crates/x/instance/a.txt crates/x/lib/a.rs matches nothing (exit 1)
- git check-ignore matches target/x, .venv/x, .pytest_cache/x, .ruff_cache/x, site/node_modules/x, site/dist/x, bindings/python/campion/_campion.abi3.so and crates/x/__pycache__/x.pyc
- git ls-files -ci --exclude-standard is empty
- git diff --check is clean
