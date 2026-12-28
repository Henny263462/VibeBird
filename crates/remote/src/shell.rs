use crate::{Result, Session};
use russh::ChannelMsg;
use tokio::sync::mpsc;

pub enum Order {
    Type(Vec<u8>),
    Resize(u32, u32),
}

#[derive(Clone)]
pub struct Shell(mpsc::UnboundedSender<Order>);

impl Shell {
    pub async fn open(session: &Session, columns: u32, rows: u32) -> Result<(Self, mpsc::Receiver<Vec<u8>>)> {
        let channel = session.channel().await?;
        channel.request_pty(false, "xterm-256color", columns, rows, 0, 0, &[]).await?;
        let _ = channel.set_env(false, "COLORTERM", "truecolor").await;
        channel.request_shell(true).await?;
        let (mut reading, writing) = channel.split();
        let (orders, mut waiting) = mpsc::unbounded_channel();
        let (output, received) = mpsc::channel(256);
        tokio::spawn(async move {
            while let Some(message) = reading.wait().await {
                let data = match message {
                    ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => data,
                    ChannelMsg::Close => break,
                    _ => continue,
                };
                if output.send(data.to_vec()).await.is_err() {
                    break;
                }
            }
        });
        tokio::spawn(async move {
            while let Some(order) = waiting.recv().await {
                let sent = match order {
                    Order::Type(data) => writing.data_bytes(data).await,
                    Order::Resize(columns, rows) => writing.window_change(columns, rows, 0, 0).await,
                };
                if sent.is_err() {
                    return;
                }
            }
            let _ = writing.close().await;
        });
        Ok((Self(orders), received))
    }

    pub fn send(&self, data: impl Into<Vec<u8>>) {
        let _ = self.0.send(Order::Type(data.into()));
    }

    pub fn resize(&self, columns: u32, rows: u32) {
        let _ = self.0.send(Order::Resize(columns, rows));
    }
}
