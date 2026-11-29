use crate::permutation::{State, permute};
use crate::{Config, Digest, Error, Format};

const BLOCK_SIZE: usize = 64;

pub(crate) struct Engine {
    state: State,
    block: [u8; BLOCK_SIZE],
    buffered: usize,
    text_len: u64,
}

impl Engine {
    pub(crate) fn new(config: &Config) -> Self {
        let mut engine = Self {
            state: [[0; 16]; 8],
            block: [0; BLOCK_SIZE],
            buffered: 0,
            text_len: 0,
        };
        engine.push_frame(b"MN32");
        engine.push_frame(&[
            2,
            1, // Legacy frame profile byte.
            0, // Legacy frame text-policy byte.
            config.format as u8,
            config.context.len() as u8,
        ]);
        engine.push_frame(config.context.as_bytes());
        engine
    }

    pub(crate) fn push_text(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let added = u64::try_from(bytes.len()).map_err(|_| Error::TextTooLong)?;
        self.text_len = self.text_len.checked_add(added).ok_or(Error::TextTooLong)?;
        self.push_frame(bytes);
        Ok(())
    }

    fn push_frame(&mut self, mut bytes: &[u8]) {
        if self.buffered != 0 {
            let filled = bytes.len().min(BLOCK_SIZE - self.buffered);
            self.block[self.buffered..self.buffered + filled].copy_from_slice(&bytes[..filled]);
            self.buffered += filled;
            if self.buffered < BLOCK_SIZE {
                return;
            }
            absorb(&mut self.state, &self.block);
            self.buffered = 0;
            bytes = &bytes[filled..];
        }

        let mut blocks = bytes.chunks_exact(BLOCK_SIZE);
        for block in &mut blocks {
            absorb(&mut self.state, block.try_into().expect("full block"));
        }
        let tail = blocks.remainder();
        self.buffered = tail.len();
        self.block[..self.buffered].copy_from_slice(tail);
    }

    fn pad_frame(&mut self) {
        self.push_frame(&[0x80]);
        let zeroes = (56 + BLOCK_SIZE - self.buffered) % BLOCK_SIZE;
        self.push_frame(&[0; BLOCK_SIZE][..zeroes]);
        self.push_frame(&self.text_len.to_le_bytes());
        debug_assert_eq!(self.buffered, 0);
    }

    fn finalize_state(&mut self) {
        self.state[7][15] ^= 0xa3;
        permute(&mut self.state);
    }

    pub(crate) fn finish(mut self, format: Format) -> Digest {
        self.pad_frame();
        self.finalize_state();
        match format {
            Format::Han => Digest::from_han_bytes(read_positions(&self.state)),
            Format::Url => Digest::from_url_bytes(read_positions(&self.state)),
        }
    }
}

fn read_positions<const N: usize>(state: &State) -> [u8; N] {
    std::array::from_fn(|index| state[index % 8][2 * (index / 8)])
}

fn absorb(state: &mut State, block: &[u8; BLOCK_SIZE]) {
    for (index, &byte) in block.iter().enumerate() {
        state[index % 8][2 * (index / 8)] ^= byte;
    }
    permute(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        use std::fmt::Write as _;
        let mut output = String::new();
        for byte in bytes {
            write!(&mut output, "{byte:02x}").unwrap();
        }
        output
    }

    #[test]
    fn frozen_empty_han_checkpoints() {
        let mut engine = Engine::new(&Config::default());
        engine.pad_frame();
        assert_eq!(&engine.block[..10], b"MN32\x02\x01\x00\x01\x00\x80");
        assert_eq!(engine.block[10..], [0; 54]);
        assert_eq!(hex(&engine.state[0]), "17773db96b63001283641e27c650daac");

        engine.finalize_state();
        assert_eq!(hex(&engine.state[0]), "8873b1875ff9498edc2acf4f6e30d032");
        assert_eq!(
            hex(&read_positions::<64>(&engine.state)),
            concat!(
                "88e6cae8b44dcbd8b1c2a1e0557478b75f11a2fd72c8b92149c0e7be8f00d88c",
                "dcdb17ac59df56a1cf21e88132ed33036eafebb86d21a0c2d0eb480409f70f62"
            )
        );
    }

    #[test]
    fn context_header_can_cross_block_boundaries() {
        let context = "x".repeat(64);
        let config = Config::new(Format::Url, &context).unwrap();
        let framed_header = [b"MN32\x02\x01\x00\x02\x40".as_slice(), context.as_bytes()].concat();
        for split in 0..=framed_header.len() {
            let mut engine = Engine {
                state: [[0; 16]; 8],
                block: [0; BLOCK_SIZE],
                buffered: 0,
                text_len: 0,
            };
            engine.push_frame(&framed_header[..split]);
            engine.push_frame(&framed_header[split..]);
            engine.push_text(b"abc").unwrap();
            assert_eq!(
                engine.finish(Format::Url).to_string(),
                "v_1vpwO1QFCgQnuxaMtn7wK1xwGN5596"
            );
        }
        assert_eq!(
            crate::hash_text("abc", &config).unwrap().to_string(),
            "v_1vpwO1QFCgQnuxaMtn7wK1xwGN5596"
        );
    }

    #[test]
    fn prepared_length_never_wraps() {
        let mut hasher = crate::TextHasher::new(&Config::default());
        hasher.engine.text_len = u64::MAX - 1;
        hasher.update(b"a").unwrap();
        assert_eq!(hasher.engine.text_len, u64::MAX);
        assert_eq!(hasher.update(b"b"), Err(Error::TextTooLong));
        assert_eq!(hasher.engine.text_len, u64::MAX);
        assert_eq!(hasher.update(b""), Err(Error::TextTooLong));
        assert_eq!(hasher.finalize(), Err(Error::TextTooLong));
    }
}
