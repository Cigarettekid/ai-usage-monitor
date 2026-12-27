//! Provider marks loaded at runtime from the provider's own installed client.
//!
//! The repository never contains or redistributes these marks: the spike reads the
//! SVG files that the official VS Code extensions already installed on this PC
//! (Claude Code: `resources/claude-logo.svg`; Codex/ChatGPT: `resources/blossom-*.svg`;
//! Antigravity: `img/logo.svg`, a `currentColor` mark recoloured Steel Blue in memory).
//! Use beyond personal testing needs a trademark/rights decision (UI_DESIGN "licensed
//! provider mark ... pending rights clearance"). When a file is missing, the ring
//! falls back to a text monogram.

use std::path::PathBuf;

use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F;
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1DeviceContext5, ID2D1SvgDocument,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::Interface;

const MAX_SVG: u64 = 64 * 1024;

pub struct Logos {
    pub claude: Option<ID2D1SvgDocument>,
    /// White mark, for dark surfaces.
    pub codex_on_dark: Option<ID2D1SvgDocument>,
    /// Black mark, for light surfaces.
    pub codex_on_light: Option<ID2D1SvgDocument>,
    /// Antigravity mark in Steel Blue (owner decision 5).
    pub gemini: Option<ID2D1SvgDocument>,
}

/// Steel Blue for the Antigravity mark (matches `paint::STEEL_BLUE`).
const GEMINI_FILL: &str = "#4682B4";

fn newest_extension(prefix: &str) -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("USERPROFILE")?)
        .join(".vscode")
        .join("extensions");
    let mut found: Vec<(Vec<u64>, PathBuf)> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let rest = name.strip_prefix(prefix)?;
            let ver: Vec<u64> = rest
                .split(['.', '-'])
                .map_while(|p| p.parse().ok())
                .collect();
            Some((ver, e.path()))
        })
        .collect();
    found.sort();
    found.pop().map(|(_, p)| p)
}

/// Drops sizing attributes D2D's SVG parser does not accept (e.g. `1em`) from the
/// root element; the viewport is set explicitly when drawing.
fn sanitize(svg: &str) -> String {
    let Some(start) = svg.find("<svg") else {
        return svg.to_string();
    };
    let Some(end_rel) = svg[start..].find('>') else {
        return svg.to_string();
    };
    let end = start + end_rel;
    let mut tag = svg[start..end].to_string();
    for attr in ["width", "height", "style"] {
        let pat = format!(" {attr}=\"");
        if let Some(i) = tag.find(&pat) {
            let after = i + pat.len();
            if let Some(j) = tag[after..].find('"') {
                tag.replace_range(i..after + j + 1, "");
            }
        }
    }
    format!("{}{}{}", &svg[..start], tag, &svg[end..])
}

/// `currentColor` has no meaning outside a host page; give it a fixed colour.
fn recolor(svg: &str, fill: &str) -> String {
    svg.replace("currentColor", fill)
}

fn load_doc(dc5: &ID2D1DeviceContext5, path: PathBuf) -> Option<ID2D1SvgDocument> {
    load_doc_with(dc5, path, None)
}

fn load_doc_with(
    dc5: &ID2D1DeviceContext5,
    path: PathBuf,
    fill: Option<&str>,
) -> Option<ID2D1SvgDocument> {
    if std::fs::metadata(&path).ok()?.len() > MAX_SVG {
        return None;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    let mut clean = sanitize(&text);
    if let Some(fill) = fill {
        clean = recolor(&clean, fill);
    }
    // SAFETY: in-memory stream over our own buffer; parsed by Direct2D.
    unsafe {
        let stream = SHCreateMemStream(Some(clean.as_bytes()))?;
        dc5.CreateSvgDocument(
            &stream,
            D2D_SIZE_F {
                width: 24.0,
                height: 24.0,
            },
        )
        .ok()
    }
}

pub fn load(dc: &ID2D1DeviceContext) -> Logos {
    let Ok(dc5) = dc.cast::<ID2D1DeviceContext5>() else {
        return Logos {
            claude: None,
            codex_on_dark: None,
            codex_on_light: None,
            gemini: None,
        };
    };
    let claude = newest_extension("anthropic.claude-code-")
        .and_then(|d| load_doc(&dc5, d.join("resources").join("claude-logo.svg")));
    let codex = newest_extension("openai.chatgpt-");
    Logos {
        claude,
        codex_on_dark: codex
            .as_ref()
            .and_then(|d| load_doc(&dc5, d.join("resources").join("blossom-white.svg"))),
        codex_on_light: codex
            .and_then(|d| load_doc(&dc5, d.join("resources").join("blossom-black.svg"))),
        gemini: newest_extension("google.google-antigravity-")
            .and_then(|d| load_doc_with(&dc5, d.join("img").join("logo.svg"), Some(GEMINI_FILL))),
    }
}

#[cfg(test)]
mod tests {
    use super::{recolor, sanitize};

    #[test]
    fn antigravity_mark_is_recoloured() {
        let s = r#"<svg viewBox="0 0 113 113" width="24" height="24" fill="currentColor"><path d="M0 0"/></svg>"#;
        let out = recolor(&sanitize(s), "#4682B4");
        assert_eq!(
            out,
            r##"<svg viewBox="0 0 113 113" fill="#4682B4"><path d="M0 0"/></svg>"##
        );
    }

    #[test]
    fn sanitize_removes_root_sizing_only() {
        let s = r#"<svg height="1em" style="flex:none" viewBox="0 0 24 24" width="1em" xmlns="x"><path width="3"/></svg>"#;
        let out = sanitize(s);
        assert_eq!(
            out,
            r#"<svg viewBox="0 0 24 24" xmlns="x"><path width="3"/></svg>"#
        );
    }
}
