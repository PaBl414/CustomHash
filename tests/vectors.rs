use customhash::{Config, Digest, Error, Format, TextHasher, hash_text};

struct Vector {
    id: &'static str,
    text: String,
    config: Config,
    format: Format,
    expected: &'static str,
}

impl Vector {
    fn new(
        id: &'static str,
        text: impl Into<String>,
        format: Format,
        context: &str,
        expected: &'static str,
    ) -> Self {
        Self {
            id,
            text: text.into(),
            config: Config::new(format, context).unwrap(),
            format,
            expected,
        }
    }
}

fn vectors() -> [Vector; 18] {
    use Format::{Han, Url};
    [
        Vector::new(
            "K01",
            "",
            Han,
            "",
            "𡴦𥼨𤢍𦀘𤘂𣘠㝴𠳷䄑𣜽𠜈𤵡韀𧯾𢍀𦳌𧄛斬㯟㢡𦍡𧳁胭脃𠋯𧿸𠅡𣔂𦔫阄執嵢",
        ),
        Vector::new("K02", "", Url, "", "Bc0qKB2NSgux9RVjxO7HJ0VJpVyyhGo0"),
        Vector::new(
            "K03",
            "abc",
            Han,
            "",
            "𢻂𠳅𤶸𩇫蝌倾鿨𥀚恢𧁺弲𦘈𨁭𠘃宾𨣉𦛮𡶅㿑袑𥱃𥹣𥓒𧵵𡃐版𨽑噆𦈇𦸩𧅚繵",
        ),
        Vector::new("K04", "abc", Url, "", "UZqtidrNY6qKUvgSxvkHcoWSvL4s6_Wq"),
        Vector::new(
            "K07",
            "abc",
            Han,
            "demo/v1",
            "𡑑𠱬𦱃㵹𦿊𠎸䅄𥩂郴𤜶𠍁𤶐瞢𠭌𨍲㣺禾𥯼鼊𧎟圷儃椳𣈘𥩓桵囐媧𡹨𨇚鵕鮢",
        ),
        Vector::new(
            "K10",
            "a\nb\nc\n",
            Url,
            "",
            "sOfZMAvDPmtSxC8SYf-OvgWcKZOIBhVo",
        ),
        Vector::new(
            "K12",
            "\u{00e9}",
            Han,
            "",
            "𢱃䠺𦖌𧣾𧷂𣒪棇𨷈𥍥𤚯𣰯渘飞𤭪𢁲搳𤵯𥣖缗𢫇𤨟写𦨫𨃨脫𧚒欋𢭃𧴐𤤽𡻸𣒩",
        ),
        Vector::new(
            "K13",
            "e\u{0301}",
            Han,
            "",
            "𨐘𡃘懨𣾣𥾒晒㤖𥻤𡫆𥏣𠢺𠈎𧟷𨪛礘㒎膀潎碗𢍉𤢶𨱽稄𠮪𩀟爸𣞾鏒𨢪𥼵恠𢎽",
        ),
        Vector::new(
            "K15",
            "a".repeat(46),
            Url,
            "",
            "eejnRJzMfjab8dnGfEzgBZ3_yspwM6M3",
        ),
        Vector::new(
            "K16",
            "a".repeat(47),
            Url,
            "",
            "2GTiskuelv6VVRhMkGRIdCjj-Y5dvIfd",
        ),
        Vector::new(
            "K17",
            "a".repeat(54),
            Url,
            "",
            "x_ZtMEB2KzsASiZAwTFc5Yz2tMf8R52n",
        ),
        Vector::new(
            "K18",
            "a".repeat(55),
            Url,
            "",
            "sNTbjJCN4JggQhAwvixm771rxRmjN0Ll",
        ),
        Vector::new(
            "K19",
            "a".repeat(56),
            Url,
            "",
            "g4_10gpUcyY9eyQN454zRqcZBgRXZFL8",
        ),
        Vector::new(
            "K20",
            "a".repeat(64),
            Url,
            "",
            "ry61AUY_46nDYd-G1HIC79SEUU0tsca-",
        ),
        Vector::new(
            "K21",
            "a".repeat(128),
            Url,
            "",
            "EaW2ExvdDfSaOCAzy4GHGg2u1QuD84C0",
        ),
        Vector::new(
            "K22",
            "a".repeat(256),
            Url,
            "",
            "GLQzxwU8wpRMngoOEgfvNC1VgPRAnnbO",
        ),
        Vector::new(
            "K23",
            "abc",
            Url,
            &"x".repeat(64),
            "v_1vpwO1QFCgQnuxaMtn7wK1xwGN5596",
        ),
        Vector::new(
            "K24",
            "a\r\nb\rc\n",
            Url,
            "",
            "X0Qpu3Uve-isQBOLX1Mbqe72qUeervsx",
        ),
    ]
}

#[test]
fn all_frozen_vectors_match_and_round_trip() {
    for vector in vectors() {
        let digest = hash_text(&vector.text, &vector.config).unwrap();
        assert_eq!(digest.to_string(), vector.expected, "{}", vector.id);
        assert_eq!(digest.format(), vector.format, "{}", vector.id);
        assert_eq!(vector.expected.chars().count(), 32, "{}", vector.id);
        let parsed: Digest = vector.expected.parse().unwrap();
        assert_eq!(parsed.format(), vector.format, "{}", vector.id);
        assert_eq!(parsed, digest, "{}", vector.id);
        assert_eq!(parsed.to_string(), vector.expected, "{}", vector.id);
    }
    assert_eq!(
        vectors()[3].expected.parse::<Digest>().unwrap().as_bytes(),
        [
            0x51, 0x9a, 0xad, 0x89, 0xda, 0xcd, 0x63, 0xaa, 0x8a, 0x52, 0xf8, 0x12, 0xc6, 0xf9,
            0x07, 0x72, 0x85, 0x92, 0xbc, 0xbe, 0x2c, 0xeb, 0xf5, 0xaa
        ]
    );
}

#[test]
fn all_frozen_vectors_are_independent_of_chunk_boundaries() {
    for vector in vectors() {
        let bytes = vector.text.as_bytes();
        let expected: Digest = vector.expected.parse().unwrap();
        for split in 0..=bytes.len() {
            let mut hasher = TextHasher::new(&vector.config);
            for chunk in [b"", &bytes[..split], b"", &bytes[split..], b""] {
                hasher.update(chunk).unwrap();
            }
            assert_eq!(
                hasher.finalize().unwrap(),
                expected,
                "{} split {split}",
                vector.id
            );
        }

        let mut hasher = TextHasher::new(&vector.config);
        for byte in bytes {
            hasher.update(b"").unwrap();
            hasher.update(std::slice::from_ref(byte)).unwrap();
        }
        hasher.update(b"").unwrap();
        assert_eq!(
            hasher.finalize().unwrap(),
            expected,
            "{} bytewise",
            vector.id
        );
    }
}

#[test]
fn rejects_invalid_utf8_with_the_original_offset_and_retains_errors() {
    let invalid: &[&[u8]] = &[
        &[0x80],
        &[0xc0, 0xaf],
        &[0xe2, 0x82],
        &[0xed, 0xa0, 0x80],
        &[0xf4, 0x90, 0x80, 0x80],
        &[0xe2, 0x82, b'A'],
    ];
    let config = Config::new(Format::Url, "").unwrap();
    for prefix in [b"ab".as_slice(), b"a\r\n".as_slice(), b"a\r".as_slice()] {
        let expected = Error::InvalidUtf8 {
            offset: prefix.len() as u128,
        };
        for suffix in invalid {
            let bytes = [prefix, suffix].concat();
            for size in 1..=bytes.len() {
                let mut hasher = TextHasher::new(&config);
                for chunk in bytes.chunks(size) {
                    if let Err(error) = hasher.update(chunk) {
                        assert_eq!(error, expected);
                        assert_eq!(hasher.update(b""), Err(expected));
                        assert_eq!(hasher.update(b"abc"), Err(expected));
                        break;
                    }
                }
                assert_eq!(hasher.finalize(), Err(expected));
            }
        }
    }
}

#[test]
fn rejects_out_of_bounds_contexts_and_preserves_case() {
    let config = |context: &str| Config::new(Format::Url, context);
    assert!(config(&"x".repeat(64)).is_ok());
    for invalid in [&"x".repeat(65), "ż", "a b", "a\\b", "a\0b"] {
        assert_eq!(config(invalid), Err(Error::InvalidContext));
    }
    assert_ne!(
        hash_text("abc", &config("ABC/._-9").unwrap()),
        hash_text("abc", &config("abc/._-9").unwrap())
    );
}

#[test]
fn different_configurations_can_hash_in_parallel() {
    std::thread::scope(|scope| {
        let vectors = vectors();
        let handles: Vec<_> = vectors
            .into_iter()
            .map(|vector| {
                scope.spawn(move || {
                    assert_eq!(
                        hash_text(&vector.text, &vector.config).unwrap().to_string(),
                        vector.expected,
                        "{}",
                        vector.id
                    );
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
    });
}
