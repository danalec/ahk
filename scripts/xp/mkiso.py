"""Lab CD image builder: a minimal ISO9660 image containing run files.

The lab host does not have `mkisofs`, and the XP virtual disk is too small for
the tree binary. A virtual CD is the cleanest transfer path: the hypervisor
swaps the D: drive media for this image, and the guest copies the files from
the disc onto its own disk.

This builds plain ISO9660 without Joliet or Rock Ridge: filenames follow 8.3
rules, which Windows XP reads directly without extensions.
"""

import struct
import sys

SECTOR = 2048
ZERO = bytes([0])


def both_endian16(value):
    return struct.pack("<H", value) + struct.pack(">H", value)


def both_endian32(value):
    return struct.pack("<I", value) + struct.pack(">I", value)


def the_date():
    """Current timestamp in 7-byte ISO9660 directory-record format."""
    import datetime

    now = datetime.datetime.now()
    return struct.pack(
        "<BBBBBBB",
        now.year - 1900,
        now.month,
        now.day,
        now.hour,
        now.minute,
        now.second,
        0,
    )


def the_record(identifier, extent, length, is_directory):
    """Build one ISO9660 directory record for a file or directory."""
    padded = identifier + (ZERO if len(identifier) % 2 == 0 else b"")
    flags = 0x02 if is_directory else 0x00
    return (
        struct.pack("<B", 33 + len(padded))
        + ZERO
        + both_endian32(extent)
        + both_endian32(length)
        + the_date()
        + struct.pack("<BB", flags, 0)
        + ZERO
        + both_endian16(1)
        + struct.pack("<B", len(identifier))
        + identifier
        + (ZERO if len(identifier) % 2 == 0 else b"")
    )


def build(path, files):
    """Assemble an ISO9660 image from the given `(name_8_3, data)` pairs."""
    contents = []
    for name, data in files:
        if len(data) % SECTOR:
            data = data + ZERO * (SECTOR - len(data) % SECTOR)
        contents.append((name, data, len(data)))

    # Layout: 16 system sectors, primary volume descriptor, terminator,
    # little-endian and big-endian path tables, and the root directory.
    first = 16
    pvd = first
    terminator = first + 1
    path_table_l = first + 2
    path_table_m = first + 3
    root = first + 4
    first_file = first + 5

    # Path tables contain only the root directory.
    path_l = struct.pack("<B", 1) + ZERO + struct.pack("<I", root) + struct.pack("<H", 1)
    if len(path_l) % 2:
        path_l += ZERO
    path_m = struct.pack(">B", 1) + ZERO + struct.pack(">I", root) + struct.pack(">H", 1)
    if len(path_m) % 2:
        path_m += ZERO

    # Sector allocation for each file.
    locations = []
    sector = first_file
    for name, data, size in contents:
        locations.append((name, sector, size, data))
        sector += len(data) // SECTOR

    total = sector

    # Root directory records: `.` and `..` come first (root is its own parent).
    records = the_record(ZERO, root, SECTOR, True)
    records += the_record(bytes([1]), root, SECTOR, True)

    # File records.
    for name, extent, size, _data in locations:
        records += the_record(name.upper().encode("ascii"), extent, size, False)

    # Root self-record (copied into the primary volume descriptor).
    records += the_record(ZERO, root, SECTOR, True)

    # Primary volume descriptor.
    pvd_bytes = bytearray(SECTOR)
    pvd_bytes[0] = 1
    pvd_bytes[1:6] = b"CD001"
    pvd_bytes[6] = 1
    pvd_bytes[8:40] = b"AHK LAB".ljust(32, b" ")
    pvd_bytes[40:72] = b"AHKLAB".ljust(32, b" ")
    pvd_bytes[80:88] = both_endian32(total)
    pvd_bytes[120:124] = both_endian16(1)
    pvd_bytes[124:128] = both_endian16(1)
    pvd_bytes[128:132] = both_endian16(SECTOR)
    pvd_bytes[132:140] = both_endian32(len(path_l))
    pvd_bytes[140:144] = struct.pack("<I", path_table_l)
    pvd_bytes[148:152] = struct.pack(">I", path_table_m)
    # Root directory entry embedded inside the primary volume descriptor.
    pvd_bytes[156:156 + 34] = records[-34:]
    pvd_bytes[881] = 1

    # Volume descriptor set terminator.
    end_bytes = bytearray(SECTOR)
    end_bytes[0] = 0xFF
    end_bytes[1:6] = b"CD001"
    end_bytes[6] = 1

    image = bytearray(total * SECTOR)
    image[pvd * SECTOR:(pvd + 1) * SECTOR] = pvd_bytes
    image[terminator * SECTOR:(terminator + 1) * SECTOR] = end_bytes
    image[path_table_l * SECTOR:path_table_l * SECTOR + len(path_l)] = path_l
    image[path_table_m * SECTOR:path_table_m * SECTOR + len(path_m)] = path_m
    image[root * SECTOR:root * SECTOR + len(records)] = records
    for _name, extent, _size, data in locations:
        image[extent * SECTOR:extent * SECTOR + len(data)] = data

    with open(path, "wb") as handle:
        handle.write(image)
    return path


def main():
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    output = sys.argv[1]
    files = []
    for filepath in sys.argv[2:]:
        with open(filepath, "rb") as handle:
            files.append((filepath.split("\\")[-1].split("/")[-1], handle.read()))
    build(output, files)
    print(f"image {output} contains {len(files)} file(s)")


if __name__ == "__main__":
    main()
