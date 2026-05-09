# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
import os
import subprocess
from pathlib import Path

PROJECT_DIR = Path(__file__).resolve().parent.parent

MICROMAMBA_URL = "https://micro.mamba.pm/api/micromamba/linux-64/latest"
MAMBA_ROOT = Path("/tmp/mamba")
ENV_PREFIX = MAMBA_ROOT / "env"
MICROMAMBA_BIN = MAMBA_ROOT / "bin" / "micromamba"
ENVIRONMENT_YML = PROJECT_DIR / "environment.yml"

CARGO_TARGET_DIR = Path("/tmp/target")
BIN_NAME = "databricks-apps-rocket"
BIN = CARGO_TARGET_DIR / "release" / BIN_NAME


def run(
    cmd: list[str],
    *,
    env: dict[str, str] | None = None,
    cwd: Path | None = None,
) -> None:
    """Run a command, streaming stdout/stderr line-by-line in real time."""
    print(f">>> {' '.join(cmd)}", flush=True)
    proc = subprocess.Popen(
        cmd,
        env=env,
        cwd=cwd,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    assert proc.stdout is not None
    for line in proc.stdout:
        print(line, end="", flush=True)
    returncode = proc.wait()
    if returncode != 0:
        raise SystemExit(
            f"\nCommand failed with exit code {returncode}: {' '.join(cmd)}"
        )


def install_micromamba() -> None:
    """Download micromamba static binary to /tmp."""
    MAMBA_ROOT.mkdir(parents=True, exist_ok=True)
    run(
        [
            "sh",
            "-c",
            f"curl -Ls {MICROMAMBA_URL} | tar -xvj -C {MAMBA_ROOT} bin/micromamba",
        ]
    )
    print(f"micromamba installed to {MICROMAMBA_BIN}", flush=True)


def install_environment() -> None:
    """Create a conda environment with the Rust toolchain from environment.yml."""
    run(
        [
            str(MICROMAMBA_BIN),
            "create",
            "-y",
            "-p",
            str(ENV_PREFIX),
            "-f",
            str(ENVIRONMENT_YML),
        ]
    )
    print("Rust toolchain environment created.", flush=True)


def rust_env() -> dict[str, str]:
    """Build environment for running the Rust toolchain from the conda prefix."""
    env = os.environ.copy()
    env["PATH"] = f"{ENV_PREFIX / 'bin'}:{env.get('PATH', '')}"
    # Databricks Apps containers don't set HOME for the launcher subprocess;
    # cargo build scripts (and rustc) consult HOME for various caches.
    env.setdefault("HOME", "/tmp")
    env["CARGO_HOME"] = "/tmp/cargo"
    env["CARGO_TARGET_DIR"] = str(CARGO_TARGET_DIR)
    # Strip symbols (also set in Cargo.toml) — keeps the binary small.
    env["RUSTFLAGS"] = "-C link-arg=-s"
    return env


def build_app() -> None:
    """Compile the Rocket app in release mode."""
    env = rust_env()
    cargo_bin = str(ENV_PREFIX / "bin" / "cargo")
    # Note: --locked requires a committed Cargo.lock. The first launcher run on a
    # fresh repo will fail this if Cargo.lock is missing — generate it locally
    # with `cargo generate-lockfile` before deploying, or drop --locked.
    run([cargo_bin, "build", "--release"], env=env, cwd=PROJECT_DIR)
    print(f"Rocket binary built at {BIN}", flush=True)


def start_app() -> None:
    """Start the Rocket app, replacing the current process."""
    os.execvpe(str(BIN), [str(BIN)], rust_env())


def main() -> None:
    install_micromamba()
    install_environment()
    build_app()
    start_app()


if __name__ == "__main__":
    main()
