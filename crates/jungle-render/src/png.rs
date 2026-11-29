//! A minimal PNG writer for RGBA8 canvases, used for review sheets and test evidence.
//!
//! Pixel data is stored uncompressed: every viewer reads it, and the code stays small.
use crate::canvas::Canvas;
use std::io;

/// Writes `canvas` as an 8-bit RGBA PNG.
pub fn encode(canvas: &Canvas) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&canvas.width.to_be_bytes());
    header.extend_from_slice(&canvas.height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &zlib_store(&raw_pixels(canvas)));
    chunk(&mut out, b"IEND", &[]);
    out
}
/// Writes the PNG to `path`, creating parent directories.
pub fn write(path: &std::path::Path, canvas: &Canvas) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, encode(canvas))
}

/// Scanlines, each prefixed with filter type 0 (none).
fn raw_pixels(canvas: &Canvas) -> Vec<u8> {
    let stride = canvas.width as usize * 4;
    let mut raw = Vec::with_capacity((canvas.height as usize) * (stride + 1));
    for line in canvas.pixels.chunks_exact(stride) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    raw
}
/// A zlib stream that stores `data` without compressing it.
fn zlib_store(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    const MAX_BLOCK: usize = 65_535;
    // Even empty data needs one final block.
    let blocks: Vec<&[u8]> = if data.is_empty() {
        vec![&data[..0]]
    } else {
        data.chunks(MAX_BLOCK).collect()
    };
    let last = blocks.len() - 1;
    for (index, block) in blocks.iter().enumerate() {
        out.push(u8::from(index == last));
        let length = block.len() as u16;
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&(!length).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut checked = Vec::with_capacity(4 + data.len());
    checked.extend_from_slice(kind);
    checked.extend_from_slice(data);
    out.extend_from_slice(&crc32(&checked).to_be_bytes());
}

/// The Adler-32 checksum.
pub fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    b << 16 | a
}
/// The CRC-32 of the PNG specification (polynomial 0xEDB8_8320).
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let multiple = crc & 1;
            crc >>= 1;
            if multiple != 0 {
                crc ^= 0xEDB8_8320;
            }
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::hex;

    #[test]
    fn checksums_match_their_reference_values() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        assert_eq!(adler32(b""), 1);
    }

    #[test]
    fn a_png_has_the_signature_the_header_and_three_chunks() {
        let canvas = Canvas::filled(3, 2, hex("#ff8000"));
        let png = encode(&canvas);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[16..20], &3u32.to_be_bytes(), "width");
        assert_eq!(&png[20..24], &2u32.to_be_bytes(), "height");
        assert_eq!(&png[24..29], &[8, 6, 0, 0, 0], "RGBA8, no interlace");
        assert!(png.ends_with(b"IEND\xaeB`\x82"));
        // The zlib stream stores two scanlines of 13 bytes (filter byte + four pixels).
        let idat = png
            .windows(4)
            .position(|window| window == b"IDAT")
            .expect("IDAT");
        let zlib = &png[idat + 4..idat + 4 + (2 * 13 + 11)];
        assert_eq!(&zlib[..2], &[0x78, 0x01]);
        assert_eq!(zlib[2], 1, "one final block");
        assert_eq!(&zlib[3..5], &26u16.to_le_bytes());
        assert_eq!(zlib[5], 0xff ^ 26, "the complemented length");
    }

    #[test]
    fn stored_data_round_trips_through_the_zlib_stream() {
        let data: Vec<u8> = (0..200_000u32).map(|value| value as u8).collect();
        let zlib = zlib_store(&data);
        let mut offset = 2;
        let mut restored = Vec::new();
        let mut final_block = false;
        while !final_block {
            final_block = zlib[offset] != 0;
            let length = u16::from_le_bytes([zlib[offset + 1], zlib[offset + 2]]) as usize;
            restored.extend_from_slice(&zlib[offset + 5..offset + 5 + length]);
            offset += 5 + length;
        }
        assert_eq!(restored, data, "more than one 65535-byte block");
        assert_eq!(&zlib[offset..], &adler32(&data).to_be_bytes());
    }

    #[test]
    fn writing_creates_the_file_and_its_directory() {
        let directory =
            std::env::temp_dir().join(format!("jungle-png-test-{}", std::process::id()));
        let path = directory.join("nested").join("sheet.png");
        let canvas = Canvas::filled(2, 2, hex("#102030"));
        write(&path, &canvas).expect("write PNG");
        let bytes = std::fs::read(&path).expect("read PNG back");
        assert_eq!(bytes, encode(&canvas));
        std::fs::remove_dir_all(directory).ok();
    }
}
