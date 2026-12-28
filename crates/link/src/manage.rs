use crate::config::{Change, Config, Named, Profile, Profiles, Report, Reported, Turn};
use crate::words::{Choice, Networks, Nothing};
use crate::{EVERYTHING, LONG, NetBird, Result, SHORT};
use std::time::Duration;

const REPORT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    pub id: String,
    pub range: String,
    pub domains: Vec<String>,
    pub selected: bool,
}

impl Network {
    pub fn is_exit(&self) -> bool {
        self.range.starts_with(EVERYTHING)
    }
}

impl NetBird {
    pub async fn config(&self) -> Result<Config> {
        self.call("GetConfig", Nothing {}, SHORT).await
    }

    pub async fn change(&self, change: Change) -> Result<()> {
        self.call("SetConfig", change, SHORT).await.map(|_: Nothing| ())
    }

    pub async fn reconnect(&self) -> Result<()> {
        self.down().await?;
        self.up().await
    }

    pub async fn networks(&self) -> Result<Vec<Network>> {
        let found: Networks = self.call("ListNetworks", Nothing {}, SHORT).await?;
        let network = |route: crate::words::Route| Network { id: route.id, range: route.range, domains: route.domains, selected: route.selected };
        Ok(found.routes.into_iter().map(network).collect())
    }

    pub async fn choose(&self, ids: Vec<String>, on: bool) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let name = if on { "SelectNetworks" } else { "DeselectNetworks" };
        self.call(name, Choice { ids, append: on }, LONG).await.map(|_: Nothing| ())
    }

    pub async fn choose_exit(&self, chosen: Option<&str>) -> Result<()> {
        let found = self.networks().await?;
        let old = found.into_iter().filter(|network| network.is_exit() && network.selected).map(|network| network.id).collect();
        self.choose(old, false).await?;
        self.choose(chosen.map(str::to_string).into_iter().collect(), true).await
    }

    pub async fn profiles(&self) -> Result<Vec<Profile>> {
        self.call("ListProfiles", Nothing {}, SHORT).await.map(|found: Profiles| found.profiles)
    }

    pub async fn add_profile(&self, name: &str) -> Result<()> {
        self.call("AddProfile", Named { profile: name.into() }, SHORT).await.map(|_: Nothing| ())
    }

    pub async fn remove_profile(&self, id: &str) -> Result<()> {
        self.call("RemoveProfile", Named { profile: id.into() }, LONG).await.map(|_: Nothing| ())
    }

    pub async fn switch_profile(&self, id: &str) -> Result<()> {
        let _ = self.down().await;
        let _: Nothing = self.call("SwitchProfile", Turn { profile: Some(id.into()) }, LONG).await?;
        self.up().await
    }

    pub async fn report(&self, report: Report) -> Result<Reported> {
        self.call("DebugBundle", report, REPORT).await
    }
}
