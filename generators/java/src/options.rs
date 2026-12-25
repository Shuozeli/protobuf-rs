//! Parameters of the generators for Java and Kotlin.

/// What to generate, and how.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub generate_immutable_code: bool,
    pub generate_shared_code: bool,
    /// Generate code for the lite runtime.
    pub enforce_lite: bool,
    /// Name of a file to write the names of the generated files to.
    pub output_list_file: Option<String>,
    /// Name of a file to write the names of the annotation files to.
    pub annotation_list_file: Option<String>,
    /// Leave out what only documents the source.
    pub strip_nonfunctional_codegen: bool,
    /// Generate a Kotlin DSL that does not only work on the JVM.
    pub is_multiplatform_dsl: bool,
}

impl Options {
    /// Handles an option that both languages have. Returns false for others.
    pub fn set(&mut self, key: &str, value: &str) -> Result<bool, String> {
        match key {
            "output_list_file" => self.output_list_file = file_name(value),
            "annotation_list_file" => self.annotation_list_file = file_name(value),
            "immutable" => self.generate_immutable_code = true,
            "shared" => self.generate_shared_code = true,
            "lite" => self.enforce_lite = true,
            "experimental_strip_nonfunctional_codegen" => self.strip_nonfunctional_codegen = true,
            "annotate_code" => {
                return Err("The generator option annotate_code is not supported yet.".to_string())
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

fn file_name(value: &str) -> Option<String> {
    Some(value.to_string()).filter(|name| !name.is_empty())
}
