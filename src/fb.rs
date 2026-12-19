//! An [`embedded_graphics::draw_target::DrawTarget`] that writes to a Linux framebuffer
//! device (e.g. `/dev/fb0`), so mousefood can render Ratatui onto it.

use std::error::Error;

use framebuffer::Framebuffer;
use mousefood::embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Dimensions, Point, Size},
    pixelcolor::{Rgb888, RgbColor},
    primitives::Rectangle,
    Pixel,
};

pub struct FbDisplay {
    fb: Framebuffer,
    buf: Vec<u8>,
    width: u32,
    height: u32,
    line_length: u32,
    bytes_per_pixel: u32,
    red: (u32, u32),
    green: (u32, u32),
    blue: (u32, u32),
}

impl FbDisplay {
    pub fn open(path: &str) -> Result<Self, Box<dyn Error>> {
        let fb = Framebuffer::new(path)?;
        let info = &fb.var_screen_info;
        let width = info.xres;
        let height = info.yres;
        let line_length = fb.fix_screen_info.line_length;
        let bytes_per_pixel = info.bits_per_pixel / 8;
        let buf_len = (line_length * info.yres_virtual.max(height)) as usize;

        Ok(Self {
            red: (info.red.offset, info.red.length),
            green: (info.green.offset, info.green.length),
            blue: (info.blue.offset, info.blue.length),
            buf: vec![0u8; buf_len],
            width,
            height,
            line_length,
            bytes_per_pixel,
            fb,
        })
    }

    /// Copies the pixels drawn so far onto the real framebuffer device.
    pub fn present(&mut self) {
        self.fb.write_frame(&self.buf);
    }

    /// Packs an RGB888 color into the device's native pixel format, using the
    /// red/green/blue bitfield offsets and widths reported by the framebuffer itself.
    fn pack(&self, color: Rgb888) -> u32 {
        let r = scale_to_field(color.r(), self.red.1) << self.red.0;
        let g = scale_to_field(color.g(), self.green.1) << self.green.0;
        let b = scale_to_field(color.b(), self.blue.1) << self.blue.0;
        r | g | b
    }
}

/// Scales an 8-bit color component into a bitfield of the given width.
fn scale_to_field(component: u8, field_bits: u32) -> u32 {
    match field_bits {
        0 => 0,
        bits if bits >= 8 => u32::from(component) << (bits - 8),
        bits => u32::from(component) >> (8 - bits),
    }
}

impl Dimensions for FbDisplay {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::zero(), Size::new(self.width, self.height))
    }
}

impl DrawTarget for FbDisplay {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let bpp = self.bytes_per_pixel as usize;
        for Pixel(point, color) in pixels {
            if point.x < 0
                || point.y < 0
                || point.x as u32 >= self.width
                || point.y as u32 >= self.height
            {
                continue;
            }
            let offset = point.y as u32 * self.line_length + point.x as u32 * self.bytes_per_pixel;
            let offset = offset as usize;
            let packed = self.pack(color).to_le_bytes();
            self.buf[offset..offset + bpp].copy_from_slice(&packed[..bpp]);
        }
        Ok(())
    }
}
