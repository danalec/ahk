//! The zlib stream of a PNG, read and written.
//!
//! The image data of a PNG is a zlib stream (RFC 1950): a two-byte header, a
//! DEFLATE body (RFC 1951) and a four-byte Adler-32 trailer. The body is read
//! and written by [`ahk::deflate`], which is the one DEFLATE of the tree --
//! the archive family of the AHK_H reads the same streams -- and this module
//! is the wrapper of the PNG around it.
//!
//! # Why the writer of a PNG does not compress
//!
//! The stream the box writes for a PNG is made of *stored* blocks -- the one
//! block kind that carries its bytes as they are. A stored block is a valid
//! DEFLATE block, and a zlib stream of stored blocks is a valid zlib stream,
//! so every decoder reads it. What it costs is size, and the size is bounded
//! by the screen: a 1920×1080 capture is about six megabytes the way a
//! screenshot is six megabytes of pixels.
//!
//! # The reader treats its input as untrusted
//!
//! A PNG arrives from a file, and the file may be damaged or hostile. The
//! reader of the body refuses each damage with the reason, and never guesses
//! and never allocates what the file asked for; this module checks the header
//! and the checksum of the wrapper the same way.

pub use ahk::deflate::InflateError;
use ahk::deflate::{adler32, inflate};

/// Read a zlib stream: the header, the DEFLATE body and the trailer.
pub fn decompress(stream: &[u8]) -> Result<Vec<u8>, InflateError> {
    if stream.len() < 2 {
        return Err(the_reason("the stream is shorter than the header of zlib"));
    }
    let (cmf, flg) = (stream[0], stream[1]);
    // The method is eight: DEFLATE, and there is no other.
    if cmf & 0x0F != 8 {
        return Err(the_reason("the compression method is not deflate"));
    }
    // The window is at most seven, and the two header bytes are a multiple of
    // thirty-one: that is the check the format prescribes.
    if cmf >> 4 > 7 {
        return Err(the_reason(
            "the window of the stream is larger than zlib allows",
        ));
    }
    if (u16::from(cmf) * 256 + u16::from(flg)) % 31 != 0 {
        return Err(the_reason("the header of the stream does not check"));
    }
    if flg & 0x20 != 0 {
        return Err(the_reason(
            "the stream names a dictionary, which a PNG does not carry",
        ));
    }
    let body = &stream[2..];
    let (output, used) = inflate(body)?;
    // The trailer is the Adler-32 of what was read, and it is part of the
    // stream (RFC 1950): a stream without it is not a stream of zlib, and
    // one that carries another one is a stream that was damaged on its way
    // here.
    if used + 4 > body.len() {
        return Err(the_reason("the stream has no checksum of its bytes"));
    }
    let stored =
        u32::from_be_bytes([body[used], body[used + 1], body[used + 2], body[used + 3]]);
    if stored != adler32(&output) {
        return Err(the_reason(
            "the checksum of the stream is not the one of its bytes",
        ));
    }
    Ok(output)
}

/// Write a zlib stream of stored blocks.
pub fn compress(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + bytes.len() / 0xFFFF * 5 + 16);
    // The header: deflate, a window of thirty-two thousand, and the check the
    // format asks for. The level bits are zero, which is what a stored block
    // says.
    out.push(0x78);
    out.push(0x01);
    // Level zero of the writer keeps the bytes as they are.
    out.extend_from_slice(&ahk::deflate::deflate(bytes, 0));
    out.extend_from_slice(&adler32(bytes).to_be_bytes());
    out
}

/// The reason a stream could not be read.
fn the_reason(reason: &'static str) -> InflateError {
    InflateError { reason }
}

#[cfg(test)]
mod tests {
    use super::{adler32, compress, decompress};

    /// A stream is the one of a text everyone knows: the Adler-32 of "abc" is
    /// the value the standard publishes.
    #[test]
    fn the_check_of_the_standard_is_the_one_it_publishes() {
        assert_eq!(adler32(b"abc"), 0x024D_0127);
    }

    /// A text is written and read back, and what comes back is the text.
    #[test]
    fn a_text_is_written_and_read_back() {
        for text in [&b""[..], b"a", b"hello, world", &[0u8; 70000][..]] {
            let stream = compress(text);
            let back = decompress(&stream).expect("the stream is read");
            assert_eq!(back, text, "a text of {} bytes", text.len());
        }
    }

    /// The stream of the format is read: `deflate` of "hello" is the five
    /// bytes of the text after the two bytes of the header, and that is the
    /// stream every PNG carries.
    #[test]
    fn a_stream_of_the_format_is_read() {
        // The zlib stream of "hello", written by another implementation.
        let stream = [
            0x78, 0x9C, 0xCB, 0x48, 0xCD, 0xC9, 0xC9, 0x07, 0x00, 0x06, 0x2C, 0x02, 0x15,
        ];
        assert_eq!(decompress(&stream).expect("the stream is read"), b"hello");
    }

    /// A stream that is too short is refused, with the reason.
    #[test]
    fn a_stream_that_is_too_short_is_refused() {
        assert!(decompress(&[0x78]).is_err());
    }

    /// The header is checked, the way the format says.
    #[test]
    fn a_header_that_does_not_check_is_refused() {
        assert!(decompress(&[0x79, 0x9C, 0x00, 0x00]).is_err());
    }

    /// A stream that was damaged is refused rather than read as something.
    #[test]
    fn a_stream_that_was_damaged_is_refused() {
        let mut stream = compress(b"the bytes of a picture");
        let last = stream.len() - 1;
        stream[last] ^= 0xFF;
        assert!(decompress(&stream).is_err());
    }

    /// The checksum of the bytes is part of the stream (RFC 1950), and a
    /// stream without it is not a stream of zlib.
    #[test]
    fn a_stream_without_its_checksum_is_refused() {
        let stream = compress(b"the bytes of a picture");
        let without = &stream[..stream.len() - 4];
        assert!(
            decompress(without).is_err(),
            "the stream has no checksum of its bytes"
        );
        // A stream of two bytes is not one either.
        assert!(decompress(&stream[..2]).is_err());
    }
}
