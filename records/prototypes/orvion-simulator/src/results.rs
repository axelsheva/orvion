//! Each demo frame is an original SVG. No scene file, renderer or network is needed.
use crate::{COUNT, Node, Phase, Simulation, Status};
use std::io::{self, Cursor, Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

impl Simulation {
    pub fn result_svg(&self, n: u16) -> Option<String> {
        let f = self.frames().get(usize::from(n.checked_sub(1)?))?;
        if !matches!(
            f.status,
            Status::Submitted | Status::Accepted | Status::Disputed | Status::Paid
        ) {
            return None;
        }
        let node = match f.node? {
            Node::Atlas => "Atlas",
            Node::Vega => "Vega",
        };
        let attempt = f.attempt;
        // The moon and its reflection travel across the sky over the 100 frames.
        let x = 200 + 15 * u32::from(n);
        let y = 130 + x.abs_diff(960).pow(2) / 4500;
        let reflection = 1390 - y;
        Some(format!(
            include_str!("bridge.svg"),
            n = n,
            node = node,
            attempt = attempt,
            x = x,
            y = y,
            reflection = reflection
        ))
    }

    pub fn archive(&self) -> io::Result<Vec<u8>> {
        if !matches!(
            self.phase(),
            Phase::Accepted | Phase::Disputed | Phase::Checking | Phase::Paid
        ) {
            return Err(io::Error::other("Сначала проверьте результаты."));
        }
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for n in 1..=COUNT {
            let image = self
                .result_svg(n)
                .ok_or_else(|| io::Error::other("Нет кадра для архива."))?;
            zip.start_file(format!("B101/{n:04}.svg"), options)?;
            zip.write_all(image.as_bytes())?;
        }
        Ok(zip.finish()?.into_inner())
    }
}
