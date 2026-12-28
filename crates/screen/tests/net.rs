use std::time::{Duration, Instant};
use vibebird_screen::net::join::{Join, Need};
use vibebird_screen::net::packet::{self, Packet};
use vibebird_screen::net::split::{Shelf, split};
use vibebird_screen::words::Act;

fn body(length: usize, seed: u32) -> Vec<u8> {
    (0..length).map(|at| (at as u32).wrapping_mul(31).wrapping_add(seed) as u8).collect()
}

fn feed(join: &mut Join, packets: impl IntoIterator<Item = Vec<u8>>, now: Instant) {
    for packet in packets {
        if let Some(Packet::Video(head, piece)) = packet::read(&packet) {
            join.put(head, piece, now);
        }
    }
}

#[test]
fn spare_pieces_replace_lost_ones() {
    let data = body(25_000, 7);
    let packets = split(1, true, 5, &data, 0.2);
    assert_eq!(packets.len(), 26);
    let mut join = Join::new();
    let kept = packets.into_iter().enumerate().filter(|(index, _)| ![0, 3, 20].contains(index)).map(|(_, packet)| packet);
    feed(&mut join, kept, Instant::now());
    let whole = join.take().unwrap();
    assert!(whole.key && whole.stamp == 5);
    assert_eq!(whole.data, data);
}

#[test]
fn lost_pieces_are_asked_for_and_order_is_kept() {
    let (mut join, mut shelf, now) = (Join::new(), Shelf::default(), Instant::now());
    let frames: Vec<Vec<u8>> = (0..4).map(|seed| body(5000 + seed as usize, seed)).collect();
    for (index, data) in frames.iter().enumerate() {
        shelf.keep(index as u32 + 1, split(index as u32 + 1, index == 0, 0, data, 0.));
    }
    let sent = |frame: u32, lost: &[usize]| -> Vec<Vec<u8>> {
        shelf.find(frame, &[]).enumerate().filter(|(index, _)| !lost.contains(index)).map(|(_, packet)| packet.clone()).collect()
    };
    feed(&mut join, sent(1, &[]), now);
    assert_eq!(join.take().unwrap().frame, 1);
    feed(&mut join, sent(2, &[1, 4]), now);
    feed(&mut join, sent(4, &[]), now);
    assert!(join.take().is_none());
    let later = now + Duration::from_millis(5);
    let mut asked = Vec::new();
    for need in join.needs(Duration::from_millis(20), later) {
        let Need::Pieces(frame, pieces) = need else { panic!() };
        feed(&mut join, shelf.find(frame, &pieces).cloned().collect::<Vec<_>>(), later);
        asked.push((frame, pieces));
    }
    assert_eq!(asked, [(2, vec![1, 4]), (3, vec![])]);
    for wanted in 2..=4 {
        let whole = join.take().unwrap();
        assert_eq!((whole.frame, &whole.data), (wanted, &frames[wanted as usize - 1]));
    }
}

#[test]
fn a_hopeless_gap_asks_for_a_new_start() {
    let (mut join, now) = (Join::new(), Instant::now());
    feed(&mut join, split(1, true, 0, &body(100, 1), 0.), now);
    assert!(join.take().is_some());
    feed(&mut join, split(3, false, 0, &body(100, 3), 0.), now);
    let late = now + Duration::from_millis(400);
    assert!(matches!(join.needs(Duration::from_millis(20), late)[..], [Need::Fresh]));
    assert!(join.take().is_none() && join.is_blind());
    feed(&mut join, split(9, true, 0, &body(100, 9), 0.), late);
    assert_eq!(join.take().unwrap().frame, 9);
}

#[test]
fn acts_survive_the_trip() {
    let acts = vec![Act::Move { x: 1, y: 65535 }, Act::Button { which: 1, down: true }, Act::Key { code: 0xe038, down: false }];
    assert_eq!(packet::read(&packet::acts(77, &acts)), Some(Packet::Acts(77, acts)));
    assert_eq!(packet::read(&packet::miss(3, &[1, 9])), Some(Packet::Miss(3, vec![1, 9])));
    assert_eq!(packet::read(&[1, 0, 0]), None);
}
