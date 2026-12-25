//! Data that tells the runtime how to turn generated names back into the
//! names of `.proto` files for text format.

/// Ends the data of a name. At the start, it says that the full name follows.
const END: u8 = 0;

/// Flag of an operation that adds an underscore first.
const ADD_UNDERSCORE: u8 = 0x80;
/// Longest text one operation handles.
const MAX_SEGMENT_LENGTH: u8 = 0x1f;

/// What to do with the next characters of the generated name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Operation {
    #[default]
    Keep = 0x00,
    FirstToLower = 0x20,
    FirstToUpper = 0x40,
    AllToUpper = 0x60,
}

/// Characters handled by the same operation.
#[derive(Default)]
struct Segment {
    has_underscore: bool,
    operation: Operation,
    length: u8,
    has_other_than_uppercase: bool,
}

impl Segment {
    /// Finds the operation for the first character.
    fn start(&mut self, input: u8, desired: u8) -> Option<()> {
        self.operation = if desired == input {
            Operation::Keep
        } else if desired == input.to_ascii_uppercase() {
            Operation::FirstToUpper
        } else if desired == input.to_ascii_lowercase() {
            Operation::FirstToLower
        } else {
            return None;
        };
        self.add(desired);
        Some(())
    }

    fn add(&mut self, desired: u8) {
        self.length += 1;
        self.has_other_than_uppercase |= !desired.is_ascii_uppercase();
    }

    fn finish(&mut self, out: &mut Vec<u8>) {
        let mut byte = self.operation as u8 | self.length;
        if self.has_underscore {
            byte |= ADD_UNDERSCORE;
        }
        if byte != 0 {
            out.push(byte);
        }
        *self = Self::default();
    }
}

/// Operations that turn the input into the output, if there are any.
fn operations(input: &str, output: &str) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    let mut segment = Segment::default();
    let mut input = input.bytes();
    for desired in output.bytes() {
        if desired == b'_' {
            segment.finish(&mut data);
            segment.has_underscore = true;
            continue;
        }
        let next = input.next()?;
        if segment.length == MAX_SEGMENT_LENGTH {
            segment.finish(&mut data);
        }
        if segment.length == 0 {
            segment.start(next, desired)?;
            continue;
        }
        if desired == next {
            if segment.operation != Operation::AllToUpper || desired.is_ascii_uppercase() {
                segment.add(desired);
                continue;
            }
        } else if desired == next.to_ascii_uppercase() && !segment.has_other_than_uppercase {
            segment.operation = Operation::AllToUpper;
            segment.add(desired);
            continue;
        }
        segment.finish(&mut data);
        segment.start(next, desired)?;
    }
    if input.next().is_some() {
        return None;
    }
    segment.finish(&mut data);
    data.push(END);
    Some(data)
}

fn write_varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

/// Collects the names of the fields or values of a type.
#[derive(Debug, Default)]
pub struct DecodeData {
    count: u32,
    entries: Vec<u8>,
}

impl DecodeData {
    /// Adds how to get the desired name from the generated one.
    pub fn add(&mut self, key: i32, generated: &str, desired: &str) -> Result<(), String> {
        if generated.is_empty() {
            return Err(format!(
                "error: got empty string for making TextFormat data, input: \"\", desired: \
                 \"{desired}\"."
            ));
        }
        self.count += 1;
        write_varint(&mut self.entries, key as u32);
        let data = operations(generated, desired).unwrap_or_else(|| {
            let name = desired.bytes();
            std::iter::once(END).chain(name).chain([END]).collect()
        });
        self.entries.extend(data);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_varint(&mut bytes, self.count);
        bytes.extend(&self.entries);
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_operations() {
        // Arrange
        let long = "o".repeat(43);
        let names = [
            ("abcdefghIJ".to_string(), "abcdefghIJ".to_string()),
            ("abcdefghIJ".to_string(), "_AbcdefghIJ".to_string()),
            ("abcdefghIJ".to_string(), "ABCD__EfghI_j".to_string()),
            (format!("isL{long}ng1000"), format!("is_l{long}ng_1000")),
        ];

        // Act
        let data = names.map(|(input, output)| operations(&input, &output));

        // Assert
        let expected: [&[u8]; 4] = [
            b"\x0a\0",
            b"\xca\0",
            b"\x64\x80\xc5\xa1\0",
            b"\x02\xbf\x0f\x84\0",
        ];
        assert_eq!(data, expected.map(|bytes| Some(bytes.to_vec())));
    }

    #[test]
    fn names_that_do_not_match_are_stored() {
        // Arrange
        let mut data = DecodeData::default();

        // Act
        let result = data.add(300, "description_p", "description");

        // Assert
        assert_eq!(result, Ok(()));
        assert_eq!(data.to_bytes(), b"\x01\xac\x02\0description\0");
    }

    #[test]
    fn empty_names_are_an_error() {
        // Arrange
        let mut data = DecodeData::default();

        // Act
        let error = data.add(1, "", "_").unwrap_err();

        // Assert
        assert!(error.contains("desired: \"_\"."), "{error}");
    }
}
