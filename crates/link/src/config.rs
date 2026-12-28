use prost::Message;

#[derive(Clone, PartialEq, Message)]
pub struct Config {
    #[prost(string, tag = "1")]
    pub server: String,
    #[prost(string, tag = "4")]
    pub shared_key: String,
    #[prost(string, tag = "6")]
    pub interface: String,
    #[prost(int64, tag = "7")]
    pub port: i64,
    #[prost(int64, tag = "8")]
    pub mtu: i64,
    #[prost(bool, tag = "9")]
    pub manual_start: bool,
    #[prost(bool, tag = "10")]
    pub ssh: bool,
    #[prost(bool, tag = "11")]
    pub rosenpass: bool,
    #[prost(bool, tag = "12")]
    pub rosenpass_optional: bool,
    #[prost(bool, tag = "13")]
    pub silent: bool,
    #[prost(bool, tag = "14")]
    pub lazy: bool,
    #[prost(bool, tag = "15")]
    pub block_inbound: bool,
    #[prost(bool, tag = "16")]
    pub watch_network: bool,
    #[prost(bool, tag = "17")]
    pub no_dns: bool,
    #[prost(bool, tag = "18")]
    pub no_client_routes: bool,
    #[prost(bool, tag = "19")]
    pub no_server_routes: bool,
    #[prost(bool, tag = "20")]
    pub block_lan: bool,
    #[prost(bool, tag = "21")]
    pub ssh_root: bool,
    #[prost(bool, tag = "22")]
    pub ssh_local: bool,
    #[prost(bool, tag = "23")]
    pub ssh_remote: bool,
    #[prost(bool, tag = "24")]
    pub ssh_files: bool,
    #[prost(bool, tag = "25")]
    pub ssh_open: bool,
    #[prost(int32, tag = "26")]
    pub ssh_seconds: i32,
    #[prost(bool, tag = "27")]
    pub no_ipv6: bool,
    #[prost(string, repeated, tag = "28")]
    pub managed: Vec<String>,
    #[prost(bool, tag = "29")]
    pub jobs: bool,
    #[prost(bool, tag = "30")]
    pub vnc: bool,
    #[prost(bool, tag = "31")]
    pub vnc_open: bool,
    #[prost(bool, tag = "32")]
    pub relay_only: bool,
    #[prost(bool, tag = "33")]
    pub quantum: bool,
    #[prost(bool, tag = "34")]
    pub quantum_strict: bool,
}

#[derive(Clone, PartialEq, Message)]
pub struct Change {
    #[prost(string, tag = "2")]
    pub profile: String,
    #[prost(string, tag = "3")]
    pub server: String,
    #[prost(bool, optional, tag = "5")]
    pub rosenpass: Option<bool>,
    #[prost(string, optional, tag = "6")]
    pub interface: Option<String>,
    #[prost(int64, optional, tag = "7")]
    pub port: Option<i64>,
    #[prost(string, optional, tag = "8")]
    pub shared_key: Option<String>,
    #[prost(bool, optional, tag = "9")]
    pub manual_start: Option<bool>,
    #[prost(bool, optional, tag = "10")]
    pub ssh: Option<bool>,
    #[prost(bool, optional, tag = "11")]
    pub rosenpass_optional: Option<bool>,
    #[prost(bool, optional, tag = "12")]
    pub watch_network: Option<bool>,
    #[prost(bool, optional, tag = "13")]
    pub no_client_routes: Option<bool>,
    #[prost(bool, optional, tag = "14")]
    pub no_server_routes: Option<bool>,
    #[prost(bool, optional, tag = "15")]
    pub no_dns: Option<bool>,
    #[prost(bool, optional, tag = "17")]
    pub block_lan: Option<bool>,
    #[prost(bool, optional, tag = "18")]
    pub silent: Option<bool>,
    #[prost(bool, optional, tag = "19")]
    pub lazy: Option<bool>,
    #[prost(bool, optional, tag = "20")]
    pub block_inbound: Option<bool>,
    #[prost(int64, optional, tag = "28")]
    pub mtu: Option<i64>,
    #[prost(bool, optional, tag = "29")]
    pub ssh_root: Option<bool>,
    #[prost(bool, optional, tag = "30")]
    pub ssh_files: Option<bool>,
    #[prost(bool, optional, tag = "31")]
    pub ssh_local: Option<bool>,
    #[prost(bool, optional, tag = "32")]
    pub ssh_remote: Option<bool>,
    #[prost(bool, optional, tag = "33")]
    pub ssh_open: Option<bool>,
    #[prost(int32, optional, tag = "34")]
    pub ssh_seconds: Option<i32>,
    #[prost(bool, optional, tag = "35")]
    pub no_ipv6: Option<bool>,
    #[prost(bool, optional, tag = "38")]
    pub jobs: Option<bool>,
    #[prost(bool, optional, tag = "39")]
    pub vnc: Option<bool>,
    #[prost(bool, optional, tag = "40")]
    pub vnc_open: Option<bool>,
    #[prost(bool, optional, tag = "41")]
    pub relay_only: Option<bool>,
    #[prost(bool, optional, tag = "42")]
    pub quantum: Option<bool>,
    #[prost(bool, optional, tag = "43")]
    pub quantum_strict: Option<bool>,
}

impl Change {
    pub fn to_text(&self) -> String {
        self.encode_to_vec().iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn from_text(text: &str) -> Option<Self> {
        let bytes = (0..text.len()).step_by(2).map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok());
        Self::decode(bytes.collect::<Option<Vec<u8>>>()?.as_slice()).ok()
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct Profile {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(bool, tag = "2")]
    pub active: bool,
    #[prost(string, tag = "3")]
    pub id: String,
}

#[derive(Clone, PartialEq, Message)]
pub(crate) struct Profiles {
    #[prost(message, repeated, tag = "1")]
    pub profiles: Vec<Profile>,
}

#[derive(Clone, PartialEq, Message)]
pub(crate) struct Named {
    #[prost(string, tag = "2")]
    pub profile: String,
}

#[derive(Clone, PartialEq, Message)]
pub(crate) struct Turn {
    #[prost(string, optional, tag = "1")]
    pub profile: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Report {
    #[prost(bool, tag = "1")]
    pub anonymous: bool,
    #[prost(bool, tag = "3")]
    pub system: bool,
    #[prost(string, tag = "4")]
    pub upload: String,
    #[prost(string, tag = "8")]
    pub level: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct Reported {
    #[prost(string, tag = "1")]
    pub path: String,
    #[prost(string, tag = "2")]
    pub key: String,
    #[prost(string, tag = "3")]
    pub problem: String,
}
