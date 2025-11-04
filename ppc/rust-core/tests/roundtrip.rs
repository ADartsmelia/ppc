use ppc_core::{compress_stream, decompress_stream, CodecOptions};

#[test]
fn roundtrip_small() {
    let inputs = vec![
        ("hello world", b"hello world".to_vec()),
        ("zeros", vec![0u8; 1024]),
        ("0..255", (0..255u8).collect::<Vec<u8>>())
    ];
    for (name, data) in inputs {
        let mut enc = Vec::new();
        let mut rd: &[u8] = &data;
        compress_stream(&mut rd, &mut enc, &CodecOptions::default()).unwrap();

        let mut dec = Vec::new();
        let mut er: &[u8] = &enc;
        decompress_stream(&mut er, &mut dec, &CodecOptions::default()).unwrap();
        if data != dec {
            println!("Test '{}' failed: original len={}, decoded len={}", name, data.len(), dec.len());
            for i in 0..data.len().min(dec.len()).min(10) {
                if data[i] != dec[i] {
                    println!("  First diff at {}: orig={}, dec={}", i, data[i], dec[i]);
                    break;
                }
            }
        }
        assert_eq!(data, dec, "Test '{}' failed", name);
    }
}
