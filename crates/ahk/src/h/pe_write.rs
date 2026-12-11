//! Clean-room `no_std` PE32+ resource-only DLL builder.
//!
//! Emits a minimal, spec-compliant 1024-byte PE32+ DLL containing a single
//! `.rsrc` section with an empty `IMAGE_RESOURCE_DIRECTORY`. Windows
//! `LoadLibraryExW(..., LOAD_LIBRARY_AS_DATAFILE)` and `BeginUpdateResourceW`
//! accept this image directly, and it serves both AHK_H `ResDllCreate(Path)`
//! and the pure-Rust PE foundation of `docs/design/ahk2exe-design.md`.

use alloc::vec;
use alloc::vec::Vec;

/// Total size of the minimal PE32+ resource-only DLL image: 512 bytes of
/// aligned headers plus one 512-byte `.rsrc` section.
pub const MINIMAL_RESOURCE_DLL_SIZE: usize = 0x400;

/// File offset of the PE signature (`e_lfanew`).
const PE_HEADER_OFFSET: usize = 0x80;

/// Size of the PE32+ optional header (standard + Windows-specific + 16 data
/// directories).
const OPTIONAL_HEADER_SIZE: u16 = 0xF0;

/// Standard section alignment (4 KiB).
const SECTION_ALIGNMENT: u32 = 0x1000;

/// Standard file alignment (512 bytes).
const FILE_ALIGNMENT: u32 = 0x200;

/// Size of an empty `IMAGE_RESOURCE_DIRECTORY` header (16 bytes).
const EMPTY_RESOURCE_DIR_SIZE: u32 = 0x10;

/// Write a little-endian `u16` at `offset`.
fn put_u16(buf: &mut [u8], offset: usize, value: u16) {
    buf[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

/// Write a little-endian `u32` at `offset`.
fn put_u32(buf: &mut [u8], offset: usize, value: u32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Write a little-endian `u64` at `offset`.
fn put_u64(buf: &mut [u8], offset: usize, value: u64) {
    buf[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

/// Build a minimal valid PE32+ resource-only DLL image (`1024` bytes).
///
/// Layout:
/// - `0x000..0x040`: MS-DOS header (`MZ`, `e_lfanew = 0x80`)
/// - `0x080..0x084`: PE signature (`"PE\0\0"`)
/// - `0x084..0x098`: COFF file header (`AMD64`, 1 section, `DLL`)
/// - `0x098..0x188`: PE32+ optional header (`DataDirectory[2]` -> `.rsrc`)
/// - `0x188..0x1B0`: `.rsrc` section header
/// - `0x200..0x400`: `.rsrc` section data (empty 16-byte resource directory,
///   zero-padded to `FileAlignment`)
pub fn minimal_resource_dll() -> Vec<u8> {
    let mut image = vec![0u8; MINIMAL_RESOURCE_DLL_SIZE];

    // --- MS-DOS header (IMAGE_DOS_HEADER) ---
    put_u16(&mut image, 0x00, 0x5A4D); // e_magic = "MZ"
    put_u16(&mut image, 0x02, 0x0090); // e_cblp
    put_u16(&mut image, 0x04, 0x0003); // e_cp
    put_u16(&mut image, 0x08, 0x0004); // e_cparhdr
    put_u16(&mut image, 0x0C, 0xFFFF); // e_maxalloc
    put_u16(&mut image, 0x10, 0x00B8); // e_sp
    put_u16(&mut image, 0x18, 0x0040); // e_lfarlc
    put_u32(&mut image, 0x3C, PE_HEADER_OFFSET as u32); // e_lfanew

    // --- PE signature ---
    image[PE_HEADER_OFFSET..PE_HEADER_OFFSET + 4].copy_from_slice(b"PE\0\0");

    // --- COFF file header (IMAGE_FILE_HEADER at 0x84..0x98) ---
    let coff = PE_HEADER_OFFSET + 4;
    put_u16(&mut image, coff, 0x8664); // Machine = IMAGE_FILE_MACHINE_AMD64
    put_u16(&mut image, coff + 2, 1); // NumberOfSections = 1 (.rsrc)
    put_u16(&mut image, coff + 16, OPTIONAL_HEADER_SIZE); // SizeOfOptionalHeader = 0xF0
    // Characteristics: EXECUTABLE_IMAGE (0x0002) | LARGE_ADDRESS_AWARE (0x0020) | DLL (0x2000)
    put_u16(&mut image, coff + 18, 0x2022);

    // --- PE32+ optional header (IMAGE_OPTIONAL_HEADER64 at 0x98..0x188) ---
    let opt = coff + 20;
    put_u16(&mut image, opt, 0x020B); // Magic = IMAGE_NT_OPTIONAL_HDR64_MAGIC
    image[opt + 2] = 14; // MajorLinkerVersion
    put_u32(&mut image, opt + 8, FILE_ALIGNMENT); // SizeOfInitializedData
    put_u64(&mut image, opt + 24, 0x0000_0001_8000_0000); // ImageBase
    put_u32(&mut image, opt + 32, SECTION_ALIGNMENT); // SectionAlignment
    put_u32(&mut image, opt + 36, FILE_ALIGNMENT); // FileAlignment
    put_u16(&mut image, opt + 40, 6); // MajorOperatingSystemVersion
    put_u16(&mut image, opt + 48, 6); // MajorSubsystemVersion
    put_u32(&mut image, opt + 56, SECTION_ALIGNMENT * 2); // SizeOfImage (0x2000)
    put_u32(&mut image, opt + 60, FILE_ALIGNMENT); // SizeOfHeaders (0x200)
    put_u16(&mut image, opt + 68, 3); // Subsystem = IMAGE_SUBSYSTEM_WINDOWS_CUI
    // DllCharacteristics: HIGH_ENTROPY_VA (0x0020) | DYNAMIC_BASE (0x0040)
    //                   | NX_COMPAT (0x0100) | NO_SEH (0x0400)
    put_u16(&mut image, opt + 70, 0x0560);
    put_u64(&mut image, opt + 72, 0x0010_0000); // SizeOfStackReserve
    put_u64(&mut image, opt + 80, 0x0000_1000); // SizeOfStackCommit
    put_u64(&mut image, opt + 88, 0x0010_0000); // SizeOfHeapReserve
    put_u64(&mut image, opt + 96, 0x0000_1000); // SizeOfHeapCommit
    put_u32(&mut image, opt + 108, 16); // NumberOfRvaAndSizes

    // DataDirectory[2] = IMAGE_DIRECTORY_ENTRY_RESOURCE (at opt + 112 + 2*8 = 0x118)
    let rsrc_dir = opt + 112 + 2 * 8;
    put_u32(&mut image, rsrc_dir, SECTION_ALIGNMENT); // VirtualAddress = 0x1000
    put_u32(&mut image, rsrc_dir + 4, EMPTY_RESOURCE_DIR_SIZE); // Size = 0x10

    // --- Section header #0: `.rsrc` (IMAGE_SECTION_HEADER at 0x188..0x1B0) ---
    let sec = opt + OPTIONAL_HEADER_SIZE as usize;
    image[sec..sec + 8].copy_from_slice(b".rsrc\0\0\0");
    put_u32(&mut image, sec + 8, EMPTY_RESOURCE_DIR_SIZE); // VirtualSize = 0x10
    put_u32(&mut image, sec + 12, SECTION_ALIGNMENT); // VirtualAddress = 0x1000
    put_u32(&mut image, sec + 16, FILE_ALIGNMENT); // SizeOfRawData = 0x200
    put_u32(&mut image, sec + 20, FILE_ALIGNMENT); // PointerToRawData = 0x200
    // Characteristics: IMAGE_SCN_CNT_INITIALIZED_DATA (0x40) | IMAGE_SCN_MEM_READ (0x4000_0000)
    put_u32(&mut image, sec + 36, 0x4000_0040);

    // 0x200..0x210 is already zeroed (empty IMAGE_RESOURCE_DIRECTORY: 0 named, 0 ID entries).
    image
}

/// Quick structural check that `bytes` carries a valid DOS + PE signature and
/// fits the declared COFF + optional header.
pub fn is_valid_pe_header(bytes: &[u8]) -> bool {
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return false;
    }
    let pe_offset = u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    if pe_offset + 24 > bytes.len() || &bytes[pe_offset..pe_offset + 4] != b"PE\0\0" {
        return false;
    }
    let opt_size =
        u16::from_le_bytes([bytes[pe_offset + 20], bytes[pe_offset + 21]]) as usize;
    pe_offset + 24 + opt_size <= bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_u16(buf: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([buf[offset], buf[offset + 1]])
    }

    fn read_u32(buf: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes([
            buf[offset],
            buf[offset + 1],
            buf[offset + 2],
            buf[offset + 3],
        ])
    }

    #[test]
    fn minimal_resource_dll_has_valid_pe32_plus_layout() {
        let dll = minimal_resource_dll();
        assert_eq!(dll.len(), MINIMAL_RESOURCE_DLL_SIZE);
        assert!(is_valid_pe_header(&dll));

        // DOS header
        assert_eq!(&dll[0..2], b"MZ");
        assert_eq!(read_u32(&dll, 0x3C), 0x80);

        // PE + COFF header
        assert_eq!(&dll[0x80..0x84], b"PE\0\0");
        assert_eq!(read_u16(&dll, 0x84), 0x8664); // AMD64
        assert_eq!(read_u16(&dll, 0x86), 1); // 1 section
        assert_eq!(read_u16(&dll, 0x94), 0xF0); // PE32+ optional header size
        assert_ne!(read_u16(&dll, 0x96) & 0x2000, 0); // IMAGE_FILE_DLL

        // PE32+ optional header + Resource DataDirectory
        assert_eq!(read_u16(&dll, 0x98), 0x020B);
        assert_eq!(read_u32(&dll, 0xD0), 0x2000); // SizeOfImage
        assert_eq!(read_u32(&dll, 0xD4), 0x200); // SizeOfHeaders
        assert_eq!(read_u32(&dll, 0x104), 16); // NumberOfRvaAndSizes
        assert_eq!(read_u32(&dll, 0x118), 0x1000); // Resource RVA
        assert_eq!(read_u32(&dll, 0x11C), 0x10); // Resource Size

        // .rsrc section header
        assert_eq!(&dll[0x188..0x190], b".rsrc\0\0\0");
        assert_eq!(read_u32(&dll, 0x190), 0x10); // VirtualSize
        assert_eq!(read_u32(&dll, 0x194), 0x1000); // VirtualAddress
        assert_eq!(read_u32(&dll, 0x198), 0x200); // SizeOfRawData
        assert_eq!(read_u32(&dll, 0x19C), 0x200); // PointerToRawData

        // Empty IMAGE_RESOURCE_DIRECTORY at file offset 0x200
        assert!(dll[0x200..0x210].iter().all(|&b| b == 0));
    }

    #[test]
    fn is_valid_pe_header_rejects_invalid_bytes() {
        assert!(!is_valid_pe_header(&[]));
        assert!(!is_valid_pe_header(b"ELF\x7f"));
        let mut bad = minimal_resource_dll();
        bad[0x80] = b'X';
        assert!(!is_valid_pe_header(&bad));
    }
}
