use crate::device::Target;
use vibebird_link::NetBird;
use vibebird_remote::{Access, Error, HOST_PORT, Session, pipe};

#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    Access(Option<String>),
    Changed(String),
    Failed(String),
}

pub async fn open(net: NetBird, target: Target, access: Access) -> Result<Session, Trouble> {
    let port = if target.vibebird { HOST_PORT } else { 22 };
    let address = format!("{}:{port}", target.address);
    let dialed = tokio::task::spawn_blocking(move || net.dial("tcp", &address)).await;
    let stream = match dialed {
        Ok(Ok(stream)) => stream,
        Ok(Err(error)) => return Err(Trouble::Failed(explain(&target, &error.to_string()))),
        Err(_) => return Err(Trouble::Failed("Die Verbindung wurde abgebrochen.".into())),
    };
    Session::open(pipe(stream), &access).await.map_err(|error| match error {
        Error::Denied if target.vibebird => Trouble::Failed(format!("{} hat die Anmeldung abgelehnt.", target.name)),
        Error::Denied => Trouble::Access(Some("Benutzer oder Passwort stimmt nicht.".into())),
        Error::Changed { found } => Trouble::Changed(found),
        _ if target.vibebird => Trouble::Failed(explain(&target, "refused")),
        other => Trouble::Failed(other.to_string()),
    })
}

fn explain(target: &Target, error: &str) -> String {
    let name = &target.name;
    if error.contains("refused") && target.vibebird {
        format!("{name} ist gerade nicht freigegeben. Schalte dort in VibeBird „Dieses Gerät“ ein.")
    } else if error.contains("refused") {
        format!("Auf {name} läuft kein SSH-Server. Installiere dort VibeBird oder schalte SSH ein.")
    } else if error.contains("deadline") || error.contains("timeout") || error.contains("timed out") {
        format!("{name} antwortet nicht. Ist das Gerät an und SSH eingeschaltet?")
    } else {
        format!("{name} ist nicht erreichbar: {error}")
    }
}
