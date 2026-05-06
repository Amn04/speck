use criterion::{black_box, criterion_group, criterion_main, Criterion};
use speck_core::DeltaBuilder;

fn bench_small_delta(c: &mut Criterion) {
    let old = include_bytes!("../../tests/data/firmware_v1.bin");
    let new = include_bytes!("../../tests/data/firmware_v2.bin");
    
    c.bench_function("delta_small", |b| {
        b.iter(|| {
            let builder = DeltaBuilder::new();
            let _ = builder.build(black_box(old), black_box(new));
        })
    });
}

fn bench_large_delta(c: &mut Criterion) {
    let old = vec![0u8; 32768];
    let mut new = old.clone();
    // Modify 10% of bytes
    for i in (0..new.len()).step_by(10) {
        new[i] = new[i].wrapping_add(1);
    }
    
    c.bench_function("delta_large_32k", |b| {
        b.iter(|| {
            let builder = DeltaBuilder::new();
            let _ = builder.build(black_box(&old), black_box(&new));
        })
    });
}

criterion_group!(benches, bench_small_delta, bench_large_delta);
criterion_main!(benches);
