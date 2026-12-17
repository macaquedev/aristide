//! Optional offline interpolation probe for tools/ab/lab. Input is a stream
//! of little-endian (source frames, output frames, speed, mono f32 samples).
use aristide_engine::{bank::Sample, resample::SincTables};
use std::io::{self, BufRead, Read, Write};

fn main() -> io::Result<()> {
    let tables = SincTables::new();
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    while !input.fill_buf()?.is_empty() {
        let mut header = [0; 12];
        input.read_exact(&mut header)?;
        let count = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
        let frames = u32::from_le_bytes(header[4..8].try_into().unwrap());
        let speed = f32::from_le_bytes(header[8..].try_into().unwrap()) as f64;
        assert!(count < 10_000_000 && frames < 10_000_000);
        let mut raw = vec![0; count * 4];
        input.read_exact(&mut raw)?;
        let data = raw
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        let sample = Sample::new(data, 1, 48000., None, u64::MAX).unwrap();
        let kernel = tables.select(speed);
        for i in 0..frames {
            let x = tables
                .read(kernel, &sample, 128. + speed * i as f64, None)
                .0;
            output.write_all(&x.to_le_bytes())?;
        }
        output.flush()?;
    }
    Ok(())
}
