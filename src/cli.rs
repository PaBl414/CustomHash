use customhash::{Config, Digest, Error, Format, TextHasher, hash_text};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;

const VERSION: &str = concat!(
    env!("CARGO_PKG_NAME"),
    " ",
    env!("CARGO_PKG_VERSION"),
    " (mnu32)"
);
const MAIN_HELP: &str = "\
CustomHash - Compute and verify offline mnu32 text fingerprints.

Usage:
  CustomHash hash [OPTIONS] SOURCE
  CustomHash verify [OPTIONS] --expect DIGEST SOURCE
  CustomHash --help
  CustomHash --version

Examples:
  CustomHash hash --text abc
  CustomHash hash --format url --text abc
  CustomHash verify --expect UZqtidrNY6qKUvgSxvkHcoWSvL4s6_Wq --text abc

Fingerprints have 32 Unicode scalar values. Han is the hash default.
URL is ASCII, suitable for manual entry and ASCII-only fields.
Use 'CustomHash hash --help' or 'CustomHash verify --help' for options.";

const COMMON_HELP: &str = "\
Sources (choose exactly one):
  --text TEXT          UTF-8 text. Use --text= for an empty string.
  --file PATH          Read a UTF-8 file. '-' is a literal filename.
  --stdin              Read UTF-8 until end of standard input.

Options:
  --format han|url     Han uses 32 Unicode scalars. URL uses 32 ASCII characters.
  --context LABEL      Public ASCII label of up to 64 bytes (default: empty).
                       Allowed: A-Z, a-z, 0-9 and . _ / -";

enum Source {
    Text(String),
    File(PathBuf),
    Stdin,
}

enum Command {
    Help,
    HashHelp,
    VerifyHelp,
    Version,
    Fingerprint {
        config: Config,
        source: Source,
        expected: Option<Digest>,
    },
}

#[derive(Debug)]
struct Failure {
    code: u8,
    message: String,
}

impl Failure {
    fn usage(message: &'static str) -> Self {
        Self {
            code: 2,
            message: message.to_owned(),
        }
    }

    fn io(message: &'static str) -> Self {
        Self {
            code: 4,
            message: message.to_owned(),
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let code = match error {
            Error::InvalidContext | Error::InvalidDigest => 2,
            Error::InvalidUtf8 { .. } | Error::TextTooLong => 3,
        };
        Self {
            code,
            message: error.to_string(),
        }
    }
}

pub(crate) fn run(
    args: impl IntoIterator<Item = OsString>,
    input: &mut impl Read,
    output: &mut impl Write,
    diagnostics: &mut impl Write,
) -> u8 {
    match parse(args.into_iter()).and_then(|command| execute(command, input, output)) {
        Ok(code) => code,
        Err(error) => {
            let _ = writeln!(diagnostics, "CustomHash: {}", error.message);
            error.code
        }
    }
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Command, Failure> {
    let Some(subcommand) = args.next() else {
        return Ok(Command::Help);
    };
    let verify = match subcommand.to_str() {
        Some("--help") => return standalone(args, Command::Help),
        Some("--version") => return standalone(args, Command::Version),
        Some("hash") => false,
        Some("verify") => true,
        _ => {
            return Err(Failure::usage(
                "expected 'hash', 'verify', '--help' or '--version'",
            ));
        }
    };

    let mut args = args.peekable();
    if args.next_if(|arg| arg == "--help").is_some() {
        return standalone(
            args,
            if verify {
                Command::VerifyHelp
            } else {
                Command::HashHelp
            },
        );
    }

    let mut source = None;
    let mut format = None;
    let mut context = None;
    let mut expected = None;

    while let Some(option) = args.next() {
        let encoded = option.as_encoded_bytes();
        let equals = encoded.iter().position(|&byte| byte == b'=');
        let name = &encoded[..equals.unwrap_or(encoded.len())];
        let mut value = || {
            equals
                .map(|index| native_option_suffix(&option, index + 1))
                .or_else(|| args.next())
                .ok_or_else(|| Failure::usage("missing option value"))
        };

        match name {
            b"--stdin" if equals.is_none() => set_source(&mut source, Source::Stdin)?,
            b"--stdin" => return Err(Failure::usage("--stdin does not take a value")),
            b"--text" => set_source(&mut source, Source::Text(unicode(value()?)?))?,
            b"--file" => {
                let path = value()?;
                if path.is_empty() {
                    return Err(Failure::usage("--file requires a nonempty path"));
                }
                set_source(&mut source, Source::File(path.into()))?;
            }
            b"--format" => {
                let format_value = match value()?.to_str() {
                    Some("han") => Format::Han,
                    Some("url") => Format::Url,
                    _ => return Err(Failure::usage("--format must be han or url")),
                };
                set_once(&mut format, format_value)?;
            }
            b"--context" => set_once(&mut context, unicode(value()?)?)?,
            b"--expect" if verify => set_once(&mut expected, unicode(value()?)?)?,
            b"--expect" => return Err(Failure::usage("--expect is only available with verify")),
            _ => return Err(Failure::usage("unknown option or unexpected argument")),
        }
    }

    let source = source.ok_or_else(|| Failure::usage("specify exactly one input source"))?;
    let expected = if verify {
        let text = expected.ok_or_else(|| Failure::usage("verify requires --expect"))?;
        Some(match format {
            Some(format) => Digest::parse_in_format(&text, format)?,
            None => text.parse::<Digest>()?,
        })
    } else {
        None
    };
    let format = format
        .or_else(|| expected.as_ref().map(Digest::format))
        .unwrap_or_default();
    let config = Config::new(format, context.as_deref().unwrap_or_default())?;
    Ok(Command::Fingerprint {
        config,
        source,
        expected,
    })
}

fn standalone(
    mut rest: impl Iterator<Item = OsString>,
    command: Command,
) -> Result<Command, Failure> {
    if rest.next().is_some() {
        return Err(Failure::usage("help and version must be used on their own"));
    }
    Ok(command)
}

fn unicode(value: OsString) -> Result<String, Failure> {
    value
        .into_string()
        .map_err(|_| Failure::usage("option value must be valid Unicode"))
}

fn set_source(slot: &mut Option<Source>, source: Source) -> Result<(), Failure> {
    if slot.is_some() {
        return Err(Failure::usage("specify exactly one input source"));
    }
    *slot = Some(source);
    Ok(())
}

fn set_once<T>(slot: &mut Option<T>, value: T) -> Result<(), Failure> {
    if slot.is_some() {
        return Err(Failure::usage("option supplied more than once"));
    }
    *slot = Some(value);
    Ok(())
}

// The recognized option name and '=' are ASCII, so each is one UTF-16 code unit.
#[cfg(windows)]
fn native_option_suffix(option: &OsStr, start: usize) -> OsString {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let wide: Vec<_> = option.encode_wide().skip(start).collect();
    OsString::from_wide(&wide)
}

#[cfg(unix)]
fn native_option_suffix(option: &OsStr, start: usize) -> OsString {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    OsString::from_vec(option.as_bytes()[start..].to_vec())
}

fn execute(
    command: Command,
    input: &mut impl Read,
    output: &mut impl Write,
) -> Result<u8, Failure> {
    let (line, status) = match command {
        Command::Help => (MAIN_HELP.to_owned(), 0),
        Command::Version => (VERSION.to_owned(), 0),
        Command::HashHelp => (
            format!(
                "Usage: CustomHash hash [OPTIONS] SOURCE\n\n{COMMON_HELP}\n\nDefault format: han.\nExample: CustomHash hash --format url --text abc"
            ),
            0,
        ),
        Command::VerifyHelp => (
            format!(
                "Usage: CustomHash verify [OPTIONS] --expect DIGEST SOURCE\n\n{COMMON_HELP}\n  --expect DIGEST      Required canonical 32-character fingerprint.\n\nThe format is detected from DIGEST by default.\nExample: CustomHash verify --expect UZqtidrNY6qKUvgSxvkHcoWSvL4s6_Wq --text abc"
            ),
            0,
        ),
        Command::Fingerprint {
            config,
            source,
            expected,
        } => {
            let actual = match source {
                Source::Text(text) => hash_text(&text, &config)?,
                Source::File(path) => {
                    let mut file =
                        File::open(path).map_err(|_| Failure::io("cannot open input file"))?;
                    hash_reader(&mut file, &config)?
                }
                Source::Stdin => hash_reader(input, &config)?,
            };
            match expected {
                Some(expected) if actual == expected => ("MATCH".to_owned(), 0),
                Some(_) => ("MISMATCH".to_owned(), 1),
                None => (actual.to_string(), 0),
            }
        }
    };
    // Keep each write valid UTF-8 for the native Windows console.
    let response = line + "\n";
    output
        .write_all(response.as_bytes())
        .map_err(|_| Failure::io("cannot write standard output"))?;
    output
        .flush()
        .map_err(|_| Failure::io("cannot flush standard output"))?;
    Ok(status)
}

fn hash_reader(reader: &mut impl Read, config: &Config) -> Result<Digest, Failure> {
    let mut buffer = [0; 64 * 1024];
    let mut hasher = TextHasher::new(config);
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => return Ok(hasher.finalize()?),
            Ok(size) => hasher.update(&buffer[..size])?,
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Err(Failure::io("cannot read input")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    struct ScriptedReader {
        reads: usize,
        last: io::Result<usize>,
    }

    impl Read for ScriptedReader {
        fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
            self.reads += 1;
            match self.reads {
                1 => Err(ErrorKind::Interrupted.into()),
                2 => {
                    output[..3].copy_from_slice(b"abc");
                    Ok(3)
                }
                _ => std::mem::replace(&mut self.last, Ok(0)),
            }
        }
    }

    struct BrokenOutput {
        write_fails: bool,
    }

    impl Write for BrokenOutput {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.write_fails {
                return Err(ErrorKind::BrokenPipe.into());
            }
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(ErrorKind::BrokenPipe.into())
        }
    }

    #[test]
    fn retries_interrupted_reads_and_reports_failure_after_data() {
        for fails in [false, true] {
            let mut reader = ScriptedReader {
                reads: 0,
                last: if fails {
                    Err(ErrorKind::Other.into())
                } else {
                    Ok(0)
                },
            };
            let mut output = Vec::new();
            let mut diagnostics = Vec::new();
            let code = run(
                ["hash", "--stdin", "--format=url"].map(OsString::from),
                &mut reader,
                &mut output,
                &mut diagnostics,
            );
            assert_eq!(reader.reads, 3);
            if fails {
                assert_eq!(code, 4);
                assert!(output.is_empty());
                assert_eq!(diagnostics, b"CustomHash: cannot read input\n");
            } else {
                assert_eq!(code, 0);
                assert_eq!(output, b"UZqtidrNY6qKUvgSxvkHcoWSvL4s6_Wq\n");
                assert!(diagnostics.is_empty());
            }
        }
    }

    #[test]
    fn detects_write_and_flush_errors() {
        for (write_fails, expected) in [
            (true, "CustomHash: cannot write standard output\n"),
            (false, "CustomHash: cannot flush standard output\n"),
        ] {
            let mut diagnostics = Vec::new();
            let code = run(
                ["hash", "--text", "abc"].map(OsString::from),
                &mut io::empty(),
                &mut BrokenOutput { write_fails },
                &mut diagnostics,
            );
            assert_eq!(code, 4);
            assert_eq!(diagnostics, expected.as_bytes());
        }
    }
}
