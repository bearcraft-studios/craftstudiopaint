//! Our own sRGB colour profile, worked out from the standard's numbers: an ICC version 2.1
//! monitor profile named "sRGB IEC61966-2.1" (as exports name the profile they embed: measured)
//! with the sRGB primaries taken to the profile's D50 white, the D65 media white and a 1024-step
//! curve of sRGB's transfer function for each channel.

/// The profile's name, as exports show and embed it (measured).
pub const SRGB_NAME: &str = "sRGB IEC61966-2.1";

fn s15(v: f64) -> [u8; 4] {
    ((v * 65536.0).round() as i32).to_be_bytes()
}

fn xyz_tag(x: f64, y: f64, z: f64) -> Vec<u8> {
    let mut t = b"XYZ \0\0\0\0".to_vec();
    for v in [x, y, z] {
        t.extend_from_slice(&s15(v));
    }
    t
}

type V3 = [f64; 3];
type M3 = [V3; 3];

fn mul(m: &M3, v: V3) -> V3 {
    let [a, b, c] = *m;
    let dot = |r: V3| r[0] * v[0] + r[1] * v[1] + r[2] * v[2];
    [dot(a), dot(b), dot(c)]
}

fn det(m: &M3) -> f64 {
    let [[a, b, c], [d, e, f], [g, h, i]] = *m;
    a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
}

fn inverse(m: &M3) -> M3 {
    let [[a, b, c], [d, e, f], [g, h, i]] = *m;
    let k = 1.0 / det(m);
    [
        [(e * i - f * h) * k, (c * h - b * i) * k, (b * f - c * e) * k],
        [(f * g - d * i) * k, (a * i - c * g) * k, (c * d - a * f) * k],
        [(d * h - e * g) * k, (b * g - a * h) * k, (a * e - b * d) * k],
    ]
}

/// sRGB's red, green and blue as XYZ under D50 (the primaries' chromaticities with the D65 white,
/// taken to D50 by the Bradford transform).
pub fn primaries_d50() -> [V3; 3] {
    let xyz = |(x, y): (f64, f64)| [x / y, 1.0, (1.0 - x - y) / y];
    let (r, g, b) = (xyz((0.64, 0.33)), xyz((0.30, 0.60)), xyz((0.15, 0.06)));
    let white = xyz((0.3127, 0.3290));
    // the primaries as columns, each scaled so the three add up to the white
    let cols: M3 = [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]];
    let [sr, sg, sb] = mul(&inverse(&cols), white);
    const BRADFORD: M3 = [[0.8951, 0.2664, -0.1614], [-0.7502, 1.7135, 0.0367], [0.0389, -0.0685, 1.0296]];
    let (src, dst) = (mul(&BRADFORD, white), mul(&BRADFORD, [0.9642, 1.0, 0.8249]));
    let back = inverse(&BRADFORD);
    let adapt = |v: V3| {
        let c = mul(&BRADFORD, v);
        mul(&back, [c[0] * dst[0] / src[0], c[1] * dst[1] / src[1], c[2] * dst[2] / src[2]])
    };
    [adapt(r.map(|v| v * sr)), adapt(g.map(|v| v * sg)), adapt(b.map(|v| v * sb))]
}

/// sRGB's transfer function: a stored value (0..1) to light (0..1).
pub fn srgb_to_linear(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// The profile's bytes.
pub fn srgb_profile() -> Vec<u8> {
    let name = SRGB_NAME.as_bytes();
    let mut desc = b"desc\0\0\0\0".to_vec();
    desc.extend_from_slice(&(name.len() as u32 + 1).to_be_bytes());
    desc.extend_from_slice(name);
    desc.push(0);
    // no Unicode or ScriptCode description
    desc.extend_from_slice(&[0; 8]);
    desc.extend_from_slice(&[0; 3]);
    desc.extend_from_slice(&[0; 67]);
    let mut cprt = b"text\0\0\0\0".to_vec();
    cprt.extend_from_slice(b"No copyright, use freely\0");
    let p = primaries_d50();
    let mut curve = b"curv\0\0\0\0".to_vec();
    curve.extend_from_slice(&1024u32.to_be_bytes());
    for i in 0..1024 {
        let v = (srgb_to_linear(f64::from(i) / 1023.0) * 65535.0).round().clamp(0.0, 65535.0) as u16;
        curve.extend_from_slice(&v.to_be_bytes());
    }
    let tags: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"desc", desc),
        (b"cprt", cprt),
        // the media white as the standard's D65 (as version 2 profiles of sRGB keep it)
        (b"wtpt", xyz_tag(0.95045, 1.0, 1.08905)),
        (b"bkpt", xyz_tag(0.0, 0.0, 0.0)),
        (b"rXYZ", xyz_tag(p[0][0], p[0][1], p[0][2])),
        (b"gXYZ", xyz_tag(p[1][0], p[1][1], p[1][2])),
        (b"bXYZ", xyz_tag(p[2][0], p[2][1], p[2][2])),
        (b"rTRC", curve),
    ];
    // the three curves share one tag's data
    let count = tags.len() as u32 + 2;
    let mut table = Vec::new();
    let mut data = Vec::new();
    let mut offset = 128 + 4 + 12 * count as usize;
    let mut trc = (0u32, 0u32);
    for (sig, body) in &tags {
        while !offset.is_multiple_of(4) {
            data.push(0);
            offset += 1;
        }
        table.extend_from_slice(*sig);
        table.extend_from_slice(&(offset as u32).to_be_bytes());
        table.extend_from_slice(&(body.len() as u32).to_be_bytes());
        if *sig == b"rTRC" {
            trc = (offset as u32, body.len() as u32);
        }
        data.extend_from_slice(body);
        offset += body.len();
    }
    for sig in [b"gTRC", b"bTRC"] {
        table.extend_from_slice(sig);
        table.extend_from_slice(&trc.0.to_be_bytes());
        table.extend_from_slice(&trc.1.to_be_bytes());
    }
    while !data.len().is_multiple_of(4) {
        data.push(0);
    }
    let size = 128 + 4 + table.len() + data.len();
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(&(size as u32).to_be_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&0x0210_0000u32.to_be_bytes());
    out.extend_from_slice(b"mntrRGB XYZ ");
    // made 2026-12-01
    for v in [2026u16, 12, 1, 0, 0, 0] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    out.extend_from_slice(b"acsp");
    out.extend_from_slice(&[0; 4 + 4 + 4 + 4 + 8 + 4]);
    // the profile connection space's illuminant (D50)
    for v in [0.9642, 1.0, 0.8249] {
        out.extend_from_slice(&s15(v));
    }
    out.extend_from_slice(&[0; 4 + 16 + 28]);
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&table);
    out.extend_from_slice(&data);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn be32(b: &[u8], at: usize) -> u32 {
        u32::from_be_bytes(b[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn the_profile_is_a_whole_version_2_monitor_profile_named_as_measured() {
        let p = srgb_profile();
        assert_eq!(be32(&p, 0) as usize, p.len());
        assert_eq!(&p[12..24], b"mntrRGB XYZ ");
        assert_eq!(&p[36..40], b"acsp");
        assert_eq!(be32(&p, 8), 0x0210_0000);
        let n = be32(&p, 128) as usize;
        let tag = |sig: &[u8]| {
            (0..n).find_map(|i| {
                let at = 132 + 12 * i;
                (&p[at..at + 4] == sig).then(|| (be32(&p, at + 4) as usize, be32(&p, at + 8) as usize))
            })
        };
        let (off, _) = tag(b"desc").unwrap();
        let len = be32(&p, off + 8) as usize;
        assert_eq!(&p[off + 12..off + 12 + len - 1], SRGB_NAME.as_bytes());
        // every tag's data inside the profile, 4-byte aligned
        for i in 0..n {
            let at = 132 + 12 * i;
            let (o, l) = (be32(&p, at + 4) as usize, be32(&p, at + 8) as usize);
            assert!(o % 4 == 0 && o + l <= p.len());
        }
        assert_eq!(tag(b"rTRC"), tag(b"bTRC"));
    }

    #[test]
    fn the_primaries_come_out_as_the_standard_profiles_numbers() {
        // measured in the profile exports embed: 0.43607 0.22249 0.01392 / 0.38515 0.71687 0.09708 /
        // 0.14307 0.06061 0.71410
        let p = primaries_d50();
        let want = [[0.43607, 0.22249, 0.01392], [0.38515, 0.71687, 0.09708], [0.14307, 0.06061, 0.71410]];
        for (a, b) in p.iter().zip(want.iter()) {
            for (x, y) in a.iter().zip(b.iter()) {
                assert!((x - y).abs() < 0.0006, "{p:?}");
            }
        }
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-12 && srgb_to_linear(0.0) == 0.0);
    }
}
