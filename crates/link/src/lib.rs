mod wire;
mod words;

use hyper_util::rt::TokioIo;
use prost::Message;
use std::time::Duration;
use tonic::client::Grpc;
use tonic::codegen::http::uri::PathAndQuery;
use tonic::transport::{Channel, Endpoint};
use tonic::{Code, Request, Status};
use tonic_prost::ProstCodec;
use words::{Choice, LoginReply, LoginRequest, Networks, Nothing, Peer, StatusReply, StatusRequest, WaitRequest};

const SHORT: Duration = Duration::from_secs(10);
const LONG: Duration = Duration::from_secs(60);
const BROWSER: Duration = Duration::from_secs(15 * 60);
const EVERYTHING: &str = "0.0.0.0/0";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Der NetBird-Dienst läuft nicht.")]
    Missing,
    #[error("{0}")]
    NetBird(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Connected,
    Connecting,
    SignedOut,
    Off,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Login {
    pub link: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub name: String,
    pub address: String,
    pub linked: bool,
    pub relayed: bool,
    pub latency_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Overview {
    pub state: State,
    pub version: String,
    pub server: String,
    pub problem: String,
    pub name: String,
    pub address: String,
    pub devices: Vec<Device>,
    pub networks: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Exit {
    pub id: String,
    pub selected: bool,
}

#[derive(Clone)]
pub struct NetBird(Channel);

impl NetBird {
    pub fn new() -> Self {
        let endpoint = Endpoint::from_static("http://netbird");
        Self(endpoint.connect_with_connector_lazy(tower::service_fn(|_| async { wire::open().await.map(TokioIo::new) })))
    }

    pub async fn overview(&self) -> Result<Overview> {
        let reply: StatusReply = self.call("Status", StatusRequest { full: true, probe: false }, SHORT).await?;
        Ok(overview(reply))
    }

    pub async fn login(&self, server: &str, setup_key: &str) -> Result<Option<Login>> {
        let request = LoginRequest { setup_key: setup_key.into(), server: server.into() };
        let reply: LoginReply = self.call("Login", request, LONG).await?;
        let link = if reply.whole_link.is_empty() { reply.link } else { reply.whole_link };
        Ok(reply.browser.then_some(Login { link, code: reply.code }))
    }

    pub async fn wait_login(&self, code: &str) -> Result<()> {
        self.call("WaitSSOLogin", WaitRequest { code: code.into() }, BROWSER).await.map(|_: Nothing| ())
    }

    pub async fn up(&self) -> Result<()> {
        self.call("Up", Nothing {}, LONG).await.map(|_: Nothing| ())
    }

    pub async fn down(&self) -> Result<()> {
        self.call("Down", Nothing {}, LONG).await.map(|_: Nothing| ())
    }

    pub async fn sign_out(&self) -> Result<()> {
        self.call("Logout", Nothing {}, LONG).await.map(|_: Nothing| ())
    }

    pub async fn exits(&self) -> Result<Vec<Exit>> {
        let networks: Networks = self.call("ListNetworks", Nothing {}, SHORT).await?;
        let exits = networks.routes.into_iter().filter(|route| route.range.starts_with(EVERYTHING));
        Ok(exits.map(|route| Exit { id: route.id, selected: route.selected }).collect())
    }

    pub async fn choose_exit(&self, chosen: Option<&str>) -> Result<()> {
        let ids: Vec<String> = self.exits().await?.into_iter().filter(|exit| exit.selected).map(|exit| exit.id).collect();
        if !ids.is_empty() {
            let _: Nothing = self.call("DeselectNetworks", Choice { ids, append: false }, LONG).await?;
        }
        if let Some(chosen) = chosen {
            let _: Nothing = self.call("SelectNetworks", Choice { ids: vec![chosen.into()], append: true }, LONG).await?;
        }
        Ok(())
    }

    async fn call<Q, A>(&self, name: &str, question: Q, patience: Duration) -> Result<A>
    where
        Q: Message + Send + Sync + 'static,
        A: Message + Default + Send + Sync + 'static,
    {
        let mut client = Grpc::new(self.0.clone());
        client.ready().await.map_err(|_| Error::Missing)?;
        let path = PathAndQuery::try_from(format!("/daemon.DaemonService/{name}")).expect("path");
        let mut request = Request::new(question);
        request.set_timeout(patience);
        let codec: ProstCodec<Q, A> = ProstCodec::default();
        let asking = tokio::time::timeout(patience, client.unary(request, path, codec));
        match asking.await {
            Ok(Ok(reply)) => Ok(reply.into_inner()),
            Ok(Err(status)) => Err(explain(status)),
            Err(_) => Err(Error::NetBird("deadline exceeded".into())),
        }
    }
}

impl Default for NetBird {
    fn default() -> Self {
        Self::new()
    }
}

fn explain(status: Status) -> Error {
    if status.code() == Code::Unavailable { Error::Missing } else { Error::NetBird(status.message().to_string()) }
}

fn overview(reply: StatusReply) -> Overview {
    let full = reply.full.unwrap_or_default();
    let (server, own) = (full.server.unwrap_or_default(), full.own.unwrap_or_default());
    let state = match reply.status.as_str() {
        "Connected" => State::Connected,
        "Connecting" => State::Connecting,
        "NeedsLogin" | "LoginFailed" | "SessionExpired" => State::SignedOut,
        _ => State::Off,
    };
    Overview {
        state,
        version: reply.version,
        server: server.address.trim_end_matches(":443").to_string(),
        problem: server.error,
        name: before(&own.name, '.'),
        address: before(&own.address, '/'),
        devices: full.peers.into_iter().map(device).collect(),
        networks: full.networks,
    }
}

fn device(peer: Peer) -> Device {
    let latency = peer.latency.unwrap_or_default();
    Device {
        name: before(&peer.name, '.'),
        address: before(&peer.address, '/'),
        linked: peer.status == "Connected",
        relayed: peer.relayed,
        latency_ms: latency.seconds as f64 * 1000. + f64::from(latency.nanos) / 1_000_000.,
    }
}

fn before(text: &str, end: char) -> String {
    text.split(end).next().unwrap_or_default().to_string()
}
