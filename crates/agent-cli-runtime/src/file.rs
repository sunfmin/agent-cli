//! A command's file parameter (`agent-cli help serve`, "Files"): here a
//! path, `--photo <path>`, which [`FileArg::read`] reads; served, a part of
//! a `multipart/form-data` body named as the parameter is, beside the part
//! `request`. Either way `handle` takes the same [`File`], and the tool
//! declares how large one may be once, for both.
//!
//! In the `Request`'s JSON a file is the name of the part that holds it:
//! [`serve::call`](crate::serve::call) serializes it so, and takes the
//! file's bytes as that part; a server reads the parts, then gives each to
//! the file that names it as the `Request` is deserialized. Serialized
//! anywhere else, as for the audit of an operator's write, a file is
//! `{part, name, content_type, bytes}`, `bytes` its length: what it is,
//! without its bytes, which no server reads as a file.

use std::{borrow::Cow, cell::RefCell};

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser::SerializeStruct};

/// A file a command takes: its bytes, the name it had, and what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// The parameter that names it, `photo` for `--photo`: its part's name.
    pub part: String,
    /// The file's own name, without its directory, such as `meal.jpg`.
    pub name: String,
    /// Its content type, such as `image/jpeg`: as its name's extension
    /// says ([`crate::content_type_of`]), or as its part says, served.
    pub content_type: String,
    /// Its bytes, whole: at most the tool's limit.
    pub bytes: Vec<u8>,
}

thread_local! {
    /// The files [`serve::call`](crate::serve::call) is sending, collected
    /// as its `Request` is serialized; `None` outside it.
    static SENDING: RefCell<Option<Vec<File>>> = const { RefCell::new(None) };
    /// The files a server read from a request's parts, each taken by the
    /// file that names it as its `Request` is deserialized; `None` outside
    /// it.
    static RECEIVED: RefCell<Option<Vec<File>>> = const { RefCell::new(None) };
}

/// Runs `serialize`, and answers what it answered with every file it
/// serialized, in its order: the parts to send beside it.
#[cfg(feature = "serve")]
pub(crate) fn sending<T>(serialize: impl FnOnce() -> T) -> (T, Vec<File>) {
    SENDING.with(|sending| *sending.borrow_mut() = Some(Vec::new()));
    let serialized = serialize();
    let files = SENDING.with(|sending| sending.borrow_mut().take());
    (serialized, files.unwrap_or_default())
}

/// Runs `deserialize`, each file it deserializes taken from `files` by its
/// part's name.
#[cfg(feature = "serve")]
pub(crate) fn receiving<T>(files: Vec<File>, deserialize: impl FnOnce() -> T) -> T {
    RECEIVED.with(|received| *received.borrow_mut() = Some(files));
    let deserialized = deserialize();
    RECEIVED.with(|received| received.borrow_mut().take());
    deserialized
}

impl Serialize for File {
    /// The name of its part, the file itself collected to be sent as that
    /// part, inside [`serve::call`](crate::serve::call); outside it, what
    /// it is without its bytes: `{part, name, content_type, bytes}`, `bytes`
    /// their length.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let collected = SENDING.with(|sending| match sending.borrow_mut().as_mut() {
            Some(files) => {
                files.push(self.clone());
                true
            }
            None => false,
        });
        if collected {
            return serializer.serialize_str(&self.part);
        }
        let mut shown = serializer.serialize_struct("File", 4)?;
        shown.serialize_field("part", &self.part)?;
        shown.serialize_field("name", &self.name)?;
        shown.serialize_field("content_type", &self.content_type)?;
        shown.serialize_field("bytes", &self.bytes.len())?;
        shown.end()
    }
}

impl<'de> Deserialize<'de> for File {
    /// The file of the part its JSON names, which the server read.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<File, D::Error> {
        let part = String::deserialize(deserializer)?;
        let taken = RECEIVED.with(|received| {
            let mut received = received.borrow_mut();
            let files = received.as_mut()?;
            let at = files.iter().position(|file| file.part == part)?;
            Some(files.remove(at))
        });
        taken.ok_or_else(|| de::Error::custom(format!("no part {part} holds the file it names")))
    }
}

impl JsonSchema for File {
    fn schema_name() -> Cow<'static, str> {
        "File".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "The name of the multipart part that holds the file: its parameter's own name.",
        })
    }
}

/// All of `reader`, or `None` once it is past `limit` bytes: no more than
/// one byte past it is read.
#[cfg(feature = "files")]
pub(crate) fn capped(reader: impl std::io::Read, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}

#[cfg(feature = "files")]
pub use arg::{FileArg, is_file_arg};

/// A file parameter as clap parses it.
#[cfg(feature = "files")]
mod arg {
    use std::{ffi::OsStr, path::PathBuf};

    use clap::builder::{TypedValueParser, ValueParser, ValueParserFactory};

    use super::File;
    use crate::{Refusal, content_type_of};

    /// A file parameter, `--photo <path>`: the path given, and the
    /// parameter's name. A field of this type is how a tool's clap tree
    /// says a command takes a file, and how `Api` finds its parts.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct FileArg {
        part: String,
        path: PathBuf,
    }

    impl FileArg {
        /// The file at its path, if it is at most `limit` bytes, the tool's
        /// limit (`too_large` otherwise); `bad_file` when it cannot be read.
        pub fn read(&self, limit: u64) -> Result<File, Refusal> {
            let shown = self.path.display().to_string();
            let bad = |error: std::io::Error| Refusal::BadFile {
                path: shown.clone(),
                message: error.to_string(),
            };
            let too_large = || Refusal::TooLarge {
                what: format!("the file {shown}"),
                limit,
            };
            let file = std::fs::File::open(&self.path).map_err(bad)?;
            if file.metadata().map_err(bad)?.len() > limit {
                return Err(too_large());
            }
            // A file that grows, or a pipe, is read no further past it.
            let bytes = super::capped(file, limit)
                .map_err(bad)?
                .ok_or_else(too_large)?;
            let name = self
                .path
                .file_name()
                .map_or_else(|| shown.clone(), |name| name.to_string_lossy().into_owned());
            Ok(File {
                part: self.part.clone(),
                content_type: content_type_of(&name).to_owned(),
                name,
                bytes,
            })
        }
    }

    /// Parses a [`FileArg`], named by its argument's id.
    #[derive(Clone, Copy)]
    pub struct FileArgParser;

    impl TypedValueParser for FileArgParser {
        type Value = FileArg;

        fn parse_ref(
            &self,
            _: &clap::Command,
            arg: Option<&clap::Arg>,
            value: &OsStr,
        ) -> Result<FileArg, clap::Error> {
            Ok(FileArg {
                part: arg.map_or_else(String::new, |arg| arg.get_id().to_string()),
                path: PathBuf::from(value),
            })
        }
    }

    impl ValueParserFactory for FileArg {
        type Parser = FileArgParser;

        fn value_parser() -> FileArgParser {
            FileArgParser
        }
    }

    /// Whether `arg` is a file parameter: its value a [`FileArg`].
    pub fn is_file_arg(arg: &clap::Arg) -> bool {
        arg.get_value_parser().type_id() == ValueParser::new(FileArgParser).type_id()
    }
}
