//! Sidebar background options; pixels are premultiplied for native composition.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Background {
    pub color: u32,
    pub opacity: u8,
}
impl Background {
    pub fn validate(self) -> Result<(), String> {
        if self.color > 0xffffff || self.opacity > 100 {
            Err("Invalid background color or opacity".into())
        } else {
            Ok(())
        }
    }
    pub fn parse_color(text: &str) -> Result<u32, String> {
        let text = text.trim().strip_prefix('#').unwrap_or(text.trim());
        if text.len() != 6 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Enter a six-digit hex color, for example #202020.".into());
        }
        u32::from_str_radix(text, 16).map_err(|_| "Invalid hex color.".into())
    }
    pub fn parse_opacity(text: &str) -> Result<u8, String> {
        let v = text
            .trim()
            .trim_end_matches('%')
            .parse::<u8>()
            .map_err(|_| "Enter opacity from 0 to 100 percent.".to_string())?;
        if v > 100 {
            Err("Enter opacity from 0 to 100 percent.".into())
        } else {
            Ok(v)
        }
    }
    pub fn hex(self) -> String {
        format!("#{:06X}", self.color)
    }
    pub fn premultiplied(self) -> [u8; 4] {
        let a = (self.opacity as u32 * 255 + 50) / 100;
        [
            ((self.color >> 16 & 255) * a / 255) as u8,
            ((self.color >> 8 & 255) * a / 255) as u8,
            ((self.color & 255) * a / 255) as u8,
            a as u8,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_and_opacity_inputs_are_validated_and_normalized() {
        assert_eq!(Background::parse_color(" #aBc123 ").unwrap(), 0xabc123);
        assert_eq!(
            Background {
                color: 0xabc123,
                opacity: 40
            }
            .hex(),
            "#ABC123"
        );
        for s in ["#fff", "#1234567", "red", "#GG0000", ""] {
            assert!(Background::parse_color(s).is_err());
        }
        for s in ["0", "50", "100%"] {
            assert!(Background::parse_opacity(s).is_ok());
        }
        for s in ["-1", "101", "25.5", "NaN", ""] {
            assert!(Background::parse_opacity(s).is_err());
        }
    }
    #[test]
    fn background_alpha_is_premultiplied_without_changing_foreground_opacity() {
        assert_eq!(
            Background {
                color: 0x123456,
                opacity: 0
            }
            .premultiplied(),
            [0; 4]
        );
        assert_eq!(
            Background {
                color: 0x123456,
                opacity: 100
            }
            .premultiplied(),
            [18, 52, 86, 255]
        );
        assert_eq!(
            Background {
                color: 0x123456,
                opacity: 40
            }
            .premultiplied(),
            [7, 20, 34, 102]
        );
    }
}
