use super::tests::{polynomial_product, reference_inverse};
use super::{CONSTANTS, State, matrix, round, substitute, table_round};
use std::fmt::Write as _;
use std::path::Path;

const SAMPLES: usize = 32;
const BITS: usize = 1024;
const CHECKPOINTS: [usize; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 24];

pub(super) fn seed_states() -> [State; SAMPLES] {
    let mut generator = 0x4d4e_5533_3276_3200_u64;
    std::array::from_fn(|_| {
        let mut state = [[0; 16]; 8];
        for word in state.iter_mut().flat_map(|row| row.chunks_exact_mut(8)) {
            generator = generator.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut value = generator;
            value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            word.copy_from_slice(&(value ^ (value >> 31)).to_le_bytes());
        }
        state
    })
}

fn coordinates(bit: usize) -> (usize, usize, usize) {
    (bit / 128, (bit / 8) % 16, bit % 8)
}

fn flipped(mut state: State, bit: usize) -> State {
    let (row, column, offset) = coordinates(bit);
    state[row][column] ^= 1 << offset;
    state
}

fn distance(left: &State, right: &State) -> u32 {
    left.iter()
        .flatten()
        .zip(right.iter().flatten())
        .map(|(&a, &b)| (a ^ b).count_ones())
        .sum()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stats {
    min: u32,
    sum: u32,
    min_sample: usize,
}

impl Stats {
    const EMPTY: Self = Self {
        min: u32::MAX,
        sum: 0,
        min_sample: 0,
    };

    fn observe(&mut self, value: u32, sample: usize) {
        self.sum += value;
        if value < self.min {
            self.min = value;
            self.min_sample = sample;
        }
    }
}

type Round = fn(&mut State, usize, &State);

fn collect_diffusion(apply: Round, states: &[State; SAMPLES]) -> Vec<[Stats; BITS]> {
    let mut results = vec![[Stats::EMPTY; BITS]; CHECKPOINTS.len()];
    for (sample, original) in states.iter().copied().enumerate() {
        let mut baseline = original;
        let mut snapshots = [[[0; 16]; 8]; CHECKPOINTS.len()];
        let mut checkpoints = CHECKPOINTS.iter().zip(&mut snapshots).peekable();
        for (index, constants) in CONSTANTS.iter().enumerate() {
            apply(&mut baseline, index, constants);
            if let Some((_, snapshot)) = checkpoints.next_if(|(step, _)| **step == index + 1) {
                *snapshot = baseline;
            }
        }
        for bit in 0..BITS {
            let mut changed = flipped(original, bit);
            assert_eq!(distance(&original, &changed), 1);
            let mut checkpoints = CHECKPOINTS
                .iter()
                .zip(&snapshots)
                .zip(&mut results)
                .peekable();
            for (index, constants) in CONSTANTS.iter().enumerate() {
                apply(&mut changed, index, constants);
                if let Some(((_, snapshot), stats)) =
                    checkpoints.next_if(|((step, _), _)| **step == index + 1)
                {
                    let delta = distance(snapshot, &changed);
                    assert!(
                        (1..=BITS as u32).contains(&delta),
                        "sample {sample}, input bit {bit}, round {}",
                        index + 1
                    );
                    stats[bit].observe(delta, sample);
                }
            }
        }
    }
    results
}

fn csv(results: &[[Stats; BITS]]) -> String {
    let mut text = String::from(
        "round,input_bit,row,column,bit_in_byte,samples,min_changed,sum_changed,mean_changed\n",
    );
    for (&round, stats) in CHECKPOINTS.iter().zip(results) {
        for (input_bit, stats) in stats.iter().enumerate() {
            let (row, column, bit_in_byte) = coordinates(input_bit);
            // 100,000 is divisible by 32, so the five decimals are exact.
            let scaled = stats.sum * (100_000 / SAMPLES as u32);
            writeln!(
                text,
                "{round},{input_bit},{row},{column},{bit_in_byte},{SAMPLES},{},{},{}.{:05}",
                stats.min,
                stats.sum,
                scaled / 100_000,
                scaled % 100_000
            )
            .unwrap();
        }
    }
    text
}

#[test]
#[ignore = "full release diffusion study"]
fn diffusion_full() {
    let states = seed_states();
    let baseline = collect_diffusion(table_round, &states);
    let baseline_csv = csv(&baseline);
    let measured = collect_diffusion(round, &states);
    let measured_csv = csv(&measured);
    assert!(baseline == measured);
    assert!(baseline_csv == measured_csv);
    assert_eq!(measured_csv.lines().count(), 1 + BITS * CHECKPOINTS.len());

    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/analysis");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("diffusion-mnu32.csv"), measured_csv).unwrap();

    for (&step, stats) in CHECKPOINTS.iter().zip(&measured) {
        let (min_bit, minimum) = stats.iter().enumerate().min_by_key(|(_, s)| s.min).unwrap();
        let (lowest_bit, lowest) = stats.iter().enumerate().min_by_key(|(_, s)| s.sum).unwrap();
        println!(
            "{step},{},{min_bit},{},{:.5},{lowest_bit},{:.5}",
            minimum.min,
            minimum.min_sample,
            stats.iter().map(|s| f64::from(s.sum)).sum::<f64>() / (SAMPLES * BITS) as f64,
            f64::from(lowest.sum) / SAMPLES as f64
        );
    }
}

#[test]
fn indexing_distance_and_aggregation() {
    let state = [[0; 16]; 8];
    for (bit, expected) in [
        (0, (0, 0, 0)),
        (127, (0, 15, 7)),
        (128, (1, 0, 0)),
        (1023, (7, 15, 7)),
    ] {
        assert_eq!(coordinates(bit), expected);
        let (row, column, offset) = expected;
        let changed = flipped(state, bit);
        assert_eq!(distance(&state, &changed), 1);
        assert_eq!(changed[row][column], 1 << offset);
    }
    assert_eq!(distance(&state, &state), 0);
    let mut stats = Stats::EMPTY;
    for (sample, value) in [9, 3, 5, 3].into_iter().enumerate() {
        stats.observe(value, sample);
    }
    assert_eq!(
        stats,
        Stats {
            min: 3,
            sum: 20,
            min_sample: 1
        }
    );
}

#[test]
fn substitution_difference_distribution() {
    let values: [u8; 256] = std::array::from_fn(|value| substitute(value as u8));
    let mut max = (0, 0, 0);
    for a in 1..256 {
        let mut row = [0_u16; 256];
        for x in 0..256 {
            row[usize::from(values[x] ^ values[x ^ a])] += 1;
        }
        assert_eq!(row.iter().sum::<u16>(), 256, "input difference {a:#04x}");
        assert_eq!(row[0], 0, "input difference {a:#04x}");
        for (b, count) in row.into_iter().enumerate() {
            assert!(count <= 4, "input {a:#04x}, output {b:#04x}, count {count}");
            if count > max.2 {
                max = (a, b, count);
            }
        }
    }
    assert_eq!(
        max.2, 4,
        "maximum at input {:#04x}, output {:#04x}",
        max.0, max.1
    );
}

fn determinant(mut values: [[u8; 8]; 8], size: usize, inverses: &[u8; 256]) -> u8 {
    let mut product = 1;
    for column in 0..size {
        let Some(pivot_row) = (column..size).find(|&row| values[row][column] != 0) else {
            return 0;
        };
        values.swap(column, pivot_row);
        let pivot = values[column][column];
        product = polynomial_product(product, pivot);
        let inverse = inverses[usize::from(pivot)];
        let mut normalized = values[column];
        for entry in &mut normalized[column..size] {
            *entry = polynomial_product(*entry, inverse);
        }
        for row in &mut values[column + 1..size] {
            let factor = row[column];
            for (entry, &coefficient) in row[column..size].iter_mut().zip(&normalized[column..size])
            {
                *entry ^= polynomial_product(factor, coefficient);
            }
        }
    }
    product
}

#[test]
fn every_square_minor_is_invertible() {
    let inverses = std::array::from_fn(|value| reference_inverse(value as u8));
    let identity = std::array::from_fn(|row| std::array::from_fn(|col| u8::from(row == col)));
    assert_eq!(determinant(identity, 8, &inverses), 1);
    let mut duplicate = identity;
    duplicate[0] = duplicate[1];
    assert_eq!(determinant(duplicate, 8, &inverses), 0);
    let mut swapped = identity;
    swapped.swap(0, 1);
    swapped[1][1] = 0x13;
    swapped[1][0] = 0x53;
    assert_eq!(determinant(swapped, 8, &inverses), 0x53);

    let matrix = matrix();
    let mut counts = [0; 8];
    for row_mask in 1_u8..=255 {
        let size = row_mask.count_ones() as usize;
        for col_mask in (1_u8..=255).filter(|mask| mask.count_ones() as usize == size) {
            let mut minor = [[0; 8]; 8];
            for (row, input) in minor.iter_mut().zip(
                matrix
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| row_mask & (1 << index) != 0)
                    .map(|(_, row)| row),
            ) {
                for (entry, input) in row.iter_mut().zip(
                    input
                        .iter()
                        .enumerate()
                        .filter(|(index, _)| col_mask & (1 << index) != 0)
                        .map(|(_, entry)| entry),
                ) {
                    *entry = *input;
                }
            }
            assert_ne!(
                determinant(minor, size, &inverses),
                0,
                "rows {row_mask:#04x}, columns {col_mask:#04x}"
            );
            counts[size - 1] += 1;
        }
    }
    assert_eq!(counts, [64, 784, 3136, 4900, 3136, 784, 64, 1]);
    assert_eq!(counts.iter().sum::<usize>(), 12_869);
}
