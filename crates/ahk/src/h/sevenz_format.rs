//! Pure-Rust `#![no_std]` reader and writer for the `.7z` v0.4 container format.
//!
//! Uses only `alloc`, [`crate::crc32`], and [`crate::deflate`], with zero
//! external dependencies or host DLLs. Non-empty file streams are compressed
//! with raw PKWARE Deflate (7z codec `[0x04, 0x01, 0x08]`) when smaller than raw
//! bytes, or stored uncompressed (`[0x00]`), and every extracted stream is
//! verified against its stored CRC32 and checked for path traversal.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::crc32::crc32;
use crate::deflate::{deflate, inflate_with_limit};

const MAGIC: [u8; 6] = [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C];
const VERSION_MAJOR: u8 = 0;
const VERSION_MINOR: u8 = 4;

// 7z Property IDs
const K_END: u8 = 0x00;
const K_HEADER: u8 = 0x01;
const K_MAIN_STREAMS_INFO: u8 = 0x04;
const K_FILES_INFO: u8 = 0x05;
const K_PACK_INFO: u8 = 0x06;
const K_UNPACK_INFO: u8 = 0x07;
const K_SUB_STREAMS_INFO: u8 = 0x08;
const K_SIZE: u8 = 0x09;
const K_CRC: u8 = 0x0A;
const K_FOLDER: u8 = 0x0B;
const K_CODERS_UNPACK_SIZE: u8 = 0x0C;
const K_NUM_UNPACK_STREAM: u8 = 0x0D;
const K_EMPTY_STREAM: u8 = 0x0E;
const K_EMPTY_FILE: u8 = 0x0F;
const K_ANTI: u8 = 0x10;
const K_NAME: u8 = 0x11;
const K_WIN_ATTRIBUTES: u8 = 0x15;
const K_ENCODED_HEADER: u8 = 0x17;

const CODEC_COPY: &[u8] = &[0x00];
const CODEC_DEFLATE: &[u8] = &[0x04, 0x01, 0x08];

const MAX_INFLATE_BYTES: usize = 512 * 1024 * 1024;

/// An input entry to pack into a `.7z` archive.
#[derive(Debug, Clone)]
pub struct SevenZEntry {
    pub name: String,
    pub data: Vec<u8>,
    pub is_dir: bool,
    pub attributes: u32,
}

/// Metadata for a parsed item inside a `.7z` archive.
#[derive(Debug, Clone)]
pub struct SevenZItem {
    pub name: String,
    pub size: u64,
    pub compressed: u64,
    pub crc: u32,
    pub method: String,
    pub is_dir: bool,
    pub attributes: u32,
    payload: Vec<u8>,
}

/// A parsed `.7z` archive kept in memory.
#[derive(Debug, Clone)]
pub struct SevenZArchive {
    pub items: Vec<SevenZItem>,
}

impl SevenZArchive {
    pub fn extract(&self, index: usize) -> Result<Vec<u8>, String> {
        let item = self
            .items
            .get(index)
            .ok_or_else(|| "7z entry index out of range".to_string())?;
        Ok(item.payload.clone())
    }
}

/// Returns `true` when `bytes` begins with the 6-byte `.7z` signature.
pub fn is_7z_magic(bytes: &[u8]) -> bool {
    bytes.len() >= 6 && bytes[..6] == MAGIC
}

// -- 7z variable-length UINT64 encoding -------------------------------------------

fn write_u64(out: &mut Vec<u8>, mut value: u64) {
    let mut first = 0u8;
    let mut mask = 0x80u8;
    let mut extra = 0usize;
    for i in 0..8usize {
        if value < (1u64 << (7 * (i + 1))) {
            first |= (value >> (8 * i)) as u8;
            extra = i;
            break;
        }
        first |= mask;
        mask >>= 1;
        if i == 7 {
            extra = 8;
        }
    }
    out.push(first);
    for _ in 0..extra {
        out.push((value & 0xFF) as u8);
        value >>= 8;
    }
}

fn read_byte(data: &[u8], pos: &mut usize) -> Result<u8, String> {
    let b = *data
        .get(*pos)
        .ok_or_else(|| "unexpected end of 7z header".to_string())?;
    *pos += 1;
    Ok(b)
}

fn read_bytes<'a>(data: &'a [u8], pos: &mut usize, len: usize) -> Result<&'a [u8], String> {
    let end = pos
        .checked_add(len)
        .ok_or_else(|| "7z length overflow".to_string())?;
    let slice = data
        .get(*pos..end)
        .ok_or_else(|| "unexpected end of 7z header".to_string())?;
    *pos = end;
    Ok(slice)
}

fn read_u32_le(data: &[u8], pos: &mut usize) -> Result<u32, String> {
    let slice = read_bytes(data, pos, 4)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(data: &[u8], pos: &mut usize) -> Result<u64, String> {
    let slice = read_bytes(data, pos, 8)?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_num(data: &[u8], pos: &mut usize) -> Result<u64, String> {
    let first = read_byte(data, pos)?;
    let mut mask = 0x80u8;
    let mut value = 0u64;
    for i in 0..8usize {
        if (first & mask) == 0 {
            let high = (first & (mask.wrapping_sub(1))) as u64;
            return Ok(value | (high << (8 * i)));
        }
        let next = read_byte(data, pos)? as u64;
        value |= next << (8 * i);
        mask >>= 1;
    }
    Ok(value)
}

fn read_usize(data: &[u8], pos: &mut usize) -> Result<usize, String> {
    let v = read_num(data, pos)?;
    usize::try_from(v).map_err(|_| "7z integer exceeds addressable range".to_string())
}

// -- writer -----------------------------------------------------------------------

struct StreamBlob {
    packed: Vec<u8>,
    unpack_len: u64,
    crc: u32,
    codec: &'static [u8],
}

fn write_bitvec(out: &mut Vec<u8>, bits: &[bool]) {
    let byte_len = bits.len().div_ceil(8);
    let start = out.len();
    out.resize(start + byte_len, 0);
    for (idx, &bit) in bits.iter().enumerate() {
        if bit {
            out[start + (idx >> 3)] |= 0x80 >> (idx & 7);
        }
    }
}

fn write_prop(out: &mut Vec<u8>, id: u8, body: &[u8]) {
    out.push(id);
    write_u64(out, body.len() as u64);
    out.extend_from_slice(body);
}

/// Encode `entries` into a complete `.7z` v0.4 byte stream.
pub fn write_7z(entries: &[SevenZEntry], level: u8) -> Result<Vec<u8>, String> {
    let mut clean_names = Vec::with_capacity(entries.len());
    let mut streams = Vec::new();
    let mut packed_all = Vec::new();
    let mut is_empty_stream = Vec::with_capacity(entries.len());
    let mut empty_is_file = Vec::new();

    for entry in entries {
        let safe = super::zip::the_name(&entry.name, entry.is_dir)?;
        let safe_trimmed = safe.trim_end_matches('/').to_string();
        if safe_trimmed.is_empty() && !entry.is_dir {
            return Err("7z entry name cannot be empty".to_string());
        }
        clean_names.push(safe_trimmed);
        let empty = entry.is_dir || entry.data.is_empty();
        is_empty_stream.push(empty);
        if empty {
            empty_is_file.push(!entry.is_dir);
        } else {
            let compressed = deflate(&entry.data, level);
            let (packed, codec) = if compressed.len() < entry.data.len() {
                (compressed, CODEC_DEFLATE)
            } else {
                (entry.data.clone(), CODEC_COPY)
            };
            packed_all.extend_from_slice(&packed);
            streams.push(StreamBlob {
                packed,
                unpack_len: entry.data.len() as u64,
                crc: crc32(&entry.data),
                codec,
            });
        }
    }

    let mut header = Vec::new();
    header.push(K_HEADER);

    if !streams.is_empty() {
        header.push(K_MAIN_STREAMS_INFO);
        // kPackInfo
        header.push(K_PACK_INFO);
        write_u64(&mut header, 0);
        write_u64(&mut header, streams.len() as u64);
        header.push(K_SIZE);
        for s in &streams {
            write_u64(&mut header, s.packed.len() as u64);
        }
        header.push(K_END);

        // kUnpackInfo
        header.push(K_UNPACK_INFO);
        header.push(K_FOLDER);
        write_u64(&mut header, streams.len() as u64);
        header.push(0x00); // External = 0
        for s in &streams {
            write_u64(&mut header, 1); // NumCoders = 1
            header.push(s.codec.len() as u8);
            header.extend_from_slice(s.codec);
        }
        header.push(K_CODERS_UNPACK_SIZE);
        for s in &streams {
            write_u64(&mut header, s.unpack_len);
        }
        header.push(K_CRC);
        header.push(0x01); // AllAreDefined = 1
        for s in &streams {
            header.extend_from_slice(&s.crc.to_le_bytes());
        }
        header.push(K_END);
        header.push(K_END); // end kMainStreamsInfo
    }

    // kFilesInfo
    header.push(K_FILES_INFO);
    write_u64(&mut header, entries.len() as u64);

    if is_empty_stream.iter().any(|&v| v) {
        let mut prop = Vec::new();
        write_bitvec(&mut prop, &is_empty_stream);
        write_prop(&mut header, K_EMPTY_STREAM, &prop);
        if empty_is_file.iter().any(|&v| v) {
            let mut fprop = Vec::new();
            write_bitvec(&mut fprop, &empty_is_file);
            write_prop(&mut header, K_EMPTY_FILE, &fprop);
        }
    }

    if !entries.is_empty() {
        let mut names_prop = vec![0x00]; // External = 0
        for name in &clean_names {
            for unit in name.encode_utf16() {
                names_prop.extend_from_slice(&unit.to_le_bytes());
            }
            names_prop.extend_from_slice(&[0x00, 0x00]);
        }
        write_prop(&mut header, K_NAME, &names_prop);

        let mut attrs_prop = vec![0x01, 0x00]; // AllAreDefined = 1, External = 0
        for entry in entries {
            let attr = if entry.attributes != 0 {
                entry.attributes
            } else if entry.is_dir {
                0x10
            } else {
                0x20
            };
            attrs_prop.extend_from_slice(&attr.to_le_bytes());
        }
        write_prop(&mut header, K_WIN_ATTRIBUTES, &attrs_prop);
    }

    header.push(K_END); // end kFilesInfo
    header.push(K_END); // end kHeader

    let next_offset = packed_all.len() as u64;
    let next_size = header.len() as u64;
    let next_crc = crc32(&header);

    let mut out = Vec::with_capacity(32 + packed_all.len() + header.len());
    out.resize(32, 0);
    out[..6].copy_from_slice(&MAGIC);
    out[6] = VERSION_MAJOR;
    out[7] = VERSION_MINOR;
    out[12..20].copy_from_slice(&next_offset.to_le_bytes());
    out[20..28].copy_from_slice(&next_size.to_le_bytes());
    out[28..32].copy_from_slice(&next_crc.to_le_bytes());
    let start_crc = crc32(&out[12..32]);
    out[8..12].copy_from_slice(&start_crc.to_le_bytes());

    out.extend_from_slice(&packed_all);
    out.extend_from_slice(&header);
    Ok(out)
}

// -- reader -----------------------------------------------------------------------

struct CoderInfo {
    codec_id: Vec<u8>,
    num_in: usize,
    num_out: usize,
}

struct FolderInfo {
    coders: Vec<CoderInfo>,
    unpack_sizes: Vec<u64>,
    crc: Option<u32>,
}

struct StreamsInfo {
    pack_pos: u64,
    pack_sizes: Vec<u64>,
    folders: Vec<FolderInfo>,
    #[allow(dead_code)]
    sub_counts: Vec<usize>,
    sub_sizes: Vec<Vec<u64>>,
    sub_crcs: Vec<Vec<Option<u32>>>,
}

fn read_bool_vector(data: &[u8], pos: &mut usize, count: usize) -> Result<Vec<bool>, String> {
    let byte_len = count.div_ceil(8);
    let raw = read_bytes(data, pos, byte_len)?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        out.push((raw[i >> 3] & (0x80 >> (i & 7))) != 0);
    }
    Ok(out)
}

const MAX_7Z_ENTRIES: usize = 1_000_000;
const MAX_7Z_STREAMS: usize = 65_536;

fn read_all_or_defined_bools(data: &[u8], pos: &mut usize, count: usize) -> Result<Vec<bool>, String> {
    if count > MAX_7Z_ENTRIES {
        return Err(format!("7z entry count {count} exceeds limit"));
    }
    let all = read_byte(data, pos)?;
    if all != 0 {
        Ok(vec![true; count])
    } else {
        read_bool_vector(data, pos, count)
    }
}

fn read_crc_list(data: &[u8], pos: &mut usize, count: usize) -> Result<Vec<Option<u32>>, String> {
    let defined = read_all_or_defined_bools(data, pos, count)?;
    let defined_count = defined.iter().filter(|&&b| b).count();
    let remaining = data.len().saturating_sub(*pos);
    if defined_count.saturating_mul(4) > remaining {
        return Err("unexpected end of 7z CRC list".to_string());
    }
    let mut out = Vec::with_capacity(count);
    for is_def in defined {
        if is_def {
            out.push(Some(read_u32_le(data, pos)?));
        } else {
            out.push(None);
        }
    }
    Ok(out)
}

fn parse_folder(data: &[u8], pos: &mut usize) -> Result<FolderInfo, String> {
    let num_coders = read_usize(data, pos)?;
    if num_coders == 0 || num_coders > 16 {
        return Err(format!("invalid 7z coder count: {num_coders}"));
    }
    let mut coders = Vec::with_capacity(num_coders);
    let mut total_out = 0usize;
    let mut total_in = 0usize;
    for _ in 0..num_coders {
        let flags = read_byte(data, pos)?;
        let id_len = (flags & 0x0F) as usize;
        let is_complex = (flags & 0x10) != 0;
        let has_attrs = (flags & 0x20) != 0;
        if (flags & 0x80) != 0 {
            return Err("unsupported 7z coder flags".to_string());
        }
        let codec_id = read_bytes(data, pos, id_len)?.to_vec();
        let (num_in, num_out) = if is_complex {
            (read_usize(data, pos)?, read_usize(data, pos)?)
        } else {
            (1, 1)
        };
        if has_attrs {
            let prop_len = read_usize(data, pos)?;
            let _ = read_bytes(data, pos, prop_len)?;
        }
        total_in = total_in
            .checked_add(num_in)
            .filter(|&n| n <= MAX_7Z_STREAMS)
            .ok_or_else(|| "7z folder input stream count exceeds limit".to_string())?;
        total_out = total_out
            .checked_add(num_out)
            .filter(|&n| n <= MAX_7Z_STREAMS)
            .ok_or_else(|| "7z folder output stream count exceeds limit".to_string())?;
        coders.push(CoderInfo {
            codec_id,
            num_in,
            num_out,
        });
    }
    let num_bind_pairs = total_out.saturating_sub(1);
    for _ in 0..num_bind_pairs {
        let _ = read_num(data, pos)?;
        let _ = read_num(data, pos)?;
    }
    let num_packed = total_in.saturating_sub(num_bind_pairs);
    if num_packed > 1 {
        for _ in 0..num_packed {
            let _ = read_num(data, pos)?;
        }
    }
    Ok(FolderInfo {
        coders,
        unpack_sizes: Vec::new(),
        crc: None,
    })
}

fn parse_streams_info(data: &[u8], pos: &mut usize) -> Result<StreamsInfo, String> {
    let mut pack_pos = 0u64;
    let mut pack_sizes = Vec::new();
    let mut folders = Vec::new();
    let mut sub_counts = Vec::new();
    let mut sub_sizes = Vec::new();
    let mut sub_crcs = Vec::new();

    loop {
        let id = read_byte(data, pos)?;
        match id {
            K_END => break,
            K_PACK_INFO => {
                pack_pos = read_num(data, pos)?;
                let num_pack = read_usize(data, pos)?;
                loop {
                    let pid = read_byte(data, pos)?;
                    match pid {
                        K_END => break,
                        K_SIZE => {
                            for _ in 0..num_pack {
                                pack_sizes.push(read_num(data, pos)?);
                            }
                        }
                        K_CRC => {
                            let _ = read_crc_list(data, pos, num_pack)?;
                        }
                        other => return Err(format!("unsupported 7z PackInfo property {other:#x}")),
                    }
                }
            }
            K_UNPACK_INFO => loop {
                let uid = read_byte(data, pos)?;
                match uid {
                    K_END => break,
                    K_FOLDER => {
                        let num_folders = read_usize(data, pos)?;
                        let external = read_byte(data, pos)?;
                        if external != 0 {
                            return Err("external 7z folders are not supported".to_string());
                        }
                        for _ in 0..num_folders {
                            folders.push(parse_folder(data, pos)?);
                        }
                    }
                    K_CODERS_UNPACK_SIZE => {
                        for folder in &mut folders {
                            let total_out: usize = folder.coders.iter().map(|c| c.num_out).sum();
                            for _ in 0..total_out {
                                folder.unpack_sizes.push(read_num(data, pos)?);
                            }
                        }
                    }
                    K_CRC => {
                        let crcs = read_crc_list(data, pos, folders.len())?;
                        for (folder, crc) in folders.iter_mut().zip(crcs) {
                            folder.crc = crc;
                        }
                    }
                    other => return Err(format!("unsupported 7z UnpackInfo property {other:#x}")),
                }
            },
            K_SUB_STREAMS_INFO => {
                sub_counts = vec![1; folders.len()];
                sub_sizes.clear();
                sub_crcs.clear();
                loop {
                    let sid = read_byte(data, pos)?;
                    match sid {
                        K_END => break,
                        K_NUM_UNPACK_STREAM => {
                            for slot in &mut sub_counts {
                                *slot = read_usize(data, pos)?;
                            }
                        }
                        K_SIZE => {
                            sub_sizes.clear();
                            for (fi, &cnt) in sub_counts.iter().enumerate() {
                                let total = folders
                                    .get(fi)
                                    .and_then(|f| f.unpack_sizes.last().copied())
                                    .unwrap_or(0);
                                let mut list = Vec::with_capacity(cnt);
                                if cnt > 0 {
                                    let mut sum = 0u64;
                                    for _ in 0..(cnt - 1) {
                                        let part = read_num(data, pos)?;
                                        sum = sum.saturating_add(part);
                                        list.push(part);
                                    }
                                    list.push(total.saturating_sub(sum));
                                }
                                sub_sizes.push(list);
                            }
                        }
                        K_CRC => {
                            let unknown_crc_streams: usize = folders
                                .iter()
                                .enumerate()
                                .map(|(fi, f)| {
                                    let cnt = sub_counts.get(fi).copied().unwrap_or(1);
                                    if cnt == 1 && f.crc.is_some() {
                                        0
                                    } else {
                                        cnt
                                    }
                                })
                                .sum();
                            let flat = read_crc_list(data, pos, unknown_crc_streams)?;
                            let mut flat_idx = 0usize;
                            sub_crcs.clear();
                            for (fi, f) in folders.iter().enumerate() {
                                let cnt = sub_counts.get(fi).copied().unwrap_or(1);
                                if cnt == 1 && f.crc.is_some() {
                                    sub_crcs.push(vec![f.crc]);
                                } else {
                                    let end = (flat_idx + cnt).min(flat.len());
                                    sub_crcs.push(flat[flat_idx..end].to_vec());
                                    flat_idx = end;
                                }
                            }
                        }
                        other => {
                            return Err(format!("unsupported 7z SubStreamsInfo property {other:#x}"));
                        }
                    }
                }
            }
            other => return Err(format!("unsupported 7z StreamsInfo property {other:#x}")),
        }
    }

    if sub_counts.is_empty() {
        sub_counts = vec![1; folders.len()];
    }
    if sub_sizes.is_empty() {
        for folder in &folders {
            let total = folder.unpack_sizes.last().copied().unwrap_or(0);
            sub_sizes.push(vec![total]);
        }
    }
    if sub_crcs.is_empty() {
        for (fi, folder) in folders.iter().enumerate() {
            let cnt = sub_counts.get(fi).copied().unwrap_or(1);
            if cnt == 1 {
                sub_crcs.push(vec![folder.crc]);
            } else {
                sub_crcs.push(vec![None; cnt]);
            }
        }
    }

    Ok(StreamsInfo {
        pack_pos,
        pack_sizes,
        folders,
        sub_counts,
        sub_sizes,
        sub_crcs,
    })
}

fn codec_label(id: &[u8]) -> &'static str {
    if id == CODEC_COPY {
        "Copy"
    } else if id == CODEC_DEFLATE {
        "Deflate"
    } else if id == [0x03, 0x01, 0x01] {
        "LZMA"
    } else if id == [0x21] {
        "LZMA2"
    } else {
        "Unsupported"
    }
}

fn decode_folder(
    payload_base: &[u8],
    pack_offset: usize,
    pack_size: usize,
    folder: &FolderInfo,
) -> Result<Vec<u8>, String> {
    if folder.coders.len() != 1 || folder.coders[0].num_in != 1 || folder.coders[0].num_out != 1 {
        return Err("7z archive uses chained/complex coders not supported by native no_std codec".to_string());
    }
    let end = pack_offset
        .checked_add(pack_size)
        .ok_or_else(|| "7z stream offset overflow".to_string())?;
    let packed = payload_base
        .get(pack_offset..end)
        .ok_or_else(|| "7z packed stream points past archive end".to_string())?;
    let codec = &folder.coders[0].codec_id;
    let unpack_len = folder.unpack_sizes.last().copied().unwrap_or(0) as usize;

    let decoded = if codec.as_slice() == CODEC_COPY {
        if packed.len() < unpack_len {
            return Err("7z stored stream is truncated".to_string());
        }
        packed[..unpack_len].to_vec()
    } else if codec.as_slice() == CODEC_DEFLATE {
        let limit = unpack_len.clamp(1, MAX_INFLATE_BYTES);
        let (plain, _) = inflate_with_limit(packed, limit)
            .map_err(|reason| format!("7z deflate decode failed: {reason}"))?;
        if unpack_len > 0 && plain.len() != unpack_len {
            return Err(format!(
                "7z deflate size mismatch: expected {unpack_len}, got {}",
                plain.len()
            ));
        }
        plain
    } else {
        return Err(format!(
            "7z archive uses unsupported codec {} (native codec supports Deflate/Copy)",
            codec_label(codec)
        ));
    };

    if let Some(expected_crc) = folder.crc {
        let actual = crc32(&decoded);
        if actual != expected_crc {
            return Err(format!(
                "7z CRC32 mismatch (expected {expected_crc:#010x}, got {actual:#010x})"
            ));
        }
    }

    Ok(decoded)
}

fn parse_utf16le_names(raw: &[u8], count: usize) -> Result<Vec<String>, String> {
    if raw.is_empty() {
        return Err("empty 7z kName property".to_string());
    }
    if raw[0] != 0 {
        return Err("external 7z names are not supported".to_string());
    }
    let mut names = Vec::with_capacity(count);
    let mut pos = 1usize;
    for _ in 0..count {
        let mut units = Vec::new();
        loop {
            if pos + 2 > raw.len() {
                return Err("unterminated UTF-16 name in 7z header".to_string());
            }
            let unit = u16::from_le_bytes([raw[pos], raw[pos + 1]]);
            pos += 2;
            if unit == 0 {
                break;
            }
            units.push(unit);
        }
        let name = String::from_utf16(&units)
            .map_err(|_| "invalid UTF-16 name in 7z header".to_string())?;
        names.push(name);
    }
    Ok(names)
}

/// Read and verify a `.7z` archive from `bytes`.
pub fn read_7z(bytes: &[u8]) -> Result<SevenZArchive, String> {
    if bytes.len() < 32 {
        return Err("not a 7z archive: shorter than 32-byte header".to_string());
    }
    if !is_7z_magic(bytes) {
        return Err("not a 7z archive: signature mismatch".to_string());
    }
    let mut pos = 8usize;
    let start_crc = read_u32_le(bytes, &mut pos)?;
    if crc32(&bytes[12..32]) != start_crc {
        return Err("corrupt 7z StartHeaderCRC".to_string());
    }
    let next_offset = read_u64_le(bytes, &mut pos)?;
    let next_size = read_u64_le(bytes, &mut pos)?;
    let next_crc = read_u32_le(bytes, &mut pos)?;

    let header_start = 32usize
        .checked_add(
            usize::try_from(next_offset)
                .map_err(|_| "7z NextHeaderOffset overflow".to_string())?,
        )
        .ok_or_else(|| "7z header offset overflow".to_string())?;
    let header_len =
        usize::try_from(next_size).map_err(|_| "7z NextHeaderSize overflow".to_string())?;
    let header_end = header_start
        .checked_add(header_len)
        .ok_or_else(|| "7z header end overflow".to_string())?;
    let mut header_slice = bytes
        .get(header_start..header_end)
        .ok_or_else(|| "7z NextHeader extends past end of archive".to_string())?
        .to_vec();
    if crc32(&header_slice) != next_crc {
        return Err("corrupt 7z NextHeaderCRC".to_string());
    }

    let mut hpos = 0usize;
    let first_id = read_byte(&header_slice, &mut hpos)?;
    if first_id == K_ENCODED_HEADER {
        let enc_streams = parse_streams_info(&header_slice, &mut hpos)?;
        let Some(folder) = enc_streams.folders.first() else {
            return Err("empty encoded 7z header".to_string());
        };
        let pack_off = 32usize
            .checked_add(enc_streams.pack_pos as usize)
            .ok_or_else(|| "7z encoded header offset overflow".to_string())?;
        let pack_sz = enc_streams.pack_sizes.first().copied().unwrap_or(0) as usize;
        header_slice = decode_folder(bytes, pack_off, pack_sz, folder)?;
        hpos = 0;
        let inner_id = read_byte(&header_slice, &mut hpos)?;
        if inner_id != K_HEADER {
            return Err(format!("unexpected 7z inner header id {inner_id:#x}"));
        }
    } else if first_id != K_HEADER {
        return Err(format!("unexpected 7z header id {first_id:#x}"));
    }

    let mut main_streams: Option<StreamsInfo> = None;
    let mut num_files = 0usize;
    let mut empty_streams: Vec<bool> = Vec::new();
    let mut empty_files: Vec<bool> = Vec::new();
    let mut anti_files: Vec<bool> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut attrs: Vec<u32> = Vec::new();

    loop {
        let id = read_byte(&header_slice, &mut hpos)?;
        match id {
            K_END => break,
            K_MAIN_STREAMS_INFO => {
                main_streams = Some(parse_streams_info(&header_slice, &mut hpos)?);
            }
            K_FILES_INFO => {
                num_files = read_usize(&header_slice, &mut hpos)?;
                loop {
                    let pid = read_byte(&header_slice, &mut hpos)?;
                    if pid == K_END {
                        break;
                    }
                    let prop_size = read_usize(&header_slice, &mut hpos)?;
                    let prop_data = read_bytes(&header_slice, &mut hpos, prop_size)?;
                    let mut ppos = 0usize;
                    match pid {
                        K_EMPTY_STREAM => {
                            empty_streams = read_bool_vector(prop_data, &mut ppos, num_files)?;
                        }
                        K_EMPTY_FILE => {
                            let empty_cnt = empty_streams.iter().filter(|&&b| b).count();
                            empty_files = read_bool_vector(prop_data, &mut ppos, empty_cnt)?;
                        }
                        K_ANTI => {
                            let empty_cnt = empty_streams.iter().filter(|&&b| b).count();
                            anti_files = read_bool_vector(prop_data, &mut ppos, empty_cnt)?;
                        }
                        K_NAME => {
                            names = parse_utf16le_names(prop_data, num_files)?;
                        }
                        K_WIN_ATTRIBUTES => {
                            let defined = read_all_or_defined_bools(prop_data, &mut ppos, num_files)?;
                            let external = read_byte(prop_data, &mut ppos)?;
                            if external != 0 {
                                return Err("external 7z attributes are not supported".to_string());
                            }
                            attrs = Vec::with_capacity(num_files);
                            for is_def in defined {
                                attrs.push(if is_def {
                                    read_u32_le(prop_data, &mut ppos)?
                                } else {
                                    0
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {
                // Skip unknown top-level section safely
                break;
            }
        }
    }

    // Decode all non-empty substreams cleanly in archive order
    struct DecodedStream {
        payload: Vec<u8>,
        compressed: u64,
        crc: u32,
        method: String,
    }
    let mut decoded_streams = Vec::new();
    if let Some(streams) = main_streams {
        let mut cur_pack_off = 32usize
            .checked_add(
                usize::try_from(streams.pack_pos)
                    .map_err(|_| "7z pack_pos overflow".to_string())?,
            )
            .ok_or_else(|| "7z pack offset overflow".to_string())?;

        for (fi, folder) in streams.folders.iter().enumerate() {
            let pack_len = usize::try_from(streams.pack_sizes.get(fi).copied().unwrap_or(0))
                .map_err(|_| "7z pack size overflow".to_string())?;
            let folder_bytes = decode_folder(bytes, cur_pack_off, pack_len, folder)?;
            cur_pack_off = cur_pack_off
                .checked_add(pack_len)
                .ok_or_else(|| "7z pack cursor overflow".to_string())?;

            let method = folder
                .coders
                .first()
                .map(|c| codec_label(&c.codec_id).to_string())
                .unwrap_or_else(|| "Copy".to_string());
            let sizes = streams.sub_sizes.get(fi).cloned().unwrap_or_default();
            let crcs = streams.sub_crcs.get(fi).cloned().unwrap_or_default();
            let mut offset = 0usize;
            for (si, &sz_u64) in sizes.iter().enumerate() {
                let sz = usize::try_from(sz_u64)
                    .map_err(|_| "7z substream size overflow".to_string())?;
                let end = offset
                    .checked_add(sz)
                    .ok_or_else(|| "7z substream slice overflow".to_string())?;
                let slice = folder_bytes
                    .get(offset..end)
                    .ok_or_else(|| "7z substream extends past folder unpack size".to_string())?
                    .to_vec();
                let actual_crc = crc32(&slice);
                if let Some(Some(exp)) = crcs.get(si).copied()
                    && actual_crc != exp
                {
                    return Err(format!(
                        "7z substream CRC32 mismatch (expected {exp:#010x}, got {actual_crc:#010x})"
                    ));
                }
                decoded_streams.push(DecodedStream {
                    payload: slice,
                    compressed: if sizes.len() == 1 { pack_len as u64 } else { sz_u64 },
                    crc: actual_crc,
                    method: method.clone(),
                });
                offset = end;
            }
        }
    }

    let mut items = Vec::with_capacity(num_files);
    let mut empty_cursor = 0usize;
    let mut stream_cursor = 0usize;
    for i in 0..num_files {
        let raw_name = names
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("entry_{i}"));
        let is_empty = empty_streams.get(i).copied().unwrap_or(false);
        let attr = attrs.get(i).copied().unwrap_or(0);
        let mut is_dir = false;
        let mut is_anti = false;
        if is_empty {
            let is_file = empty_files.get(empty_cursor).copied().unwrap_or(false);
            is_anti = anti_files.get(empty_cursor).copied().unwrap_or(false);
            is_dir = !is_file;
            empty_cursor += 1;
        } else if (attr & 0x10) != 0 && raw_name.ends_with('/') {
            is_dir = true;
        }
        if is_anti {
            continue;
        }
        let safe_name = super::zip::the_name(&raw_name, is_dir)?;
        if is_empty {
            items.push(SevenZItem {
                name: safe_name,
                size: 0,
                compressed: 0,
                crc: 0,
                method: "None".to_string(),
                is_dir,
                attributes: attr,
                payload: Vec::new(),
            });
        } else {
            let stream = decoded_streams
                .get(stream_cursor)
                .ok_or_else(|| "7z file table references missing stream".to_string())?;
            stream_cursor += 1;
            items.push(SevenZItem {
                name: safe_name,
                size: stream.payload.len() as u64,
                compressed: stream.compressed,
                crc: stream.crc,
                method: stream.method.clone(),
                is_dir: false,
                attributes: attr,
                payload: stream.payload.clone(),
            });
        }
    }

    Ok(SevenZArchive { items })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_files_empty_dirs_and_unicode() {
        let big = vec![b'A'; 4096];
        let entries = vec![
            SevenZEntry {
                name: "hello.txt".to_string(),
                data: b"hello 7z world!".to_vec(),
                is_dir: false,
                attributes: 0x20,
            },
            SevenZEntry {
                name: "sub/big.txt".to_string(),
                data: big.clone(),
                is_dir: false,
                attributes: 0x20,
            },
            SevenZEntry {
                name: "empty.txt".to_string(),
                data: Vec::new(),
                is_dir: false,
                attributes: 0x20,
            },
            SevenZEntry {
                name: "folder".to_string(),
                data: Vec::new(),
                is_dir: true,
                attributes: 0x10,
            },
            SevenZEntry {
                name: "dados/café.txt".to_string(),
                data: "olá".as_bytes().to_vec(),
                is_dir: false,
                attributes: 0x20,
            },
        ];

        let packed = write_7z(&entries, 5).expect("encode 7z");
        assert!(is_7z_magic(&packed));

        let arc = read_7z(&packed).expect("decode 7z");
        assert_eq!(arc.items.len(), 5);
        assert_eq!(arc.items[0].name, "hello.txt");
        assert_eq!(arc.extract(0).unwrap(), b"hello 7z world!");
        assert_eq!(arc.items[1].name, "sub/big.txt");
        assert_eq!(arc.items[1].method, "Deflate");
        assert!(arc.items[1].compressed < big.len() as u64);
        assert_eq!(arc.extract(1).unwrap(), big);
        assert_eq!(arc.items[2].name, "empty.txt");
        assert!(!arc.items[2].is_dir);
        assert_eq!(arc.extract(2).unwrap(), Vec::<u8>::new());
        assert_eq!(arc.items[3].name, "folder/");
        assert!(arc.items[3].is_dir);
        assert_eq!(arc.items[4].name, "dados/café.txt");
        assert_eq!(arc.extract(4).unwrap(), "olá".as_bytes());
    }

    #[test]
    fn corrupt_header_and_stream_crc_are_rejected() {
        let entries = vec![SevenZEntry {
            name: "a.bin".to_string(),
            data: b"payload-1234567890".to_vec(),
            is_dir: false,
            attributes: 0x20,
        }];
        let mut packed = write_7z(&entries, 5).expect("encode");
        // Corrupt last byte of header -> NextHeaderCRC mismatch
        let last = packed.len() - 1;
        packed[last] ^= 0xFF;
        assert!(read_7z(&packed).is_err());

        // Fresh archive, corrupt StartHeaderCRC
        let mut packed2 = write_7z(&entries, 5).expect("encode");
        packed2[8] ^= 0x01;
        assert!(read_7z(&packed2).is_err());
    }

    #[test]
    fn rejects_unbounded_bool_crc_and_folder_counts() {
        let mut pos = 0usize;
        assert!(read_all_or_defined_bools(&[1], &mut pos, MAX_7Z_ENTRIES + 1).is_err());

        let mut crc_pos = 0usize;
        assert!(read_crc_list(&[1], &mut crc_pos, 4).is_err());

        // Complex coder with huge num_in (0x10_0000 = varint [0xC0, 0x00, 0x00, 0x10])
        // num_coders=1, flags=0x11 (id_len=1 + is_complex=0x10), codec=[0], num_in=0x100000
        let crafted_folder = [0x01, 0x11, 0x00, 0xE0, 0x10, 0x00, 0x00, 0x01];
        let mut folder_pos = 0usize;
        assert!(parse_folder(&crafted_folder, &mut folder_pos).is_err());
    }
}
