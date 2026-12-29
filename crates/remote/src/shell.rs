use crate::{Result, Session};
use russh::{ChannelMsg, Sig};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use tokio::sync::mpsc;

pub(crate) const NAME: &str = "VIBEBIRD_SHELL";
pub(crate) const HEAD: u32 = 7;
pub(crate) const PAST: u32 = 8;

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Head {
    pub columns: u32,
    pub rows: u32,
    pub length: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Running {
    pub id: String,
    pub title: String,
    pub busy: bool,
    pub age: u64,
    pub used: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    Past { columns: u32, rows: u32, data: Vec<u8> },
    Fresh(Vec<u8>),
}

impl Output {
    pub fn data(&self) -> &[u8] {
        let (Self::Past { data, .. } | Self::Fresh(data)) = self;
        data
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Cut,
    Over,
    Taken,
}

enum Order {
    Type(Vec<u8>),
    Resize(u32, u32),
    End,
}

#[derive(Clone)]
pub struct Shell {
    orders: mpsc::UnboundedSender<Order>,
    end: Arc<AtomicU8>,
}

impl Shell {
    pub async fn open(session: &Session, id: &str, columns: u32, rows: u32) -> Result<(Self, mpsc::Receiver<Output>)> {
        let channel = session.channel().await?;
        channel.request_pty(false, "xterm-256color", columns, rows, 0, 0, &[]).await?;
        let _ = channel.set_env(false, "COLORTERM", "truecolor").await;
        if !id.is_empty() {
            channel.set_env(false, NAME, id).await?;
        }
        channel.request_shell(true).await?;
        let (mut reading, writing) = channel.split();
        let (orders, mut waiting) = mpsc::unbounded_channel();
        let (output, received) = mpsc::channel(256);
        let end = Arc::new(AtomicU8::new(End::Cut as u8));
        let ending = end.clone();
        tokio::spawn(async move {
            let (mut head, mut past) = (Head::default(), Vec::new());
            while let Some(message) = reading.wait().await {
                let shown = match message {
                    ChannelMsg::ExtendedData { data, ext: HEAD } => {
                        head = serde_json::from_slice(&data).unwrap_or_default();
                        continue;
                    }
                    ChannelMsg::ExtendedData { data, ext: PAST } => {
                        past.extend_from_slice(&data);
                        if past.len() < head.length {
                            continue;
                        }
                        Output::Past { columns: head.columns, rows: head.rows, data: std::mem::take(&mut past) }
                    }
                    ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => Output::Fresh(data.to_vec()),
                    ChannelMsg::ExitStatus { .. } | ChannelMsg::ExitSignal { .. } => {
                        ending.store(End::Over as u8, Relaxed);
                        continue;
                    }
                    ChannelMsg::Close => {
                        let _ = ending.compare_exchange(End::Cut as u8, End::Taken as u8, Relaxed, Relaxed);
                        break;
                    }
                    _ => continue,
                };
                if output.send(shown).await.is_err() {
                    break;
                }
            }
        });
        tokio::spawn(async move {
            while let Some(order) = waiting.recv().await {
                let sent = match order {
                    Order::Type(data) => writing.data_bytes(data).await,
                    Order::Resize(columns, rows) => writing.window_change(columns, rows, 0, 0).await,
                    Order::End => writing.signal(Sig::TERM).await,
                };
                if sent.is_err() {
                    return;
                }
            }
            let _ = writing.close().await;
        });
        Ok((Self { orders, end }, received))
    }

    pub fn send(&self, data: impl Into<Vec<u8>>) {
        let _ = self.orders.send(Order::Type(data.into()));
    }

    pub fn resize(&self, columns: u32, rows: u32) {
        let _ = self.orders.send(Order::Resize(columns, rows));
    }

    pub fn finish(&self) {
        let _ = self.orders.send(Order::End);
    }

    pub fn end(&self) -> End {
        match self.end.load(Relaxed) {
            1 => End::Over,
            2 => End::Taken,
            _ => End::Cut,
        }
    }
}
