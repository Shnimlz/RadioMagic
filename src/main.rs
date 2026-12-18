#![warn(clippy::all, clippy::pedantic)]
include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
use dsp::{DspChain, DspParams, FilterType, StereoBiquad, apply_preset_to_params};
use std::io::{self, Read, Write};

const RATE: f32 = 48000.0;

fn encode(frame: &mut [u8; 8], l: f32, r: f32, side: f32, drive: f32) {
    let mid = f32::midpoint(l, r);
    let width = (l - r) * 0.5 * side;
    for (dst, x) in frame
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip([mid + width, mid - width])
    {
        dst.copy_from_slice(&((x * drive).tanh() * 0.85).to_le_bytes());
    }
}

// Stereo f32le via FFmpeg. Render near layer to stdout and optional shared Far layer to file.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = std::env::args().nth(1).ok_or("missing preset")?;
    let (preset, lo, hi, drive, side) = match mode.as_str() {
        "Radio" => ("radio", 250., 4100., 1.55, 0.),
        "Tape" => ("music", 50., 11000., 1.25, 0.8),
        "Stereo" => ("music", 38., 16000., 1.05, 1.),
        "Bass" => ("bass-boost-3d", 28., 17500., 1.08, 1.15),
        _ => return Err("unknown preset".into()),
    };
    let mut distant = std::env::args()
        .nth(2)
        .map(|path| -> io::Result<_> { Ok(io::BufWriter::new(std::fs::File::create(path)?)) })
        .transpose()?;
    let mut air = StereoBiquad::new(FilterType::LowPass, 1450., 0., RATE);
    let mut params = DspParams::default();
    apply_preset_to_params(preset, &mut params)?;
    let mut chain = DspChain::new(RATE);
    chain.rebuild(&params, RATE);
    let mut hp = StereoBiquad::new(FilterType::HighPass, lo, 0., RATE);
    let mut lp = StereoBiquad::new(FilterType::LowPass, hi, 0., RATE);
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut bytes = [0u8; 7680];
    let mut left = [0f32; 960];
    let mut right = left;
    loop {
        let mut n = 0;
        while n < bytes.len() {
            let k = input.read(&mut bytes[n..])?;
            if k == 0 {
                break;
            }
            n += k;
        }
        if n == 0 {
            break;
        }
        if n % 8 != 0 {
            return Err("partial PCM frame".into());
        }
        for (i, b) in bytes[..n].as_chunks::<8>().0.iter().enumerate() {
            left[i] = f32::from_le_bytes(b[..4].try_into()?);
            right[i] = f32::from_le_bytes(b[4..].try_into()?);
        }
        chain.process_planar(&mut left[..n / 8], &mut right[..n / 8]);
        for (i, b) in bytes[..n].as_chunks_mut::<8>().0.iter_mut().enumerate() {
            let (l, r) = hp.process_pair(left[i], right[i]);
            let (l, r) = lp.process_pair(l, r);
            encode(b, l, r, side, drive);
        }
        output.write_all(&bytes[..n])?;
        if let Some(far_out) = distant.as_mut() {
            for frame in bytes[..n].as_chunks_mut::<8>().0.iter_mut() {
                let l = f32::from_le_bytes(frame[..4].try_into()?);
                let r = f32::from_le_bytes(frame[4..].try_into()?);
                let mono = f32::midpoint(l, r);
                let (low, _) = air.process_pair(mono, mono);
                let far = 0.85 * low + 0.15 * mono;
                frame[..4].copy_from_slice(&far.to_le_bytes());
                frame[4..].copy_from_slice(&far.to_le_bytes());
            }
            far_out.write_all(&bytes[..n])?;
        }
    }
    if let Some(far_out) = distant.as_mut() {
        far_out.flush()?;
    }
    output.flush()?;
    Ok(())
}
