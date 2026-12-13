//! Windows.Media.Ocr, called directly through WinRT (no PowerShell, no temp files).

use helper_core::image::Bgra;
use serde::Serialize;
use windows::core::HSTRING;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub struct Ocr {
    engine: OcrEngine,
    pub language: String,
    pub max_dim: u32,
}

/// OCR languages installed on this PC.
pub fn available_languages() -> Vec<String> {
    let Ok(langs) = OcrEngine::AvailableRecognizerLanguages() else {
        return vec![];
    };
    langs
        .into_iter()
        .filter_map(|l| l.LanguageTag().ok().map(|t| t.to_string()))
        .collect()
}

pub fn init_thread() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
}

impl Ocr {
    /// `preferred`: "auto" or a language tag.
    pub fn new(preferred: &str) -> Result<Self, String> {
        let available = available_languages();
        let order: Vec<&str> = if preferred != "auto" && !preferred.is_empty() {
            vec![preferred]
        } else {
            vec!["zh-Hant-TW", "zh-TW", "zh-Hant", "zh-HK", "zh-Hans-CN", "zh-CN", "zh-Hans", "ko", "ja", "en"]
        };
        let tag = order
            .iter()
            .find_map(|want| {
                available
                    .iter()
                    .find(|a| a.eq_ignore_ascii_case(want) || a.to_lowercase().starts_with(&want.to_lowercase()))
                    .cloned()
            })
            .or_else(|| available.first().cloned())
            .ok_or_else(|| "這台電腦沒有安裝任何 OCR 語言套件".to_string())?;
        let lang = Language::CreateLanguage(&HSTRING::from(tag.as_str())).map_err(|e| e.to_string())?;
        let engine = OcrEngine::TryCreateFromLanguage(&lang).map_err(|e| format!("無法建立 OCR 引擎: {e}"))?;
        let max_dim = OcrEngine::MaxImageDimension().unwrap_or(2600);
        Ok(Self { engine, language: tag, max_dim })
    }

    pub fn recognize(&self, img: &Bgra) -> Result<Vec<OcrLine>, String> {
        let run = || -> windows::core::Result<Vec<OcrLine>> {
            let writer = DataWriter::new()?;
            writer.WriteBytes(&img.data)?;
            let buffer = writer.DetachBuffer()?;
            let bmp = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
                &buffer,
                BitmapPixelFormat::Bgra8,
                img.width as i32,
                img.height as i32,
                BitmapAlphaMode::Premultiplied,
            )?;
            let result = self.engine.RecognizeAsync(&bmp)?.get()?;
            let mut out = Vec::new();
            for line in result.Lines()? {
                let text = line.Text()?.to_string();
                // Union of the word boxes.
                let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for w in line.Words()? {
                    if let Ok(r) = w.BoundingRect() {
                        x0 = x0.min(r.X as f64);
                        y0 = y0.min(r.Y as f64);
                        x1 = x1.max((r.X + r.Width) as f64);
                        y1 = y1.max((r.Y + r.Height) as f64);
                    }
                }
                if x0 > x1 {
                    (x0, y0, x1, y1) = (0.0, 0.0, 0.0, 0.0);
                }
                out.push(OcrLine { text, x: x0, y: y0, w: x1 - x0, h: y1 - y0 });
            }
            Ok(out)
        };
        run().map_err(|e| e.to_string())
    }
}
