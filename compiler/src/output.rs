//! Collects generated files before anything is written to disk.

use protoc_rs_analyzer::text_format;
use protoc_rs_schema::plugin::CodeGeneratorResponse;
use protoc_rs_schema::{DescriptorMessage, GeneratedCodeAnnotation, GeneratedCodeInfo};
use std::collections::BTreeMap;
use std::path::Path;

use crate::encoding::PoolTypes;
use crate::files::write_file;
use crate::zip;
use crate::{error_text, Failed};

/// Files for one output location.
#[derive(Default)]
pub(crate) struct OutputFiles {
    files: BTreeMap<String, Vec<u8>>,
    has_error: bool,
}

/// A file, or text to insert into a file generated earlier.
struct Chunk {
    name: String,
    insertion_point: String,
    content: Vec<u8>,
    info: GeneratedCodeInfo,
}

pub(crate) fn is_archive(location: &str) -> bool {
    [".zip", ".jar", ".srcjar"]
        .iter()
        .any(|suffix| location.ends_with(suffix))
}

impl OutputFiles {
    pub(crate) fn names(&self) -> impl Iterator<Item = &String> {
        self.files.keys()
    }

    /// Adds what a generator returned.
    pub(crate) fn add_response(
        &mut self,
        response: CodeGeneratorResponse,
        generator: &str,
    ) -> Result<(), String> {
        let mut current: Option<Chunk> = None;
        for file in response.file {
            let name = file.name.unwrap_or_default();
            let insertion_point = file.insertion_point.unwrap_or_default();
            let content = file.content.unwrap_or_default();
            match &mut current {
                Some(chunk) if name.is_empty() && insertion_point.is_empty() => {
                    chunk.content.extend(content);
                    continue;
                }
                None if name.is_empty() && insertion_point.is_empty() => {
                    return Err(format!(
                        "{generator}: First file chunk returned by plugin did not specify a file \
                         name."
                    ));
                }
                _ => {}
            }
            let next = Chunk {
                name,
                insertion_point,
                content,
                info: file.generated_code_info.unwrap_or_default(),
            };
            if let Some(chunk) = current.replace(next) {
                self.add(chunk);
            }
        }
        if let Some(chunk) = current {
            self.add(chunk);
        }
        Ok(())
    }

    fn add(&mut self, chunk: Chunk) {
        let Chunk { name, content, .. } = &chunk;
        if chunk.insertion_point.is_empty() {
            if self.files.contains_key(name) {
                eprintln!("{name}: Tried to write the same file twice.");
                self.has_error = true;
            } else {
                self.files.insert(name.clone(), content.clone());
            }
            return;
        }
        let Some(target) = self.files.get_mut(name) else {
            eprintln!("{name}: Tried to insert into file that doesn't exist.");
            self.has_error = true;
            return;
        };
        let Some(position) = insertion_position(target, &chunk.insertion_point) else {
            eprintln!(
                "{name}: insertion point \"{}\" not found.",
                chunk.insertion_point
            );
            self.has_error = true;
            return;
        };
        let mut text = content.clone();
        if !text.is_empty() && !text.ends_with(b"\n") {
            text.push(b'\n');
        }
        let is_blank = |byte: &&u8| matches!(byte, b' ' | b'\t');
        let indent_length = target[position..].iter().take_while(is_blank).count();
        let indent = target[position..position + indent_length].to_vec();
        let mut indented = Vec::new();
        for line in text.split_inclusive(|byte| *byte == b'\n') {
            indented.extend_from_slice(&indent);
            indented.extend_from_slice(line);
        }
        let insertion = Insertion {
            offset: position,
            length: indented.len(),
            indent_length,
            text: &text,
            info: &chunk.info,
        };
        target.splice(position..position, indented);
        self.update_metadata(name, &insertion);
    }

    /// Moves the annotations in the `.pb.meta` file that belongs to a file.
    fn update_metadata(&mut self, name: &str, insertion: &Insertion) {
        let metadata_name = format!("{name}.pb.meta");
        let Some(existing) = self.files.get(&metadata_name) else {
            if !insertion.info.annotation.is_empty() {
                let info = insertion.update(&GeneratedCodeInfo::default());
                self.files.insert(metadata_name, info.to_bytes());
            }
            return;
        };
        let updated = match GeneratedCodeInfo::from_bytes(existing) {
            Ok(info) => insertion.update(&info).to_bytes(),
            Err(_) => match update_text_metadata(existing, insertion) {
                Some(updated) => updated,
                None => {
                    eprintln!("{metadata_name}: Could not parse metadata as wire or text format.");
                    return;
                }
            },
        };
        self.files.insert(metadata_name, updated);
    }

    pub(crate) fn write_to_directory(
        &self,
        directory: &str,
        allow_escape: bool,
    ) -> Result<(), Failed> {
        if self.has_error {
            return Err(Failed);
        }
        if let Err(error) = std::fs::metadata(directory) {
            eprintln!("{directory}: {}", error_text(&error));
            return Err(Failed);
        }
        for (name, contents) in &self.files {
            if !allow_escape && name.contains("..") {
                eprintln!(
                    "Output file names must never have a relative path. ({name}). Use \
                     --unsafe_allow_out_dir_escape to disable this error if intentional."
                );
                return Err(Failed);
            }
            create_parent_directories(directory, name)?;
            write_file(&format!("{directory}{name}"), contents)?;
        }
        Ok(())
    }

    pub(crate) fn write_to_archive(
        &mut self,
        path: &str,
        allow_escape: bool,
    ) -> Result<(), Failed> {
        if path.ends_with(".jar") {
            let manifest = "Manifest-Version: 1.0\nCreated-By: 1.6.0 (protoc)\n\n";
            let name = "META-INF/MANIFEST.MF".to_string();
            self.files.entry(name).or_insert_with(|| manifest.into());
        }
        if self.has_error {
            return Err(Failed);
        }
        let escaping = self
            .files
            .keys()
            .filter(|name| !allow_escape && name.contains(".."));
        for name in escaping {
            eprintln!(
                "WARNING: Output file names must never have a relative path. ({name}). This will \
                 become an error in a future breaking change release of Protobuf. Use \
                 --unsafe_allow_out_dir_escape to suppress this warning if intentional."
            );
        }
        write_file(path, &zip::archive(self.files.iter()))
    }
}

fn create_parent_directories(directory: &str, name: &str) -> Result<(), Failed> {
    let mut path = directory.to_string();
    let parts: Vec<&str> = name
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    let Some((_, parents)) = parts.split_last() else {
        return Ok(());
    };
    for part in parents {
        path.push_str(part);
        if !Path::new(&path).exists() {
            if let Err(error) = std::fs::create_dir(&path) {
                eprintln!(
                    "{name}: while trying to create directory {path}: {}",
                    error_text(&error)
                );
                return Err(Failed);
            }
        }
        path.push('/');
    }
    Ok(())
}

/// Start of the line, or of the comment, that has the insertion point.
fn insertion_position(target: &[u8], insertion_point: &str) -> Option<usize> {
    let marker = format!("@@protoc_insertion_point({insertion_point})");
    let mut windows = target.windows(marker.len());
    let position = windows.position(|window| window == marker.as_bytes())?;
    if position > 3 && &target[position - 3..position - 1] == b"/*" {
        return Some(position - 3);
    }
    let line_end = target[..position].iter().rposition(|byte| *byte == b'\n');
    Some(line_end.map_or(0, |end| end + 1))
}

struct Insertion<'a> {
    offset: usize,
    /// Length of the text with indentation.
    length: usize,
    indent_length: usize,
    /// The text without indentation, which `info` is about.
    text: &'a [u8],
    info: &'a GeneratedCodeInfo,
}

impl Insertion<'_> {
    /// Annotations of the file after the insertion.
    fn update(&self, existing: &GeneratedCodeInfo) -> GeneratedCodeInfo {
        let offset = i32::try_from(self.offset).unwrap_or(i32::MAX);
        let is_before = |a: &&GeneratedCodeAnnotation| a.begin.unwrap_or(0) < offset;
        let split = existing.annotation.iter().take_while(is_before).count();
        let (before, after) = existing.annotation.split_at(split);
        let mut annotation = before.to_vec();
        annotation.extend(self.shifted_annotations());
        let shift = self.length as i32;
        annotation.extend(after.iter().map(|a| moved(a, shift, shift)));
        GeneratedCodeInfo {
            annotation,
            ..Default::default()
        }
    }

    fn shifted_annotations(&self) -> Vec<GeneratedCodeAnnotation> {
        let mut position = 0;
        let mut offset = self.offset + self.indent_length;
        let mut shifted = Vec::new();
        for annotation in &self.info.annotation {
            let begin = annotation.begin.unwrap_or(0) as usize;
            let end = annotation.end.unwrap_or(0) as usize;
            let mut inner_indent = 0;
            while position < end && position + 1 < self.text.len() {
                if self.text[position] == b'\n' {
                    if position >= begin {
                        inner_indent += self.indent_length;
                    } else {
                        offset += self.indent_length;
                    }
                }
                position += 1;
            }
            let start_shift = offset as i32;
            offset += inner_indent;
            shifted.push(moved(annotation, start_shift, offset as i32));
        }
        shifted
    }
}

fn moved(
    annotation: &GeneratedCodeAnnotation,
    begin_shift: i32,
    end_shift: i32,
) -> GeneratedCodeAnnotation {
    GeneratedCodeAnnotation {
        begin: Some(annotation.begin.unwrap_or(0) + begin_shift),
        end: Some(annotation.end.unwrap_or(0) + end_shift),
        ..annotation.clone()
    }
}

fn update_text_metadata(text: &[u8], insertion: &Insertion) -> Option<Vec<u8>> {
    let pool = protoc_rs_analyzer::builtin_pool();
    let message_type = pool.find_message(GeneratedCodeInfo::FULL_NAME)?;
    let (message, _) = text_format::parse(&mut PoolTypes(pool), message_type, text);
    let info = GeneratedCodeInfo::from_bytes(&message?.to_bytes(pool)).ok()?;
    let updated = insertion.update(&info).to_bytes();
    let message =
        protoc_rs_analyzer::dynamic::DynamicMessage::from_bytes(pool, message_type, &updated);
    Some(text_format::print(pool, &message.ok()?).into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use protoc_rs_schema::plugin::GeneratedFile;

    fn file(name: &str, insertion_point: &str, content: &str) -> GeneratedFile {
        GeneratedFile {
            name: Some(name.to_string()),
            insertion_point: Some(insertion_point.to_string()),
            content: Some(content.into()),
            ..Default::default()
        }
    }

    fn add(files: Vec<GeneratedFile>) -> (OutputFiles, Result<(), String>) {
        let mut output = OutputFiles::default();
        let response = CodeGeneratorResponse {
            file: files,
            ..Default::default()
        };
        let result = output.add_response(response, "protoc-gen-test");
        (output, result)
    }

    #[test]
    fn inserted_text_gets_the_indentation_of_the_marker() {
        // Arrange
        let target = "a {\n  // @@protoc_insertion_point(x)\n}\n";

        // Act
        let (output, _) = add(vec![file("f", "", target), file("f", "x", "one\ntwo")]);

        // Assert
        let expected = "a {\n  one\n  two\n  // @@protoc_insertion_point(x)\n}\n";
        assert_eq!(output.files["f"], expected.as_bytes());
    }

    #[test]
    fn text_is_inserted_before_an_inline_comment_marker() {
        // Arrange
        let target = "class A /* @@protoc_insertion_point(x) */ {}\n";

        // Act
        let (output, _) = add(vec![file("f", "", target), file("f", "x", "B")]);

        // Assert
        let expected = "class A B\n/* @@protoc_insertion_point(x) */ {}\n";
        assert_eq!(output.files["f"], expected.as_bytes());
    }

    #[test]
    fn chunks_without_a_name_continue_the_file() {
        // Arrange
        let unnamed = GeneratedFile {
            content: Some(b"two".to_vec()),
            ..Default::default()
        };

        // Act
        let (output, _) = add(vec![file("f", "", "one "), unnamed]);

        // Assert
        assert_eq!(output.files["f"], b"one two");
    }

    #[test]
    fn first_chunk_needs_a_name() {
        // Arrange
        let unnamed = GeneratedFile::default();

        // Act
        let (_, result) = add(vec![unnamed]);

        // Assert
        let expected =
            "protoc-gen-test: First file chunk returned by plugin did not specify a file name.";
        assert_eq!(result, Err(expected.to_string()));
    }
}
