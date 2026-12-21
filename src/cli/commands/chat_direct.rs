use crate::api::ApiClient;
use anyhow::{Context, Result, ensure};
use clap::Args;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use uuid::Uuid;

#[derive(Args)]
pub struct DirectArgs {
    /// Assistant enabled in your personal settings
    #[arg(long, value_parser = ["dots", "duet"])]
    agent: String,
    /// Pin the listening session to this organization
    #[arg(long)]
    pub org: String,
    /// Exchange length-prefixed JSON with Chrome via native messaging
    #[arg(long)]
    native: bool,
    /// Stop after one listen, even when no request arrives
    #[arg(long)]
    once: bool,
    /// Exchange newline-delimited JSON with a local client
    #[arg(long, required_unless_present = "native", conflicts_with = "native")]
    json: bool,
}

const MAX_FRAME: usize = 128 * 1024;

fn input(mut reader: impl BufRead, native: bool) -> Result<Value> {
    let mut bytes = Vec::new();
    if native {
        let mut size = [0; 4];
        reader.read_exact(&mut size)?;
        let length = u32::from_ne_bytes(size) as usize;
        ensure!(length <= MAX_FRAME, "Oversized message");
        bytes.resize(length, 0);
        reader.read_exact(&mut bytes)?;
    } else {
        reader
            .take(MAX_FRAME as u64 + 1)
            .read_until(b'\n', &mut bytes)?;
        ensure!(
            bytes.len() <= MAX_FRAME && bytes.ends_with(b"\n"),
            "Expected a JSON line"
        );
    }
    serde_json::from_slice(&bytes).context("Invalid direct chat message")
}

fn output(mut writer: impl Write, native: bool, message: &Value) -> Result<()> {
    let bytes = serde_json::to_vec(message)?;
    ensure!(bytes.len() <= MAX_FRAME, "Oversized message");
    if native {
        writer.write_all(&(bytes.len() as u32).to_ne_bytes())?;
    }
    writer.write_all(&bytes)?;
    if !native {
        writer.write_all(b"\n")?;
    }
    writer.flush()?;
    Ok(())
}

fn matched_reply<'a>(response: &'a Value, marker: &str) -> Option<&'a str> {
    let text = response["answer"].as_str()?.trim();
    let (first, rest) = text.split_once('\n')?;
    let (body, last) = rest.rsplit_once('\n')?;
    let body = body.trim();
    (first.trim() == marker
        && last.trim() == format!("END-{marker}")
        && !body.is_empty()
        && !body.contains(marker)
        && body.chars().count() <= 10_000)
        .then_some(body)
}

fn prompt_for(agent: &str, marker: &str, text: &str) -> Value {
    let prompt = format!(
        "Addness から本人の依頼です。回答は元の部屋に掲載されます。ほかの会話や秘密情報を含めず、ツールで返信せず、回答をここに1通で書いてください。先頭行には {marker} だけを、最終行には END-{marker} だけを書いてください。\n\n{}",
        text
    );
    json!({"status":"request","agent":agent,"prompt":prompt,"marker":marker})
}

pub async fn run(args: &DirectArgs, client: &ApiClient) -> Result<()> {
    let session = Uuid::new_v4().to_string();
    let agent = args.agent.as_str();
    let send = |v: Value| output(io::stdout().lock(), args.native, &v);
    let receive = || input(io::stdin().lock(), args.native);
    loop {
        let marker = format!("ADDNESS-{}", Uuid::new_v4().simple());
        if args.native {
            let ready = receive()?;
            ensure!(ready["ready"] == agent, "Wrong target");
            if ready["test"] == true {
                send(prompt_for(
                    agent,
                    &marker,
                    "接続テストです。上記の開始行と終了行の間に、17+25 の答えを半角数字だけで書いてください。外部操作は不要です。",
                ))?;
                let ok = matched_reply(&receive()?, &marker) == Some("42");
                let status = if ok { "verified" } else { "unconfirmed" };
                return send(json!({"status":status,"agent":agent}));
            }
        }
        let Some(request) = client.listen_chat_agent(agent, &session, args.once).await? else {
            send(json!({"status":"idle","agent":agent}))?;
            if args.once {
                return Ok(());
            }
            continue;
        };
        let id = Uuid::parse_str(&request.request_id)?;
        send(prompt_for(agent, &marker, &request.text))?;
        let response = receive()?;
        if let Some(answer) = matched_reply(&response, &marker) {
            client.reply_chat_agent(id, answer).await?;
            send(json!({"status":"replied","agent":agent}))?;
        } else {
            client.reply_chat_agent(id, "AI の回答を確認できませんでした。再送前に本人の会話と接続状態を確認してください。").await?;
            send(json!({"status":"unconfirmed","agent":agent}))?;
            anyhow::bail!("No matching response");
        }
        if args.once {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_framing_is_bounded_and_independent_of_line_breaks() {
        let mut bytes = Vec::new();
        let message = json!({"answer":"test\n答え\nEND-test"});
        output(&mut bytes, true, &message).unwrap();
        assert_eq!(
            u32::from_ne_bytes(bytes[..4].try_into().unwrap()) as usize,
            bytes.len() - 4
        );
        assert_eq!(input(&bytes[..], true).unwrap(), message);
        assert!(input(&u32::MAX.to_ne_bytes()[..], true).is_err());
        assert!(input(&bytes[..bytes.len() - 1], true).is_err());
    }

    #[test]
    fn accepts_only_a_complete_response_for_this_request() {
        let message = json!({"answer":"A\r\n回答\r\nEND-A"});
        assert_eq!(matched_reply(&message, "A"), Some("回答"));
        for text in [
            "B\nother\nEND-B",
            "A\npartial",
            "A\n\nEND-A",
            "A\nA\nEND-A",
            "A\nanswer\nEND-B",
            "A\nanswer\nEND-A\nextra",
        ] {
            assert_eq!(matched_reply(&json!({"answer":text}), "A"), None);
        }
    }
}
