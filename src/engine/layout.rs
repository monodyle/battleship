//! Ship layouts on a board of any small size, as bit masks.
//!
//! A cell `(row, col)` of a `width` x `height` board is bit `row * width + col`.
//! The board must have at most 128 cells.

use rand::Rng;

/// Every way to put a ship of `len` cells on the board, as masks.
pub fn placements(width: usize, height: usize, len: usize) -> Vec<u128> {
    assert!(width * height <= 128, "the board must fit in a u128");
    let mut out = Vec::new();
    if len == 0 {
        return out;
    }
    for row in 0..height {
        for col in 0..width {
            if col + len <= width {
                out.push((0..len).fold(0u128, |m, i| m | 1 << (row * width + col + i)));
            }
            // A ship of one cell has one direction only.
            if len > 1 && row + len <= height {
                out.push((0..len).fold(0u128, |m, i| m | 1 << ((row + i) * width + col)));
            }
        }
    }
    out
}

/// A random layout of ships with these lengths, one mask per ship.
/// Every legal layout has the same chance.
///
/// It draws each ship on its own and throws the whole layout away when two
/// ships overlap. Keeping the ships that fit and redrawing only the last one
/// would favor some layouts (see [`sample_sequential`]).
///
/// Panics if a ship does not fit on the empty board. If the ships fit one by
/// one but not together, the call does not return.
pub fn sample_uniform<R: Rng + ?Sized>(
    width: usize,
    height: usize,
    lengths: &[usize],
    rng: &mut R,
) -> Vec<u128> {
    let options: Vec<Vec<u128>> = lengths.iter().map(|&l| placements(width, height, l)).collect();
    assert!(options.iter().all(|o| !o.is_empty()), "a ship does not fit on the board");
    sample_uniform_from(&options, rng)
}

/// Like [`sample_uniform`], with the placements of each ship given.
pub fn sample_uniform_from<R: Rng + ?Sized>(options: &[Vec<u128>], rng: &mut R) -> Vec<u128> {
    let mut masks = vec![0u128; options.len()];
    'layout: loop {
        let mut used = 0u128;
        for (slot, opts) in masks.iter_mut().zip(options) {
            let mask = opts[rng.gen_range(0..opts.len())];
            if used & mask != 0 {
                continue 'layout;
            }
            used |= mask;
            *slot = mask;
        }
        return masks;
    }
}

/// The method of the first version of this project: place the ships one after
/// another, shortest first, and redraw a ship until it fits.
///
/// This does NOT give every legal layout the same chance. A layout whose early
/// ships leave little room for the later ones is drawn too often. It is kept
/// to measure that bias. Returns one mask per ship in the order of `lengths`,
/// or `None` if a ship found no room in 100 tries.
pub fn sample_sequential<R: Rng + ?Sized>(
    width: usize,
    height: usize,
    lengths: &[usize],
    rng: &mut R,
) -> Option<Vec<u128>> {
    let mut order: Vec<usize> = (0..lengths.len()).collect();
    order.sort_by_key(|&i| lengths[i]);
    let mut masks = vec![0u128; lengths.len()];
    let mut used = 0u128;
    for i in order {
        let len = lengths[i];
        let mut placed = false;
        for _ in 0..100 {
            let horizontal = rng.gen::<bool>();
            let (row, col) = (rng.gen_range(0..height), rng.gen_range(0..width));
            let fits = if horizontal { col + len <= width } else { row + len <= height };
            if !fits {
                continue;
            }
            let mask = (0..len).fold(0u128, |m, k| {
                let (r, c) = if horizontal { (row, col + k) } else { (row + k, col) };
                m | 1 << (r * width + c)
            });
            if used & mask == 0 {
                used |= mask;
                masks[i] = mask;
                placed = true;
                break;
            }
        }
        if !placed {
            return None;
        }
    }
    Some(masks)
}

/// Every legal layout, by brute force. For small boards and tests.
pub fn enumerate(width: usize, height: usize, lengths: &[usize]) -> Vec<Vec<u128>> {
    let options: Vec<Vec<u128>> = lengths.iter().map(|&l| placements(width, height, l)).collect();
    let mut out = Vec::new();
    let mut current = Vec::new();
    fn go(options: &[Vec<u128>], used: u128, current: &mut Vec<u128>, out: &mut Vec<Vec<u128>>) {
        if current.len() == options.len() {
            out.push(current.clone());
            return;
        }
        for &mask in &options[current.len()] {
            if used & mask == 0 {
                current.push(mask);
                go(options, used | mask, current, out);
                current.pop();
            }
        }
    }
    go(&options, 0, &mut current, &mut out);
    out
}
