//! The instrument of the measurement: what a PE image holds, read out of the
//! file.
//!
//! ```text
//! ahk-dll-probe <image> [--needle <text or {GUID}>]...
//! ```
//!
//! It prints the machine of the image, every export with its ordinal, the
//! strings of its version resource, and -- for every needle -- the places
//! the needle is found at, with the section each place is in. A needle that
//! begins with `{` is a GUID and is looked for as the sixteen bytes a
//! structure of the machine holds; any other needle is looked for as ASCII
//! and as units of two bytes.
//!
//! **The probe never runs the image.** It opens the file and reads bytes.

use std::env;
use std::fs;
use std::process::ExitCode;

use ahk_dll::pe::{Image, find_all, the_bytes_of_a_guid, the_bytes_of_a_text};

fn main() -> ExitCode {
    let mut arguments = env::args().skip(1);
    let Some(path) = arguments.next() else {
        eprintln!("ahk-dll-probe <image> [--needle <text or {{GUID}}>]...");
        return ExitCode::from(2);
    };
    let mut needles: Vec<String> = Vec::new();
    while let Some(argument) = arguments.next() {
        if argument == "--needle" {
            match arguments.next() {
                Some(needle) => needles.push(needle),
                None => {
                    eprintln!("--needle wants a text or a {{GUID}}");
                    return ExitCode::from(2);
                }
            }
        } else {
            eprintln!("the argument is not known: {argument}");
            return ExitCode::from(2);
        }
    }
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(reason) => {
            eprintln!("the file is not read: {path}: {reason}");
            return ExitCode::from(1);
        }
    };
    let image = match Image::parse(&bytes) {
        Ok(image) => image,
        Err(reason) => {
            eprintln!("{path}: {reason}");
            return ExitCode::from(1);
        }
    };
    println!("# {path}");
    println!("bytes\t{}", bytes.len());
    println!("machine\t0x{:04x}\t{}", image.machine(), image.machine_name());
    println!("bits\t{}", if image.is_64() { 64 } else { 32 });
    println!(
        "kind\t{}",
        if image.is_dll() { "dll" } else { "exe" }
    );
    println!(
        "library\t{}",
        image.library_name().unwrap_or_else(|| "-".to_string())
    );
    for section in image.sections() {
        println!(
            "section\t{}\t0x{:x}\t0x{:x}\t0x{:x}\t0x{:x}",
            section.name,
            section.address,
            section.size_in_memory,
            section.place_in_the_file,
            section.flags
        );
    }
    match image.exports() {
        Ok(exports) => {
            println!("exports\t{}", exports.len());
            for export in &exports {
                println!(
                    "export\t{}\t{}\t0x{:x}\t{}\t{}\t{}",
                    export.ordinal,
                    export.name.as_deref().unwrap_or("-"),
                    export.address,
                    export.section.as_deref().unwrap_or("-"),
                    export.forwarder.as_deref().unwrap_or("-"),
                    if export.is_data { "data" } else { "code" }
                );
            }
            match image.the_ordinals_without_a_name() {
                Ok(ordinals) if !ordinals.is_empty() => {
                    println!(
                        "ordinals-without-a-name\t{}",
                        ordinals
                            .iter()
                            .map(|ordinal| ordinal.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    );
                }
                Ok(_) => {}
                Err(reason) => println!("ordinals-without-a-name\t{reason}"),
            }
        }
        Err(reason) => println!("exports\t{reason}"),
    }
    for (name, value) in image.version_strings() {
        println!("version\t{name}\t{value}");
    }
    if let Some(version) = image.the_fixed_version() {
        println!(
            "fixed-version\tfile\t{}.{}.{}.{}\tproduct\t{}.{}.{}.{}",
            version.file[0],
            version.file[1],
            version.file[2],
            version.file[3],
            version.product[0],
            version.product[1],
            version.product[2],
            version.product[3]
        );
    }
    for needle in &needles {
        if needle.trim_start().starts_with('{') {
            match the_bytes_of_a_guid(needle) {
                Some(guid) => {
                    for place in find_all(&bytes, &guid) {
                        let section = image
                            .sections()
                            .iter()
                            .find(|section| {
                                (place as u32) >= section.place_in_the_file
                                    && (place as u32)
                                        < section.place_in_the_file + section.size_in_the_file
                            })
                            .map(|section| section.name.clone())
                            .unwrap_or_else(|| "-".to_string());
                        println!("needle\t{needle}\tguid\t0x{place:x}\t{section}");
                    }
                }
                None => println!("needle\t{needle}\tnot a GUID"),
            }
            continue;
        }
        let (ascii, wide) = the_bytes_of_a_text(needle);
        for (kind, pattern) in [("ascii", ascii), ("wide", wide)] {
            for place in find_all(&bytes, &pattern) {
                let section = image
                    .sections()
                    .iter()
                    .find(|section| {
                        (place as u32) >= section.place_in_the_file
                            && (place as u32) < section.place_in_the_file + section.size_in_the_file
                    })
                    .map(|section| section.name.clone())
                    .unwrap_or_else(|| "-".to_string());
                println!("needle\t{needle}\t{kind}\t0x{place:x}\t{section}");
            }
        }
    }
    ExitCode::SUCCESS
}
