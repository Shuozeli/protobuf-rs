//! Writes uncompressed ZIP archives.

/// 1 January 1980, the first date the format can express.
const DOS_EPOCH: u16 = 1 << 5 | 1;
const VERSION: u16 = 10;
const LOCAL_HEADER: u32 = 0x0403_4b50;
const DIRECTORY_ENTRY: u32 = 0x0201_4b50;
const DIRECTORY_END: u32 = 0x0605_4b50;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let is_odd = crc & 1 == 1;
            crc >>= 1;
            if is_odd {
                crc ^= 0xedb8_8320;
            }
        }
    }
    !crc
}

fn put_shorts(out: &mut Vec<u8>, values: &[u16]) {
    out.extend(values.iter().flat_map(|value| value.to_le_bytes()));
}

fn put_words(out: &mut Vec<u8>, values: &[u32]) {
    out.extend(values.iter().flat_map(|value| value.to_le_bytes()));
}

/// Packs files in the given order.
pub(crate) fn archive<'a>(files: impl Iterator<Item = (&'a String, &'a Vec<u8>)>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut directory = Vec::new();
    let mut count = 0u16;
    for (name, contents) in files {
        let offset = out.len() as u32;
        let size = contents.len() as u32;
        let sizes = [crc32(contents), size, size];

        put_words(&mut out, &[LOCAL_HEADER]);
        put_shorts(&mut out, &[VERSION, 0, 0, 0, DOS_EPOCH]);
        put_words(&mut out, &sizes);
        put_shorts(&mut out, &[name.len() as u16, 0]);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(contents);

        put_words(&mut directory, &[DIRECTORY_ENTRY]);
        put_shorts(&mut directory, &[VERSION, VERSION, 0, 0, 0, DOS_EPOCH]);
        put_words(&mut directory, &sizes);
        put_shorts(&mut directory, &[name.len() as u16, 0, 0, 0, 0]);
        put_words(&mut directory, &[0, offset]);
        directory.extend_from_slice(name.as_bytes());
        count += 1;
    }
    let directory_offset = out.len() as u32;
    let directory_size = directory.len() as u32;
    out.append(&mut directory);
    put_words(&mut out, &[DIRECTORY_END]);
    put_shorts(&mut out, &[0, 0, count, count]);
    put_words(&mut out, &[directory_size, directory_offset]);
    put_shorts(&mut out, &[0]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_the_standard_check_value() {
        // Arrange
        let bytes = b"123456789";

        // Act
        let crc = crc32(bytes);

        // Assert
        assert_eq!(crc, 0xcbf4_3926);
    }
}
