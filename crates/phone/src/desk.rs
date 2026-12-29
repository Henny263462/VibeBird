use crate::door::Door;
use crate::words::Trouble;
use std::net::Ipv4Addr;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Running {
    pub id: String,
    pub title: String,
    pub busy: bool,
    pub age: u64,
    pub used: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Lan {
    pub mac: Vec<u8>,
    pub address: String,
    pub prefix: u8,
}

impl From<vibebird_remote::Lan> for Lan {
    fn from(lan: vibebird_remote::Lan) -> Self {
        Self { mac: lan.mac.to_vec(), address: lan.address.to_string(), prefix: lan.prefix }
    }
}

impl Lan {
    fn known(&self) -> Option<vibebird_remote::Lan> {
        let address: Ipv4Addr = self.address.parse().ok()?;
        Some(vibebird_remote::Lan { mac: self.mac.as_slice().try_into().ok()?, address, prefix: self.prefix })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum Deed {
    Lock,
    Sleep,
    Restart,
    Off,
}

impl From<Deed> for vibebird_remote::Deed {
    fn from(deed: Deed) -> Self {
        match deed {
            Deed::Lock => Self::Lock,
            Deed::Sleep => Self::Sleep,
            Deed::Restart => Self::Restart,
            Deed::Off => Self::Off,
        }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl Door {
    pub async fn shells(&self) -> Result<Vec<Running>, Trouble> {
        let all = self.session.shells().await?;
        let one = |vibebird_remote::Running { id, title, busy, age, used }| Running { id, title, busy, age, used };
        Ok(all.into_iter().map(one).collect())
    }

    pub async fn end_shell(&self, id: String) -> Result<(), Trouble> {
        Ok(self.session.end_shell(&id).await?)
    }

    pub async fn lans(&self) -> Result<Vec<Lan>, Trouble> {
        Ok(self.session.lans().await?.into_iter().map(Lan::from).collect())
    }

    pub async fn wake(&self, lans: Vec<Lan>) -> Result<bool, Trouble> {
        Ok(self.session.wake(lans.iter().filter_map(Lan::known).collect()).await?)
    }

    pub async fn power(&self, deed: Deed) -> Result<(), Trouble> {
        Ok(self.session.power(deed.into()).await?)
    }
}
