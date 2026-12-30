//! Import zdjęć z aparatów Fujifilm (Bluetooth budzi Wi-Fi) i Nikon (domowa sieć albo Wi-Fi aparatu).
//! Tylko odczyt: nic tu nie kasuje ani nie zmienia plików na karcie. Protokoły opisują `camera/PROTOKOL.md` i `camera/NIKON.md`.
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::unimplemented, clippy::dbg_macro))]
#[cfg(windows)]
pub mod ble;
pub mod exif;
pub mod fetch;
pub mod home;
pub mod import;
pub mod makes;
pub mod nikon;
pub mod ptpip;
pub mod session;
pub mod talk;
#[cfg(windows)]
pub mod vault;
#[cfg(windows)]
pub mod wifi;

/// Pod tą nazwą aparat widzi program.
pub const CLIENT: &str = "PhotoSelector";

/// Sieć aparatu. Celowo bez `Debug`: nazwa i hasło nie mogą trafić do dziennika.
#[derive(Clone)]
pub struct Network {
    pub ssid: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    /// Użytkownik przerwał.
    Stopped,
    /// Połączenie się zerwało albo aparat zamilkł.
    Lost(String),
    /// Aparat wyłączył swoje Wi-Fi. Pomaga dopiero ponowne obudzenie przez Bluetooth.
    Gone,
    /// Aparat odmówił: operacja i kod odpowiedzi.
    Refused(u16, u16),
    /// Odpowiedź niezgodna z protokołem.
    Odd(String),
    /// Kłopot z zapisem na dysku.
    Disk(String),
    /// W folderze jest już inny plik o tej nazwie.
    Taken(String),
    /// Coś trzeba zrobić na aparacie albo w Windows. Tekst dla użytkownika.
    Needs(String),
}
pub type Result<T> = std::result::Result<T, Fault>;

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Fault::Stopped => write!(f, "Przerwano."),
            Fault::Lost(e) => write!(f, "Utracono połączenie z aparatem: {e}"),
            Fault::Gone => write!(f, "Utracono połączenie z aparatem, bo wyłączył swoje Wi-Fi."),
            Fault::Refused(op, code) => write!(f, "Aparat odmówił (operacja {op:04x}, kod {code:04x})."),
            Fault::Odd(e) => write!(f, "Niezrozumiała odpowiedź aparatu: {e}"),
            Fault::Disk(e) => write!(f, "Nie udało się zapisać zdjęcia: {e}"),
            Fault::Taken(name) => write!(f, "W folderze jest już inny plik {name}. Nie nadpisano go."),
            Fault::Needs(e) => write!(f, "{e}"),
        }
    }
}
impl std::error::Error for Fault {}
