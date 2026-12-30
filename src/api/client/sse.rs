use anyhow::{Result, bail};
use reqwest::Response;

/// Incremental WHATWG Server-Sent Events parser.
///
/// Replaces `eventsource-stream` (RUSTSEC-2026-0733: panics on a leading UTF-8 BOM)
/// while keeping the same `(event_type, data)` contract used by AI chat streams.
#[derive(Default)]
pub(super) struct SseParser {
    bom_resolved: bool,
    pending_utf8: Vec<u8>,
    line_buf: String,
    pending_cr: bool,
    event_type: Option<String>,
    data: String,
    has_data: bool,
}

impl SseParser {
    pub(super) fn push_bytes<F>(&mut self, bytes: &[u8], on_event: &mut F) -> Result<()>
    where
        F: FnMut(&str, &str) -> Result<()>,
    {
        if bytes.is_empty() {
            return Ok(());
        }
        self.pending_utf8.extend_from_slice(bytes);

        if !self.bom_resolved {
            const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];
            if self.pending_utf8.starts_with(UTF8_BOM) {
                self.pending_utf8.drain(..UTF8_BOM.len());
                self.bom_resolved = true;
            } else if self.pending_utf8.len() < UTF8_BOM.len()
                && UTF8_BOM.starts_with(&self.pending_utf8)
            {
                return Ok(());
            } else {
                self.bom_resolved = true;
            }
        }

        match std::str::from_utf8(&self.pending_utf8) {
            Ok(valid) => {
                let chunk = valid.to_string();
                self.pending_utf8.clear();
                self.push_str(&chunk, on_event)?;
            }
            Err(err) => {
                let valid_up_to = err.valid_up_to();
                if valid_up_to > 0 {
                    let chunk = std::str::from_utf8(&self.pending_utf8[..valid_up_to])
                        .expect("valid_up_to guarantees valid UTF-8")
                        .to_string();
                    self.pending_utf8.drain(..valid_up_to);
                    self.push_str(&chunk, on_event)?;
                }
                if err.error_len().is_some() {
                    bail!("invalid UTF-8 sequence in SSE stream");
                }
            }
        }

        Ok(())
    }

    pub(super) fn finish<F>(&mut self, on_event: &mut F) -> Result<()>
    where
        F: FnMut(&str, &str) -> Result<()>,
    {
        if !self.bom_resolved && !self.pending_utf8.is_empty() {
            self.bom_resolved = true;
            let remaining = std::mem::take(&mut self.pending_utf8);
            self.push_bytes(&remaining, on_event)?;
        }
        if !self.pending_utf8.is_empty() {
            bail!("incomplete UTF-8 sequence at end of SSE stream");
        }
        self.pending_cr = false;
        Ok(())
    }

    fn push_str<F>(&mut self, text: &str, on_event: &mut F) -> Result<()>
    where
        F: FnMut(&str, &str) -> Result<()>,
    {
        for ch in text.chars() {
            if self.pending_cr {
                self.pending_cr = false;
                if ch == '\n' {
                    continue;
                }
            }

            match ch {
                '\n' => self.process_line(on_event)?,
                '\r' => {
                    self.process_line(on_event)?;
                    self.pending_cr = true;
                }
                other => self.line_buf.push(other),
            }
        }
        Ok(())
    }

    fn process_line<F>(&mut self, on_event: &mut F) -> Result<()>
    where
        F: FnMut(&str, &str) -> Result<()>,
    {
        let line = std::mem::take(&mut self.line_buf);
        if line.is_empty() {
            if self.has_data {
                let event_type = self
                    .event_type
                    .take()
                    .unwrap_or_else(|| "message".to_string());
                let data = std::mem::take(&mut self.data);
                self.has_data = false;
                on_event(&event_type, &data)?;
            } else {
                self.event_type = None;
            }
            return Ok(());
        }

        if line.starts_with(':') {
            return Ok(());
        }

        let (field, value) = match line.split_once(':') {
            Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
            None => (line.as_str(), ""),
        };

        match field {
            "event" => {
                self.event_type = Some(value.to_string());
            }
            "data" => {
                if self.has_data {
                    self.data.push('\n');
                }
                self.data.push_str(value);
                self.has_data = true;
            }
            _ => {}
        }

        Ok(())
    }
}

pub(super) async fn consume_sse_stream<F>(mut response: Response, mut on_event: F) -> Result<()>
where
    F: FnMut(&str, &str) -> Result<()>,
{
    let mut parser = SseParser::default();
    while let Some(chunk) = response.chunk().await? {
        parser.push_bytes(&chunk, &mut on_event)?;
    }
    parser.finish(&mut on_event)
}

#[cfg(test)]
mod tests {
    use super::SseParser;

    #[test]
    fn handles_leading_utf8_bom_without_panicking() {
        let mut parser = SseParser::default();
        let mut events = Vec::new();
        // Split the 3-byte BOM across two chunks as well.
        parser
            .push_bytes(&[0xEF, 0xBB], &mut |e, d| {
                events.push((e.to_string(), d.to_string()));
                Ok(())
            })
            .unwrap();
        parser
            .push_bytes(
                b"\xBFevent: text_delta\ndata: {\"text\":\"ok\"}\n\n",
                &mut |e, d| {
                    events.push((e.to_string(), d.to_string()));
                    Ok(())
                },
            )
            .unwrap();
        parser
            .finish(&mut |e, d| {
                events.push((e.to_string(), d.to_string()));
                Ok(())
            })
            .unwrap();
        assert_eq!(
            events,
            vec![("text_delta".to_string(), r#"{"text":"ok"}"#.to_string())]
        );
    }

    #[test]
    fn handles_split_multibyte_utf8_and_crlf_across_chunks() {
        let mut parser = SseParser::default();
        let mut events = Vec::new();
        let payload = "event: text_delta\r\ndata: こんにちは\r\ndata: 世界\r\n\r\n: keepalive\n\ndata: default_evt\n\n";
        let bytes = payload.as_bytes();
        // Feed 1 byte at a time to exercise every boundary (UTF-8, CRLF, BOM check).
        for b in bytes {
            parser
                .push_bytes(&[*b], &mut |e, d| {
                    events.push((e.to_string(), d.to_string()));
                    Ok(())
                })
                .unwrap();
        }
        parser
            .finish(&mut |e, d| {
                events.push((e.to_string(), d.to_string()));
                Ok(())
            })
            .unwrap();
        assert_eq!(
            events,
            vec![
                ("text_delta".to_string(), "こんにちは\n世界".to_string()),
                ("message".to_string(), "default_evt".to_string()),
            ]
        );
    }

    #[test]
    fn ignores_event_without_data_and_incomplete_trailing_event() {
        let mut parser = SseParser::default();
        let mut events = Vec::new();
        parser
            .push_bytes(
                b"event: empty\n\nevent: partial\ndata: unfinished\n",
                &mut |e, d| {
                    events.push((e.to_string(), d.to_string()));
                    Ok(())
                },
            )
            .unwrap();
        parser
            .finish(&mut |e, d| {
                events.push((e.to_string(), d.to_string()));
                Ok(())
            })
            .unwrap();
        assert!(events.is_empty());
    }

    #[test]
    fn dispatches_cr_only_event_immediately_without_waiting_for_next_byte() {
        let mut parser = SseParser::default();
        let mut events = Vec::new();
        parser
            .push_bytes(b"event: text_delta\rdata: hello\r\r", &mut |e, d| {
                events.push((e.to_string(), d.to_string()));
                Ok(())
            })
            .unwrap();
        assert_eq!(
            events,
            vec![("text_delta".to_string(), "hello".to_string())]
        );
    }
}
