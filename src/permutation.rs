pub(crate) type State = [[u8; 16]; 8];

const ROUNDS: usize = 24;
const SHIFT: [usize; 8] = [0, 1, 2, 3, 5, 8, 11, 13];
const X: [u8; 8] = [0x01, 0x07, 0x16, 0x2b, 0x3d, 0x52, 0x68, 0x7f];
const Y: [u8; 8] = [0x80, 0x8d, 0xa1, 0xb4, 0xc7, 0xda, 0xe2, 0xf9];

const fn multiply(mut left: u8, mut right: u8) -> u8 {
    let mut product = 0;
    let mut step = 0;
    while step < 8 {
        product ^= left & 0_u8.wrapping_sub(right & 1);
        left = double(left);
        right >>= 1;
        step += 1;
    }
    product
}

const fn double(value: u8) -> u8 {
    (value << 1) ^ (0x1d & 0_u8.wrapping_sub(value >> 7))
}

const fn inverse(value: u8) -> u8 {
    let p2 = multiply(value, value);
    let p3 = multiply(p2, value);
    let p6 = multiply(p3, p3);
    let p12 = multiply(p6, p6);
    let p15 = multiply(p12, p3);
    let p30 = multiply(p15, p15);
    let p60 = multiply(p30, p30);
    let p120 = multiply(p60, p60);
    let p240 = multiply(p120, p120);
    let p252 = multiply(p240, p12);
    multiply(p252, p2)
}

const fn substitute(value: u8) -> u8 {
    let base = inverse(value);
    base ^ base.rotate_left(1) ^ base.rotate_left(4) ^ 0xa7
}

const fn matrix() -> [[u8; 8]; 8] {
    let mut result = [[0; 8]; 8];
    let mut row = 0;
    while row < 8 {
        let mut column = 0;
        while column < 8 {
            result[row][column] = inverse(X[row] ^ Y[column]);
            column += 1;
        }
        row += 1;
    }
    result
}

const fn round_constants() -> [State; ROUNDS] {
    let mut result = [[[0; 16]; 8]; ROUNDS];
    let mut generator = 0xb7e1_u32;
    let mut index = 0;
    while index < ROUNDS * 128 {
        generator = (3 * generator) % 65_537;
        let value = generator - 1;
        result[index / 128][(index / 16) % 8][index % 16] = (value ^ (value >> 8)) as u8;
        index += 1;
    }
    result
}

#[cfg(test)]
const fn contribution_table() -> [[u64; 256]; 8] {
    let matrix = matrix();
    let mut result = [[0; 256]; 8];
    let mut byte = 0;
    while byte < 256 {
        let substituted = substitute(byte as u8);
        let mut source_row = 0;
        while source_row < 8 {
            let mut row = 0;
            let mut column = [0; 8];
            while row < 8 {
                column[row] = multiply(matrix[row][source_row], substituted);
                row += 1;
            }
            result[source_row][byte] = u64::from_le_bytes(column);
            source_row += 1;
        }
        byte += 1;
    }
    result
}

static CONSTANTS: [State; ROUNDS] = round_constants();
#[cfg(test)]
static TABLE: [[u64; 256]; 8] = contribution_table();

fn mix_pair(first: u8, second: u8) -> (u8, u8) {
    let x = first.wrapping_add(second.rotate_left(3));
    (x, second ^ x.rotate_left(5))
}

#[cfg(test)]
fn table_round(state: &mut State, index: usize, constants: &State) {
    let mut mixed = [[0; 16]; 8];
    for column in 0..16 {
        let mut combined = 0;
        for source_row in 0..8 {
            let source_column = (column + SHIFT[source_row]) % 16;
            let byte = state[source_row][source_column] ^ constants[source_row][source_column];
            combined ^= TABLE[source_row][usize::from(byte)];
        }
        for (row, byte) in mixed.iter_mut().zip(combined.to_le_bytes()) {
            row[column] = byte;
        }
    }

    mix_pairs(state, mixed, index);
}

fn mix_pairs(state: &mut State, mixed: State, index: usize) {
    let parity = index % 2;
    for (destination, source) in state.iter_mut().zip(mixed) {
        for first in (parity..16).step_by(2) {
            let second = (first + 1) % 16;
            (destination[first], destination[second]) = mix_pair(source[first], source[second]);
        }
    }
}

// Each mask contains one byte per destination row. Its bytes are all ones
// where the corresponding public matrix coefficient has the selected bit.
const fn column_masks() -> [[u64; 8]; 8] {
    let coefficients = matrix();
    let mut masks = [[0; 8]; 8];
    let mut source = 0;
    while source < 8 {
        let mut bit = 0;
        while bit < 8 {
            let mut rows = [0; 8];
            let mut row = 0;
            while row < 8 {
                rows[row] = 0_u8.wrapping_sub((coefficients[row][source] >> bit) & 1);
                row += 1;
            }
            masks[source][bit] = u64::from_le_bytes(rows);
            bit += 1;
        }
        source += 1;
    }
    masks
}

static COLUMN_MASKS: [[u64; 8]; 8] = column_masks();

fn column_contribution(mut value: u8, masks: &[u64; 8]) -> u64 {
    let mut contribution = 0;
    for &mask in masks {
        let repeated = u64::from(value) * 0x0101_0101_0101_0101;
        contribution ^= repeated & mask;
        value = double(value);
    }
    contribution
}

fn round(state: &mut State, index: usize, constants: &State) {
    let substituted: State = std::array::from_fn(|row| {
        std::array::from_fn(|column| substitute(state[row][column] ^ constants[row][column]))
    });
    let mut mixed = [[0; 16]; 8];
    for column in 0..16 {
        let mut combined = 0;
        for (row, (shift, masks)) in SHIFT.into_iter().zip(&COLUMN_MASKS).enumerate() {
            let source_column = (column + shift) % 16;
            combined ^= column_contribution(substituted[row][source_column], masks);
        }
        for (row, byte) in mixed.iter_mut().zip(combined.to_le_bytes()) {
            row[column] = byte;
        }
    }
    mix_pairs(state, mixed, index);
}

pub(crate) fn permute(state: &mut State) {
    for (index, constants) in CONSTANTS.iter().enumerate() {
        round(state, index, constants);
    }
}

#[cfg(test)]
mod analysis;

#[cfg(test)]
mod tests {
    use super::*;

    // Multiply polynomials first, then reduce the complete product.
    pub(super) fn polynomial_product(left: u8, right: u8) -> u8 {
        let mut product = 0;
        for bit in 0..8 {
            if right & (1 << bit) != 0 {
                product ^= u16::from(left) << bit;
            }
        }
        for bit in (8..15).rev() {
            if product & (1 << bit) != 0 {
                product ^= 0x11d << (bit - 8);
            }
        }
        product as u8
    }

    pub(super) fn reference_inverse(value: u8) -> u8 {
        (1..=255)
            .find(|&candidate| polynomial_product(value, candidate) == 1)
            .unwrap_or(0)
    }

    fn reference_substitute(value: u8) -> u8 {
        let inverse = reference_inverse(value);
        inverse ^ inverse.rotate_left(1) ^ inverse.rotate_left(4) ^ 0xa7
    }

    fn reference_round(state: State, index: usize) -> State {
        let mut generator = 0xb7e1_u32;
        let mut substituted = [[0; 16]; 8];
        for _ in 0..128 * index {
            generator = (3 * generator) % 65_537;
        }
        for (input, output) in state
            .into_iter()
            .flatten()
            .zip(substituted.iter_mut().flatten())
        {
            generator = (3 * generator) % 65_537;
            let [low, high, _, _] = (generator - 1).to_le_bytes();
            *output = reference_substitute(input ^ low ^ high);
        }
        let shifted: State = std::array::from_fn(|row| {
            std::array::from_fn(|column| substituted[row][(column + SHIFT[row]) % 16])
        });
        let mixed: State = std::array::from_fn(|row| {
            let coefficients = Y.map(|value| reference_inverse(X[row] ^ value));
            std::array::from_fn(|column| {
                shifted
                    .iter()
                    .zip(coefficients)
                    .fold(0, |sum, (input, coefficient)| {
                        sum ^ polynomial_product(coefficient, input[column])
                    })
            })
        });
        let mut result = [[0; 16]; 8];
        for (source, destination) in mixed.into_iter().zip(&mut result) {
            for pair in 0..8 {
                let i = 2 * pair + index % 2;
                let j = (i + 1) % 16;
                let x = ((u16::from(source[i]) + u16::from(source[j].rotate_left(3))) % 256) as u8;
                destination[i] = x;
                destination[j] = source[j] ^ x.rotate_left(5);
            }
        }
        result
    }

    #[test]
    fn field_and_column_operations_match_reference() {
        for left in 0..=u8::MAX {
            for right in 0..=u8::MAX {
                assert_eq!(
                    multiply(left, right),
                    polynomial_product(left, right),
                    "{left:#04x} * {right:#04x}"
                );
            }
        }
        let mut seen = [false; 256];
        for byte in 0..=255 {
            let substituted = reference_substitute(byte);
            assert_eq!(substitute(byte), substituted);
            assert!(!std::mem::replace(
                &mut seen[usize::from(substituted)],
                true
            ));
            for (column, table) in TABLE.iter().enumerate() {
                let expected = X.map(|value| {
                    polynomial_product(reference_inverse(value ^ Y[column]), substituted)
                });
                assert_eq!(table[usize::from(byte)].to_le_bytes(), expected);
                assert_eq!(
                    column_contribution(substituted, &COLUMN_MASKS[column]).to_le_bytes(),
                    expected
                );
            }
        }
    }

    #[test]
    fn every_round_matches_reference() {
        let increasing = std::array::from_fn(|r| std::array::from_fn(|c| (16 * r + c) as u8));
        for (sample, mut fast) in [[[0; 16]; 8], increasing]
            .into_iter()
            .chain(analysis::seed_states())
            .enumerate()
        {
            let mut reference = fast;
            let mut table = fast;
            for (index, constants) in CONSTANTS.iter().enumerate() {
                round(&mut fast, index, constants);
                reference = reference_round(reference, index);
                table_round(&mut table, index, constants);
                assert_eq!(fast, reference, "sample {sample}, round {index}");
                assert_eq!(
                    fast, table,
                    "table baseline, sample {sample}, round {index}"
                );
            }
        }
    }

    #[test]
    fn pair_mixing_is_reversible() {
        for first in 0_u8..=255 {
            for second in 0_u8..=255 {
                let (x, y) = mix_pair(first, second);
                let b = y ^ x.rotate_left(5);
                let a = x.wrapping_sub(b.rotate_left(3));
                assert_eq!((a, b), (first, second));
            }
        }
    }

    #[test]
    fn frozen_components_and_first_round() {
        assert_eq!(
            std::array::from_fn::<_, 16, _>(|index| substitute(index as u8)),
            [
                0xa7, 0xb4, 0xdc, 0xf5, 0x1a, 0x35, 0x8e, 0xc3, 0x8b, 0xd8, 0x1c, 0x87, 0x33, 0xf2,
                0x95, 0x75
            ]
        );
        assert_eq!(
            matrix()[0],
            [0x54, 0x53, 0x1c, 0xf2, 0xa3, 0x78, 0xf0, 0x42]
        );
        assert_eq!(
            CONSTANTS[0][0],
            [
                0x87, 0x94, 0xc3, 0xdb, 0x6d, 0x30, 0xd1, 0x93, 0xe8, 0x3f, 0x3f, 0xbe, 0x3e, 0xbc,
                0xa7, 0x11
            ]
        );
        assert_eq!(
            CONSTANTS[1][0],
            [
                0x53, 0xb3, 0xb4, 0x1c, 0xd2, 0x09, 0xfd, 0xf9, 0x0c, 0x36, 0x54, 0xfd, 0xf3, 0xed,
                0x06, 0x74
            ]
        );
        let mut state = [[0; 16]; 8];
        for (index, &byte) in b"MN32\x02\x01\x00\x01\x00\x80".iter().enumerate() {
            state[index % 8][2 * (index / 8)] ^= byte;
        }
        round(&mut state, 0, &CONSTANTS[0]);
        assert_eq!(
            state[0],
            [
                0xa9, 0xd5, 0x0d, 0x62, 0xa7, 0x12, 0x45, 0x70, 0x9a, 0x2b, 0x0b, 0xc1, 0x72, 0x35,
                0xcb, 0xc0
            ]
        );
    }
}
