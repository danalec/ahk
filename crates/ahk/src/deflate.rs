//! DEFLATE (RFC 1951), read and written.
//!
//! The reader is the one the pictures of the box needed first -- a PNG
//! carries a zlib stream, and the body of a zlib stream is DEFLATE -- and
//! it is written from the description of the format rather than from the
//! source of another implementation. It lives in this crate because the
//! archive family of the AHK_H ([`crate::h::zip`]) reads the same streams,
//! and the box reads a PNG through it: there is one decoder in the tree.
//!
//! # The writer compresses
//!
//! The writer makes the three kinds of block the format defines. Level zero
//! keeps the bytes as they are (a stored block); the other levels look for
//! a match of the bytes that came before (a length and a distance), and the
//! block is written with the codes the format fixes or with codes made for
//! the block itself, whichever is shorter. The level is the one the page of
//! the fork names: zero is the lowest compression and nine the highest, and
//! the levels differ in how many places the search for a match visits, at
//! which length it stops looking for a longer one, and whether a match is
//! held back one byte when the next byte starts a longer one.
//!
//! The codes are Huffman codes, built here from the counts of the symbols
//! by the merging of the two least frequent, and no code is longer than the
//! format allows (fifteen bits, seven for the code of the code lengths): a
//! tree that is too deep is built again with every count halved, which
//! flattens it, until it fits.
//!
//! # The reader treats its input as untrusted
//!
//! A stream arrives from a file or from the memory of a script, and either
//! may be damaged or hostile. A length that runs past the end of the stream,
//! a Huffman code that cannot be built, a distance that reaches further
//! back than the output, a block kind the format does not define: each of
//! them is an error with the reason, and never a guess and never an
//! allocation the stream asked for.

use alloc::vec;
use alloc::vec::Vec;

/// The largest value a stored block can carry.
const STORED_LIMIT: usize = 0xFFFF;

/// The reason a stream could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InflateError {
    /// What went wrong, in a sentence.
    pub reason: &'static str,
}

impl core::fmt::Display for InflateError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "{}", self.reason)
    }
}

#[cfg(feature = "std")]
impl std::error::Error for InflateError {}

/// Default decompression output ceiling (256 MiB) for untrusted callers.
pub const DEFAULT_MAX_INFLATE: usize = 256 * 1024 * 1024;

/// Read a DEFLATE body with an explicit output byte ceiling.
pub fn inflate_with_limit(input: &[u8], max_output: usize) -> Result<(Vec<u8>, usize), InflateError> {
    let mut reader = Bits::new(input);
    let mut output: Vec<u8> = Vec::new();
    loop {
        let last = reader.take(1)? == 1;
        match reader.take(2)? {
            0 => a_stored_block(&mut reader, &mut output, max_output)?,
            1 => the_fixed_block(&mut reader, &mut output, max_output)?,
            2 => the_dynamic_block(&mut reader, &mut output, max_output)?,
            _ => return Err(the_reason("the block kind is not one the format defines")),
        }
        if last {
            break;
        }
    }
    reader.align();
    Ok((output, reader.bytes_read()))
}

/// Read a DEFLATE body, and answer what it holds and how many bytes it took.
///
/// The count is the one a wrapper needs: the trailer of a zlib stream and
/// of a gzip stream follow the body, and the next entry of an archive
/// follows it too.
pub fn inflate(input: &[u8]) -> Result<(Vec<u8>, usize), InflateError> {
    inflate_with_limit(input, DEFAULT_MAX_INFLATE)
}

fn check_output_room(output: &[u8], add: usize, max_output: usize) -> Result<(), InflateError> {
    match output.len().checked_add(add) {
        Some(total) if total <= max_output => Ok(()),
        _ => Err(the_reason("the inflated stream exceeds the output limit")),
    }
}

/// A block whose bytes are the output.
fn a_stored_block(
    reader: &mut Bits<'_>,
    output: &mut Vec<u8>,
    max_output: usize,
) -> Result<(), InflateError> {
    reader.align();
    let length = reader.take(16)? as usize;
    let complement = reader.take(16)? as usize;
    if length != !complement & 0xFFFF {
        return Err(the_reason(
            "the length of a stored block does not match its complement",
        ));
    }
    let bytes = reader.bytes(length)?;
    check_output_room(output, bytes.len(), max_output)?;
    output.extend_from_slice(bytes);
    Ok(())
}

/// The block whose codes are the ones the format fixes.
fn the_fixed_block(
    reader: &mut Bits<'_>,
    output: &mut Vec<u8>,
    max_output: usize,
) -> Result<(), InflateError> {
    let literals = the_fixed_literal_code();
    let distances = the_fixed_distance_code();
    the_codes(reader, output, &literals, &distances, max_output)
}

/// A block whose codes are described in the block itself.
fn the_dynamic_block(
    reader: &mut Bits<'_>,
    output: &mut Vec<u8>,
    max_output: usize,
) -> Result<(), InflateError> {
    let literals_count = reader.take(5)? as usize + 257;
    let distances_count = reader.take(5)? as usize + 1;
    let lengths_count = reader.take(4)? as usize + 4;
    if literals_count > 286 || distances_count > 30 {
        return Err(the_reason(
            "the block describes more codes than the format allows",
        ));
    }
    // The lengths of the codes of the lengths are given in the order the
    // format fixes, and not in the order of the alphabet.
    let order: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let mut lengths = [0u8; 19];
    for place in 0..lengths_count {
        lengths[order[place]] = reader.take(3)? as u8;
    }
    let length_code = Code::build(&lengths)?;
    // The lengths of the literals and of the distances, run-length coded.
    let mut all = vec![0u8; literals_count + distances_count];
    let mut place = 0;
    while place < all.len() {
        let symbol = length_code.read(reader)?;
        match symbol {
            0..=15 => {
                all[place] = symbol as u8;
                place += 1;
            }
            16 => {
                if place == 0 {
                    return Err(the_reason("a repeat of a length has nothing to repeat"));
                }
                let previous = all[place - 1];
                let count = 3 + reader.take(2)? as usize;
                if place + count > all.len() {
                    return Err(the_reason("a repeat of a length runs past the codes"));
                }
                for _ in 0..count {
                    all[place] = previous;
                    place += 1;
                }
            }
            17 => {
                let count = 3 + reader.take(3)? as usize;
                if place + count > all.len() {
                    return Err(the_reason("a run of zeros runs past the codes"));
                }
                place += count;
            }
            18 => {
                let count = 11 + reader.take(7)? as usize;
                if place + count > all.len() {
                    return Err(the_reason("a run of zeros runs past the codes"));
                }
                place += count;
            }
            _ => {
                return Err(the_reason(
                    "the block uses a length the format does not define",
                ));
            }
        }
    }
    let literals = Code::build(&all[..literals_count])?;
    let distances = Code::build(&all[literals_count..])?;
    the_codes(reader, output, &literals, &distances, max_output)
}

/// The lengths a match of a given code takes, and the extra bits it carries.
const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// Read the symbols of a block, with the codes it gave.
fn the_codes(
    reader: &mut Bits<'_>,
    output: &mut Vec<u8>,
    literals: &Code,
    distances: &Code,
    max_output: usize,
) -> Result<(), InflateError> {
    loop {
        let symbol = literals.read(reader)?;
        match symbol {
            0..=255 => {
                check_output_room(output, 1, max_output)?;
                output.push(symbol as u8);
            }
            256 => return Ok(()),
            257..=285 => {
                let index = (symbol - 257) as usize;
                let length =
                    LENGTH_BASE[index] as usize + reader.take(LENGTH_EXTRA[index])? as usize;
                let code = distances.read(reader)? as usize;
                if code >= 30 {
                    return Err(the_reason(
                        "the block names a distance the format does not define",
                    ));
                }
                let distance =
                    DISTANCE_BASE[code] as usize + reader.take(DISTANCE_EXTRA[code])? as usize;
                if distance == 0 || distance > output.len() {
                    return Err(the_reason(
                        "the match reaches further back than the output goes",
                    ));
                }
                check_output_room(output, length, max_output)?;
                // The match is copied a byte at a time on purpose: it may
                // overlap itself, and a `copy_within` of an overlapping range
                // is not the answer the format asks for.
                let start = output.len() - distance;
                for step in 0..length {
                    let byte = output[start + step];
                    output.push(byte);
                }
            }
            _ => {
                return Err(the_reason(
                    "the block names a length the format does not define",
                ));
            }
        }
    }
}

/// A Huffman code, as the canonical code the format describes.
///
/// The code is kept as the canonical lengths and the first code of each
/// length, which is the shape the format defines. Reading a symbol walks the
/// bits one at a time: the bits arrive least significant first, so the value
/// is built by appending each bit to the right, and the first length whose
/// range holds the value is the symbol.
struct Code {
    /// How many codes have each length: `counts[bits]` is the number of codes
    /// of `bits` bits.
    counts: [u16; 16],
    /// The symbols, in the order the canonical code numbers them.
    symbols: Vec<u16>,
}

impl Code {
    /// Build the canonical code of the lengths.
    fn build(lengths: &[u8]) -> Result<Code, InflateError> {
        let mut counts = [0u16; 16];
        for length in lengths {
            if *length as usize > 15 {
                return Err(the_reason("a code is longer than the format allows"));
            }
            counts[*length as usize] += 1;
        }
        counts[0] = 0;
        // The symbols, in the order of their codes: the order of the alphabet
        // within a length, and the lengths from the shortest up.
        let mut symbols = Vec::with_capacity(lengths.iter().filter(|l| **l > 0).count());
        for bits in 1..16 {
            for (symbol, length) in lengths.iter().enumerate() {
                if *length as usize == bits {
                    symbols.push(symbol as u16);
                }
            }
        }
        Ok(Code { counts, symbols })
    }

    /// Read one symbol.
    fn read(&self, reader: &mut Bits<'_>) -> Result<u16, InflateError> {
        let mut code = 0u16;
        let mut first = 0u16;
        let mut index = 0u16;
        for bits in 1..=15 {
            code |= reader.take(1)? as u16;
            let count = self.counts[bits];
            if code >= first && code - first < count {
                let place = (index + (code - first)) as usize;
                return self
                    .symbols
                    .get(place)
                    .copied()
                    .ok_or_else(|| the_reason("the stream uses a code it did not describe"));
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(the_reason("the stream uses a code it did not describe"))
    }
}

/// The code the format fixes for the literals and the lengths.
fn the_fixed_literal_code() -> Code {
    let mut lengths = [0u8; 288];
    for length in lengths.iter_mut().take(144) {
        *length = 8;
    }
    for length in lengths.iter_mut().take(256).skip(144) {
        *length = 9;
    }
    for length in lengths.iter_mut().take(280).skip(256) {
        *length = 7;
    }
    for length in lengths.iter_mut().take(288).skip(280) {
        *length = 8;
    }
    Code::build(&lengths).expect("the code of the format is a code")
}

/// The code the format fixes for the distances.
fn the_fixed_distance_code() -> Code {
    Code::build(&[5u8; 30]).expect("the code of the format is a code")
}

/// The bits of a DEFLATE stream, read from the least significant up.
struct Bits<'a> {
    bytes: &'a [u8],
    /// The byte the next bit comes from.
    at: usize,
    /// How many bits of that byte are already spent.
    spent: u32,
}

impl<'a> Bits<'a> {
    fn new(bytes: &'a [u8]) -> Bits<'a> {
        Bits {
            bytes,
            at: 0,
            spent: 0,
        }
    }

    /// Read the whole number of `count` bits, the least significant first.
    fn take(&mut self, count: u8) -> Result<u32, InflateError> {
        let mut value = 0u32;
        for place in 0..count {
            let byte = *self
                .bytes
                .get(self.at)
                .ok_or_else(|| the_reason("the stream ends before its blocks do"))?;
            let bit = (byte >> self.spent) & 1;
            value |= u32::from(bit) << place;
            self.spent += 1;
            if self.spent == 8 {
                self.spent = 0;
                self.at += 1;
            }
        }
        Ok(value)
    }

    /// Drop the bits that are left of the byte being read.
    fn align(&mut self) {
        if self.spent != 0 {
            self.spent = 0;
            self.at += 1;
        }
    }

    /// Take the bytes that follow, which must be `count` of them.
    fn bytes(&mut self, count: usize) -> Result<&'a [u8], InflateError> {
        let end = self
            .at
            .checked_add(count)
            .ok_or_else(|| the_reason("the stream asks for more bytes than it has"))?;
        let slice = self
            .bytes
            .get(self.at..end)
            .ok_or_else(|| the_reason("the stream ends before its blocks do"))?;
        self.at = end;
        Ok(slice)
    }

    /// How many bytes were read.
    fn bytes_read(&self) -> usize {
        self.at
    }
}

/// The Adler-32 of the bytes.
pub fn adler32(bytes: &[u8]) -> u32 {
    let mut first: u32 = 1;
    let mut second: u32 = 0;
    for byte in bytes {
        first = (first + u32::from(*byte)) % 65521;
        second = (second + first) % 65521;
    }
    (second << 16) | first
}

/// The reason a stream could not be read.
fn the_reason(reason: &'static str) -> InflateError {
    InflateError { reason }
}

// -- the writer ----------------------------------------------------------------

/// The shortest and the longest match the format codes.
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
/// How far back a match may reach.
const WINDOW: usize = 32768;
/// The hash of three bytes is kept in a table of this many places.
const HASH_BITS: u32 = 15;
const HASH_SIZE: usize = 1 << HASH_BITS;

/// How hard the writer looks for a match.
struct TheEffort {
    /// How many places with the same hash the search visits.
    chain: usize,
    /// The length at which the search stops looking for a longer match.
    nice: usize,
    /// Whether a match is held back when the next byte starts a longer one.
    lazy: bool,
}

/// The effort of a level of the page of the fork.
///
/// The table is the one of the fork (`LiteZip.cpp:4930-4941`, the table of
/// the configuration): the columns there are the good one, the lazy one, the
/// nice one and the chain one, and the tree keeps the last three of them --
/// the lazy one as the answer to whether a match is held back.
fn the_effort(level: u8) -> TheEffort {
    match level {
        0 => TheEffort { chain: 0, nice: 0, lazy: false },
        1 => TheEffort { chain: 4, nice: 8, lazy: true },
        2 => TheEffort { chain: 8, nice: 16, lazy: true },
        3 => TheEffort { chain: 32, nice: 32, lazy: true },
        4 => TheEffort { chain: 16, nice: 16, lazy: true },
        5 => TheEffort { chain: 32, nice: 32, lazy: true },
        6 => TheEffort { chain: 128, nice: 128, lazy: true },
        7 => TheEffort { chain: 256, nice: 128, lazy: true },
        8 => TheEffort { chain: 1024, nice: MAX_MATCH, lazy: true },
        _ => TheEffort { chain: 4096, nice: MAX_MATCH, lazy: true },
    }
}

/// A literal byte, or a match: a length and a distance.
#[derive(Clone, Copy)]
enum Token {
    Literal(u8),
    Match { length: usize, distance: usize },
}

/// Write a DEFLATE body of the bytes, at a level from 0 to 9.
pub fn deflate(input: &[u8], level: u8) -> Vec<u8> {
    let effort = the_effort(level.min(9));
    let mut writer = Writer::new();
    // The positions are numbers of four bytes, and a stream that has more
    // bytes than that is kept as it is.
    if effort.chain == 0 || input.len() >= u32::MAX as usize {
        writer.the_stored_blocks(input, true);
    } else {
        let mut matcher = Matcher::new(input, effort);
        // A block ends when it holds enough tokens that its counts describe
        // the bytes near them, and a larger archive is many blocks.
        let mut tokens: Vec<Token> = Vec::new();
        let mut from = 0usize;
        let mut at = 0usize;
        while at < input.len() {
            let token = matcher.the_token_at(at);
            // A literal is one byte, and a match is its length of them.
            if let Token::Match { length, .. } = token {
                at += length;
            } else {
                at += 1;
            }
            tokens.push(token);
            if tokens.len() >= 16384 {
                writer.the_block(&tokens, &input[from..at], false);
                tokens.clear();
                from = at;
            }
        }
        writer.the_block(&tokens, &input[from..], true);
    }
    // The last byte is completed with zeros.
    writer.align();
    writer.bytes
}

/// The places of the three bytes that start at every position of the input.
struct Matcher<'a> {
    input: &'a [u8],
    effort: TheEffort,
    /// The last position of every hash of three bytes.
    head: Vec<u32>,
    /// The position before each one that has the same hash.
    prev: Vec<u32>,
}

impl<'a> Matcher<'a> {
    fn new(input: &'a [u8], effort: TheEffort) -> Matcher<'a> {
        Matcher {
            input,
            effort,
            head: vec![u32::MAX; HASH_SIZE],
            prev: vec![u32::MAX; input.len()],
        }
    }

    fn the_hash(&self, at: usize) -> usize {
        ((u32::from(self.input[at]) << 10)
            ^ (u32::from(self.input[at + 1]) << 5)
            ^ u32::from(self.input[at + 2])) as usize
            & (HASH_SIZE - 1)
    }

    /// Remember the place of the three bytes that start here.
    fn remember(&mut self, at: usize) {
        if at + MIN_MATCH > self.input.len() {
            return;
        }
        let hash = self.the_hash(at);
        self.prev[at] = self.head[hash];
        self.head[hash] = at as u32;
    }

    /// The longest match of the bytes at `at` in the window before it, and
    /// how far back it is.
    fn the_match_at(&self, at: usize) -> Option<(usize, usize)> {
        let limit = MAX_MATCH.min(self.input.len() - at);
        if limit < MIN_MATCH {
            return None;
        }
        let mut best = MIN_MATCH - 1;
        let mut distance_of_the_best = 0;
        let mut candidate = self.head[self.the_hash(at)];
        let oldest = at.saturating_sub(WINDOW) as u32;
        let mut visited = 0;
        while candidate < at as u32 && candidate >= oldest && visited < self.effort.chain {
            let place = candidate as usize;
            // The byte after the best match says at once whether this one
            // can be longer than it.
            if self.input[place + best] == self.input[at + best] {
                let mut length = 0;
                while length < limit && self.input[place + length] == self.input[at + length] {
                    length += 1;
                }
                if length > best {
                    best = length;
                    distance_of_the_best = at - place;
                    if length >= self.effort.nice || length == limit {
                        break;
                    }
                }
            }
            candidate = self.prev[place];
            visited += 1;
        }
        (best >= MIN_MATCH).then_some((best, distance_of_the_best))
    }

    /// The token that encodes the bytes at `at`: a literal, or a match.
    ///
    /// The place is remembered after the search, so that the search does not
    /// find the bytes in themselves.
    fn the_token_at(&mut self, at: usize) -> Token {
        let found = self.the_match_at(at);
        self.remember(at);
        if self.effort.lazy
            && let Some((length, _)) = found
            && length < self.effort.nice
            && at + 1 < self.input.len()
        {
            // The next byte starts a longer match: this one is a literal.
            if self
                .the_match_at(at + 1)
                .is_some_and(|(next, _)| next > length)
            {
                return Token::Literal(self.input[at]);
            }
        }
        match found {
            Some((length, distance)) => {
                for place in at + 1..at + length {
                    self.remember(place);
                }
                Token::Match { length, distance }
            }
            None => Token::Literal(self.input[at]),
        }
    }
}

/// The bits of a stream, written from the least significant up.
struct Writer {
    bytes: Vec<u8>,
    /// The bits of the byte being written, at the bottom of it.
    held: u32,
    /// How many bits the byte being written holds.
    count: u8,
}

impl Writer {
    fn new() -> Writer {
        Writer {
            bytes: Vec::new(),
            held: 0,
            count: 0,
        }
    }

    /// Put `count` bits of `value`, the least significant first.
    fn put(&mut self, value: u32, count: u8) {
        self.held |= (value & ((1 << count) - 1)) << self.count;
        self.count += count;
        while self.count >= 8 {
            self.bytes.push(self.held as u8);
            self.held >>= 8;
            self.count -= 8;
        }
    }

    /// Put the bits of a Huffman code, the most significant first.
    fn put_the_code(&mut self, code: u16, length: u8) {
        for place in (0..length).rev() {
            self.put(u32::from((code >> place) & 1), 1);
        }
    }

    /// How many bits were written, the ones of the byte being written among
    /// them.
    fn the_bits(&self) -> usize {
        self.bytes.len() * 8 + usize::from(self.count)
    }

    /// Follow with what another writer wrote.
    fn follow(&mut self, other: Writer) {
        self.bytes.extend_from_slice(&other.bytes);
        self.put(other.held, other.count);
    }

    /// The bytes as stored blocks: the one kind of block that keeps them.
    fn the_stored_blocks(&mut self, bytes: &[u8], last: bool) {
        if bytes.is_empty() {
            // The stream has one block, and it is empty.
            self.put(u32::from(last), 1);
            self.put(0, 2);
            self.align();
            self.put(0, 16);
            self.put(0xFFFF, 16);
            return;
        }
        let mut at = 0;
        loop {
            let count = STORED_LIMIT.min(bytes.len() - at);
            let the_end = at + count == bytes.len();
            self.put(u32::from(last && the_end), 1);
            self.put(0, 2);
            self.align();
            self.put(count as u32, 16);
            self.put(u32::from(!(count as u16)), 16);
            self.bytes.extend_from_slice(&bytes[at..at + count]);
            at += count;
            if the_end {
                return;
            }
        }
    }

    /// Drop the bits that are left of the byte being written, as zeros.
    fn align(&mut self) {
        if self.count > 0 {
            self.bytes.push(self.held as u8);
            self.held = 0;
            self.count = 0;
        }
    }

    /// Write the tokens of one block, in the shortest of the three shapes
    /// the format gives: the bytes as they are, the codes the format fixes,
    /// or codes made for this block.
    fn the_block(&mut self, tokens: &[Token], bytes: &[u8], last: bool) {
        let mut stored = Writer::new();
        stored.the_stored_blocks(bytes, last);
        let mut fixed = Writer::new();
        fixed.the_header(last, 1);
        let (literal_lengths, literal_codes) = the_fixed_codes();
        fixed.put_the_tokens(
            tokens,
            &literal_lengths,
            &literal_codes,
            &[5; 30],
            &the_codes_of(&[5; 30]),
        );
        let mut own = Writer::new();
        own.the_block_in_its_own_code(tokens, last);
        let least = stored
            .the_bits()
            .min(fixed.the_bits())
            .min(own.the_bits());
        let chosen = if stored.the_bits() == least {
            stored
        } else if fixed.the_bits() == least {
            fixed
        } else {
            own
        };
        self.follow(chosen);
    }

    /// The three bits that open a block.
    fn the_header(&mut self, last: bool, kind: u32) {
        self.put(u32::from(last), 1);
        self.put(kind, 2);
    }

    /// Write the block with codes made for it: the lengths of the codes of
    /// the literals and of the distances, the lengths of the codes of those
    /// lengths, and the tokens.
    fn the_block_in_its_own_code(&mut self, tokens: &[Token], last: bool) {
        let mut literal_counts = [0u32; 286];
        let mut distance_counts = [0u32; 30];
        the_counts(tokens, &mut literal_counts, &mut distance_counts);
        let literal_lengths = the_lengths(&literal_counts, 15);
        let distance_lengths = the_lengths(&distance_counts, 15);
        let literal_codes = the_codes_of(&literal_lengths);
        let distance_codes = the_codes_of(&distance_lengths);

        let literals_count = the_last_that_is_not_zero(&literal_lengths).max(257);
        let distances_count = the_last_that_is_not_zero(&distance_lengths).max(1);
        let mut lengths = Vec::with_capacity(literals_count + distances_count);
        lengths.extend_from_slice(&literal_lengths[..literals_count]);
        lengths.extend_from_slice(&distance_lengths[..distances_count]);
        let stream = the_run_length_coding(&lengths);
        let mut counts_of_the_stream = [0u32; 19];
        for (symbol, _, _) in &stream {
            counts_of_the_stream[*symbol as usize] += 1;
        }
        let lengths_of_the_stream = the_lengths(&counts_of_the_stream, 7);
        let codes_of_the_stream = the_codes_of(&lengths_of_the_stream);

        self.the_header(last, 2);
        self.put((literals_count - 257) as u32, 5);
        self.put((distances_count - 1) as u32, 5);
        // The lengths of the codes of the lengths come in the order the
        // format fixes, and the ones that are zero at the end are left out.
        let order: [usize; 19] = [
            16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
        ];
        let mut the_code_lengths_count = 4;
        for place in (4..19).rev() {
            if lengths_of_the_stream[order[place]] != 0 {
                the_code_lengths_count = place + 1;
                break;
            }
        }
        self.put((the_code_lengths_count - 4) as u32, 4);
        for place in 0..the_code_lengths_count {
            self.put(u32::from(lengths_of_the_stream[order[place]]), 3);
        }
        for (symbol, extra, bits) in stream {
            self.put_the_code(
                codes_of_the_stream[symbol as usize],
                lengths_of_the_stream[symbol as usize],
            );
            self.put(extra, bits);
        }
        self.put_the_tokens(
            tokens,
            &literal_lengths,
            &literal_codes,
            &distance_lengths,
            &distance_codes,
        );
    }
}

/// The lengths and the codes the format fixes for every block.
fn the_fixed_codes() -> (Vec<u8>, Vec<u16>) {
    let mut lengths = vec![0u8; 288];
    lengths[0..144].fill(8);
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    lengths[280..288].fill(8);
    let codes = the_codes_of(&lengths);
    (lengths, codes)
}

/// The place of the last length that is not zero.
fn the_last_that_is_not_zero(lengths: &[u8]) -> usize {
    lengths
        .iter()
        .rposition(|length| *length != 0)
        .map_or(0, |place| place + 1)
}

/// Count the symbols of the tokens.
fn the_counts(
    tokens: &[Token],
    literal_counts: &mut [u32; 286],
    distance_counts: &mut [u32; 30],
) {
    for token in tokens {
        match *token {
            Token::Literal(byte) => literal_counts[usize::from(byte)] += 1,
            Token::Match { length, distance } => {
                literal_counts[the_length_code(length).0 as usize] += 1;
                distance_counts[the_distance_code(distance).0 as usize] += 1;
            }
        }
    }
    // The end of the block is a symbol too.
    literal_counts[256] = 1;
}

/// The symbol that codes a length, with the extra bits it carries.
///
/// The last symbol takes no extra bits: a length of 258 is its base itself.
fn the_length_code(length: usize) -> (u16, u32, u8) {
    let mut index = LENGTH_BASE.len() - 1;
    while LENGTH_BASE[index] as usize > length {
        index -= 1;
    }
    (
        257 + index as u16,
        (length - LENGTH_BASE[index] as usize) as u32,
        LENGTH_EXTRA[index],
    )
}

/// The symbol that codes a distance, with the extra bits it carries.
fn the_distance_code(distance: usize) -> (u16, u32, u8) {
    let mut index = DISTANCE_BASE.len() - 1;
    while DISTANCE_BASE[index] as usize > distance {
        index -= 1;
    }
    (
        index as u16,
        (distance - DISTANCE_BASE[index] as usize) as u32,
        DISTANCE_EXTRA[index],
    )
}

impl Writer {
    /// Put the tokens, and the end of the block.
    fn put_the_tokens(
        &mut self,
        tokens: &[Token],
        literal_lengths: &[u8],
        literal_codes: &[u16],
        distance_lengths: &[u8],
        distance_codes: &[u16],
    ) {
        for token in tokens {
            match *token {
                Token::Literal(byte) => {
                    let symbol = usize::from(byte);
                    self.put_the_code(literal_codes[symbol], literal_lengths[symbol]);
                }
                Token::Match { length, distance } => {
                    let (symbol, extra, bits) = the_length_code(length);
                    self.put_the_code(
                        literal_codes[usize::from(symbol)],
                        literal_lengths[usize::from(symbol)],
                    );
                    self.put(extra, bits);
                    let (symbol, extra, bits) = the_distance_code(distance);
                    self.put_the_code(
                        distance_codes[usize::from(symbol)],
                        distance_lengths[usize::from(symbol)],
                    );
                    self.put(extra, bits);
                }
            }
        }
        self.put_the_code(literal_codes[256], literal_lengths[256]);
    }
}

/// The lengths of the code of every symbol of an alphabet, from how often
/// the symbol occurs, and none of them longer than `limit`.
///
/// The tree of the code is made by the merging of the two symbols of the
/// least count, over and over, and the depth of a leaf is its length. A
/// tree that is deeper than the limit is made again with every count
/// halved and kept at one: the symbols that occur stay in the tree, and the
/// tree of equal counts is balanced -- nine deep for the 288 symbols of the
/// literals -- so the lengths fit in the end.
fn the_lengths(counts: &[u32], limit: u8) -> Vec<u8> {
    let mut counts = counts.to_vec();
    loop {
        let lengths = the_lengths_of_the_tree(&counts);
        if lengths.iter().all(|length| *length <= limit) {
            return lengths;
        }
        for count in counts.iter_mut().filter(|count| **count > 0) {
            *count = (*count >> 1) | 1;
        }
    }
}

/// The depths of the leaves of the tree of the counts.
fn the_lengths_of_the_tree(counts: &[u32]) -> Vec<u8> {
    let leaves = counts.len();
    // Every node is a leaf or the sum of two nodes: its parent is the node
    // made of it and of another one.
    let mut parent = vec![usize::MAX; leaves * 2];
    let mut weight: Vec<u64> = counts.iter().map(|count| u64::from(*count)).collect();
    weight.resize(leaves * 2, 0);
    let mut alive: Vec<usize> = (0..leaves).filter(|&place| counts[place] > 0).collect();
    let mut nodes = leaves;
    while alive.len() > 1 {
        // The two of the least weight: the lower place wins a tie.
        let first = the_least(&alive, &weight);
        let one = alive.swap_remove(first);
        let second = the_least(&alive, &weight);
        let other = alive[second];
        parent[one] = nodes;
        parent[other] = nodes;
        weight[nodes] = weight[one] + weight[other];
        alive[second] = nodes;
        nodes += 1;
    }
    (0..leaves)
        .map(|leaf| {
            if counts[leaf] == 0 {
                return 0;
            }
            let mut depth = 0u8;
            let mut node = leaf;
            while parent[node] != usize::MAX {
                depth += 1;
                node = parent[node];
            }
            // A symbol alone has a code of one bit: the format lets a code
            // of one symbol stand incomplete.
            depth.max(1)
        })
        .collect()
}

/// The place, in `alive`, of the node of the least weight.
fn the_least(alive: &[usize], weight: &[u64]) -> usize {
    let mut least = 0;
    for place in 1..alive.len() {
        if weight[alive[place]] < weight[alive[least]] {
            least = place;
        }
    }
    least
}

/// The canonical codes of the lengths: the codes of a length follow the
/// codes of the length before, and the symbols of one length are numbered
/// in the order of the alphabet.
fn the_codes_of(lengths: &[u8]) -> Vec<u16> {
    let mut counts = [0u16; 16];
    for length in lengths {
        counts[usize::from(*length)] += 1;
    }
    counts[0] = 0;
    let mut next = [0u16; 16];
    let mut code = 0u16;
    for bits in 1..16 {
        code = (code + counts[bits - 1]) << 1;
        next[bits] = code;
    }
    lengths
        .iter()
        .map(|length| {
            let bits = usize::from(*length);
            if bits == 0 {
                return 0;
            }
            let code = next[bits];
            next[bits] += 1;
            code
        })
        .collect()
}

/// The lengths as the stream of the code lengths: a length that repeats
/// repeats through the symbols 16, 17 and 18, and the answer is the symbol,
/// the value of its extra bits and how many there are.
fn the_run_length_coding(lengths: &[u8]) -> Vec<(u16, u32, u8)> {
    let mut stream = Vec::new();
    let mut at = 0;
    while at < lengths.len() {
        let value = lengths[at];
        let mut run = 1;
        while at + run < lengths.len() && lengths[at + run] == value {
            run += 1;
        }
        if value == 0 {
            let mut left = run;
            while left >= 11 {
                let count = left.min(138);
                stream.push((18, (count - 11) as u32, 7));
                left -= count;
            }
            if left >= 3 {
                stream.push((17, (left - 3) as u32, 3));
                left = 0;
            }
            stream.extend(core::iter::repeat_n((0, 0, 0), left));
        } else {
            stream.push((u16::from(value), 0, 0));
            let mut left = run - 1;
            while left >= 3 {
                let count = left.min(6);
                stream.push((16, (count - 3) as u32, 2));
                left -= count;
            }
            stream.extend(core::iter::repeat_n((u16::from(value), 0, 0), left));
        }
        at += run;
    }
    stream
}

#[cfg(test)]
mod tests {
    use super::{adler32, deflate, inflate};
    use alloc::vec;
    use alloc::vec::Vec;

    /// A text everyone knows: the Adler-32 of "abc" is the value the
    /// standard publishes.
    #[test]
    fn the_check_of_the_standard_is_the_one_it_publishes() {
        assert_eq!(adler32(b"abc"), 0x024D_0127);
    }

    /// A text of the box, the one the pictures of a PNG are made of: a
    /// generator of numbers that look like nothing, so that no byte of it
    /// is a match of another.
    fn the_irregular(count: usize) -> Vec<u8> {
        let mut state = 0x1234_5678u32;
        (0..count)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect()
    }

    /// The streams of another implementation: zlib wrote each body, and the
    /// text is what it holds. The bodies cover the three kinds of block, a
    /// length of 258 and a distance that is not one.
    fn the_streams_of_zlib() -> Vec<(Vec<u8>, Vec<u8>)> {
        let text: Vec<u8> = b"the quick brown fox jumps over the lazy dog. "
            .iter()
            .copied()
            .cycle()
            .take(900)
            .collect();
        let mut repeated = vec![b'a'; 1000];
        repeated.extend(vec![b'b'; 300]);
        repeated.extend(vec![b'a'; 500]);
        vec![
            (
                vec![
                    0x2B, 0xC9, 0x48, 0x55, 0x28, 0x2C, 0xCD, 0x4C, 0xCE, 0x56, 0x48, 0x2A, 0xCA,
                    0x2F, 0xCF, 0x53, 0x48, 0xCB, 0xAF, 0x50, 0xC8, 0x2A, 0xCD, 0x2D, 0x28, 0x56,
                    0xC8, 0x2F, 0x4B, 0x2D, 0x52, 0x28, 0x01, 0x4A, 0xE7, 0x24, 0x56, 0x55, 0x2A,
                    0xA4, 0xE4, 0xA7, 0xEB, 0x81, 0x79, 0xA3, 0x8A, 0x47, 0x15, 0x8F, 0x2A, 0xA6,
                    0xAA, 0x62, 0x00,
                ],
                text,
            ),
            (
                vec![0xCB, 0x48, 0xCD, 0xC9, 0xC9, 0x57, 0xC8, 0x40, 0x27, 0x01],
                b"hello hello hello hello".to_vec(),
            ),
            (
                vec![0x4B, 0x4C, 0x1C, 0x05, 0xA3, 0x60, 0x14, 0x0C, 0x77, 0x90, 0x34, 0x0A, 0x88,
                    0x06, 0xA3, 0xA9, 0x65, 0xE4, 0x01, 0x00],
                repeated,
            ),
        ]
    }

    /// The streams of the format are read, and the count of their bytes is
    /// the one a wrapper needs: the body of "hello" is the first ten bytes
    /// of the zlib stream every PNG carries after its two-byte header.
    #[test]
    fn a_stream_of_another_implementation_is_read() {
        for (body, text) in the_streams_of_zlib() {
            let (output, used) = inflate(&body).expect("the stream is read");
            assert_eq!(output, text);
            assert_eq!(used, body.len(), "the count of the bytes of the body");
        }
    }

    /// A text is written and read back at every level, and what comes back
    /// is the text: the empty text, one byte, a text with matches of every
    /// length, bytes that match nothing, a text of more than one stored
    /// block, and a text of many blocks.
    #[test]
    fn a_text_is_written_and_read_back_at_every_level() {
        let mut texts = the_streams_of_zlib().into_iter().map(|(_, text)| text).collect::<Vec<_>>();
        texts.push(Vec::new());
        texts.push(b"a".to_vec());
        texts.push(the_irregular(70000));
        let mut mixed = the_irregular(1000);
        for _ in 0..200 {
            let head = mixed[..700].to_vec();
            mixed.extend_from_slice(&head);
            mixed.extend_from_slice(&the_irregular(300));
        }
        texts.push(mixed);
        for text in &texts {
            for level in 0..=9 {
                let written = deflate(text, level);
                let (back, used) = inflate(&written).unwrap_or_else(|reason| {
                    panic!(
                        "the stream of the tree is not read at the level {level} of a text of {} bytes: {reason:?}",
                        text.len()
                    )
                });
                assert_eq!(back, *text, "a text of {} bytes at the level {level}", text.len());
                assert_eq!(used, written.len());
            }
        }
    }

    /// Level zero keeps the bytes: the block is a stored one, and the five
    /// bytes of its header say five bytes follow.
    #[test]
    fn level_zero_keeps_the_bytes() {
        assert_eq!(
            deflate(b"hello", 0),
            [0x01, 0x05, 0x00, 0xFA, 0xFF, b'h', b'e', b'l', b'l', b'o']
        );
    }

    /// The levels are told apart by the size: level zero is the bytes and
    /// five bytes of header, the first level compresses a text that has
    /// matches, the highest level makes the shortest stream of a text whose
    /// matches are found by visiting many places, and no level makes the
    /// irregular bytes much longer.
    #[test]
    fn the_levels_are_told_apart_by_the_size() {
        let text = &the_streams_of_zlib()[0].1;
        let sizes: Vec<usize> = (1..=9).map(|level| deflate(text, level).len()).collect();
        assert_eq!(deflate(text, 0).len(), text.len() + 5, "the stored block of level zero");
        assert!(sizes[8] < 100, "the sizes are {sizes:?}");

        let mut the_hard_one = the_irregular(600);
        for _ in 0..400 {
            // A match of forty bytes at a distance that changes every time,
            // among bytes that match nothing.
            let at = the_hard_one.len() % 500;
            let found = the_hard_one[at..at + 40].to_vec();
            the_hard_one.extend_from_slice(&found);
            the_hard_one.extend_from_slice(&the_irregular(3));
        }
        let sizes: Vec<usize> = (1..=9).map(|level| deflate(&the_hard_one, level).len()).collect();
        assert!(
            sizes[0] > sizes[8],
            "the lowest level makes the longest stream: {sizes:?}"
        );

        let irregular = the_irregular(70000);
        assert!(deflate(&irregular, 9).len() <= irregular.len() + 40);
    }

    /// A stream that was damaged is refused rather than read as something.
    #[test]
    fn a_stream_that_was_damaged_is_refused() {
        let written = deflate(b"the bytes of a picture, and of another one", 9);
        for place in [written.len() - 1, written.len() / 2] {
            let mut damaged = written.clone();
            damaged[place] ^= 0xFF;
            // A damaged code may still be a code: then the stream ends
            // before its end-of-block, or the count is wrong, or the text is
            // not the text -- and it is never the text read to its end.
            if let Ok((back, used)) = inflate(&damaged) {
                assert!(
                    back != b"the bytes of a picture, and of another one" || used != written.len()
                );
            }
        }
        assert!(inflate(&[0x07]).is_err(), "a block of a kind the format does not define");
        assert!(inflate(&[0x01, 0x05, 0x00, 0x00, 0x00]).is_err(), "the complement does not match");
    }

    /// The effort of a level is the one of the table of the fork
    /// (`LiteZip.cpp:4930-4941`): the chain and the nice one of every level,
    /// and the lazy one of every level but the first.
    #[test]
    fn the_effort_of_a_level_is_the_one_of_the_fork() {
        use super::the_effort;
        assert_eq!(the_effort(0).chain, 0, "the level zero keeps the bytes");
        assert_eq!(the_effort(1).chain, 4);
        assert_eq!(the_effort(1).nice, 8);
        assert!(the_effort(1).lazy);
        assert_eq!(the_effort(4).nice, 16);
        assert_eq!(the_effort(4).chain, 16);
        assert_eq!(the_effort(6).chain, 128);
        assert_eq!(the_effort(6).nice, 128);
        assert_eq!(the_effort(7).chain, 256);
        assert_eq!(the_effort(8).chain, 1024);
        assert_eq!(the_effort(9).chain, 4096);
        assert_eq!(the_effort(9).nice, 258);
    }

    #[test]
    fn inflate_with_limit_rejects_zip_bomb_before_huge_allocation() {
        let payload = vec![0u8; 2 * 1024 * 1024];
        let compressed = deflate(&payload, 9);
        assert!(compressed.len() < 16 * 1024);
        let err = super::inflate_with_limit(&compressed, 64 * 1024)
            .expect_err("compressed stream exceeding max_output must fail");
        assert!(err.reason.contains("output limit"));
    }
}
