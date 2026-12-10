//! Doing work on every core: compositing a big canvas in strips, and
//! exporting many frames at once. In the browser (no threads here) it all
//! happens in turn, with the same results.

use crate::document::Rgba;

/// How many threads to use.
pub fn threads() -> usize {
    if cfg!(target_arch = "wasm32") {
        1
    } else {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(16))
    }
}

/// Fill `out` piece by piece on every core: `f` gets each piece and the
/// index of its first pixel. Small images aren't split.
pub fn fill(out: &mut [Rgba], f: impl Fn(usize, &mut [Rgba]) + Sync) {
    const SMALLEST: usize = 64 * 1024;
    let pieces = (out.len() / SMALLEST).clamp(1, threads());
    if pieces == 1 {
        return f(0, out);
    }
    let size = out.len().div_ceil(pieces);
    std::thread::scope(|s| {
        for (k, piece) in out.chunks_mut(size).enumerate() {
            let f = &f;
            s.spawn(move || f(k * size, piece));
        }
    });
}

/// `items.map(f)`, on every core, in order.
pub fn map<T: Send>(items: &[usize], f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let n = threads().min(items.len());
    if n <= 1 {
        return items.iter().map(|&i| f(i)).collect();
    }
    let size = items.len().div_ceil(n);
    std::thread::scope(|s| {
        let running: Vec<_> = items
            .chunks(size)
            .map(|chunk| {
                let f = &f;
                s.spawn(move || chunk.iter().map(|&i| f(i)).collect::<Vec<T>>())
            })
            .collect();
        running
            .into_iter()
            .flat_map(|t| t.join().expect("a worker thread panicked"))
            .collect()
    })
}

/// `f` for each item on every core, a few at a time so memory stays
/// small, handing each result to `then` in order.
pub fn each<T: Send>(
    items: &[usize],
    f: impl Fn(usize) -> T + Sync,
    mut then: impl FnMut(usize, T) -> Result<(), String>,
) -> Result<(), String> {
    for batch in items.chunks(threads() * 2) {
        for (&i, out) in batch.iter().zip(map(batch, &f)) {
            then(i, out)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_is_shared_out_and_kept_in_order() {
        let items: Vec<usize> = (0..100).collect();
        assert_eq!(
            map(&items, |i| i * 2),
            (0..100).map(|i| i * 2).collect::<Vec<_>>()
        );
        let mut seen = Vec::new();
        each(
            &items,
            |i| i + 1,
            |i, v| {
                seen.push((i, v));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(seen, (0..100).map(|i| (i, i + 1)).collect::<Vec<_>>());
        let stopped = each(
            &items,
            |i| i,
            |i, _| if i == 7 { Err("no".into()) } else { Ok(()) },
        );
        assert!(stopped.is_err());

        let mut big = vec![[0u8; 4]; 300_000];
        fill(&mut big, |start, piece| {
            for (k, p) in piece.iter_mut().enumerate() {
                p[0] = ((start + k) % 251) as u8;
            }
        });
        assert!(big.iter().enumerate().all(|(i, p)| p[0] == (i % 251) as u8));
    }
}
