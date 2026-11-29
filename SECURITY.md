# Security scope

mnu32 is an experimental deterministic text fingerprint. Its suitability is limited to local comparisons and educational use. Keep passwords, authentication, signatures and authenticity decisions on established, reviewed primitives designed for those uses.

The algorithm and its settings are public. Anyone with a fingerprint can test guesses offline. Two different texts can produce the same fingerprint. A verification match establishes equality of fingerprints. The context is a public domain label.

In a classical ideal-function model, for an output of `n` bits, generic collision search takes on the order of `2^(n/2)` evaluations and random-target preimage search takes on the order of `2^n`. The idealized generic collision-work estimates are 2^256 for the 512-bit Han encoding and 2^96 for the 192-bit URL encoding. The actual resistance of mnu32 is unknown. Since 1.1.0 the permutation uses fixed-iteration field arithmetic and addresses derived from public indices. Inspection of the optimized Windows GNU x86-64 permutation found branches and memory addresses derived from public counters and positions. That finding is limited to the inspected build and permutation. Input length and UTF-8 handling have separate execution characteristics. See the [analysis report](docs/analysis/report.md).

The application has no networking, telemetry or history. It is intended for local use. Shell history and other processes with sufficient local access may see arguments. UTF-8 conformance tests and frozen vectors establish implementation compatibility. mnu32 has had no independent cryptographic review.

Background references are the [NIST hash functions project](https://csrc.nist.gov/projects/hash-functions) and the [OWASP Password Storage Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html).
