# CustomHash

CustomHash is my original hashing project. Its current algorithm, `mnu32`, was designed by AI. The command-line tool and Rust library generate deterministic fingerprints of UTF-8 text offline, with no third-party dependencies.

## Build

Install Rust 1.85 or newer and a native linker. The default Windows Rust toolchain uses the Visual C++ build tools. On Linux, install your distribution's C compiler and linker.

```sh
cargo build --release --locked --offline
```

Run `target\release\CustomHash.exe` on Windows or `target/release/CustomHash` on Linux. Add the executable directory to PATH to use the commands below as written. From that directory in PowerShell, use `.\CustomHash.exe`.

## Usage

```text
CustomHash --version
CustomHash 1.1.0 (mnu32)

CustomHash hash --format url --text abc
UZqtidrNY6qKUvgSxvkHcoWSvL4s6_Wq

CustomHash verify --expect UZqtidrNY6qKUvgSxvkHcoWSvL4s6_Wq --text abc
MATCH

CustomHash hash --file notes.txt --context notes/v1
CustomHash hash --stdin --format url
CustomHash hash --text=
```

| Option | Behavior |
|---|---|
| `--text TEXT`, `--file PATH`, `--stdin` | Supply exactly one source. Use `--text=` for empty text and `--file -` for a file literally named `-`. |
| `--format han\|url` | Han is the hash default. It represents 64 bytes in 32 Unicode scalar values. URL represents 24 bytes in 32 ASCII characters. Verification detects the format unless you select one explicitly. Each format hashes a distinct frame. |
| `--context LABEL` | Optional public label of up to 64 ASCII letters, digits, dots, underscores, slashes or hyphens. The default is empty. Use the same case-sensitive label when verifying. |
| `--expect DIGEST` | Required for `verify`. Supply the exact fingerprint as printed, without its trailing newline. |

The algorithm hashes exact UTF-8 bytes, including spaces, CR, LF and a leading BOM. File and stdin input can also contain NUL. In PowerShell, use single quotes for literal shell characters, for example `.\CustomHash.exe hash --format url --text '()@$!'`. Windows PowerShell 5.1 may drop embedded double quotes when passing native arguments. Use a UTF-8 file when the exact bytes matter. Some pipelines add a newline or transcode text. Shell history may expose arguments.

The exit codes are 0 for success, 1 for a verification mismatch, 2 for invalid arguments or a malformed fingerprint, 3 for invalid UTF-8 or an oversized input, and 4 for I/O failures.

## Rust library

Import `customhash`. Use `hash_text` for a complete string or `TextHasher::update` and `finalize` for streaming. `Config::default()` selects Han with an empty context. `Config::new(format, context)` validates custom settings.

Run `cargo test --locked` to check compatibility vectors and CLI behavior. Run `cargo bench --bench throughput --locked` to measure throughput. The [1.1.0 analysis report](docs/analysis/report.md) contains reproducible diffusion data, compatibility checks and the performance comparison with 1.0.0.

The algorithm is experimental. Its cryptographic resistance remains unverified. See the [complete algorithm specification](ALGORITHM.md) and [security scope](SECURITY.md).
