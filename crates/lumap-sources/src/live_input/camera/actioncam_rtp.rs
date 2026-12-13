//! RFC 2435 RTP/JPEG reassembly and packetization for Generalplus/Sightline streams.

use crate::Frame;

// Standard RFC 2435 Appendix A / ITU-T.81 luminance & chrominance quant tables (Q = 50 baseline).
const STD_LUMA_QUANT: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

const STD_CHROMA_QUANT: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

// ITU-T.81 Annex K standard Huffman tables (table class + id byte + 16 bit counts + symbols).
const DHT_LUMA_DC: &[u8] = &[
    0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b,
];
const DHT_CHROMA_DC: &[u8] = &[
    0x01, 0x00, 0x03, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b,
];
const DHT_LUMA_AC: &[u8] = &[
    0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05, 0x04, 0x04, 0x00, 0x00, 0x01,
    0x7d, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61,
    0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1,
    0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27,
    0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68,
    0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88,
    0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6,
    0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4,
    0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1,
    0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7,
    0xf8, 0xf9, 0xfa,
];
const DHT_CHROMA_AC: &[u8] = &[
    0x11, 0x00, 0x02, 0x01, 0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02,
    0x77, 0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61,
    0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52,
    0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a,
    0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47,
    0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67,
    0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86,
    0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4,
    0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2,
    0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9,
    0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7,
    0xf8, 0xf9, 0xfa,
];

fn scale_quant_table(base: &[u8; 64], q: u8) -> [u8; 64] {
    let q = u32::from(q.clamp(1, 99));
    let factor = if q < 50 { 5000 / q } else { 200 - 2 * q };
    let mut out = [1u8; 64];
    for (dst, &src) in out.iter_mut().zip(base.iter()) {
        let scaled = ((u32::from(src) * factor + 50) / 100).clamp(1, 255);
        *dst = scaled as u8;
    }
    out
}

fn write_dht(out: &mut Vec<u8>, body: &[u8]) {
    out.extend_from_slice(&[0xFF, 0xC4]);
    let len = (body.len() + 2) as u16;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(body);
}

fn write_dqt(out: &mut Vec<u8>, precision: u8, table_id: u8, data: &[u8]) {
    out.extend_from_slice(&[0xFF, 0xDB]);
    let len = (data.len() + 3) as u16;
    out.extend_from_slice(&len.to_be_bytes());
    out.push(((precision & 0x0F) << 4) | (table_id & 0x0F));
    out.extend_from_slice(data);
}

#[allow(clippy::too_many_arguments)]
fn synthesize_jpeg_header(
    type_byte: u8,
    q: u8,
    width: u16,
    height: u16,
    restart_interval: Option<u16>,
    quant_tables: &[(u8, Vec<u8>)],
) -> Vec<u8> {
    let mut hdr = Vec::with_capacity(640);
    // SOI
    hdr.extend_from_slice(&[0xFF, 0xD8]);

    // DQT
    if quant_tables.is_empty() {
        let q_clamped = q.min(99);
        write_dqt(
            &mut hdr,
            0,
            0,
            &scale_quant_table(&STD_LUMA_QUANT, q_clamped),
        );
        write_dqt(
            &mut hdr,
            0,
            1,
            &scale_quant_table(&STD_CHROMA_QUANT, q_clamped),
        );
    } else {
        for (idx, (prec, table)) in quant_tables.iter().enumerate() {
            write_dqt(&mut hdr, *prec, idx as u8, table);
        }
    }

    // Optional DRI
    if let Some(ri) = restart_interval.filter(|&r| r > 0) {
        hdr.extend_from_slice(&[0xFF, 0xDD, 0x00, 0x04]);
        hdr.extend_from_slice(&ri.to_be_bytes());
    }

    // SOF0 (Baseline DCT)
    let subsampling_v = if (type_byte & 0x3F) == 1 { 0x22 } else { 0x21 };
    hdr.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
    hdr.extend_from_slice(&height.to_be_bytes());
    hdr.extend_from_slice(&width.to_be_bytes());
    hdr.extend_from_slice(&[
        0x03, // 3 components Y, Cb, Cr
        0x01,
        subsampling_v,
        0x00,
        0x02,
        0x11,
        0x01,
        0x03,
        0x11,
        0x01,
    ]);

    // Standard Huffman tables
    write_dht(&mut hdr, DHT_LUMA_DC);
    write_dht(&mut hdr, DHT_CHROMA_DC);
    write_dht(&mut hdr, DHT_LUMA_AC);
    write_dht(&mut hdr, DHT_CHROMA_AC);

    // SOS
    hdr.extend_from_slice(&[
        0xFF, 0xDA, 0x00, 0x0C, 0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00,
    ]);
    hdr
}

/// Reassembles RFC 2435 RTP/JPEG UDP packets into decoded RGBA [`Frame`]s.
#[derive(Debug, Default)]
pub struct RtpJpegReassembler {
    active_timestamp: Option<u32>,
    expected_offset: usize,
    jpeg_buf: Vec<u8>,
}

impl RtpJpegReassembler {
    /// Creates an empty reassembler ready for the next RTP/JPEG frame.
    pub fn new() -> Self {
        Self::default()
    }

    /// Consumes one raw UDP RTP/JPEG packet. Returns `Ok(Some(Frame))` when the packet marks the
    /// end of a complete frame and decodes cleanly.
    #[allow(clippy::too_many_lines)]
    pub fn push_packet(&mut self, packet: &[u8]) -> Result<Option<Frame>, String> {
        if packet.len() < 12 + 8 {
            return Err("RTP/JPEG packet shorter than minimum 20-byte header".into());
        }
        let cc = (packet[0] & 0x0F) as usize;
        let has_ext = (packet[0] & 0x10) != 0;
        let marker = (packet[1] & 0x80) != 0;
        let payload_type = packet[1] & 0x7F;
        if payload_type != 26 && payload_type != 96 {
            return Err(format!("unexpected RTP payload type {payload_type}"));
        }
        let timestamp = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);

        let mut pos = 12 + cc * 4;
        if has_ext {
            if packet.len() < pos + 4 {
                return Err("truncated RTP extension header".into());
            }
            let ext_words = u16::from_be_bytes([packet[pos + 2], packet[pos + 3]]) as usize;
            pos += 4 + ext_words * 4;
        }
        if packet.len() < pos + 8 {
            return Err("truncated RFC 2435 main JPEG header".into());
        }

        // RFC 2435 8-byte JPEG main header.
        let frag_offset = ((u32::from(packet[pos + 1]) << 16)
            | (u32::from(packet[pos + 2]) << 8)
            | u32::from(packet[pos + 3])) as usize;
        let jpeg_type = packet[pos + 4];
        let q = packet[pos + 5];
        let width = u16::from(packet[pos + 6]) * 8;
        let height = u16::from(packet[pos + 7]) * 8;
        pos += 8;

        let mut restart_interval = None;
        if (jpeg_type & 0x40) != 0 {
            if packet.len() < pos + 4 {
                return Err("truncated RFC 2435 restart marker header".into());
            }
            restart_interval = Some(u16::from_be_bytes([packet[pos], packet[pos + 1]]));
            pos += 4;
        }

        let mut quant_tables = Vec::new();
        if q >= 128 && frag_offset == 0 {
            if packet.len() < pos + 4 {
                return Err("truncated RFC 2435 quantization table header".into());
            }
            let precision_flags = packet[pos + 1];
            let qlen = u16::from_be_bytes([packet[pos + 2], packet[pos + 3]]) as usize;
            pos += 4;
            if packet.len() < pos + qlen {
                return Err("truncated RFC 2435 quantization table bytes".into());
            }
            let mut qpos = pos;
            let qend = pos + qlen;
            let mut idx = 0usize;
            while qpos < qend {
                let is_16 = (precision_flags & (1 << idx)) != 0;
                let tlen = if is_16 { 128 } else { 64 };
                if qpos + tlen > qend {
                    return Err("incomplete quantization table entry".into());
                }
                quant_tables.push((u8::from(is_16), packet[qpos..qpos + tlen].to_vec()));
                qpos += tlen;
                idx += 1;
            }
            pos += qlen;
        }

        let scan_chunk = &packet[pos..];

        if frag_offset == 0 || self.active_timestamp != Some(timestamp) {
            if frag_offset != 0 {
                // Missed packet 0 for this frame; drop until next frame start.
                self.active_timestamp = None;
                self.expected_offset = 0;
                self.jpeg_buf.clear();
                return Ok(None);
            }
            self.active_timestamp = Some(timestamp);
            self.expected_offset = 0;
            self.jpeg_buf.clear();
            let header = synthesize_jpeg_header(
                jpeg_type,
                q,
                width,
                height,
                restart_interval,
                &quant_tables,
            );
            self.jpeg_buf.extend_from_slice(&header);
        } else if frag_offset != self.expected_offset {
            self.active_timestamp = None;
            self.expected_offset = 0;
            self.jpeg_buf.clear();
            return Ok(None);
        }

        self.jpeg_buf.extend_from_slice(scan_chunk);
        self.expected_offset += scan_chunk.len();

        if !marker {
            return Ok(None);
        }

        if !self.jpeg_buf.ends_with(&[0xFF, 0xD9]) {
            self.jpeg_buf.extend_from_slice(&[0xFF, 0xD9]);
        }

        let decoded = image::load_from_memory_with_format(&self.jpeg_buf, image::ImageFormat::Jpeg)
            .map_err(|e| format!("decode reassembled RFC 2435 JPEG: {e}"))?
            .to_rgba8();
        let (w, h) = decoded.dimensions();
        self.active_timestamp = None;
        self.expected_offset = 0;
        self.jpeg_buf.clear();

        Ok(Some(Frame {
            width: w,
            height: h,
            rgba: decoded.into_raw(),
        }))
    }
}

/// Splits a baseline JPEG byte slice into RFC 2435 RTP/JPEG packets (for testing & mock servers).
#[allow(clippy::too_many_lines)]
pub fn split_jpeg_to_rfc2435_packets(
    jpeg: &[u8],
    ssrc: u32,
    timestamp: u32,
    start_seq: u16,
    max_payload: usize,
) -> Result<Vec<Vec<u8>>, String> {
    if !jpeg.starts_with(&[0xFF, 0xD8]) {
        return Err("missing JPEG SOI marker".into());
    }
    let mut pos = 2usize;
    let mut width = 0u16;
    let mut height = 0u16;
    let mut jpeg_type = 0u8;
    let mut quant_tables: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut scan_start = None;

    while pos + 3 < jpeg.len() {
        if jpeg[pos] != 0xFF {
            pos += 1;
            continue;
        }
        let marker = jpeg[pos + 1];
        if marker == 0xD9 || marker == 0x00 {
            pos += 2;
            continue;
        }
        let seg_len = u16::from_be_bytes([jpeg[pos + 2], jpeg[pos + 3]]) as usize;
        if pos + 2 + seg_len > jpeg.len() {
            return Err("truncated JPEG segment".into());
        }
        let seg = &jpeg[pos + 4..pos + 2 + seg_len];
        match marker {
            0xDB => {
                let mut qpos = 0usize;
                while qpos < seg.len() {
                    let info = seg[qpos];
                    let prec = (info >> 4) & 0x0F;
                    let tlen = if prec == 0 { 64 } else { 128 };
                    if qpos + 1 + tlen > seg.len() {
                        break;
                    }
                    quant_tables.push((prec, seg[qpos + 1..qpos + 1 + tlen].to_vec()));
                    qpos += 1 + tlen;
                }
            }
            0xC0 => {
                height = u16::from_be_bytes([seg[1], seg[2]]);
                width = u16::from_be_bytes([seg[3], seg[4]]);
                let y_sampling = seg.get(7).copied().unwrap_or(0x22);
                jpeg_type = u8::from(y_sampling == 0x22);
            }
            0xDA => {
                scan_start = Some(pos + 2 + seg_len);
                break;
            }
            _ => {}
        }
        pos += 2 + seg_len;
    }

    let start = scan_start.ok_or_else(|| "missing SOS marker in JPEG".to_string())?;
    let mut scan_end = jpeg.len();
    if jpeg.ends_with(&[0xFF, 0xD9]) {
        scan_end -= 2;
    }
    let scan_data = &jpeg[start..scan_end];
    if width == 0 || height == 0 || scan_data.is_empty() {
        return Err("missing dimensions or scan payload in JPEG".into());
    }

    let chunk_size = max_payload.max(64);
    let mut packets = Vec::new();
    let mut offset = 0usize;
    let mut seq = start_seq;
    let w8 = (width / 8) as u8;
    let h8 = (height / 8) as u8;

    while offset < scan_data.len() {
        let is_first = offset == 0;
        let overhead = if is_first {
            12 + 8 + 4 + quant_tables.iter().map(|(_, t)| t.len()).sum::<usize>()
        } else {
            12 + 8
        };
        let take = (chunk_size.saturating_sub(overhead))
            .max(32)
            .min(scan_data.len() - offset);
        let is_last = offset + take >= scan_data.len();

        let mut pkt = Vec::with_capacity(overhead + take);
        pkt.push(0x80); // V=2, no padding/ext/csrc
        pkt.push(if is_last { 0x80 | 0x1A } else { 0x1A });
        pkt.extend_from_slice(&seq.to_be_bytes());
        pkt.extend_from_slice(&timestamp.to_be_bytes());
        pkt.extend_from_slice(&ssrc.to_be_bytes());

        // RFC 2435 main header
        pkt.push(0); // type-specific
        pkt.push(((offset >> 16) & 0xFF) as u8);
        pkt.push(((offset >> 8) & 0xFF) as u8);
        pkt.push((offset & 0xFF) as u8);
        pkt.push(jpeg_type);
        pkt.push(if is_first && !quant_tables.is_empty() {
            255
        } else {
            50
        });
        pkt.push(w8);
        pkt.push(h8);

        if is_first && !quant_tables.is_empty() {
            let mut flags = 0u8;
            let mut total_len = 0usize;
            for (idx, (prec, table)) in quant_tables.iter().enumerate() {
                if *prec != 0 {
                    flags |= 1 << idx;
                }
                total_len += table.len();
            }
            pkt.push(0); // mbz
            pkt.push(flags);
            pkt.extend_from_slice(&(total_len as u16).to_be_bytes());
            for (_, table) in &quant_tables {
                pkt.extend_from_slice(table);
            }
        }

        pkt.extend_from_slice(&scan_data[offset..offset + take]);
        packets.push(pkt);
        offset += take;
        seq = seq.wrapping_add(1);
    }
    Ok(packets)
}
