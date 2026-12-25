//! The table that the runtime uses to check if an enum has a value.

const BLOCK_SIZE: u32 = 32;

fn add_bit(bitmap: &mut [u32], bit: u32) {
    bitmap[(bit / BLOCK_SIZE) as usize] |= 1 << (bit % BLOCK_SIZE);
}

/// Appends sorted values in the order of a binary tree in an array, where the
/// children of the entry `i` are at `2 * i + 1` and `2 * i + 2`.
fn append_as_tree(sorted: &[i32], out: &mut Vec<u32>) {
    fn fill(node: usize, sorted: &mut impl Iterator<Item = i32>, tree: &mut [u32]) {
        if node >= tree.len() {
            return;
        }
        fill(2 * node + 1, sorted, tree);
        if let Some(value) = sorted.next() {
            tree[node] = value as u32;
        }
        fill(2 * node + 2, sorted, tree);
    }
    let start = out.len();
    out.resize(start + sorted.len(), 0);
    fill(0, &mut sorted.iter().copied(), &mut out[start..]);
}

/// Encodes sorted values without duplicates.
///
/// The first values are a sequence without gaps. A bitmap has those that
/// follow closely, and a search tree has the others.
pub fn encode(values: &[i32]) -> Vec<u32> {
    let is_short = |value: &i32| i16::try_from(*value).is_ok();
    let start = values.iter().position(is_short).unwrap_or(values.len());
    let (too_small, rest) = values.split_at(start);
    let first = i64::from(rest.first().copied().unwrap_or(0));
    let in_sequence = |(index, value): &(usize, &i32)| {
        *index < 0xFFFF && i64::from(**value) == first + *index as i64
    };
    let length = rest.iter().enumerate().take_while(in_sequence).count();

    let mut bitmap: Vec<u32> = Vec::new();
    let mut after_bitmap: Vec<i32> = Vec::new();
    let position = |value: i32| (i64::from(value) - first - length as i64) as u32;
    for value in &rest[length..] {
        let bit = position(*value);
        let bitmap_size = (u64::from(bit) + u64::from(BLOCK_SIZE)) / u64::from(BLOCK_SIZE);
        if bitmap_size <= bitmap.len() as u64 {
            add_bit(&mut bitmap, bit);
            continue;
        }
        let size_with_tree = (bitmap.len() + 1 + after_bitmap.len()) as u64;
        if bitmap_size <= size_with_tree && bitmap_size * u64::from(BLOCK_SIZE) < 0x10000 {
            bitmap.resize(bitmap_size as usize, 0);
            for moved in after_bitmap.drain(..) {
                add_bit(&mut bitmap, position(moved));
            }
            add_bit(&mut bitmap, bit);
        } else {
            after_bitmap.push(*value);
        }
    }

    let mut others = too_small.to_vec();
    others.append(&mut after_bitmap);
    let mut out = vec![
        u32::from(first as u16) | (length as u32) << 16,
        (BLOCK_SIZE * bitmap.len() as u32) | ((others.len() as u32) << 16),
    ];
    out.append(&mut bitmap);
    append_as_tree(&others, &mut out);
    out
}
