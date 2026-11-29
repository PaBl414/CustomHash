use crate::{Error, Format};
use std::{fmt, str::FromStr};

const SYMBOLS: usize = 32;
const URL_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A raw 64-byte Han digest or 24-byte URL digest with canonical text encoding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Digest(DigestBytes);

#[derive(Clone, Debug, Eq, PartialEq)]
enum DigestBytes {
    Han([u8; 64]),
    Url([u8; 24]),
}

impl Digest {
    pub(crate) fn from_han_bytes(bytes: [u8; 64]) -> Self {
        Self(DigestBytes::Han(bytes))
    }

    pub(crate) fn from_url_bytes(bytes: [u8; 24]) -> Self {
        Self(DigestBytes::Url(bytes))
    }

    pub fn format(&self) -> Format {
        match self.0 {
            DigestBytes::Han(_) => Format::Han,
            DigestBytes::Url(_) => Format::Url,
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        match &self.0 {
            DigestBytes::Han(bytes) => bytes,
            DigestBytes::Url(bytes) => bytes,
        }
    }

    /// Decodes a canonical 32-scalar fingerprint in the specified format.
    pub fn parse_in_format(text: &str, format: Format) -> Result<Self, Error> {
        match format {
            Format::Han => {
                let mut chars = text.chars();
                let mut bytes = [0; 64];
                for pair in bytes.chunks_exact_mut(2) {
                    let word = chars
                        .next()
                        .and_then(han_word)
                        .ok_or(Error::InvalidDigest)?;
                    pair.copy_from_slice(&word.to_be_bytes());
                }
                if chars.next().is_some() {
                    return Err(Error::InvalidDigest);
                }
                Ok(Self::from_han_bytes(bytes))
            }
            Format::Url => {
                if text.len() != SYMBOLS {
                    return Err(Error::InvalidDigest);
                }
                let mut bytes = [0; 24];
                for (group, triple) in text
                    .as_bytes()
                    .chunks_exact(4)
                    .zip(bytes.chunks_exact_mut(3))
                {
                    let a = url_index(group[0]).ok_or(Error::InvalidDigest)?;
                    let b = url_index(group[1]).ok_or(Error::InvalidDigest)?;
                    let c = url_index(group[2]).ok_or(Error::InvalidDigest)?;
                    let d = url_index(group[3]).ok_or(Error::InvalidDigest)?;
                    triple.copy_from_slice(&[
                        (a << 2) | (b >> 4),
                        (b << 4) | (c >> 2),
                        (c << 6) | d,
                    ]);
                }
                Ok(Self::from_url_bytes(bytes))
            }
        }
    }
}

impl FromStr for Digest {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        let format = if text.is_ascii() {
            Format::Url
        } else {
            Format::Han
        };
        Self::parse_in_format(text, format)
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        use fmt::Write as _;

        match &self.0 {
            DigestBytes::Han(bytes) => {
                for pair in bytes.chunks_exact(2) {
                    formatter.write_char(han_char(u16::from_be_bytes([pair[0], pair[1]])))?;
                }
            }
            DigestBytes::Url(bytes) => {
                let mut encoded = [0; SYMBOLS];
                for (group, triple) in encoded.chunks_exact_mut(4).zip(bytes.chunks_exact(3)) {
                    let a = triple[0];
                    let b = triple[1];
                    let c = triple[2];
                    group[0] = URL_ALPHABET[usize::from(a >> 2)];
                    group[1] = URL_ALPHABET[usize::from(((a & 3) << 4) | (b >> 4))];
                    group[2] = URL_ALPHABET[usize::from(((b & 15) << 2) | (c >> 6))];
                    group[3] = URL_ALPHABET[usize::from(c & 63)];
                }
                formatter.write_str(std::str::from_utf8(&encoded).expect("ASCII alphabet"))?;
            }
        }
        Ok(())
    }
}

fn han_char(word: u16) -> char {
    let word = u32::from(word);
    let scalar = match word {
        0x0000..=0x51ff => 0x4e00 + word,
        0x5200..=0x6bbf => 0x3400 + word - 0x5200,
        _ => 0x20000 + word - 0x6bc0,
    };
    char::from_u32(scalar).expect("Han alphabet always maps to a Unicode scalar")
}

fn han_word(character: char) -> Option<u16> {
    let scalar = u32::from(character);
    let word = match scalar {
        0x4e00..=0x9fff => scalar - 0x4e00,
        0x3400..=0x4dbf => 0x5200 + scalar - 0x3400,
        0x20000..=0x2943f => 0x6bc0 + scalar - 0x20000,
        _ => return None,
    };
    Some(word as u16)
}

fn url_index(byte: u8) -> Option<u8> {
    Some(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'-' => 62,
        b'_' => 63,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_han_mapping_and_boundaries() {
        let ranges = [0x4e00..=0x9fff, 0x3400..=0x4dbf, 0x20000..=0x2943f];
        for (word, scalar) in (0..=u16::MAX).zip(ranges.into_iter().flatten()) {
            let character = han_char(word);
            assert_eq!(u32::from(character), scalar);
            assert_eq!(han_word(character), Some(word));
        }
        for (word, scalar) in [
            (0, 0x4e00),
            (0x51ff, 0x9fff),
            (0x5200, 0x3400),
            (0x6bbf, 0x4dbf),
            (0x6bc0, 0x20000),
            (0xffff, 0x2943f),
        ] {
            assert_eq!(u32::from(han_char(word)), scalar);
        }
        for scalar in [0x41, 0x4dc0, 0x29440] {
            assert_eq!(han_word(char::from_u32(scalar).unwrap()), None);
        }
    }

    #[test]
    fn isolated_url_encoding() {
        let digest = Digest::from_url_bytes(std::array::from_fn(|index| index as u8));
        let text = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYX";
        assert_eq!(digest.to_string(), text);
        assert_eq!(text.parse::<Digest>(), Ok(digest));
    }
}
