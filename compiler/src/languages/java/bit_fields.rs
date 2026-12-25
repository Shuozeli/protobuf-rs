//! Expressions for the bits that tell which fields are set. Every bit field
//! has 32 of them.

pub const BITS_PER_FIELD: usize = 32;

/// Number of bit fields for that many bits.
pub fn bit_field_count(bits: usize) -> usize {
    bits.div_ceil(BITS_PER_FIELD)
}

pub fn bit_field_name(index: usize) -> String {
    format!("bitField{index}_")
}

/// Name of the bit field of a bit and the mask for the bit.
fn position(bit: usize) -> (String, String) {
    let name = bit_field_name(bit / BITS_PER_FIELD);
    let mask = format!("0x{:08x}", 1u32 << (bit % BITS_PER_FIELD));
    (name, mask)
}

pub fn get_bit(bit: usize) -> String {
    let (name, mask) = position(bit);
    format!("(({name} & {mask}) != 0)")
}

pub fn set_bit(bit: usize) -> String {
    let (name, mask) = position(bit);
    format!("{name} |= {mask}")
}

pub fn clear_bit(bit: usize) -> String {
    let (name, mask) = position(bit);
    format!("{name} = ({name} & ~{mask})")
}

/// Reads a bit of the copy that `buildPartial` starts from.
pub fn get_bit_from_local(bit: usize) -> String {
    let (name, mask) = position(bit);
    format!("((from_{name} & {mask}) != 0)")
}

/// Sets a bit of the copy that `buildPartial` puts into the message.
pub fn set_bit_to_local(bit: usize) -> String {
    let (name, mask) = position(bit);
    format!("to_{name} |= {mask}")
}
