//! Small, deterministic mock images, independent of external render software.
use super::*;
use network::{Frame, Order, Scene, Status};

pub(super) fn image(o: &Order, f: &Frame) -> String {
    let scene = o.render.as_ref().map_or_else(
        || {
            if o.draft.title.starts_with("Затмение") {
                Scene::Orbit
            } else if o.draft.title.starts_with("Долина") {
                Scene::Dunes
            } else {
                Scene::Bridge
            }
        },
        |r| r.offer.brief.scene,
    );
    let first = o.render.as_ref().map_or(1, |r| r.offer.brief.first);
    let n = f.number + first - 1;
    let x = 200 + (f.number - 1) * 1500 / o.draft.count.saturating_sub(1).max(1);
    artwork(scene, n, x, o.draft.resolution, Some((o, f)))
}

/// The first frame uses the same artwork before and after reservation.
/// Only the credit line changes once there is an actual lease.
pub(super) fn trial(brief: &Brief, altered: bool) -> String {
    let svg = artwork(brief.scene, brief.first, 200, brief.resolution, None);
    if altered {
        svg.replace(
            "</svg>",
            r##"<rect width="100%" height="100%" fill="#ff4270" opacity=".36"/></svg>"##,
        )
    } else {
        svg
    }
}

fn artwork(scene: Scene, n: u32, x: u32, height: u32, origin: Option<(&Order, &Frame)>) -> String {
    let y = 130 + x.abs_diff(960).pow(2) / 4500;
    let label = origin.map_or_else(|| "ПРОБА".to_owned(), |(o, _)| format!("B{}", 200 + o.id));
    let node = origin.map_or(0, |(_, f)| f.node);
    let attempt = origin.map_or(0, |(_, f)| f.attempt);
    let width = height * 16 / 9;
    let source = match scene {
        Scene::Bridge => {
            let reflection = 1390 - y;
            format!(
                include_str!("../../bridge.svg"),
                n = n,
                node = node,
                attempt = attempt,
                x = x,
                y = y,
                reflection = reflection
            )
            .replace("B101", &label)
        }
        Scene::Dunes | Scene::Orbit => {
            let scenery = if scene == Scene::Dunes {
                format!(
                    r##"<defs>
<linearGradient id="a" x2="0" y2="1"><stop stop-color="#715c8a"/><stop offset=".5" stop-color="#ffa981"/><stop offset="1" stop-color="#ffe9a9"/></linearGradient>
<linearGradient id="b" x2=".9" y2=".6"><stop stop-color="#ffc989"/><stop offset="1" stop-color="#ad473a"/></linearGradient>
<linearGradient id="c" x2=".3" y2="1"><stop stop-color="#f6975d"/><stop offset="1" stop-color="#66243d"/></linearGradient>
</defs><rect width="1920" height="1080" fill="url(#a)"/><circle cx="{x}" cy="{y}" r="112" fill="#fff0c4"/>
<path d="M0 508Q420 319 945 488T1920 436V1080H0" fill="#d77353"/>
<path d="M0 636Q682 349 1111 592T1920 506V1080H0" fill="url(#b)"/>
<path d="M0 614Q542 860 1170 624T1920 621V1080H0" fill="url(#c)"/>
<path d="M0 953Q492 610 1384 871T1920 859V1080H0" fill="#762c3f"/>"##
                )
            } else {
                format!(
                    r##"<defs><radialGradient id="p" cx=".8" cy=".2" r=".82"><stop stop-color="#dff5ff"/><stop offset=".24" stop-color="#95dcff"/><stop offset=".55" stop-color="#5455c8"/><stop offset="1" stop-color="#120f36"/></radialGradient><pattern id="s" width="221" height="156" patternUnits="userSpaceOnUse"><circle r="1.8" cx="25" cy="48" fill="white"/><circle r="1" cx="141" cy="82" fill="white"/><circle r="1" cx="87" cy="134" fill="#a8caff"/></pattern></defs>
<rect width="1920" height="1080" fill="#0c1028"/><rect width="1920" height="1080" fill="url(#s)"/>
<circle cx="939" cy="823" r="610" fill="url(#p)"/><circle cx="{x}" cy="{y}" r="64" fill="url(#p)"/>
<g fill="none" transform="rotate(-15 900 690)"><ellipse cx="931" cy="663" rx="1150" ry="183" stroke="#cff4ff" stroke-width="20" opacity=".5"/><ellipse cx="931" cy="663" rx="1210" ry="210" stroke="#b18ccc" stroke-width="5"/></g>"##
                )
            };
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080" viewBox="0 0 1920 1080">{scenery}<text x="50" y="1030" font-family="monospace" font-size="26" fill="white">ORVION / MOCK · {label} / {n:04} · {node} GPU / {attempt}</text></svg>"#
            )
        }
    };
    let source = if origin.is_none() {
        source.replace("0 GPU / 0", "Blender")
    } else {
        source
    };
    source.replacen(
        "width=\"1920\" height=\"1080\"",
        &format!("width=\"{width}\" height=\"{height}\""),
        1,
    )
}

pub(super) fn batch(lab: &Lab, job: u32, numbers: Vec<u32>) -> Checked<Value> {
    let order = lab
        .net
        .orders
        .get(job.wrapping_sub(1) as usize)
        .filter(|o| o.draft.customer == 1)
        .ok_or("Заказ отсутствует в кабинете.")?;
    if !(1..=16).contains(&numbers.len()) {
        return Err("За один шаг можно запросить от 1 до 16 файлов.");
    }
    let files = numbers
        .into_iter()
        .map(|number| {
            let f = order
                .frames
                .get(number.wrapping_sub(1) as usize)
                .filter(|f| f.state == Status::Paid)
                .ok_or("Кадр ещё не готов к выдаче.")?;
            let svg = image(order, f);
            Ok(json!({"number":number,"checksum":crc32fast::hash(svg.as_bytes()),"svg":svg}))
        })
        .collect::<Checked<Vec<_>>>()?;
    Ok(json!({"workspace":lab.workspace(),"run":lab.run(),"job":job,"files":files}))
}
