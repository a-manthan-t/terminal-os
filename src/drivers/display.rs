use core::fmt::Error;

use alloc::{format, string::String, vec::Vec};
use ratatui::{
    backend::{Backend, ClearType, WindowSize},
    buffer::Cell,
    layout::{Position, Size},
    style::{Color, Modifier},
};

use crate::{drivers::io::read_str, print};

pub struct Display {
    cursor_position: Position, // Store some data so it can be accessed synchronously.
    pub win_size: Size,
    pub buffer: Vec<u8>, // A queue of messages to send over uart (sending done in main).
}

impl Display {
    pub async fn get_window_size() -> Size {
        // Set cursor to a large position so it wraps back to the furthest cell from the origin.
        // The position is then read and used to read the dimensions of the screen.
        print!("\x1b[999;999H\x1b[6n");
        print!("\x1b[H");

        if let Some((pre, width)) = read_str('R').await.split_once(';')
            && let Some((_, height)) = pre.split_once('[')
            && let Ok(width) = width.parse()
            && let Ok(height) = height.parse()
        {
            Size { width, height }
        } else {
            Size {
                width: 80,
                height: 24,
            }
        }
    }

    pub async fn new() -> Self {
        Self {
            cursor_position: Position::default(),
            win_size: Display::get_window_size().await,
            buffer: Vec::new(),
        }
    }

    fn colour_to_ansi(colour: Color, is_bg: bool) -> String {
        let base = if is_bg { 10 } else { 0 };

        match colour {
            Color::Reset => String::from(if is_bg { "49" } else { "39" }),

            Color::Black => format!("{}", 30 + base),
            Color::Red => format!("{}", 31 + base),
            Color::Green => format!("{}", 32 + base),
            Color::Yellow => format!("{}", 33 + base),
            Color::Blue => format!("{}", 34 + base),
            Color::Magenta => format!("{}", 35 + base),
            Color::Cyan => format!("{}", 36 + base),
            Color::Gray => format!("{}", 37 + base),

            Color::DarkGray => format!("{}", 90 + base),
            Color::LightRed => format!("{}", 91 + base),
            Color::LightGreen => format!("{}", 92 + base),
            Color::LightYellow => format!("{}", 93 + base),
            Color::LightBlue => format!("{}", 94 + base),
            Color::LightMagenta => format!("{}", 95 + base),
            Color::LightCyan => format!("{}", 96 + base),
            Color::White => format!("{}", 97 + base),

            Color::Indexed(i) => {
                let layer = if is_bg { 48 } else { 38 };
                format!("{};5;{}", layer, i)
            }

            Color::Rgb(r, g, b) => {
                let layer = if is_bg { 48 } else { 38 };
                format!("{};2;{};{};{}", layer, r, g, b)
            }
        }
    }
}

impl Backend for Display {
    type Error = Error;

    fn draw<'a, I: Iterator<Item = (u16, u16, &'a Cell)>>(
        &mut self,
        content: I,
    ) -> Result<(), Self::Error> {
        for (x, y, cell) in content {
            if cell.skip {
                continue;
            }

            self.set_cursor_position(Position { x, y }).ok();
            self.buffer.extend_from_slice(b"\x1b[");

            // Add styling.
            if cell.modifier.contains(Modifier::BOLD) {
                self.buffer.extend_from_slice(b"1;");
            }
            if cell.modifier.contains(Modifier::DIM) {
                self.buffer.extend_from_slice(b"2;");
            }
            if cell.modifier.contains(Modifier::ITALIC) {
                self.buffer.extend_from_slice(b"3;");
            }
            if cell.modifier.contains(Modifier::UNDERLINED) {
                self.buffer.extend_from_slice(b"4;");
            }
            if cell.modifier.contains(Modifier::SLOW_BLINK) {
                self.buffer.extend_from_slice(b"5;");
            }
            if cell.modifier.contains(Modifier::REVERSED) {
                self.buffer.extend_from_slice(b"7;");
            }
            if cell.modifier.contains(Modifier::CROSSED_OUT) {
                self.buffer.extend_from_slice(b"9;");
            }

            // Add colours.
            self.buffer
                .extend_from_slice(Display::colour_to_ansi(cell.bg, true).as_bytes());
            self.buffer.push(';' as u32 as u8);
            self.buffer
                .extend_from_slice(Display::colour_to_ansi(cell.fg, false).as_bytes());

            // Remove trailing ; and end style.
            if self.buffer.last().is_some_and(|&c| c == b';') {
                self.buffer.pop();
            }
            self.buffer.push(b'm');

            // Add symbol and reset style.
            self.buffer.extend_from_slice(cell.symbol().as_bytes());
            self.buffer.extend_from_slice(b"\x1b[0m");
        }
        Ok(())
    }

    fn hide_cursor(&mut self) -> Result<(), Self::Error> {
        self.buffer.extend_from_slice(b"\x1b[?25l");
        Ok(())
    }

    fn show_cursor(&mut self) -> Result<(), Self::Error> {
        self.buffer.extend_from_slice(b"\x1b[?25h");
        Ok(())
    }

    fn get_cursor_position(&mut self) -> Result<Position, Self::Error> {
        self.buffer.extend_from_slice(b"\x1b[6n");
        Ok(self.cursor_position)
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> Result<(), Self::Error> {
        self.cursor_position = position.into();
        self.buffer.extend_from_slice(
            format!(
                "\x1b[{};{}H",
                self.cursor_position.y + 1,
                self.cursor_position.x + 1,
            )
            .as_bytes(),
        );
        Ok(())
    }

    fn clear(&mut self) -> Result<(), Self::Error> {
        self.buffer.extend_from_slice(b"\x1b[3J\x1b[H");
        Ok(())
    }

    fn clear_region(&mut self, clear_type: ClearType) -> Result<(), Self::Error> {
        match clear_type {
            ClearType::All => self.buffer.extend_from_slice(b"\x1b[2J\x1b[H"),
            ClearType::AfterCursor => self.buffer.extend_from_slice(b"\x1b[0J"),
            ClearType::BeforeCursor => self.buffer.extend_from_slice(b"\x1b[1J"),
            ClearType::CurrentLine => self.buffer.extend_from_slice(b"\x1b[2K"),
            ClearType::UntilNewLine => self.buffer.extend_from_slice(b"\x1b[0K"),
        }
        Ok(())
    }

    fn size(&self) -> Result<Size, Self::Error> {
        Ok(self.win_size)
    }

    fn window_size(&mut self) -> Result<WindowSize, Self::Error> {
        Ok(WindowSize {
            columns_rows: self.win_size,
            // We don't have a concept of pixels on our text based display.
            pixels: Size {
                width: 0,
                height: 0,
            },
        })
    }

    /// A no-op, since pushing is asynchronously handled.
    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}
