use reqwest::Url;
use scraper::{ElementRef, Html, Node, Selector};
use std::collections::HashSet;
use vercel_runtime::{Error, Request, Response, ResponseBody, run, service_fn};

const SITE: &str = "https://wuthering.gg";
const NAV: &[(&str, &str)] = &[("", "Beranda"), ("characters", "Karakter"), ("tier-list", "Tier"), ("echos", "Echo"), ("weapons", "Senjata"), ("items", "Item"), ("codes", "Kode"), ("guide", "Panduan"), ("builder", "Builder"), ("map", "Peta")];
const ITEM_TABS: &[&str] = &["supplies", "echoes", "development-materials", "valuables", "resources", "missions"];
const PER_PAGE: usize = 60;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn link(href: &str) -> String {
    match href.strip_prefix("/id") {
        Some("") => "/".into(),
        Some(rest) if rest.starts_with('/') => rest.into(),
        _ if href.starts_with('/') => format!("{SITE}{href}"),
        _ => href.into(),
    }
}

fn card(el: ElementRef) -> bool {
    let v = el.value();
    v.classes().any(|c| c == "cha-card" || c == "item" || c == "cha") && el.select(&Selector::parse("img").unwrap()).next().is_some()
}

fn matches(el: ElementRef, q: &str) -> bool {
    let sel = Selector::parse("img").unwrap();
    let alts = el.select(&sel).filter_map(|i| i.attr("alt"));
    el.text().chain(alts).any(|t| t.to_lowercase().contains(q))
}

fn render(el: ElementRef, q: &str, out: &mut String) {
    let v = el.value();
    let name = v.name();
    let has = |c: &str| v.classes().any(|x| x == c);
    if name == "button" {
        let t: String = el.text().collect();
        let t = t.trim();
        let low = t.to_lowercase();
        if !v.attr("style").unwrap_or_default().contains("display: none") && (low == "kedaluwarsa" || low == "expired") {
            out.push_str(&format!("<span class=\"kd\">{}</span>", esc(t)));
        }
        return;
    }
    if matches!(name, "nav" | "footer" | "script" | "style" | "svg" | "button" | "input" | "select" | "label" | "iframe")
        || ["list-modal", "slider-target", "filters", "pagination", "swap", "paneltoggle", "types"].iter().any(|c| has(c))
        || (!q.is_empty() && card(el) && !matches(el, q))
    {
        return;
    }
    if name == "img" {
        let src = v.attr("src").unwrap_or_default();
        if !src.is_empty() {
            out.push_str(&format!("<img loading=\"lazy\" src=\"{}\" alt=\"{}\"", esc(&link(src)), esc(v.attr("alt").unwrap_or_default())));
            for k in ["width", "height"] {
                if let Some(n) = v.attr(k) {
                    out.push_str(&format!(" {k}=\"{}\"", esc(n)));
                }
            }
            out.push('>');
        }
        return;
    }
    let fold = has("skill-details");
    let tag = if fold || has("sections") { "details" } else if has("sec-name") { "summary" } else { name };
    out.push_str(&format!("<{tag}"));
    if let Some(c) = v.attr("class") {
        out.push_str(&format!(" class=\"{}\"", esc(c)));
    }
    if let (true, Some(h)) = (name == "a", v.attr("href")) {
        if h.starts_with('/') || h.starts_with("https://") {
            out.push_str(&format!(" href=\"{}\"", esc(&link(h))));
        }
    }
    out.push('>');
    if matches!(name, "br" | "hr") {
        return;
    }
    if fold {
        out.push_str("<summary>Detail skill</summary>");
    }
    for child in el.children() {
        match child.value() {
            Node::Text(t) => out.push_str(&esc(t)),
            Node::Element(_) => render(ElementRef::wrap(child).unwrap(), q, out),
            _ => {}
        }
    }
    out.push_str(&format!("</{tag}>"));
}

fn content(html: &str, q: &str) -> String {
    let doc = Html::parse_document(html);
    let mut out = String::new();
    for css in [".main-layout", "#__nuxt", "body"] {
        if let Some(root) = doc.select(&Selector::parse(css).unwrap()).next() {
            for child in root.children().filter_map(ElementRef::wrap) {
                render(child, q, &mut out);
            }
            break;
        }
    }
    out
}

fn rows(html: &str, q: &str) -> Vec<String> {
    let doc = Html::parse_document(html);
    doc.select(&Selector::parse("table.items-table tr").unwrap())
        .filter(|r| r.select(&Selector::parse("td").unwrap()).next().is_some())
        .filter(|r| q.is_empty() || matches(*r, q))
        .map(|r| {
            let mut s = String::new();
            render(r, "", &mut s);
            s
        })
        .collect()
}

async fn fetch(client: reqwest::Client, path: String) -> Result<String, String> {
    let url = format!("{SITE}/id/{path}");
    let res = client.get(url.trim_end_matches('/')).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("wuthering.gg menjawab {}", res.status()));
    }
    res.text().await.map_err(|e| e.to_string())
}

fn route(url: &Url) -> String {
    let p = url.query_pairs().find(|(n, _)| n == "p").map(|(_, v)| v.into_owned());
    let raw = p.unwrap_or_else(|| url.path().to_string());
    let raw = raw.trim_matches('/');
    let raw = raw.strip_prefix("api/data").unwrap_or(raw).trim_matches('/');
    let mut base = Url::parse("http://x").unwrap();
    base.set_path(raw);
    let encoded = base.path().trim_start_matches('/').to_string();
    if raw.contains('%') { raw.to_string() } else { encoded }
}

async fn items(client: &reqwest::Client, path: &str, q: &str, page: usize) -> Option<String> {
    let mut paths = vec![path.to_string()];
    if path == "items" {
        paths.extend(ITEM_TABS.iter().map(|t| format!("items/{t}")));
    }
    let jobs: Vec<_> = paths.into_iter().map(|p| tokio::spawn(fetch(client.clone(), p))).collect();
    let mut seen = HashSet::new();
    let mut all = Vec::new();
    let mut ok = false;
    for job in jobs {
        if let Ok(Ok(html)) = job.await {
            ok = true;
            all.extend(rows(&html, q).into_iter().filter(|r| seen.insert(r.clone())));
        }
    }
    if !ok {
        return None;
    }
    let pages = all.len().div_ceil(PER_PAGE).max(1);
    let page = page.clamp(1, pages);
    let mut out = String::from("<h1>Item</h1><div class=\"links\">");
    for t in ITEM_TABS {
        out.push_str(&format!("<a href=\"/items/{t}\">{}</a>", t.replace('-', " ")));
    }
    out.push_str(&format!("</div><p>{} item</p><table>", all.len()));
    out.extend(all.into_iter().skip((page - 1) * PER_PAGE).take(PER_PAGE));
    let qs = Url::parse_with_params("http://x", [("q", q)]).ok()?.query()?.to_string();
    out.push_str("</table><div class=\"pager\">");
    let to = |n: usize, label: &str| format!("<a href=\"/{path}?{}&amp;page={n}\">{label}</a>", esc(&qs));
    out.push_str(&if page > 1 { to(page - 1, "Sebelumnya") } else { "<span></span>".into() });
    out.push_str(&format!("<span>{page} / {pages}</span>"));
    out.push_str(&if page < pages { to(page + 1, "Berikutnya") } else { "<span></span>".into() });
    out.push_str("</div>");
    Some(out)
}

fn valid(path: &str) -> bool {
    let parts: Vec<_> = path.split('/').collect();
    path.is_empty()
        || (parts.len() <= 3
            && NAV.iter().any(|(p, _)| *p == parts[0])
            && parts.iter().all(|s| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "-&'%".contains(c))))
}

fn shell(path: &str, q: &str, body: &str) -> String {
    let section = path.split('/').next().unwrap_or_default();
    let nav: String = NAV.iter().map(|(p, n)| format!("<a href=\"/{p}\"{}>{n}</a>", if *p == section { " class=\"on\"" } else { "" })).collect();
    let search = if ["characters", "echos", "weapons", "items"].contains(&path) || path.starts_with("items/") {
        format!("<form action=\"/{}\"><input name=\"q\" value=\"{}\" placeholder=\"Cari nama\" aria-label=\"Cari nama\"><button>Cari</button></form>", esc(path), esc(q))
    } else {
        String::new()
    };
    format!("<!doctype html><html lang=\"id\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Database Wuthering Waves</title><link rel=\"stylesheet\" href=\"https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@400;700&amp;display=swap\"><style>{}</style><nav>{nav}</nav><main>{search}{body}</main><footer>Data dan gambar dari wuthering.gg. Tidak berafiliasi dengan Kuro Games.</footer><script>{}</script></html>", include_str!("style.css"), include_str!("app.js"))
}

async fn handler(req: Request) -> Result<Response<ResponseBody>, Error> {
    let url = Url::parse("http://x")?.join(&req.uri().to_string())?;
    let param = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned()).unwrap_or_default();
    let path = route(&url);
    let q = param("q").trim().to_lowercase();
    let page = param("page").parse().unwrap_or(1);
    let body = if !valid(&path) {
        Err("Halaman tidak dikenal".to_string())
    } else if path == "map" {
        Ok("<h1>Peta</h1><div id=\"map\">Memuat peta...</div>".to_string())
    } else if path == "builder" {
        Ok("<h1>Builder</h1><div id=\"builder\">Memuat karakter...</div>".to_string())
    } else {
        let client = reqwest::Client::builder().user_agent("Mozilla/5.0").timeout(std::time::Duration::from_secs(8)).build()?;
        if path == "items" || path.starts_with("items/") {
            items(&client, &path, &q, page).await.ok_or_else(|| "Daftar item tidak bisa diambil".to_string())
        } else {
            fetch(client, path.clone()).await.map(|h| content(&h, &q)).and_then(|s| if s.is_empty() { Err("Isi halaman kosong".to_string()) } else { Ok(s) })
        }
    };
    let (status, cache, body) = match body {
        Ok(b) => (200, "s-maxage=600, stale-while-revalidate=3600", b),
        Err(e) => {
            eprintln!("{path}: {e}");
            (502, "no-store", format!("<h1>Data belum bisa diambil</h1><p>{}</p>", esc(&e)))
        }
    };
    Ok(Response::builder()
        .status(status)
        .header("content-type", "text/html; charset=utf-8")
        .header("cache-control", cache)
        .body(ResponseBody::from(shell(&path, &q, &body)))?)
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    run(service_fn(handler)).await
}

#[cfg(test)]
mod t {
    #[test]
    fn renders() {
        let h = r#"<div class="main-layout"><nav>x</nav><ul><li class="cha-card"><a href="/id/characters/a" onclick="y"><img src="/i.png" alt="Anna">Anna</a></li></ul></div>"#;
        let out = super::content(h, "");
        assert!(out.contains("href=\"/characters/a\"") && out.contains("wuthering.gg/i.png") && !out.contains("onclick"));
        assert!(!super::content(h, "zzz").contains("Anna"));
        let r = |u: &str| super::route(&reqwest::Url::parse(u).unwrap());
        assert_eq!(r("http://x/codes"), "codes");
        assert_eq!(r("http://x/api/data?p=echos/a"), "echos/a");
        assert_eq!(r("http://x/api/data"), "");
        assert!(super::valid("guide/adventure/x") && !super::valid("../x"));
    }
}
