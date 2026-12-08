//! Latency histogram: records the time of every request with about 3 % precision, in a
//! fixed amount of memory, so percentiles can be reported without storing every sample.

/// Sub-buckets per power of two. 32 gives a relative error of at most 1/32 ≈ 3 %.
const SUB_BITS: u32 = 5;
const SUB: usize = 1 << SUB_BITS;
/// Powers of two covered: up to 2^40 ns ≈ 18 minutes, far more than any request takes.
const GROUPS: usize = 40;

#[derive(Clone)]
pub(crate) struct Histogram {
    counts: Vec<u64>,
    total: u64,
    max_ns: u64,
}

impl Histogram {
    pub(crate) fn new() -> Self {
        Histogram {
            counts: vec![0; GROUPS * SUB],
            total: 0,
            max_ns: 0,
        }
    }

    fn index(ns: u64) -> usize {
        if ns < SUB as u64 {
            return ns as usize;
        }
        let magnitude = 63 - ns.leading_zeros(); // position of the highest bit, >= SUB_BITS
        let group = (magnitude - SUB_BITS + 1) as usize;
        let sub = ((ns >> (magnitude - SUB_BITS)) as usize) & (SUB - 1);
        (group * SUB + sub).min(GROUPS * SUB - 1)
    }

    /// Upper edge of a bucket, in nanoseconds (the value reported for it).
    fn upper(index: usize) -> u64 {
        let group = index / SUB;
        let sub = (index % SUB) as u64;
        if group == 0 {
            return sub;
        }
        let shift = group as u32 - 1;
        ((SUB as u64 + sub + 1) << shift) - 1
    }

    pub(crate) fn record(&mut self, ns: u64) {
        self.counts[Self::index(ns)] += 1;
        self.total += 1;
        self.max_ns = self.max_ns.max(ns);
    }

    pub(crate) fn merge(&mut self, other: &Histogram) {
        for (a, b) in self.counts.iter_mut().zip(&other.counts) {
            *a += b;
        }
        self.total += other.total;
        self.max_ns = self.max_ns.max(other.max_ns);
    }

    /// The latency below which `q` (0–1) of the requests completed, in nanoseconds.
    pub(crate) fn percentile(&self, q: f64) -> u64 {
        if self.total == 0 {
            return 0;
        }
        let rank = ((q * self.total as f64).ceil() as u64).clamp(1, self.total);
        let mut seen = 0;
        for (i, &c) in self.counts.iter().enumerate() {
            seen += c;
            if seen >= rank {
                return Self::upper(i).min(self.max_ns);
            }
        }
        self.max_ns
    }

    pub(crate) fn max_ns(&self) -> u64 {
        self.max_ns
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_are_within_three_percent() {
        let mut h = Histogram::new();
        for us in 1..=10_000u64 {
            h.record(us * 1000);
        }
        for (q, expected) in [
            (0.5, 5_000_000.0),
            (0.99, 9_900_000.0),
            (0.999, 9_990_000.0),
        ] {
            let got = h.percentile(q) as f64;
            assert!(
                (got - expected).abs() / expected < 0.035,
                "q={q}: {got} vs {expected}"
            );
        }
        assert_eq!(h.max_ns(), 10_000_000);
        assert_eq!(h.percentile(1.0), 10_000_000);
    }

    #[test]
    fn small_values_and_merge() {
        let mut a = Histogram::new();
        let mut b = Histogram::new();
        a.record(3);
        b.record(20_000);
        a.merge(&b);
        assert_eq!(a.percentile(0.5), 3);
        assert!(a.percentile(1.0) == 20_000);
        assert_eq!(Histogram::new().percentile(0.5), 0);
    }

    #[test]
    fn buckets_are_monotonic() {
        let mut last = 0;
        for ns in [
            0u64,
            1,
            31,
            32,
            33,
            63,
            64,
            100,
            1000,
            65_535,
            1 << 30,
            u64::MAX >> 30,
        ] {
            let i = Histogram::index(ns);
            assert!(i >= last);
            assert!(Histogram::upper(i) >= ns.min(Histogram::upper(GROUPS * SUB - 1)));
            last = i;
        }
    }
}
