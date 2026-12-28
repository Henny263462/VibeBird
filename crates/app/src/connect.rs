use crate::device::Target;
use std::io::{Error as Failure, ErrorKind};
use std::time::Duration;
use tokio::net::TcpStream;
use vibebird_remote::{Access, Error, HOST_PORT, STAGE_PORT, Session};

const PATIENCE: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    Access(Option<String>),
    Changed(String),
    Failed(String),
}

pub async fn open(target: Target, access: Access) -> Result<Session, Trouble> {
    let port = match (target.stage, target.vibebird) {
        (true, _) => STAGE_PORT,
        (_, true) => HOST_PORT,
        _ => 22,
    };
    let dialing = TcpStream::connect(format!("{}:{port}", target.place()));
    let stream = match tokio::time::timeout(PATIENCE, dialing).await {
        Ok(Ok(stream)) => stream,
        Ok(Err(error)) => return Err(Trouble::Failed(explain(&target, &error))),
        Err(_) => return Err(Trouble::Failed(explain(&target, &ErrorKind::TimedOut.into()))),
    };
    let _ = stream.set_nodelay(true);
    Session::open(stream, &access).await.map_err(|error| match error {
        Error::Denied if target.vibebird => Trouble::Failed(format!("{} hat die Anmeldung abgelehnt.", target.name)),
        Error::Denied => Trouble::Access(Some("Benutzer oder Passwort stimmt nicht.".into())),
        Error::Changed { found } => Trouble::Changed(found),
        _ if target.vibebird => Trouble::Failed(explain(&target, &ErrorKind::ConnectionRefused.into())),
        other => Trouble::Failed(other.to_string()),
    })
}

fn explain(target: &Target, error: &Failure) -> String {
    let name = &target.name;
    match error.kind() {
        ErrorKind::ConnectionRefused if target.vibebird => {
            format!("{name} ist gerade nicht freigegeben. Schalte dort in VibeBird „Dieses Gerät“ ein.")
        }
        ErrorKind::ConnectionRefused => format!("Auf {name} läuft kein SSH-Server. Installiere dort VibeBird oder schalte SSH ein."),
        ErrorKind::TimedOut => format!("{name} antwortet nicht. Ist das Gerät an und VibeBird dort freigegeben?"),
        _ => format!("{name} ist nicht erreichbar: {error}"),
    }
}
