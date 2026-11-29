use crate::{Error, engine::Engine};

pub(crate) struct TextInput {
    offset: u128,
    pending: [u8; 3],
    pending_len: usize,
}

impl TextInput {
    pub(crate) fn new() -> Self {
        Self {
            offset: 0,
            pending: [0; 3],
            pending_len: 0,
        }
    }

    pub(crate) fn update(&mut self, mut bytes: &[u8], engine: &mut Engine) -> Result<(), Error> {
        if bytes.is_empty() {
            return Ok(());
        }

        if self.pending_len != 0 {
            let mut sequence = [0; 4];
            let previous = self.pending_len;
            let width = match self.pending[0] {
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                _ => 4,
            };
            let taken = (width - previous).min(bytes.len());
            let held = previous + taken;
            sequence[..previous].copy_from_slice(&self.pending[..previous]);
            sequence[previous..held].copy_from_slice(&bytes[..taken]);
            match std::str::from_utf8(&sequence[..held]) {
                Ok(_) => {
                    engine.push_text(&sequence[..held])?;
                    self.offset += held as u128;
                    self.pending_len = 0;
                    bytes = &bytes[taken..];
                }
                Err(error) if error.error_len().is_none() => {
                    self.pending[..held].copy_from_slice(&sequence[..held]);
                    self.pending_len = held;
                    return Ok(());
                }
                Err(_) => {
                    return Err(Error::InvalidUtf8 {
                        offset: self.offset,
                    });
                }
            }
        }

        match std::str::from_utf8(bytes) {
            Ok(_) => {
                engine.push_text(bytes)?;
                self.offset += bytes.len() as u128;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                engine.push_text(&bytes[..valid])?;
                self.offset += valid as u128;
                if error.error_len().is_some() {
                    return Err(Error::InvalidUtf8 {
                        offset: self.offset,
                    });
                }
                let pending = &bytes[valid..];
                self.pending[..pending.len()].copy_from_slice(pending);
                self.pending_len = pending.len();
            }
        }
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<(), Error> {
        if self.pending_len != 0 {
            return Err(Error::InvalidUtf8 {
                offset: self.offset,
            });
        }
        Ok(())
    }
}
