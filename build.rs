use std::{
    env,
    fs::{read, read_dir, write},
    path::Path,
};

use codegen::Scope;
use embedded_graphics::{pixelcolor::Rgb888, prelude::*};
use tinybmp::Bmp;

fn main() {
    let img_files = read_dir("./images").unwrap();

    let out_dir = env::var("OUT_DIR").unwrap();
    let out = Path::new(&out_dir);

    let mut scope = Scope::new();

    scope
        .new_struct("BitmapData")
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
            .ret("BitmapData")
            .line("BitmapData {")
            .line(format!("height: {},", output.height))
            .line(format!("width: {},", output.width))
            .line(format!(
                "data: include_bytes!(concat!(env!(\"OUT_DIR\"), \"{}\")).to_vec(),",
                data_output_file_name
            ))
            .line("}");
    }

    write(out.join("bitmap_generated.rs"), scope.to_string()).unwrap();
}

pub struct BitmapData {
    pub data: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

pub fn bmp_to_1bpp(bytes: &[u8]) -> Result<BitmapData, tinybmp::ParseError> {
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
    Ok(BitmapData {
        data,
        width,
        height,
    })
}
