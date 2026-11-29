# Security scope

mnu32 is an experimental deterministic text fingerprint. Its suitability is limited to local comparisons and educational use. Keep passwords, authentication, signatures and authenticity decisions on established, reviewed primitives designed for those uses.

The algorithm and its settings are public. Anyone with a fingerprint can test guesses offline. Two different texts can produce the same fingerprint. A verification match establishes equality of fingerprints. The context is a public domain label.

In a classical ideal-function model, for an output of `n` bits, generic collision search takes on the order of `2^(n/2)` evaluations and random-target preimage search takes on the order of `2^n`. Han carries 512 bits and URL carries 192 bits. These are output-width estimates. The actual resistance of mnu32 is unknown. The optimized implementation uses input-indexed lookup tables that can expose cache access patterns to an observer.

The application has no networking, telemetry or history. It is intended for local use. Shell history and other processes with sufficient local access may see arguments. UTF-8 conformance tests and frozen vectors establish implementation compatibility. mnu32 has had no independent cryptographic review.

Background references are the [NIST hash functions project](https://csrc.nist.gov/projects/hash-functions) and the [OWASP Password Storage Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html).
