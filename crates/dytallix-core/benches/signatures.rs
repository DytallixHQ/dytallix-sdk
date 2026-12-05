use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use dytallix_core::keypair::DytallixKeypair;
use dytallix_core::signature::{batch_verify_mldsa65, verify_mldsa65, verify_slhdsa};
use std::hint::black_box;

fn signature_benchmarks(c: &mut Criterion) {
    let message = [0x42; 32];
    let keypair = DytallixKeypair::generate();
    let mut ml = c.benchmark_group("ml-dsa-65");
    ml.bench_function("keygen", |b| b.iter(DytallixKeypair::generate));
    ml.bench_function("sign", |b| {
        // Deterministic signing repeats the same rejection-sampling path for
        // a fixed key and digest. Cycle through distinct 32-byte messages.
        let mut index = 0u32;
        b.iter(|| {
            let mut digest = message;
            digest[..4].copy_from_slice(&index.to_le_bytes());
            index = index.wrapping_add(1);
            keypair.sign(black_box(&digest)).unwrap()
        })
    });

    // Distinct signed digests stand in for unrelated transactions in a block.
    // Generation, signing and correctness checks are outside the timed loop.
    let inputs: Vec<_> = (0..1024u32)
        .map(|index| {
            let mut digest = message;
            digest[..4].copy_from_slice(&index.to_le_bytes());
            let signer = DytallixKeypair::generate();
            let signature = signer.sign(&digest).unwrap();
            let pk = signer.public_key().to_vec();
            assert!(verify_mldsa65(&pk, &digest, &signature).unwrap());
            (pk, digest.to_vec(), signature)
        })
        .collect();
    let (pk, digest, sig) = &inputs[0];
    ml.throughput(Throughput::Elements(1));
    ml.bench_function("verify", |b| {
        b.iter(|| assert!(verify_mldsa65(pk, black_box(digest), sig).unwrap()))
    });
    for size in [64, 256, 1024] {
        let batch = &inputs[..size];
        assert!(batch_verify_mldsa65(batch).unwrap().iter().all(|v| *v));
        ml.throughput(Throughput::Elements(size as u64));
        ml.bench_with_input(BenchmarkId::new("verify_batch", size), batch, |b, items| {
            b.iter(|| batch_verify_mldsa65(black_box(items)).unwrap())
        });
    }
    ml.finish();

    let signer = DytallixKeypair::generate_slh_dsa();
    let signature = signer.sign(&message).unwrap();
    assert!(verify_slhdsa(signer.public_key(), &message, &signature).unwrap());
    let mut slh = c.benchmark_group("sphincs-shake-192s-simple");
    slh.bench_function("sign", |b| {
        b.iter(|| signer.sign(black_box(&message)).unwrap())
    });
    slh.bench_function("verify", |b| {
        b.iter(|| {
            assert!(verify_slhdsa(signer.public_key(), black_box(&message), &signature).unwrap())
        })
    });
}

criterion_group!(benches, signature_benchmarks);
criterion_main!(benches);
