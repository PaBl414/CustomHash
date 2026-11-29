# mnu32 algorithm specification

This document specifies the complete mnu32 algorithm shipped in CustomHash 1.0.0 and 1.1.0. The historical implementation called this configuration MNU32-v2 with std and exact selected. The algorithm name and application version are display metadata. The frame defined below is the sole input to the permutation. All indexing is zero-based. A byte has eight bits. The algorithm is deterministic.

## Text and byte framing

Accept only well-formed UTF-8 per [RFC 3629](https://www.rfc-editor.org/rfc/rfc3629). Preserve Unicode scalars, including NUL and a leading BOM. Apply no Unicode or case normalization. Report the raw byte offset at the start of the first invalid sequence, including a truncated sequence at EOF.

Hash every input byte as supplied, including CR, LF, whitespace, a UTF-8 BOM and NUL. The byte count L is the UTF-8 input length, with a maximum of `2^64-1`. The context is the literal UTF-8 encoding of zero to 64 ASCII characters drawn from `A-Z a-z 0-9 . _ / -`.

| Field | Bytes |
|---|---|
| Magic | `4D 4E 33 32` |
| Frame version | `02` |
| Profile | `01` (fixed legacy profile byte) |
| Text policy | `00` (fixed legacy text-policy byte) |
| Format | `01` for han or `02` for url |
| Context length | One unsigned byte |
| Context | ASCII context bytes |
| Text | Original UTF-8 bytes |
| End marker | `80` |
| Padding | Zero to 63 zero bytes, until the frame length is 56 modulo 64 |
| Length | `L` as an unsigned little-endian 64-bit integer |

For an empty context and `abc` in Han format, the frame consists of `4D 4E 33 32 02 01 00 01 00 61 62 63 80`, then 43 zero bytes, then `03 00 00 00 00 00 00 00`. At 46 text bytes the frame still fits one block. At 47 it needs two.

## Permutation

The state `A[r,c]` is 8 rows by 16 columns of bytes. Row-major index is `16r+c`. A fresh permutation starts at round zero, and executes exactly 24 rounds (q = 0 through 23). Within one stage all reads use the stage's input, except the specified sequential computation of `x` then `y` in stage 5.

Use polynomial arithmetic in GF(2^8) with modulus `0x11D` (x⁸+x⁴+x³+x²+1). Bit `i` is the coefficient of xⁱ. Field addition is XOR. To multiply bytes, multiply their polynomials over GF(2), then reduce by x^8 + x^4 + x^3 + x^2 + 1. Equivalently, multiplying by x shifts left one bit, retains the low eight bits and XORs 0x1D if the input's high bit was set. A right operand's bit i selects the left operand multiplied by x^i. XOR the selected terms. Rotations wrap displaced high bits into the low bits. `inv(b) = b^254` in the field for nonzero `b`, with `inv(0)=0`. `rotl8` is an eight-bit left rotation.

1. **Round constants.** From `g[0] = 0xB7E1`, compute `g[i+1] = (3*g[i]) mod 65537` and `t = g[i+1]-1`. Set `K[i] = (t mod 256) XOR floor(t/256)`. Define `B[r,c] = A[r,c] XOR K[128q + 16r + c]` in round `q`.
2. **Substitute.** For `y = inv(b)`, define `S(b) = y XOR rotl8(y,1) XOR rotl8(y,4) XOR 0xA7`. Compute `U[r,c] = S(B[r,c])`.
3. **Shift rows.** For `d = [0,1,2,3,5,8,11,13]`, set `V[r,c] = U[r,(c+d[r]) mod 16]`.
4. **Mix columns.** Let `X = [01,07,16,2B,3D,52,68,7F]` and `Y = [80,8D,A1,B4,C7,DA,E2,F9]`, in hex. Set `M[r,j] = inv(X[r] XOR Y[j])`. Compute `W[r,c]` by XOR-ing `M[r,j] * V[j,c]` over the eight values of `j`, with multiplication in the field.
5. **Mix pairs.** For each row and `h = 0..7`, pair column `i = (2h + (q mod 2)) mod 16` with `j = (i+1) mod 16`. With inputs `a=W[r,i]` and `b=W[r,j]`, compute `x=(a+rotl8(b,3)) mod 256` and `y=b XOR rotl8(x,5)`. Write `x` at `i` and `y` at `j`. Every round uses all five stages.

## Absorption and extraction

Start with an all-zero state. Partition the frame into 64-byte blocks. For each block, XOR byte `k` into position `R(k)=(k mod 8, 2*floor(k/8))`. Apply the complete permutation after every block. After the last block and its permutation, XOR `0xA3` into `A[7,15]`, then apply the complete permutation once more. Read `R(0),R(1),…` in order. The Han digest takes 64 bytes. The URL digest takes 24 bytes.

## Encodings

Both formats encode exactly 32 Unicode scalar values and have disjoint alphabets. Detect the format from the canonical encoded digest. Supply the original context separately for verification. Switching the format requires recomputing the entire fingerprint because the format byte is part of the frame.

### Han

Read consecutive pairs as big-endian unsigned 16-bit words. Map each word `w` to one Unicode scalar as follows. Ranges and offsets are in hex.

| Word range | Scalar calculation | Scalar range |
|---|---|---|
| `0000–51FF` | `4E00 + w` | `4E00–9FFF` |
| `5200–6BBF` | `3400 + w - 5200` | `3400–4DBF` |
| `6BC0–FFFF` | `20000 + w - 6BC0` | `20000–2943F` |

Decode with the inverse mapping. Reject other scalars, separators and extra whitespace.

### URL

Read the 24 bytes in order with the most significant bits first, and encode each of the 32 six-bit values using:

```text
ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_
```

No padding or separators are used. This is the URL-safe alphabet from [RFC 4648 §5](https://www.rfc-editor.org/rfc/rfc4648#section-5). The incremental bytes `00` through `17` in hex encode as `AAECAwQFBgcICQoLDA0ODxAREhMUFRYX`.

## Frozen vectors

In the input column, \r and \n denote literal line-ending bytes. The multiplication sign denotes repetition. The scalar notation in K12 and K13 gives the code points in order. A dash in the context column denotes the empty string.

| ID | Input | Format | Context | Canonical fingerprint |
|---|---|---|---|---|
| K01 | empty | han | - | `𡴦𥼨𤢍𦀘𤘂𣘠㝴𠳷䄑𣜽𠜈𤵡韀𧯾𢍀𦳌𧄛斬㯟㢡𦍡𧳁胭脃𠋯𧿸𠅡𣔂𦔫阄執嵢` |
| K02 | empty | url | - | `Bc0qKB2NSgux9RVjxO7HJ0VJpVyyhGo0` |
| K03 | `abc` | han | - | `𢻂𠳅𤶸𩇫蝌倾鿨𥀚恢𧁺弲𦘈𨁭𠘃宾𨣉𦛮𡶅㿑袑𥱃𥹣𥓒𧵵𡃐版𨽑噆𦈇𦸩𧅚繵` |
| K04 | `abc` | url | - | `UZqtidrNY6qKUvgSxvkHcoWSvL4s6_Wq` |
| K07 | `abc` | han | `demo/v1` | `𡑑𠱬𦱃㵹𦿊𠎸䅄𥩂郴𤜶𠍁𤶐瞢𠭌𨍲㣺禾𥯼鼊𧎟圷儃椳𣈘𥩓桵囐媧𡹨𨇚鵕鮢` |
| K10 | `a\nb\nc\n` | url | - | `sOfZMAvDPmtSxC8SYf-OvgWcKZOIBhVo` |
| K12 | `U+00E9` | han | - | `𢱃䠺𦖌𧣾𧷂𣒪棇𨷈𥍥𤚯𣰯渘飞𤭪𢁲搳𤵯𥣖缗𢫇𤨟写𦨫𨃨脫𧚒欋𢭃𧴐𤤽𡻸𣒩` |
| K13 | `U+0065 U+0301` | han | - | `𨐘𡃘懨𣾣𥾒晒㤖𥻤𡫆𥏣𠢺𠈎𧟷𨪛礘㒎膀潎碗𢍉𤢶𨱽稄𠮪𩀟爸𣞾鏒𨢪𥼵恠𢎽` |
| K15 | `a × 46` | url | - | `eejnRJzMfjab8dnGfEzgBZ3_yspwM6M3` |
| K16 | `a × 47` | url | - | `2GTiskuelv6VVRhMkGRIdCjj-Y5dvIfd` |
| K17 | `a × 54` | url | - | `x_ZtMEB2KzsASiZAwTFc5Yz2tMf8R52n` |
| K18 | `a × 55` | url | - | `sNTbjJCN4JggQhAwvixm771rxRmjN0Ll` |
| K19 | `a × 56` | url | - | `g4_10gpUcyY9eyQN454zRqcZBgRXZFL8` |
| K20 | `a × 64` | url | - | `ry61AUY_46nDYd-G1HIC79SEUU0tsca-` |
| K21 | `a × 128` | url | - | `EaW2ExvdDfSaOCAzy4GHGg2u1QuD84C0` |
| K22 | `a × 256` | url | - | `GLQzxwU8wpRMngoOEgfvNC1VgPRAnnbO` |
| K23 | `abc` | url | `x × 64` | `v_1vpwO1QFCgQnuxaMtn7wK1xwGN5596` |
| K24 | `a\r\nb\rc\n` | url | - | `X0Qpu3Uve-isQBOLX1Mbqe72qUeervsx` |

The compatibility IDs retain their original numbering.

For streaming implementations, process the frame as bytes become available and buffer any partial 64-byte block. Validate UTF-8 across read boundaries before hashing a complete code point. Chunk boundaries do not enter the frame.

### Intermediate checkpoints

| Checkpoint | Hex bytes in order |
|---|---|
| Substitution for inputs 00–0F | `a7b4dcf51a358ec38bd81c8733f29575` |
| Matrix row 0 | `54531cf2a378f042` |
| Round 0 constants, first 16 | `8794c3db6d30d193e83f3fbe3ebca711` |
| Round 1 constants, first 16 | `53b3b41cd209fdf90c3654fdf3ed0674` |
| K01 frame block | `4d4e3332020100010080` followed by 54 zero bytes |
| K01 state row 0 after the first round | `a9d50d62a71245709a2b0bc17235cbc0` |
| K01 state row 0 after the first permutation | `17773db96b63001283641e27c650daac` |
| K01 state row 0 after the final permutation | `8873b1875ff9498edc2acf4f6e30d032` |
| K01 raw digest | `88e6cae8b44dcbd8b1c2a1e0557478b75f11a2fd72c8b92149c0e7be8f00d88cdcdb17ac59df56a1cf21e88132ed33036eafebb86d21a0c2d0eb480409f70f62` |
| K04 raw digest | `519aad89dacd63aa8a52f812c6f907728592bcbe2cebf5aa` |
