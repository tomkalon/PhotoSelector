//! Aparat w domowej sieci: komputer zostaje w swoim Wi-Fi, a aparat dołącza do tego samego routera.
//! Najpierw pytamy sieć, kto udostępnia zdjęcia (mDNS), a gdy nikt się nie zgłosi, sprawdzamy jeden port u sąsiadów.
use crate::ptpip::PORT;
use crate::session::{Dial, Link};
use crate::{Fault, Result};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

const NAMES: (Ipv4Addr, u16) = (Ipv4Addr::new(224, 0, 0, 251), 5353);
/// Pytanie o usługę `_ptp._tcp.local`, czyli aparaty z PTP/IP.
const QUESTION: &[u8] = b"\0\0\0\0\0\x01\0\0\0\0\0\0\x04_ptp\x04_tcp\x05local\0\0\x0c\0\x01";

/// Adres komputera w domowej sieci. Samo wybranie celu niczego nie wysyła.
fn own() -> Result<Ipv4Addr> {
    let at = UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("192.0.2.1:9").and_then(|()| s.local_addr()));
    match at {
        Ok(SocketAddr::V4(a)) if a.ip().is_private() => Ok(*a.ip()),
        _ => Err(Fault::Needs("Komputer nie jest połączony z domową siecią.".into())),
    }
}

/// Aparat, który zgłosił się w sieci.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub at: Ipv4Addr,
    /// Aparat czeka na parowanie. `None`, gdy o tym nie mówi.
    pub pairing: Option<bool>,
}

/// Pole `apps` z opisu usługi: `PAIR`, dopóki profil sieci nie ma swojego komputera.
fn pairing(answer: &[u8]) -> Option<bool> {
    let at = answer.windows(5).position(|w| w == b"apps=")?;
    let len = *answer.get(at.checked_sub(1)?)? as usize;
    Some(answer.get(at + 5..at + len)? == b"PAIR")
}

/// Czy odpowiedź z sieci mówi o aparacie.
fn is_camera(answer: &[u8]) -> bool {
    answer.get(2).is_some_and(|b| b & 0x80 != 0) && answer.windows(5).any(|w| w == b"\x04_ptp")
}

fn asked(own: Ipv4Addr, stop: &AtomicBool) -> Vec<Found> {
    let mut all: Vec<Found> = vec![];
    let Ok(s) = UdpSocket::bind((own, 0)) else { return all };
    let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
    let (start, mut sent) = (Instant::now(), 0);
    while start.elapsed().as_millis() < 2500 && !stop.load(Ordering::SeqCst) {
        // drugi raz, bo takie pytania w Wi-Fi czasem giną
        if start.elapsed().as_millis() >= sent * 1000 && sent < 2 {
            let _ = s.send_to(QUESTION, NAMES);
            sent += 1;
        }
        let mut b = [0; 1500];
        if let Ok((n, SocketAddr::V4(from))) = s.recv_from(&mut b)
            && is_camera(&b[..n])
        {
            let pairing = pairing(&b[..n]);
            match all.iter_mut().find(|f| f.at == *from.ip()) {
                Some(old) => old.pairing = pairing.or(old.pairing),
                None => all.push(Found { at: *from.ip(), pairing }),
            }
        }
    }
    all
}

/// Kto z sąsiedniego adresu odpowiada na porcie aparatu.
fn tried(own: Ipv4Addr, port: u16, stop: &AtomicBool) -> Vec<Ipv4Addr> {
    let (next, found) = (AtomicU8::new(1), Mutex::new(vec![]));
    std::thread::scope(|s| {
        for _ in 0..64 {
            s.spawn(|| {
                while let Ok(n) = next.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < 255).then(|| n + 1)) {
                    let [a, b, c, d] = own.octets();
                    let at = Ipv4Addr::new(a, b, c, n);
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    if n != d && TcpStream::connect_timeout(&(at, port).into(), Duration::from_millis(500)).is_ok() {
                        found.lock().unwrap_or_else(|e| e.into_inner()).push(at);
                    }
                }
            });
        }
    });
    found.into_inner().unwrap_or_else(|e| e.into_inner())
}

/// Aparaty w domowej sieci i to, czy zgłosiły się same.
pub fn find(stop: &AtomicBool) -> Result<(Vec<Found>, bool)> {
    let own = own()?;
    let all = asked(own, stop);
    if all.is_empty() { Ok((tried(own, PORT, stop).into_iter().map(|at| Found { at, pairing: None }).collect(), false)) } else { Ok((all, true)) }
}

/// Połączenie z aparatem pod znanym adresem.
pub fn dial(at: Ipv4Addr) -> Dial {
    Box::new(move || {
        let c = TcpStream::connect_timeout(&(at, PORT).into(), Duration::from_secs(5))?;
        c.set_nodelay(true)?;
        c.set_read_timeout(Some(Duration::from_secs(12)))?;
        c.set_write_timeout(Some(Duration::from_secs(12)))?;
        Ok(Box::new(c) as Box<dyn Link>)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_answers_about_cameras_count() {
        assert!(!is_camera(QUESTION) && !is_camera(b"") && !is_camera(b"\0\0\x84\0_http"));
        let mut answer = QUESTION.to_vec();
        answer[2] = 0x84;
        assert!(is_camera(&answer));
        assert_eq!(pairing(&answer), None);
        for (text, said) in [(&b"\x09apps=PAIR\x05seq=1"[..], Some(true)), (b"\x09apps=$DSC", Some(false)), (b"\x20apps=PAIR", None)] {
            assert_eq!(pairing(&[&answer, text].concat()), said);
        }
    }

    #[test]
    fn a_neighbour_with_an_open_port_is_found() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        // „komputer” ma tu adres 127.0.0.9, więc 127.0.0.1 jest sąsiadem
        let found = tried(Ipv4Addr::new(127, 0, 0, 9), server.local_addr().unwrap().port(), &AtomicBool::new(false));
        assert_eq!(found, [Ipv4Addr::LOCALHOST]);
    }
}
