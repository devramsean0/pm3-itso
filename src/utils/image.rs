use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

include!(concat!(env!("OUT_DIR"), "/bitmap_generated.rs"));

impl<'a> Bitmap {
    fn px(&self, x: usize, y: usize) -> bool {
        let stride = self.width.div_ceil(8);
        let byte = self.data[y * stride + x / 8];
        ((byte & (0x80 >> (x % 8))) != 0) ^ false
    }
}

impl Widget for Bitmap {
    fn render(self, area: Rect, buf: &mut Buffer) {
        eprintln!("area={area:?} bitmap={}x{}", self.width, self.height);

        let (pw, ph) = (area.width as usize, area.height as usize * 2);

        for cy in 0..area.height as usize {
            for cx in 0..area.width as usize {
                // nearest-neighbour sample from the source bitmap
                let sx = cx * self.width / pw;
                let top = self.px(sx, (cy * 2) * self.height / ph);
                let bot = self.px(sx, (cy * 2 + 1) * self.height / ph);

                let ch = match (top, bot) {
                    (false, false) => ' ',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (true, true) => '█',
                };
                buf[(area.x + cx as u16, area.y + cy as u16)]
                    .set_char(ch)
                    .set_fg(Color::White)
                    .set_bg(Color::Black);
            }
        }
    }
}
