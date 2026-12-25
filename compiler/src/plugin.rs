//! Runs code generators that are separate programs.

use protoc_rs_parser::number_format::c_escape;
use protoc_rs_schema::plugin::{CodeGeneratorRequest, CodeGeneratorResponse};
use protoc_rs_schema::DescriptorMessage;
use std::io::{Read, Write};
use std::process::{Child, Command, ExitStatus, Stdio};

/// How to start a plugin.
pub(crate) struct PluginCommand {
    /// Path of the program. `None` to look for `name` in the search path.
    pub(crate) path: Option<String>,
    pub(crate) name: String,
    /// Program with arguments that gets the plugin as its last argument.
    pub(crate) prefix: Vec<String>,
}

impl PluginCommand {
    fn spawn(&self) -> Result<Child, String> {
        let executable = self.path.as_ref().unwrap_or(&self.name);
        let is_searched = !self.prefix.is_empty() || self.path.is_none();
        let (program, arguments) = match self.prefix.split_first() {
            Some((program, arguments)) => {
                let arguments = arguments.iter().chain([executable]).cloned().collect();
                (program, arguments)
            }
            None => (executable, Vec::new()),
        };
        // Names without a slash would be looked up in the search path.
        let path = match program.contains(std::path::is_separator) || is_searched {
            true => program.clone(),
            false => format!("./{program}"),
        };
        let mut command = Command::new(path);
        command
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        command.spawn().map_err(|_| {
            let advice = if is_searched {
                "Please specify a program using absolute path or make sure the program is \
                 available in your PATH system variable"
            } else {
                "Please specify a program using an absolute path or a path relative to the \
                 current working directory"
            };
            eprintln!("{program}: program not found or is not executable\n{advice}");
            "Plugin failed with status code 1.".to_string()
        })
    }

    pub(crate) fn run(
        &self,
        request: &CodeGeneratorRequest,
    ) -> Result<CodeGeneratorResponse, String> {
        let mut child = self.spawn()?;
        let input = request.to_bytes();
        let mut output = Vec::new();
        let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
        std::thread::scope(|scope| {
            scope.spawn(|| {
                // A plugin may exit without reading its input. Its status and
                // output tell whether that is an error.
                stdin.map(|mut stdin| stdin.write_all(&input).is_ok())
            });
            stdout.map(|mut stdout| stdout.read_to_end(&mut output))
        });
        let status = child.wait().map_err(|error| error.to_string())?;
        if !status.success() {
            return Err(failure_message(status));
        }
        CodeGeneratorResponse::from_bytes(&output)
            .map_err(|_| format!("Plugin output is unparseable: {}", c_escape(&output)))
    }
}

fn failure_message(status: ExitStatus) -> String {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return format!("Plugin killed by signal {signal}.");
    }
    format!(
        "Plugin failed with status code {}.",
        status.code().unwrap_or(-1)
    )
}
