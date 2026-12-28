use crate::device::Seen;
use crate::hub::Hub;
use gpui::Context;
use std::time::{Duration, Instant};
use vibebird_remote::{HOST_PORT, STAGE_PORT, knock};

const AGAIN: Duration = Duration::from_secs(25);

impl Hub {
    pub fn scout(&mut self, cx: &mut Context<Self>) {
        let due = |seen: Option<&Seen>| seen.is_none_or(|seen| seen.asked.elapsed() > AGAIN);
        let addresses: Vec<String> =
            self.items.iter().map(|item| item.target.address.clone()).filter(|address| due(self.seen.get(address))).collect();
        for address in addresses {
            let Ok(place) = address.parse() else { continue };
            self.seen.entry(address.clone()).and_modify(|seen| seen.asked = Instant::now()).or_insert_with(Seen::new);
            let knocking = self.runtime.spawn(async move { tokio::join!(knock(place, HOST_PORT), knock(place, STAGE_PORT)) });
            cx.spawn(async move |this, cx| {
                let Ok(((kind, about), (stage, deep))) = knocking.await else { return };
                let _ = this.update(cx, |hub, _| {
                    if let Some(seen) = hub.seen.get_mut(&address) {
                        seen.answered(kind, stage, if about.system.is_empty() { deep } else { about });
                        let old = hub.saved.met.get(&address).cloned().unwrap_or_default();
                        if let Some(met) = seen.learned(&old) {
                            hub.saved.met.insert(address, met);
                            hub.saved.store();
                        }
                    }
                });
            })
            .detach();
        }
    }
}
