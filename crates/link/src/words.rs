use prost::Message;

#[derive(Clone, PartialEq, Message)]
pub struct Nothing {}

#[derive(Clone, PartialEq, Message)]
pub struct StatusRequest {
    #[prost(bool, tag = "1")]
    pub full: bool,
    #[prost(bool, tag = "2")]
    pub probe: bool,
}

#[derive(Clone, PartialEq, Message)]
pub struct StatusReply {
    #[prost(string, tag = "1")]
    pub status: String,
    #[prost(message, optional, tag = "2")]
    pub full: Option<Full>,
    #[prost(string, tag = "3")]
    pub version: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct Full {
    #[prost(message, optional, tag = "1")]
    pub server: Option<Server>,
    #[prost(message, optional, tag = "3")]
    pub own: Option<Own>,
    #[prost(message, repeated, tag = "4")]
    pub peers: Vec<Peer>,
    #[prost(uint64, tag = "11")]
    pub networks: u64,
}

#[derive(Clone, PartialEq, Message)]
pub struct Server {
    #[prost(string, tag = "1")]
    pub address: String,
    #[prost(bool, tag = "2")]
    pub connected: bool,
    #[prost(string, tag = "3")]
    pub error: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct Own {
    #[prost(string, tag = "1")]
    pub address: String,
    #[prost(string, tag = "4")]
    pub name: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct Peer {
    #[prost(string, tag = "1")]
    pub address: String,
    #[prost(string, tag = "3")]
    pub status: String,
    #[prost(bool, tag = "5")]
    pub relayed: bool,
    #[prost(string, tag = "9")]
    pub name: String,
    #[prost(int64, tag = "13")]
    pub received: i64,
    #[prost(int64, tag = "14")]
    pub sent: i64,
    #[prost(message, optional, tag = "17")]
    pub latency: Option<Span>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Span {
    #[prost(int64, tag = "1")]
    pub seconds: i64,
    #[prost(int32, tag = "2")]
    pub nanos: i32,
}

#[derive(Clone, PartialEq, Message)]
pub struct LoginRequest {
    #[prost(string, tag = "1")]
    pub setup_key: String,
    #[prost(string, tag = "3")]
    pub server: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct LoginReply {
    #[prost(bool, tag = "1")]
    pub browser: bool,
    #[prost(string, tag = "2")]
    pub code: String,
    #[prost(string, tag = "3")]
    pub link: String,
    #[prost(string, tag = "4")]
    pub whole_link: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct WaitRequest {
    #[prost(string, tag = "1")]
    pub code: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct Networks {
    #[prost(message, repeated, tag = "1")]
    pub routes: Vec<Route>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Route {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub range: String,
    #[prost(bool, tag = "3")]
    pub selected: bool,
    #[prost(string, repeated, tag = "4")]
    pub domains: Vec<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Choice {
    #[prost(string, repeated, tag = "1")]
    pub ids: Vec<String>,
    #[prost(bool, tag = "2")]
    pub append: bool,
}
