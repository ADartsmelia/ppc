use ppc_core::{compress_stream, decompress_stream, CodecOptions};
use std::io::Cursor;

#[test]
fn test_integration_large_file() {
    // Test with larger file (multiple chunks)
    let data: Vec<u8> = (0..1024 * 1024).map(|i| ((i * 17) % 256) as u8).collect();
    
    let mut encoded = Vec::new();
    let mut reader = Cursor::new(&data);
    compress_stream(&mut reader, &mut encoded, &CodecOptions::default()).unwrap();
    
    let mut decoded = Vec::new();
    let mut reader = Cursor::new(&encoded);
    decompress_stream(&mut reader, &mut decoded, &CodecOptions::default()).unwrap();
    
    assert_eq!(data, decoded);
}

#[test]
fn test_integration_edge_cases() {
    let test_cases = vec![
        vec![],
        vec![0],
        vec![255],
        (0u8..=255u8).collect(),
        vec![0u8; 10000],
        vec![255u8; 10000],
    ];
    
    for data in test_cases {
        let mut encoded = Vec::new();
        let mut reader = Cursor::new(&data);
        compress_stream(&mut reader, &mut encoded, &CodecOptions::default()).unwrap();
        
        let mut decoded = Vec::new();
        let mut reader = Cursor::new(&encoded);
        decompress_stream(&mut reader, &mut decoded, &CodecOptions::default()).unwrap();
        
        assert_eq!(data, decoded, "Failed for data of length {}", data.len());
    }
}

#[test]
fn test_integration_chunk_sizes() {
    let data: Vec<u8> = (0..500000).map(|i| (i % 256) as u8).collect();
    
    for chunk_size in &[64 * 1024, 128 * 1024, 256 * 1024, 512 * 1024] {
        let options = CodecOptions {
            chunk_size_target: *chunk_size,
        };
        
        let mut encoded = Vec::new();
        let mut reader = Cursor::new(&data);
        compress_stream(&mut reader, &mut encoded, &options).unwrap();
        
        let mut decoded = Vec::new();
        let mut reader = Cursor::new(&encoded);
        decompress_stream(&mut reader, &mut decoded, &options).unwrap();
        
        assert_eq!(data, decoded, "Failed with chunk size {}", chunk_size);
    }
}

#[test]
fn test_integration_version_header() {
    // Test that new files include version header
    let data = b"test data for version header";
    let mut encoded = Vec::new();
    let mut reader = Cursor::new(data);
    compress_stream(&mut reader, &mut encoded, &CodecOptions::default()).unwrap();
    
    // Check magic
    assert_eq!(&encoded[0..4], b"PPC\x01");
    
    // Check version (should be present)
    // Version is at offset 4, 2 bytes
    let version = u16::from_le_bytes([encoded[4], encoded[5]]);
    assert_eq!(version, 1, "Format version should be 1");
    
    // Should decompress correctly
    let mut decoded = Vec::new();
    let mut reader = Cursor::new(&encoded);
    decompress_stream(&mut reader, &mut decoded, &CodecOptions::default()).unwrap();
    assert_eq!(data, decoded.as_slice());
}

