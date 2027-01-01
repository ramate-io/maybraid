# GitHub Actions

Cargo Check and Test use [the reusable Nix workflow](nix-command.yml) on
Ubuntu 24.04. Run `nix develop .#ci` to reproduce the smaller Linux build
shell locally. Formatting still uses the default shell for the commit hooks.
The three push workflows use `branches: ["**"]` to include all branches.

## Cache behavior

- [rust-cache](https://github.com/Swatinem/rust-cache) keeps Cargo registry
  data and dependency artifacts under `target/`. The dev check, release
  tests and native Ubuntu smoke build have separate entries. Only successful
  builds on `main` publish them. A dependency change can restore the previous
  compatible entry and populate a new key. The environment hash uses a
  dedicated rustup home so the runner's other toolchains do not affect it.
- Both Cargo jobs restore the same Nix binary cache for the runner OS,
  architecture, flake and Rust toolchain. Only Cargo Check on `main` exports
  the store closure of its CI profile on a miss. Import keeps Nix signature
  checks enabled. Missing paths can still be fetched or built by Nix.
- Expect cold builds after a toolchain or shell change. After the first
  successful `main` push, check the next build's restore keys, time in
  `nix develop` and Cargo compile times. Use `gh cache list --limit 100`
  to check entry sizes and eviction alongside the packaging caches.

| Workflow | Trigger | What it checks or produces |
|---|---|---|
| [Cargo Check](cargo-check.yml) | Every push | `cargo check` in the flake shell. Warms dev dependencies and the shared Nix cache on `main`. |
| [Cargo Test](cargo-test.yml) | Every push | `cargo test --release --locked` in the flake shell. Saves rust-cache on `main` only. |
| [Pre-commit Formatting](pre-commit-formatting.yml) | Every push | Re-runs lib-pre-commit hooks on a throwaway commit and fails if the tree changes. Hooks are CI-only by default; opt in locally with `LIB_PRE_COMMIT_ENABLE=1`. |
| [Labels](labels.yml) | Push to `labels.yml`, or `workflow_dispatch` | Creates/updates the canonical issue labels. Deletes extras only on `main` (or a `debug(ci:labels:deletion)` commit). See [LABELS.md](LABELS.md). |
| [Script Smoke](script-smoke.yml) | Push to `main`, `pull_request`, `workflow_dispatch` | Native Ubuntu release build + lavapipe/Xvfb agent scripts. rust-cache saves on `main` only. |

Reusable [`nix-command.yml`](nix-command.yml) is `workflow_call` only. Other
workflows pass `command`, optional `nix_flake_path` (default `.`), and
`runner`.

Opt-in jobs (`ci-action::<name>` in the commit message) are indexed in
[ci-actions/README.md](ci-actions/README.md).
