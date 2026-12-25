//! A `protoc` with a chosen set of code generators.

use crate::arguments::{Arguments, Exit};
use crate::command::Command;
use crate::generators::{built_in_generators, CustomGenerator, Generator};
use crate::Failed;

/// The program that [`run`](Self::run) runs.
pub struct Program {
    pub(crate) generators: Vec<Generator>,
    /// First part of the names of plugins, such as `protoc-`. Without it there
    /// are no plugins.
    pub(crate) plugin_prefix: Option<String>,
    /// Whether imports find the files that come with `protoc`, such as
    /// `google/protobuf/any.proto`, in the program itself.
    pub(crate) has_common_files: bool,
    /// Text that `--version` prints before the version.
    pub(crate) version_info: String,
}

impl Default for Program {
    fn default() -> Self {
        Self::protoc()
    }
}

impl Program {
    /// A program without code generators, plugins and common files.
    pub fn empty() -> Self {
        Self {
            generators: Vec::new(),
            plugin_prefix: None,
            has_common_files: false,
            version_info: String::new(),
        }
    }

    /// The program `protoc-rs`.
    pub fn protoc() -> Self {
        Self {
            generators: built_in_generators(),
            plugin_prefix: Some("protoc-".to_string()),
            has_common_files: true,
            version_info: String::new(),
        }
    }

    pub fn add_generator(&mut self, generator: CustomGenerator) {
        self.generators.push(generator.into());
        self.generators.sort_by(|a, b| a.flag.cmp(&b.flag));
    }

    pub fn allow_plugins(&mut self, prefix: impl Into<String>) {
        self.plugin_prefix = Some(prefix.into());
    }

    pub fn set_version_info(&mut self, text: impl Into<String>) {
        self.version_info = text.into();
    }

    /// Runs with a command line, of which the first element is the name of
    /// the program. Returns whether there was no error.
    pub fn run(&self, command_line: &[String]) -> bool {
        let result = match Arguments::parse(self, command_line) {
            Ok(arguments) => Command { arguments }.run(),
            Err(Exit::Done) => Ok(()),
            Err(Exit::Failed) => Err(Failed),
        };
        result.is_ok()
    }

    pub(crate) fn find_by_flag(&self, flag: &str) -> Option<&Generator> {
        self.generators
            .iter()
            .find(|generator| generator.flag == flag)
    }

    pub(crate) fn find_by_option_flag(&self, flag: &str) -> Option<&Generator> {
        self.generators
            .iter()
            .find(|generator| generator.option_flag.as_deref() == Some(flag))
    }

    /// Name of the plugin for a flag such as `--foo_out`.
    pub(crate) fn plugin_name(&self, flag: &str) -> String {
        let end = flag.rfind('_').unwrap_or(flag.len());
        let prefix = self.plugin_prefix.as_deref().unwrap_or_default();
        format!("{prefix}gen-{}", flag.get(2..end).unwrap_or_default())
    }
}
