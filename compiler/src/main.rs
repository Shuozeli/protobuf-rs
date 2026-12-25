use protoc_rs_compiler::Program;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments = std::env::args_os().map(|a| a.to_string_lossy().into_owned());
    let command_line: Vec<String> = arguments.collect();
    match Program::protoc().run(&command_line) {
        true => ExitCode::SUCCESS,
        false => ExitCode::FAILURE,
    }
}
