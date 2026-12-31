//! Pictures and links dragged from a browser: which are kept, and the file each becomes. Pure rules; `handed_os` reads
//! them from the drag and saves them.

use crate::graphics::Glyph;

const PICTURES: [&str; 12] = [
    "jpg", "jpeg", "png", "gif", "webp", "avif", "bmp", "svg", "tif", "tiff", "heic", "ico",
];
/// The ending of a file that holds a web address.
pub const LINK: &str = ".url";
/// A name from a web page is cut to this many characters.
const MAX_NAME: usize = 100;
/// Longest web address kept, as browsers have it.
const MAX_ADDRESS: usize = 2083;

fn ending(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(_, ending)| ending)
}

pub fn is_picture(name: &str) -> bool {
    PICTURES
        .iter()
        .any(|known| ending(name).eq_ignore_ascii_case(known))
}

/// `name` without a link's ending.
pub fn link_title(name: &str) -> Option<&str> {
    let at = name.len().checked_sub(LINK.len())?;
    let (title, end) = name.split_at_checked(at)?;
    end.eq_ignore_ascii_case(LINK).then_some(title)
}

/// The icon of the file at `path` on the Shelf.
pub fn glyph(path: &str) -> Glyph {
    if link_title(path).is_some() {
        Glyph::Forward
    } else if is_picture(path) {
        Glyph::Display
    } else {
        Glyph::File
    }
}

/// `text` from a web page without what a file name cannot hold, or what turns its reading direction; no longer than
/// `MAX_NAME`.
fn clean(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|&c| {
            !c.is_control()
                && !"<>:\"/\\|?*".contains(c)
                && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
        })
        .take(MAX_NAME)
        .collect();
    kept.trim_matches([' ', '.']).to_owned()
}

/// A name Windows takes: not one of its reserved ones.
fn allowed(name: String) -> Option<String> {
    crate::shelf::validate(&format!(r"C:\{name}")).ok()?;
    Some(name)
}

/// The file name of a picture a browser calls `name`; none for anything that is not a picture.
pub fn picture_name(name: &str) -> Option<String> {
    let (stem, ending) = name.rsplit_once('.').filter(|_| is_picture(name))?;
    let stem = clean(stem.rsplit(['\\', '/']).next().unwrap_or(stem));
    let stem = if stem.is_empty() { "Picture" } else { &stem };
    allowed(format!("{stem}.{ending}"))
}

/// `text` as a web address that a link file can hold, or none: only pages, never a script or a file.
pub fn address(text: &str) -> Option<String> {
    let text = text.trim_matches(['\0', ' ', '\r', '\n']);
    let (scheme, rest) = text.split_once("://")?;
    let web = ["http", "https"]
        .iter()
        .any(|known| scheme.eq_ignore_ascii_case(known));
    if !web || rest.is_empty() || rest.contains(|c: char| c.is_control() || c.is_whitespace()) {
        return None;
    }
    // A link file is read in the computer's own alphabet, so anything past ASCII is written as its bytes.
    let mut address = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            address.push(c);
        } else {
            let mut units = [0; 4];
            for byte in c.encode_utf8(&mut units).bytes() {
                address.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    (address.len() <= MAX_ADDRESS).then_some(address)
}

/// The site of `address`, without `www.`.
fn site(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let host = host.split_once(':').map_or(host, |(host, _)| host);
    host.strip_prefix("www.").unwrap_or(host)
}

/// The file name of a link: its title and its site, "Garden plan, example.com.url".
pub fn link_name(title: &str, address: &str) -> Option<String> {
    let (title, site) = (clean(title), clean(site(address)));
    if site.is_empty() {
        return None;
    }
    allowed(if title.is_empty() || title.contains(&site) {
        format!("{site}{LINK}")
    } else {
        format!("{title}, {site}{LINK}")
    })
}

/// What a link file holds.
pub fn link_file(address: &str) -> String {
    format!("[InternetShortcut]\r\nURL={address}\r\n")
}

/// `name` for the `nth` file that wants it: "Harbour (2).jpg".
pub fn numbered(name: &str, nth: u32) -> String {
    match name.rsplit_once('.') {
        _ if nth < 2 => name.to_owned(),
        Some((stem, ending)) => format!("{stem} ({nth}).{ending}"),
        None => format!("{name} ({nth})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_keeps_its_name_and_only_its_name() {
        let name = |text| picture_name(text);
        assert_eq!(
            name("Harbour at dusk.jpg").as_deref(),
            Some("Harbour at dusk.jpg")
        );
        assert_eq!(name(r"..\..\Start\a.PNG").as_deref(), Some("a.PNG"));
        assert_eq!(name("?.png").as_deref(), Some("Picture.png"));
        assert_eq!(
            name("a\u{202E}gnp.exe.png").as_deref(),
            Some("agnp.exe.png")
        );
        for refused in ["setup.exe", "a.jpg.lnk", "page.html", "jpg", "nul.png"] {
            assert_eq!(name(refused), None, "{refused}");
        }
        let long = format!("{}.png", "a".repeat(400));
        assert_eq!(name(&long).unwrap().len(), MAX_NAME + 4);
    }

    #[test]
    fn only_a_web_page_is_a_link() {
        assert_eq!(
            address("https://example.com/a\0").as_deref(),
            Some("https://example.com/a")
        );
        assert_eq!(address("HTTP://x.org").as_deref(), Some("HTTP://x.org"));
        assert_eq!(
            address("https://x.org/\u{e9}").as_deref(),
            Some("https://x.org/%C3%A9")
        );
        for refused in [
            "javascript:alert(1)",
            "file://C:/a.exe",
            "https://",
            "https://a.com/\r\nIconFile=x",
            "example.com",
        ] {
            assert_eq!(address(refused), None, "{refused}");
        }
        assert_eq!(
            address(&format!("https://a.com/{}", "b".repeat(3000))),
            None
        );
    }

    #[test]
    fn a_link_is_named_by_its_title_and_its_site() {
        let name = |title, address| link_name(title, address).unwrap();
        assert_eq!(
            name("Garden plan", "https://www.example.com/plans?id=2"),
            "Garden plan, example.com.url"
        );
        assert_eq!(name("", "https://user@example.com:8080"), "example.com.url");
        assert_eq!(
            name("example.com", "https://example.com/"),
            "example.com.url"
        );
        assert_eq!(name("Q/A: \"why?\"", "https://a.io#b"), "QA why, a.io.url");
        assert_eq!(
            link_title("Garden plan, example.com.URL"),
            Some("Garden plan, example.com")
        );
        assert_eq!(link_title("a.txt"), None);
        assert_eq!(link_title("é"), None);
    }

    #[test]
    fn a_name_that_is_taken_gets_a_number() {
        assert_eq!(numbered("a.jpg", 1), "a.jpg");
        assert_eq!(numbered("a.b.jpg", 2), "a.b (2).jpg");
    }
}
