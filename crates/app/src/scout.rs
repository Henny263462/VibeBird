use crate::device::Seen;
use crate::hub::Hub;
use gpui::Context;
use std::time::{Duration, Instant};
use vibebird_remote::{Kind, knock};

const AGAIN: Duration = Duration::from_secs(25);

impl Hub {
    pub fn scout(&mut self, cx: &mut Context<Self>) {
        let due = |seen: Option<&Seen>| seen.is_none_or(|seen| seen.asked.elapsed() > AGAIN);
        let addresses: Vec<String> =
            self.items.iter().map(|item| item.target.address.clone()).filter(|address| due(self.seen.get(address))).collect();
        for address in addresses {
            let Ok(place) = address.parse() else { continue };
            self.seen.entry(address.clone()).and_modify(|seen| seen.asked = Instant::now()).or_insert_with(Seen::new);
            let knocking = self.runtime.spawn(knock(place));
            cx.spawn(async move |this, cx| {
                let kind = knocking.await.unwrap_or(Kind::Silent);
                let _ = this.update(cx, |hub, _| {
                    if let Some(seen) = hub.seen.get_mut(&address) {
                        seen.answered(kind);
                    }
                });
            })
            .detach();
        }
    }
}
