use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::mpsc::{self, Sender};

/// Fast local duration probe: parses WAV/FLAC/MP4/OGG/MP3/MKV/WebM headers in-process
/// (~0.05–0.2 ms/file, zero external dependencies) and falls back to `ffprobe` for others.
pub fn probe_duration(path: &str) -> Option<f64> {
    if let Some(secs) = probe_native(path) && secs.is_finite() && secs > 0.0 {
        return Some(secs);
    }
    probe_ffprobe(path)
}

/// Single persistent background worker for playlist duration probing (avoids thread storms).
pub fn spawn_worker<T: Send + 'static>(
    on_result: impl Fn(T, String, f64) + Send + 'static,
) -> Sender<(T, String)> {
    let (tx, rx) = mpsc::channel::<(T, String)>();
    let _ = std::thread::Builder::new()
        .name("soon-player-probe".to_owned())
        .spawn(move || {
            for (tag, path) in rx {
                if let Some(secs) = probe_duration(&path) {
                    on_result(tag, path, secs);
                }
            }
        });
    tx
}

fn probe_ffprobe(path: &str) -> Option<f64> {
    let mut cmd = std::process::Command::new("ffprobe");
    cmd.args(["-v", "error", "-show_entries", "format=duration", "-of", "default=nw=1:nk=1", path]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd.output().ok()?;
    let secs: f64 = out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().parse().ok()).flatten()?;
    (secs.is_finite() && secs > 0.0).then_some(secs)
}

fn probe_native(path: &str) -> Option<f64> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut head = [0u8; 16];
    if f.read(&mut head).ok()? < 12 {
        return None;
    }
    if &head[0..4] == b"RIFF" && &head[8..12] == b"WAVE" { return parse_wav(&mut f); }
    if &head[0..4] == b"fLaC" { return parse_flac(&mut f); }
    if &head[4..8] == b"ftyp" { return parse_mp4(&mut f, len); }
    if &head[0..4] == b"OggS" { return parse_ogg(&mut f, len); }
    if head[0..4] == [0x1A, 0x45, 0xDF, 0xA3] { return parse_mkv(&mut f, len); }
    if &head[0..3] == b"ID3" || (head[0] == 0xFF && (head[1] & 0xE0) == 0xE0) { return parse_mp3(&mut f, len); }
    None
}

fn parse_wav(f: &mut File) -> Option<f64> {
    f.seek(SeekFrom::Start(12)).ok()?;
    let (mut byte_rate, mut data_size) = (0u32, 0u32);
    let mut hdr = [0u8; 8];
    while f.read_exact(&mut hdr).is_ok() {
        let size = u32::from_le_bytes(hdr[4..8].try_into().ok()?);
        if &hdr[0..4] == b"fmt " && size >= 16 {
            let mut buf = [0u8; 16];
            f.read_exact(&mut buf).ok()?;
            byte_rate = u32::from_le_bytes(buf[8..12].try_into().ok()?);
            f.seek(SeekFrom::Current((size as i64 - 16) + (size as i64 & 1))).ok()?;
        } else if &hdr[0..4] == b"data" {
            data_size = size;
            break;
        } else {
            f.seek(SeekFrom::Current(size as i64 + (size as i64 & 1))).ok()?;
        }
    }
    (byte_rate > 0 && data_size > 0).then(|| data_size as f64 / byte_rate as f64)
}

fn parse_flac(f: &mut File) -> Option<f64> {
    f.seek(SeekFrom::Start(4)).ok()?;
    let mut buf = [0u8; 38];
    f.read_exact(&mut buf).ok()?;
    if (buf[0] & 0x7F) != 0 { return None; }
    let b = &buf[4..];
    let rate = ((b[10] as u32) << 12) | ((b[11] as u32) << 4) | ((b[12] as u32) >> 4);
    let samples = (((b[13] & 0x0F) as u64) << 32)
        | ((b[14] as u64) << 24) | ((b[15] as u64) << 16) | ((b[16] as u64) << 8) | (b[17] as u64);
    (rate > 0 && samples > 0).then(|| samples as f64 / rate as f64)
}

fn parse_mp4(f: &mut File, len: u64) -> Option<f64> {
    fn scan(f: &mut File, mut pos: u64, end: u64) -> Option<f64> {
        let mut hdr = [0u8; 8];
        while pos + 8 <= end {
            f.seek(SeekFrom::Start(pos)).ok()?;
            f.read_exact(&mut hdr).ok()?;
            let (mut size, hdr_len) = match u32::from_be_bytes(hdr[0..4].try_into().ok()?) as u64 {
                0 => (end - pos, 8),
                1 => { let mut ext = [0u8; 8]; f.read_exact(&mut ext).ok()?; (u64::from_be_bytes(ext), 16) }
                n => (n, 8),
            };
            if size < hdr_len || pos + size > end { size = end - pos; }
            match &hdr[4..8] {
                b"moov" => return scan(f, pos + hdr_len, pos + size),
                b"mvhd" => {
                    let mut b = [0u8; 32];
                    let n = f.read(&mut b).ok()?;
                    let (ts, dur) = if n >= 20 && b[0] == 0 {
                        (u32::from_be_bytes(b[12..16].try_into().ok()?), u32::from_be_bytes(b[16..20].try_into().ok()?) as u64)
                    } else if n >= 32 && b[0] == 1 {
                        (u32::from_be_bytes(b[20..24].try_into().ok()?), u64::from_be_bytes(b[24..32].try_into().ok()?))
                    } else {
                        return None;
                    };
                    return (ts > 0 && dur > 0).then(|| dur as f64 / ts as f64);
                }
                _ => pos = pos.checked_add(size)?,
            }
        }
        None
    }
    scan(f, 0, len)
}

fn parse_ogg(f: &mut File, len: u64) -> Option<f64> {
    f.seek(SeekFrom::Start(0)).ok()?;
    let mut head = [0u8; 256];
    let n = f.read(&mut head).ok()?;
    let h = &head[..n];
    let rate = if h.windows(8).any(|w| w == b"OpusHead") {
        48_000u32
    } else if let Some(i) = h.windows(7).position(|w| w == b"\x01vorbis") {
        u32::from_le_bytes(h.get(i + 12..i + 16)?.try_into().ok()?)
    } else {
        return None;
    };
    f.seek(SeekFrom::Start(len.saturating_sub(65_536))).ok()?;
    let mut tail = Vec::new();
    f.read_to_end(&mut tail).ok()?;
    let pos = tail.windows(4).rposition(|w| w == b"OggS")?;
    let gran = u64::from_le_bytes(tail.get(pos + 6..pos + 14)?.try_into().ok()?);
    (rate > 0 && gran > 0 && gran != u64::MAX).then(|| gran as f64 / rate as f64)
}

fn read_ebml_vint(f: &mut File, mask_marker: bool) -> Option<(u64, u64)> {
    let mut b = [0u8; 1];
    f.read_exact(&mut b).ok()?;
    if b[0] == 0 { return None; }
    let len = (b[0].leading_zeros() as usize) + 1;
    if len > 8 { return None; }
    let mut val = if mask_marker { (b[0] & (0xFFu8 >> len)) as u64 } else { b[0] as u64 };
    for _ in 1..len {
        f.read_exact(&mut b).ok()?;
        val = (val << 8) | b[0] as u64;
    }
    let unknown = mask_marker && val == (1u64 << (7 * len)) - 1;
    Some((if unknown { u64::MAX } else { val }, len as u64))
}

fn parse_mkv(f: &mut File, len: u64) -> Option<f64> {
    f.seek(SeekFrom::Start(0)).ok()?;
    let (mut pos, mut seg_end, mut in_segment) = (0u64, len, false);
    let mut steps = 0usize;
    while pos < seg_end && steps < 128 {
        steps += 1;
        f.seek(SeekFrom::Start(pos)).ok()?;
        let (id, id_len) = read_ebml_vint(f, false)?;
        let (sz, sz_len) = read_ebml_vint(f, true)?;
        let data_pos = pos.checked_add(id_len + sz_len)?;
        let elem_end = if sz == u64::MAX { seg_end } else { data_pos.saturating_add(sz).min(seg_end) };
        match id {
            0x1853_8067 if !in_segment => { in_segment = true; seg_end = elem_end; pos = data_pos; }
            0x1549_A966 if in_segment => {
                // Segment -> Info: read TimestampScale (default 1_000_000 ns) & Duration (f32/f64).
                let (mut scale_ns, mut dur_ticks) = (1_000_000u64, None);
                let mut p = data_pos;
                while p < elem_end {
                    f.seek(SeekFrom::Start(p)).ok()?;
                    let (cid, cl) = read_ebml_vint(f, false)?;
                    let (csz, csl) = read_ebml_vint(f, true)?;
                    let cdata = p.checked_add(cl + csl)?;
                    if csz == u64::MAX || cdata + csz > elem_end { break; }
                    if cid == 0x2AD7B1 && (1..=8).contains(&csz) {
                        let mut buf = [0u8; 8];
                        f.read_exact(&mut buf[8 - csz as usize..]).ok()?;
                        scale_ns = u64::from_be_bytes(buf);
                    } else if cid == 0x4489 && csz == 4 {
                        let mut buf = [0u8; 4];
                        f.read_exact(&mut buf).ok()?;
                        dur_ticks = Some(f32::from_be_bytes(buf) as f64);
                    } else if cid == 0x4489 && csz == 8 {
                        let mut buf = [0u8; 8];
                        f.read_exact(&mut buf).ok()?;
                        dur_ticks = Some(f64::from_be_bytes(buf));
                    }
                    p = cdata + csz;
                }
                return dur_ticks.filter(|&d| d > 0.0 && scale_ns > 0).map(|d| d * scale_ns as f64 / 1e9);
            }
            0x1F43_B675 if in_segment => break, // Reached media Cluster without Info.
            _ => pos = elem_end.max(data_pos),
        }
    }
    None
}

fn parse_mp3(f: &mut File, len: u64) -> Option<f64> {
    f.seek(SeekFrom::Start(0)).ok()?;
    let mut id3 = [0u8; 10];
    f.read_exact(&mut id3).ok()?;
    let audio_start = if &id3[0..3] == b"ID3" {
        let tag_sz = (((id3[6] & 0x7F) as u64) << 21) | (((id3[7] & 0x7F) as u64) << 14)
            | (((id3[8] & 0x7F) as u64) << 7) | ((id3[9] & 0x7F) as u64);
        10 + tag_sz + if (id3[5] & 0x10) != 0 { 10 } else { 0 }
    } else {
        0
    };
    if audio_start + 4 >= len { return None; }
    f.seek(SeekFrom::Start(audio_start)).ok()?;
    let mut buf = [0u8; 4096];
    let n = f.read(&mut buf).ok()?;
    const RATES_V1: [u32; 3] = [44_100, 48_000, 32_000];
    const BR_V1_L3: [u32; 16] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0];
    const BR_V2_L3: [u32; 16] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0];
    for i in 0..n.saturating_sub(4) {
        if buf[i] != 0xFF || (buf[i + 1] & 0xE0) != 0xE0 { continue; }
        let (ver, layer, br_i, sr_i) = ((buf[i + 1] >> 3) & 3, (buf[i + 1] >> 1) & 3, (buf[i + 2] >> 4) as usize, ((buf[i + 2] >> 2) & 3) as usize);
        if ver == 1 || layer != 1 || br_i == 0 || br_i == 15 || sr_i == 3 { continue; }
        let mpeg1 = ver == 3;
        let sample_rate = RATES_V1[sr_i] >> if mpeg1 { 0 } else if ver == 2 { 1 } else { 2 };
        let bitrate = if mpeg1 { BR_V1_L3[br_i] } else { BR_V2_L3[br_i] };
        let spf = if mpeg1 { 1152.0 } else { 576.0 };
        let xing_off = i + 4 + match (mpeg1, ((buf[i + 3] >> 6) & 3) == 3) {
            (true, false) => 32, (true, true) | (false, false) => 17, (false, true) => 9,
        };
        if let Some(tag) = buf.get(xing_off..xing_off + 12)
            && (&tag[0..4] == b"Xing" || &tag[0..4] == b"Info")
            && (u32::from_be_bytes(tag[4..8].try_into().ok()?) & 1) != 0
        {
            let frames = u32::from_be_bytes(tag[8..12].try_into().ok()?);
            if frames > 0 { return Some(frames as f64 * spf / sample_rate as f64); }
        }
        if let Some(vbri) = buf.get(i + 36..i + 54) && &vbri[0..4] == b"VBRI" {
            let frames = u32::from_be_bytes(vbri[14..18].try_into().ok()?);
            if frames > 0 { return Some(frames as f64 * spf / sample_rate as f64); }
        }
        let audio_bytes = len.saturating_sub(audio_start + i as u64);
        return (bitrate > 0 && audio_bytes > 0).then(|| (audio_bytes as f64 * 8.0) / (bitrate as f64 * 1000.0));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::probe_native;
    use std::fs;

    fn check(name: &str, bytes: &[u8], expected: f64) {
        let p = std::env::temp_dir().join(format!("soon-probe-{}-{name}", std::process::id()));
        fs::write(&p, bytes).unwrap();
        let got = probe_native(p.to_str().unwrap()).unwrap();
        let _ = fs::remove_file(&p);
        assert!((got - expected).abs() < 0.01, "{name}: got {got}, expected {expected}");
    }

    #[test]
    fn parses_native_wav_flac_mp4_ogg_mp3_mkv_headers() {
        let mut wav = b"RIFF\x00\x00\x00\x00WAVEfmt ".to_vec();
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&[1, 0, 2, 0]);
        wav.extend_from_slice(&44100u32.to_le_bytes());
        wav.extend_from_slice(&176400u32.to_le_bytes());
        wav.extend_from_slice(&[4, 0, 16, 0]);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&352800u32.to_le_bytes());
        check("a.wav", &wav, 2.0);

        let mut flac = vec![0u8; 42];
        flac[0..4].copy_from_slice(b"fLaC");
        let rate: u32 = 44100;
        (flac[18], flac[19], flac[20]) = ((rate >> 12) as u8, (rate >> 4) as u8, ((rate & 0xF) << 4) as u8);
        flac[21..26].copy_from_slice(&(132300u64).to_be_bytes()[3..8]);
        check("a.flac", &flac, 3.0);

        let mut mvhd = vec![0u8; 28];
        mvhd[0..4].copy_from_slice(&28u32.to_be_bytes());
        mvhd[4..8].copy_from_slice(b"mvhd");
        mvhd[20..24].copy_from_slice(&1000u32.to_be_bytes());
        mvhd[24..28].copy_from_slice(&12500u32.to_be_bytes());
        let mut mp4 = 16u32.to_be_bytes().to_vec();
        mp4.extend_from_slice(b"ftypisom\0\0\0\0");
        mp4.extend_from_slice(&((8 + mvhd.len()) as u32).to_be_bytes());
        mp4.extend_from_slice(b"moov");
        mp4.extend_from_slice(&mvhd);
        check("a.mp4", &mp4, 12.5);

        let mut ogg = vec![0u8; 64];
        ogg[0..4].copy_from_slice(b"OggS");
        ogg[28..36].copy_from_slice(b"OpusHead");
        ogg[40..44].copy_from_slice(b"OggS");
        ogg[46..54].copy_from_slice(&240000u64.to_le_bytes());
        check("a.opus", &ogg, 5.0);

        let mut mp3 = vec![0u8; 64];
        mp3[0..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
        mp3[36..40].copy_from_slice(b"Xing");
        mp3[40..44].copy_from_slice(&1u32.to_be_bytes());
        mp3[44..48].copy_from_slice(&1000u32.to_be_bytes());
        check("a.mp3", &mp3, 1000.0 * 1152.0 / 44100.0);

        // MKV/WebM: EBML header (empty) + Segment (unknown size 0xFF) -> Info -> TimestampScale (1_000_000 ns) + Duration (90_500.0 ms = 90.5 s)
        let mut info = Vec::new();
        info.extend_from_slice(&[0x2A, 0xD7, 0xB1, 0x83, 0x0F, 0x42, 0x40]); // TimestampScale = 1_000_000 (3 bytes)
        info.extend_from_slice(&[0x44, 0x89, 0x88]); // Duration (f64, 8 bytes)
        info.extend_from_slice(&90_500.0_f64.to_be_bytes());
        let mut mkv = vec![0x1A, 0x45, 0xDF, 0xA3, 0x80]; // EBML size=0
        mkv.extend_from_slice(&[0x18, 0x53, 0x80, 0x67, 0xFF]); // Segment size=unknown
        mkv.extend_from_slice(&[0x15, 0x49, 0xA9, 0x66, 0x80 | (info.len() as u8)]);
        mkv.extend_from_slice(&info);
        check("a.mkv", &mkv, 90.5);
    }
}
