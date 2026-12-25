//! Options from the command line.

use protoc_rs_generator::parse_parameter;
use std::collections::HashMap;
use std::io::Read;

/// The runtime the generated code is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kernel {
    Upb,
    Cpp,
}

#[derive(Debug)]
pub struct Options {
    pub kernel: Kernel,
    mapping_file_path: String,
    pub strip_nonfunctional_codegen: bool,
    pub force_lite_runtime: bool,
    pub annotate_code: bool,
    pub entry_point_file_name: String,
}

impl Options {
    pub fn parse(parameter: &str) -> Result<Self, String> {
        let arguments = parse_parameter(parameter);
        // The first one counts if an option is repeated.
        let find = |name: &str| {
            let found = arguments.iter().find(|(key, _)| key == name);
            found.map(|(_, value)| value.as_str())
        };
        let opts_in =
            |(key, value): &(String, String)| key == "experimental-codegen" && value == "enabled";
        if !arguments.iter().any(opts_in) {
            return Err(
                "The Rust codegen is highly experimental. Future versions will break \
                 existing code. Use at your own risk. You can opt-in by passing \
                 'experimental-codegen=enabled' to '--rust_opt'."
                    .to_string(),
            );
        }
        let kernel = match find("kernel") {
            Some("upb") => Kernel::Upb,
            Some("cpp") => Kernel::Cpp,
            Some(other) => {
                return Err(format!(
                    "Unknown kernel `{other}`, please specify `cpp` or `upb`."
                ))
            }
            None => {
                return Err(
                    "Mandatory option `kernel` missing, please specify `cpp` or `upb`.".to_string(),
                )
            }
        };
        let entry_point = find("generated_entry_point_rs_file_name");
        Ok(Self {
            kernel,
            mapping_file_path: find("crate_mapping").unwrap_or_default().to_string(),
            strip_nonfunctional_codegen: find("experimental_strip_nonfunctional_codegen").is_some(),
            force_lite_runtime: find("forced_lite_runtime") == Some("true"),
            annotate_code: find("annotate_code") == Some("true"),
            entry_point_file_name: entry_point.unwrap_or("generated.rs").to_string(),
        })
    }

    /// Reads the crate names of `.proto` files that belong to other crates.
    pub fn read_crate_mapping(&self) -> Result<HashMap<String, String>, String> {
        let path = &self.mapping_file_path;
        if path.is_empty() {
            return Ok(HashMap::new());
        }
        let mut file = std::fs::File::open(path).map_err(|_| "Could not open file")?;
        let mut content = Vec::new();
        file.read_to_end(&mut content)
            .map_err(|_| format!("Failed to read the file {path}. Error code: 1"))?;
        parse_crate_mapping(&String::from_utf8_lossy(&content))
    }
}

/// The mapping has the name of a crate, the number of its `.proto` files and
/// the files, each on a line of its own, for every crate.
fn parse_crate_mapping(content: &str) -> Result<HashMap<String, String>, String> {
    let mut mapping = HashMap::new();
    let mut lines = content.split('\n').filter(|line| !line.is_empty());
    while let Some(crate_name) = lines.next() {
        let count = lines.next().and_then(|line| line.trim().parse().ok());
        let count: usize = count.ok_or("Couldn't parse number of import paths in mapping file")?;
        for _ in 0..count {
            let import_path = lines
                .next()
                .ok_or_else(|| format!("Import paths of {crate_name} missing in mapping file"))?;
            mapping
                .entry(import_path.to_string())
                .or_insert_with(|| crate_name.to_string());
        }
    }
    Ok(mapping)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_mappings_list_the_files_of_every_crate() {
        // Arrange
        let content = "first\n2\na.proto\nb/c.proto\n\nsecond\n1\nd.proto\n";

        // Act
        let mapping = parse_crate_mapping(content);

        // Assert
        let expected = [
            ("a.proto", "first"),
            ("b/c.proto", "first"),
            ("d.proto", "second"),
        ];
        let expected = expected.map(|(file, name)| (file.to_string(), name.to_string()));
        assert_eq!(mapping, Ok(HashMap::from(expected)));
    }

    #[test]
    fn crate_mappings_with_missing_files_are_rejected() {
        // Arrange
        let content = "first\n2\na.proto\n";

        // Act
        let mapping = parse_crate_mapping(content);

        // Assert
        let expected = "Import paths of first missing in mapping file";
        assert_eq!(mapping, Err(expected.to_string()));
    }
}
