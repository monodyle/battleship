use rand::prelude::*;
use rand::rngs::ThreadRng;
use std::time::Instant;

const GRID_SIZE: usize = 10;
const GRID_COLS: &[char] = &['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J'];
const SHIP_SIZES: &[usize] = &[5, 4, 3, 3, 2];
const ITERATIONS: usize = 100_000;

type Grid = [[bool; GRID_SIZE]; GRID_SIZE];

fn main() {
    let mut rng = thread_rng();
    let mut counts = [[0usize; GRID_SIZE]; GRID_SIZE];

    let start_time = Instant::now();

    for _ in 0..ITERATIONS {
        let mut grid: Grid = [[false; GRID_SIZE]; GRID_SIZE];
        if place_ships(&mut grid, &mut rng) {
            for i in 0..GRID_SIZE {
                for j in 0..GRID_SIZE {
                    if grid[i][j] {
                        counts[i][j] += 1;
                    }
                }
            }
        }
    }

    let duration = start_time.elapsed();
    println!("Elapsed: {:?}", duration);
    let header = GRID_COLS
        .iter()
        .map(|c| format!("{c}      "))
        .collect::<String>();
    println!("  {}", header.trim_end());

    for i in 0..GRID_SIZE {
        print!("{} ", i);
        for j in 0..GRID_SIZE {
            let freq = counts[i][j] as f64 / ITERATIONS as f64;
            print!("{:.4} ", freq);
        }
        println!("");
    }
}

fn place_ships(grid: &mut Grid, rng: &mut ThreadRng) -> bool {
    let mut ships_placed = 0;
    let mut sizes = SHIP_SIZES.to_vec();
    sizes.sort();

    for &size in &sizes {
        let mut placed = false;
        for _ in 0..100 {
            let orientation = if rng.gen::<bool>() { 'h' } else { 'v' };
            let (x, y) = (rng.gen_range(0..GRID_SIZE), rng.gen_range(0..GRID_SIZE));
            if can_place_ship(grid, x, y, orientation, size) {
                place_ship(grid, x, y, orientation, size);
                placed = true;
                break;
            }
        }
        if !placed {
            return false;
        }
        ships_placed += 1;
    }
    ships_placed == sizes.len()
}

fn can_place_ship(grid: &Grid, x: usize, y: usize, orientation: char, size: usize) -> bool {
    if orientation == 'h' {
        if y + size > GRID_SIZE {
            return false;
        }
        for i in y..y + size {
            if grid[x][i] {
                return false;
            }
        }
    } else {
        if x + size > GRID_SIZE {
            return false;
        }
        for i in x..x + size {
            if grid[i][y] {
                return false;
            }
        }
    }
    true
}

fn place_ship(grid: &mut Grid, x: usize, y: usize, orientation: char, size: usize) {
    if orientation == 'h' {
        for i in y..y + size {
            grid[x][i] = true;
        }
    } else {
        for i in x..x + size {
            grid[i][y] = true;
        }
    }
}
