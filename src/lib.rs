//! Deterministic, experimental text fingerprints defined by the mnu32 algorithm.

mod encoding;
mod engine;
mod permutation;
mod text;

pub use encoding::Digest;
use engine::Engine;
use text::TextInput;

use std::fmt;

/// Fingerprint size and canonical alphabet.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u8)]
pub enum Format {
    #[default]
    Han = 1,
    Url = 2,
}

/// Validated settings for one fingerprint domain.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Config {
    format: Format,
    context: String,
}

impl Config {
    /// Builds a configuration with a public ASCII context of at most 64 bytes.
    pub fn new(format: Format, context: &str) -> Result<Self, Error> {
        if context.len() > 64
            || !context
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._/-".contains(&byte))
        {
            return Err(Error::InvalidContext);
        }
        Ok(Self {
            format,
            context: context.to_owned(),
        })
    }
}

/// Validation failure reported by the library.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidContext,
    InvalidDigest,
    InvalidUtf8 { offset: u128 },
    TextTooLong,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidContext => formatter.write_str(
                "context must contain at most 64 ASCII letters, digits, dots, underscores, slashes or hyphens",
            ),
            Self::InvalidDigest => formatter.write_str("invalid 32-character fingerprint"),
            Self::InvalidUtf8 { offset } => write!(formatter, "invalid UTF-8 at byte {offset}"),
            Self::TextTooLong => formatter.write_str("text exceeds 2^64 - 1 bytes"),
        }
    }
}

impl std::error::Error for Error {}

/// Incremental UTF-8 text hasher with bounded input buffering.
pub struct TextHasher {
    engine: Engine,
    input: TextInput,
    format: Format,
    error: Option<Error>,
}

impl TextHasher {
    pub fn new(config: &Config) -> Self {
        Self {
            engine: Engine::new(config),
            input: TextInput::new(),
            format: config.format,
            error: None,
        }
    }

    /// Supplies bytes in order. An input error is retained for all subsequent calls.
    pub fn update(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let result = self.input.update(bytes, &mut self.engine);
        if let Err(error) = result {
            self.error = Some(error);
        }
        result
    }

    /// Validates the end of input, finalizes the frame and returns the raw digest.
    pub fn finalize(self) -> Result<Digest, Error> {
        if let Some(error) = self.error {
            return Err(error);
        }
        self.input.finish()?;
        Ok(self.engine.finish(self.format))
    }
}

/// Computes a fingerprint for a complete UTF-8 string.
pub fn hash_text(text: &str, config: &Config) -> Result<Digest, Error> {
    let mut hasher = TextHasher::new(config);
    hasher.update(text.as_bytes())?;
    hasher.finalize()
}
