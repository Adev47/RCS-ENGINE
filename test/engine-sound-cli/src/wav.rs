//! 16-bit stereo WAV files.

use engine_sound::OUTPUT_RATE;

/// A whole file from interleaved stereo samples.
pub fn encode(stereo: &[f32]) -> Vec<u8> {
    let bytes = (stereo.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + bytes as usize);
    b.extend(b"RIFF");
    b.extend((36 + bytes).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16_u32.to_le_bytes());
    b.extend(1_u16.to_le_bytes()); // PCM
    b.extend(2_u16.to_le_bytes());
    b.extend(OUTPUT_RATE.to_le_bytes());
    b.extend((OUTPUT_RATE * 4).to_le_bytes());
    b.extend(4_u16.to_le_bytes());
    b.extend(16_u16.to_le_bytes());
    b.extend(b"data");
    b.extend(bytes.to_le_bytes());
    for x in stereo {
        b.extend(((f64::from(*x).clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    b
}

#[cfg(test)]
mod tests {
    #[test]
    fn header_and_samples() {
        let b = super::encode(&[0.0, 1.0, -1.0, 0.5]);
        assert_eq!(b.len(), 52);
        assert_eq!(&b[..4], b"RIFF");
        assert_eq!(b[4..8], 44_u32.to_le_bytes());
        assert_eq!(b[40..44], 8_u32.to_le_bytes());
        assert_eq!(b[46..48], 32767_i16.to_le_bytes());
        assert_eq!(b[48..50], (-32767_i16).to_le_bytes());
    }
}
