use vibebird_speech::{Tongue, begin, current, date, fill, heard, number, say};

#[test]
fn it_speaks_the_chosen_language() {
    assert_eq!(say("Abbrechen"), "Abbrechen");
    begin("en-GB");
    assert_eq!(current(), Tongue::English);
    assert_eq!(say("Abbrechen"), "Cancel");
    assert_eq!(fill("{} Objekte", &[&3]), "3 items");
    assert_eq!(heard("Das Gerät antwortet nicht."), "The device doesn't answer.");
    assert_eq!(heard("garten ließ sich nicht löschen."), fill("{} ließ sich nicht löschen.", &[&"garten"]));
    assert_eq!(heard("connection reset by peer"), "connection reset by peer");
    assert_eq!((number(1.5, 1), date(2001, 9, 9)), ("1.5".into(), "2001-09-09".into()));
    begin("fr_FR");
    assert_eq!((say("Abbrechen"), number(1.5, 1)), ("Annuler", "1,5".into()));
    begin("de");
    assert_eq!((say("Abbrechen"), date(2001, 9, 9)), ("Abbrechen", "09.09.2001".into()));
}
