# CustomHash 1.1.0 analysis

## Compatibility and component checks

The 24-round permutation, frame, digest extraction and encodings match the 1.0.0 algorithm. The identifier remains mnu32. All 18 frozen vectors passed, together with regression inputs captured from the 1.0.0 executable for ASCII punctuation, Polish text, emoji and an embedded NUL. Tests cover verification, different input sources, padding boundaries and arbitrary UTF-8 chunk splits.

For the substitution, all 255 nonzero input differences had 256 observations, zero hits at output difference zero and a maximum table entry of four. All 12,869 nonempty square minors of the column matrix had nonzero determinants in GF(2^8) modulo 0x11D. Counts by size were 64, 784, 3,136, 4,900, 3,136, 784, 64 and 1. All 65,536 field products, 256 substitution values and 16,384 coefficient products matched the independent polynomial reference. For 34 test states, all 24 round checkpoints matched both the independent reference and the historical table backend.

## Diffusion study

SplitMix64 seed `0x4D4E553332763200` generated 32 row-major states. For each state, 1,024 runs flipped one input bit, counted from the least significant bit of each byte. The study recorded XOR populations against a shared baseline after rounds 1 through 8 and 24. Both implementations produced identical results for all 294,912 observations and identical CSV bytes. The zero-based sample and bit below reproduce the global minimum at each checkpoint. Ties select the lowest input bit and then the first sample for that bit.

| Round | Minimum changed | Input bit at minimum | Sample | Mean changed | Bit with lowest mean | Lowest mean |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 24 | 766 | 25 | 57.24026 | 915 | 46.43750 |
| 2 | 329 | 917 | 8 | 490.53204 | 567 | 460.59375 |
| 3 | 450 | 584 | 28 | 512.14484 | 688 | 503.62500 |
| 4 | 447 | 361 | 12 | 512.08093 | 223 | 502.78125 |
| 5 | 444 | 529 | 8 | 512.12524 | 441 | 504.28125 |
| 6 | 442 | 396 | 23 | 511.84842 | 950 | 502.87500 |
| 7 | 444 | 444 | 17 | 512.00641 | 622 | 502.21875 |
| 8 | 444 | 37 | 27 | 512.18414 | 1017 | 502.62500 |
| 24 | 446 | 978 | 26 | 512.03473 | 241 | 502.78125 |

### Average changed bits by input column

Each value averages 64 input bits from the named column across all 32 samples.

| Input column | Round 1 | Round 2 | Round 4 | Round 8 |
|---:|---:|---:|---:|---:|
| 0 | 55.51221 | 489.47852 | 512.07812 | 512.60303 |
| 1 | 59.16602 | 492.03711 | 512.17090 | 512.30078 |
| 2 | 55.46387 | 487.53223 | 512.53027 | 512.18848 |
| 3 | 58.79053 | 491.47949 | 511.67090 | 512.27197 |
| 4 | 55.34717 | 488.18750 | 512.68359 | 512.32861 |
| 5 | 58.98730 | 492.73438 | 511.67041 | 512.23633 |
| 6 | 55.21582 | 488.09326 | 512.36328 | 511.77734 |
| 7 | 58.73486 | 492.77148 | 512.68604 | 512.93213 |
| 8 | 55.40527 | 488.53076 | 512.13281 | 512.06836 |
| 9 | 59.09863 | 491.40381 | 511.59619 | 511.62842 |
| 10 | 55.69873 | 489.00000 | 511.94678 | 512.07666 |
| 11 | 59.19971 | 493.06885 | 511.63135 | 511.86914 |
| 12 | 55.37402 | 487.97705 | 512.07812 | 511.94238 |
| 13 | 58.98584 | 493.53369 | 511.50488 | 512.24463 |
| 14 | 55.55469 | 489.14404 | 512.19482 | 512.22705 |
| 15 | 59.30957 | 493.54053 | 512.35645 | 512.25098 |

Two independent uniform 1,024-bit states would differ by 512 bits on average. These trials share baseline states and describe observed diffusion. The cryptanalytic security margin remains unknown.

Reproduce the [9,216-row CSV](diffusion-mnu32.csv) using this command.

```sh
cargo test --release --locked --lib diffusion_full -- --ignored --nocapture
```

The test reproduces both implementations and writes `target/analysis/diffusion-mnu32.csv`. The committed CSV SHA-256 is `51f31e757eaffe1772b9b3909d6d12a985a7ce266878549ec890943de1765e76`.

## Performance

Both versions were measured consecutively with `cargo bench --bench throughput --locked` on the same Intel Core i5-4690K under Windows x86-64, with rustc 1.100.1 (`20ddd0171`), thin LTO and one codegen unit. The benchmark hashes repeated ASCII text to Han with an empty context. It warms each input size and reports the median of seven samples of at least 200 ms per backend.

| Input | 1.0.0 ns/op | 1.0.0 MiB/s | 1.1.0 ns/op | 1.1.0 MiB/s | Time ratio |
|---|---:|---:|---:|---:|---:|
| 32 B | 8,870.7 | 3.440 | 92,721.5 | 0.329 | 10.45x |
| 4 KiB | 266,437.5 | 14.661 | 2,936,004.3 | 1.330 | 11.02x |
| 1 MiB | 66,689,633.3 | 14.995 | 772,078,900.0 | 1.295 | 11.58x |

## Optimized code inspection

Inspected rustc's post-ThinLTO assembly for the Windows `x86_64-pc-windows-gnu` release binary. The release profile sets `opt-level = 3`, `lto = "thin"` and `codegen-units = 1`. The compiler used the target's default CPU features. The following command emits assembly and a linked executable.

```sh
cargo rustc --release --bin CustomHash --locked --offline -- --emit=asm,link
```

The inspected `customhash::permutation::permute` symbol includes the inlined substitution, row shifts, column mixing and pair mixing. In the emitted customhash compilation unit, it spans lines 1289–2515. Substitution loads use the row offset and round-constant position. Field operations use registers and fixed-address loads and stores. Mixing reads use the column counter plus a fixed row shift, and packed masks use the row counter. Pair accesses use public round parity and pair indices. The conditional branches test public counters or their bounds, including the bounds-check panic path. A COFF comparison tied the compiler output to the packaged Windows executable. The linked 5,669-byte permutation matched all 5,297 non-relocation bytes of the post-LTO object. The remaining 372 bytes are 93 four-byte linker relocations. SHA-256 of the linked permutation bytes is `5c3cdb90a777d24ed0043f7cee510d84a830f1ca1933f0dd400111c4eb7861b7`. The inspection covers that permutation on this target. Linux and other builds remain uninspected. UTF-8 validation and variable input length have separate execution characteristics.

## Verification coverage

On Windows GNU x86-64, both baseline test profiles, both 1.1.0 test profiles, Clippy with warnings denied, formatting and the locked offline release build passed. The full release diffusion test passed, including a byte-for-byte comparison with the tracked CSV. Linux and Rust 1.85 checks are configured in GitHub Actions. Their results are pending.
