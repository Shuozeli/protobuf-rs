//! Where the elements of a `.proto` file are in the generated code.
//!
//! Annotated names are marked with control characters while the code is
//! written. They are removed at the end, when all positions are known.

use protoc_rs_generator::to_base64;
use protoc_rs_schema::wire::DescriptorMessage;
use protoc_rs_schema::{AnnotationSemantic, GeneratedCodeAnnotation, GeneratedCodeInfo};
use std::cell::RefCell;

const START: char = '\u{1}';
const END: char = '\u{2}';
/// Stands for the serialized annotations.
pub const ALL_ANNOTATIONS: char = '\u{3}';

/// Collects annotations, unless they are turned off.
pub struct Annotations {
    is_enabled: bool,
    /// Path of the element and meaning of every marked name.
    names: RefCell<Vec<(Vec<i32>, Option<AnnotationSemantic>)>>,
}

impl Annotations {
    pub fn new(is_enabled: bool) -> Self {
        Self {
            is_enabled,
            names: RefCell::default(),
        }
    }

    /// Marks a name that will be written once.
    pub fn mark(&self, name: &str, path: &[i32], semantic: Option<AnnotationSemantic>) -> String {
        if !self.is_enabled {
            return name.to_string();
        }
        let mut names = self.names.borrow_mut();
        names.push((path.to_vec(), semantic));
        format!("{START}{}{START}{name}{END}", names.len() - 1)
    }

    /// Replaces the marks in the finished code.
    pub fn resolve(&self, code: &str, source_file: &str) -> String {
        if !self.is_enabled {
            return code.to_string();
        }
        let names = self.names.borrow();
        let mut info = GeneratedCodeInfo::default();
        let mut out = String::with_capacity(code.len());
        let mut insert_at = None;
        let mut rest = code;
        while let Some(position) = rest.find([START, END, ALL_ANNOTATIONS]) {
            out.push_str(&rest[..position]);
            let mark = rest[position..].chars().next();
            rest = &rest[position + 1..];
            match mark {
                Some(START) => {
                    let (index, after) = rest.split_once(START).unwrap_or((rest, ""));
                    rest = after;
                    let name = index.parse().ok().and_then(|i: usize| names.get(i));
                    let (path, semantic) = name.cloned().unwrap_or_default();
                    info.annotation.push(GeneratedCodeAnnotation {
                        path,
                        source_file: Some(source_file.to_string()),
                        begin: Some(out.len() as i32),
                        semantic,
                        ..Default::default()
                    });
                }
                Some(END) => {
                    if let Some(annotation) = info.annotation.last_mut() {
                        annotation.end = Some(out.len() as i32);
                    }
                }
                _ => insert_at = Some(out.len()),
            }
        }
        out.push_str(rest);
        if let Some(position) = insert_at {
            out.insert_str(position, &to_base64(&info.to_bytes()));
        }
        out
    }
}
