use super::Args;
use crate::engine::layout::{placements, sample_sequential, sample_uniform_from};
use crate::engine::{CELLS, FLEET, SIZE};
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::time::Instant;

pub fn run(mut args: Args) -> Result<(), String> {
    let samples: usize = args.take("samples", 1_000_000)?;
    let seed: u64 = args.take("seed", 1)?;
    let method = args.take_text("method")?.unwrap_or_else(|| "both".to_string());
    args.finish()?;
    if samples == 0 {
        return Err("--samples must be at least 1".to_string());
    }

    let lengths: Vec<usize> = FLEET.iter().map(|k| k.len()).collect();
    let options: Vec<Vec<u128>> = lengths.iter().map(|&l| placements(SIZE, SIZE, l)).collect();
    let uniform = |rng: &mut StdRng| Some(sample_uniform_from(&options, rng));
    let sequential = |rng: &mut StdRng| sample_sequential(SIZE, SIZE, &lengths, rng);

    match method.as_str() {
        "uniform" => {
            print_grid("Every legal layout has the same chance", &measure(samples, seed, uniform));
        }
        "sequential" => {
            print_grid("One ship after another (biased)", &measure(samples, seed, sequential));
        }
        "both" => {
            let u = measure(samples, seed, uniform);
            let s = measure(samples, seed, sequential);
            print_grid("Every legal layout has the same chance", &u);
            print_grid("One ship after another (biased)", &s);
            let diff: Vec<f64> = u.iter().zip(&s).map(|(a, b)| b - a).collect();
            print_grid("Difference (biased minus uniform)", &diff);
            // The four centre cells and the four corners are alike by
            // symmetry, so their averages have little noise.
            let avg = |v: &[f64], cells: [usize; 4]| cells.iter().map(|&i| v[i]).sum::<f64>() / 4.0;
            let (centre, corner) = ([44, 45, 54, 55], [0, 9, 90, 99]);
            println!(
                "Centre cells: uniform {:.4}, biased {:.4}. Corner cells: uniform {:.4}, biased {:.4}.",
                avg(&u, centre), avg(&s, centre), avg(&u, corner), avg(&s, corner)
            );
            // Standard error of the difference of two shares near 0.2.
            let se = (2.0 * 0.2 * 0.8 / samples as f64).sqrt();
            println!("Noise of the difference in one cell: about {se:.4}.");
        }
        other => return Err(format!("--method: unknown method {other:?}")),
    }
    Ok(())
}

/// The share of layouts in which each cell holds a ship.
fn measure(
    samples: usize,
    seed: u64,
    mut draw: impl FnMut(&mut StdRng) -> Option<Vec<u128>>,
) -> Vec<f64> {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut counts = vec![0usize; CELLS];
    let start = Instant::now();
    let mut done = 0;
    while done < samples {
        let Some(masks) = draw(&mut rng) else { continue };
        let occupied = masks.iter().fold(0u128, |a, m| a | m);
        for (cell, count) in counts.iter_mut().enumerate() {
            *count += (occupied >> cell & 1) as usize;
        }
        done += 1;
    }
    eprintln!("{samples} layouts in {:?}", start.elapsed());
    counts.iter().map(|&c| c as f64 / samples as f64).collect()
}

fn print_grid(title: &str, values: &[f64]) {
    println!("{title}");
    print!("  ");
    for col in 0..SIZE {
        print!("  {}     ", (b'A' + col as u8) as char);
    }
    println!();
    for row in 0..SIZE {
        print!("{:>2}", row + 1);
        for col in 0..SIZE {
            print!(" {:>7.4}", values[row * SIZE + col]);
        }
        println!();
    }
    println!();
}
