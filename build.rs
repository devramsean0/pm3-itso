use std::{
    env,
    fs::{read, read_dir, read_to_string, write},
    path::Path,
};

use codegen::Scope;
use embedded_graphics::{pixelcolor::Rgb888, prelude::*};
use tinybmp::Bmp;

fn process_images() {
    let img_files = read_dir("./images").unwrap();

    let out_dir = env::var("OUT_DIR").unwrap();
    let out = Path::new(&out_dir);

    let mut scope = Scope::new();

    scope
        .new_struct("Bitmap")
        .vis("pub")
        .field("pub height", "usize")
        .field("pub width", "usize")
        .field("pub data", "Vec<u8>");

    for img_file in img_files {
        let file = img_file.unwrap();
        let name = file.file_name();
        let path = file.path();

        let data = read(path).unwrap();
        let output = bmp_to_1bpp(&data).unwrap();

        let data_output_file_name = format!("{name:?}.bin").replace("\"", "");
        write(out.join(&data_output_file_name), &output.data).unwrap();

        scope
            .new_fn(name.to_string_lossy().split(".").collect::<Vec<&str>>()[0])
            .vis("pub")
            .ret("Bitmap")
            .line("Bitmap {")
            .line(format!("height: {},", output.height))
            .line(format!("width: {},", output.width))
            .line(format!(
                "data: include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{}\")).to_vec(),",
                data_output_file_name
            ))
            .line("}");
    }

    write(out.join("bitmap_generated.rs"), scope.to_string()).unwrap();
}

/// Generates `itso_values.rs` from `./itso-values`. Each file becomes one constant named after
/// the file (`event_types.txt` -> `EVENT_TYPES`), chosen by extension:
///
/// * `.schema` - field schema rows `name type bits [bitmap_bit]`. Without a `key:` line it
///   becomes `&[FieldDef]`; with `key: u8, u8` it becomes `&[(u8, u8, &[FieldDef])]`, one entry
///   per `[22, 1]` section (section keys are written as Rust literals, e.g. `[2, None]`).
/// * `.pairs` - `code name` per line, becomes `&[(u8, &str)]`.
/// * anything else - a code list, one name per line (line number = code), becomes `&[&str]`.
///
/// In `.schema` and `.pairs` files, blank lines and lines starting with `#` are ignored.
fn process_itso_values() {
    let dir = Path::new("./itso-values");
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut paths: Vec<_> = read_dir(dir).unwrap().map(|f| f.unwrap().path()).collect();
    paths.sort(); // deterministic output

    let mut out = String::new();
    for path in paths {
        let name = path.file_stem().unwrap().to_string_lossy().to_uppercase();
        let text = read_to_string(&path).unwrap();
        let rows = || {
            text.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
        };

        match path.extension().and_then(|e| e.to_str()) {
            Some("schema") => out += &schema(&name, rows()),
            Some("pairs") => {
                out += &format!("pub const {name}: &[(u8, &str)] = &[\n");
                for row in rows() {
                    let (code, label) = row.split_once(char::is_whitespace).unwrap();
                    out += &format!("    ({code}, {:?}),\n", label.trim());
                }
                out += "];\n";
            }
            _ => {
                out += &format!("pub const {name}: &[&str] = &[\n");
                for item in text.trim_end().lines() {
                    out += &format!("    {:?},\n", item.trim_end());
                }
                out += "];\n";
            }
        }
    }

    let out_dir = env::var("OUT_DIR").unwrap();
    write(Path::new(&out_dir).join("itso_values.rs"), out).unwrap();
}

fn schema<'a>(name: &str, rows: impl Iterator<Item = &'a str>) -> String {
    let mut key_type = None;
    let mut sections: Vec<(&str, String)> = vec![];
    let mut fields = String::new(); // used when there are no sections
    for row in rows {
        if let Some(t) = row.strip_prefix("key:") {
            key_type = Some(t.trim());
        } else if let Some(key) = row.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            sections.push((key, String::new()));
        } else {
            let field = schema_field(row);
            match sections.last_mut() {
                Some((_, s)) => s.push_str(&field),
                None => fields.push_str(&field),
            }
        }
    }
    match key_type {
        None => format!("const {name}: &[FieldDef] = &[\n{fields}];\n"),
        Some(t) => {
            let mut s = format!("const {name}: &[({t}, &[FieldDef])] = &[\n");
            for (key, fields) in sections {
                s += &format!("    ({key}, &[\n{fields}    ]),\n");
            }
            s + "];\n"
        }
    }
}

/// `ExpiryTime time 11` -> `f("ExpiryTime", Ty::Time, 11),`; a 4th column adds the bitmap bit.
fn schema_field(row: &str) -> String {
    let p: Vec<&str> = row.split_whitespace().collect();
    let ty = match p[1] {
        "int" => "Ty::Int".to_string(),
        "signed" => "Ty::Signed".to_string(),
        "bytes" => "Ty::Bytes".to_string(),
        "date" => "Ty::Date".to_string(),
        "time" => "Ty::Time".to_string(),
        "dts" => "Ty::Dts".to_string(),
        "isamid" => "Ty::IsamId".to_string(),
        "loc1" => "Ty::Loc1".to_string(),
        "asciil" => "Ty::AsciiL".to_string(),
        "rfu" => "Ty::Rfu".to_string(),
        t => match t.strip_prefix("list:") {
            Some(list) => format!("Ty::List({})", list.to_uppercase()),
            None => panic!("unknown field type {t:?} in schema row {row:?}"),
        },
    };
    match p.get(3) {
        Some(bit) => format!("        c({:?}, {ty}, {}, {bit}),\n", p[0], p[2]),
        None => format!("        f({:?}, {ty}, {}),\n", p[0], p[2]),
    }
}

fn main() {
    process_images();
    process_itso_values();
}

pub struct Bitmap {
    pub data: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

pub fn bmp_to_1bpp(bytes: &[u8]) -> Result<Bitmap, tinybmp::ParseError> {
    let bmp = Bmp::<Rgb888>::from_slice(bytes)?;
    let (width, height) = (bmp.size().width as usize, bmp.size().height as usize);
    let stride = width.div_ceil(8);
    let mut data = vec![0u8; stride * height];

    for Pixel(p, c) in bmp.pixels() {
        let luma = (c.r() as u32 * 299 + c.g() as u32 * 587 + c.b() as u32 * 114) / 1000;
        if luma >= 128 {
            data[p.y as usize * stride + p.x as usize / 8] |= 0x80 >> (p.x as usize % 8);
        }
    }
    Ok(Bitmap {
        data,
        width,
        height,
    })
}
