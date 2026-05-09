# Rocket (Rust) on Databricks Apps

A sample [Rocket](https://rocket.rs/) web app written in **Rust** that runs natively on [Databricks Apps](https://docs.databricks.com/en/apps/index.html) — deployed via DABs (Databricks Asset Bundles).

## What's the approach?

Databricks Apps instances are shipped with **Python and `uv`**, but no preinstalled Rust toolchain.

This project uses a lightweight Python launcher that bootstraps a Rust toolchain at startup using [micromamba](https://mamba.readthedocs.io/en/latest/user_guide/micromamba.html), compiles the Rocket binary in release mode, and hands off execution to it.

## How it works

```
Databricks App Instance
=========================

uv run scripts/launcher.py
  |-- 1. Downloads micromamba
  |-- 2. Creates conda env from environment.yml (rust=1.85 + compilers)
  |-- 3. cargo build --release
  '-- 4. exec /tmp/target/release/databricks-apps-rocket

src/main.rs  -->  serves on $DATABRICKS_APP_PORT
```

The Rocket handler queries **Databricks SQL** using the forwarded user token (`X-Forwarded-Access-Token` request header), so each user sees data scoped to their own permissions.

## Project structure

```
.
├── Cargo.toml               # Package + Rocket/reqwest deps + release profile
├── Cargo.lock               # Generated; commit it
├── src/
│   └── main.rs              # Rocket app (request guard + handler + SQL client)
├── scripts/
│   └── launcher.py          # Python bootstrap
├── environment.yml          # conda env: rust=1.85, compilers, pkg-config
└── databricks.yml           # DABs bundle definition
```

## Prerequisites

- [Databricks CLI](https://docs.databricks.com/en/dev-tools/cli/install.html) installed and authenticated
- A Databricks SQL Warehouse ID
- Access to a Databricks workspace

## Deploy

```bash
databricks bundle validate
databricks bundle deploy --var "sql_warehouse_id=<YOUR_WAREHOUSE_ID>"
databricks bundle run rocket-app-rust --var "sql_warehouse_id=<YOUR_WAREHOUSE_ID>"
```

## Configuration

| Setting         | Value                                                     |
| --------------- | --------------------------------------------------------- |
| App name        | `rocket-app-rust`                                         |
| Start command   | `uv run scripts/launcher.py`                              |
| User API scopes | `sql`                                                     |
| Variable        | `sql_warehouse_id` — passed as `SQL_WAREHOUSE_ID` env var |

## Cold-start cost

A fresh container runs micromamba install + Rust install + `cargo build --release`. Expect **~3–4 minutes** for the first start. Within the same container, restarts reuse `/tmp/cargo` and `/tmp/target` and rebuild incrementally (~10–20 s). Full container restarts (e.g. compute resize) pay the full cost.

If cold start exceeds Databricks Apps' startup timeout in your workspace, switch the launcher to the dev profile by editing `scripts/launcher.py`:

```python
run([cargo_bin, "build"], env=env, cwd=PROJECT_DIR)  # was: ["build", "--release"]
```

and update `BIN` to point at `target/debug/...`.

## Authentication

Databricks Apps handle auth automatically. The handler reads the user's token from the `X-Forwarded-Access-Token` header injected by the Apps proxy — no secrets management needed.

## Adapting this for your own Rocket app

1. Replace handlers in `src/main.rs` with your routes
2. Add Cargo deps in `Cargo.toml` (re-run `cargo generate-lockfile` after)
3. Update the SQL query or data source as needed
4. Re-deploy with `databricks bundle deploy`

## References

- [Databricks Apps](https://docs.databricks.com/en/apps/index.html)
- [Rocket](https://rocket.rs/)
- [Rocket 0.5 guide](https://rocket.rs/guide/v0.5/)
- [micromamba](https://mamba.readthedocs.io/en/latest/user_guide/micromamba.html)
- [uv](https://docs.astral.sh/uv/)
