//! Pokazywanie plików w Eksploratorze i otwieranie ich w domyślnym programie.
use std::collections::BTreeMap;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::Shell::{Common::ITEMIDLIST, ILCreateFromPathW, ILFindLastID, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Więcej okien naraz tylko by przeszkadzało.
const MAX_FOLDERS: usize = 5;

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

/// Powłoka Windows wymaga wątku z własnym COM.
fn on_shell_thread<T: Send>(f: impl FnOnce() -> T + Send) -> Result<T, String> {
    std::thread::scope(|s| {
        s.spawn(|| {
            // SAFETY: inicjalizacja i zwolnienie COM na tym samym, własnym wątku.
            let ok = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) } >= 0;
            let r = f();
            if ok {
                unsafe { CoUninitialize() };
            }
            r
        })
        .join()
        .map_err(|_| "Nie udało się połączyć z Eksploratorem".to_string())
    })
}

struct Item(*mut ITEMIDLIST);
impl Item {
    fn new(p: &Path) -> Option<Self> {
        // SAFETY: ścieżka jest zakończona zerem i żyje przez całe wywołanie.
        let i = unsafe { ILCreateFromPathW(wide(p).as_ptr()) };
        (!i.is_null()).then_some(Self(i))
    }
}
impl Drop for Item {
    fn drop(&mut self) {
        // SAFETY: wskaźnik pochodzi z ILCreateFromPathW i zwalniamy go raz.
        unsafe { ILFree(self.0) };
    }
}

/// Wkłada pliki do schowka tak, jak robi to Eksplorator po Ctrl+C. `owner` to uchwyt okna programu.
pub fn clip(files: &[PathBuf], owner: isize) -> Result<(), String> {
    const CF_HDROP: u32 = 15;
    const COPY: u32 = 1;
    // nagłówek DROPFILES: gdzie zaczyna się lista, punkt upuszczenia i na końcu znacznik UTF-16
    let mut list: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
    list.extend(files.iter().flat_map(|p| wide(p)).chain([0]).flat_map(u16::to_le_bytes));
    let effect = wide(Path::new("Preferred DropEffect"));
    let bad = || format!("Schowek jest zajęty przez inny program. Spróbuj jeszcze raz. {}", std::io::Error::last_os_error());
    // inny program może trzymać schowek przez chwilę
    // SAFETY: uchwyt należy do okna tego procesu, a zły uchwyt kończy się tylko błędem.
    if !(0..20).any(|i| unsafe { OpenClipboard(owner as HWND) } != 0 || { std::thread::sleep(std::time::Duration::from_millis(10 * i)); false }) {
        return Err(bad());
    }
    let put = |format: u32, data: &[u8]| {
        // SAFETY: pamięć ma dokładnie `data.len()` bajtów, a po udanym SetClipboardData należy już do systemu.
        unsafe {
            let m = GlobalAlloc(GMEM_MOVEABLE, data.len());
            let to = if m.is_null() { null_mut() } else { GlobalLock(m) };
            if to.is_null() {
                return false;
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), to.cast::<u8>(), data.len());
            GlobalUnlock(m);
            let ok = !SetClipboardData(format, m).is_null();
            if !ok {
                GlobalFree(m);
            }
            ok
        }
    };
    // SAFETY: schowek jest otwarty przez ten wątek i zamykamy go raz, a nazwa formatu kończy się zerem.
    let done = unsafe { EmptyClipboard() != 0 && put(CF_HDROP, &list) && put(RegisterClipboardFormatW(effect.as_ptr()), &COPY.to_le_bytes()) };
    let r = if done { Ok(()) } else { Err(bad()) };
    unsafe { CloseClipboard() };
    r
}

/// Otwiera foldery z zaznaczonymi plikami. Zwraca liczbę folderów, których nie otwarto.
pub fn reveal(paths: &[PathBuf]) -> Result<usize, String> {
    let mut by: BTreeMap<&Path, Vec<&PathBuf>> = BTreeMap::new();
    for p in paths {
        if let Some(d) = p.parent() {
            by.entry(d).or_default().push(p);
        }
    }
    on_shell_thread(|| {
        for (dir, files) in by.iter().take(MAX_FOLDERS) {
            let folder = Item::new(dir).ok_or_else(|| format!("Nie ma folderu {}", dir.display()))?;
            let items: Vec<Item> = files.iter().filter_map(|p| Item::new(p)).collect();
            if items.is_empty() {
                return Err(format!("Nie ma już plików w {}", dir.display()));
            }
            // SAFETY: wskaźniki wskazują do wnętrza `items`, które żyją do końca bloku.
            let r = unsafe {
                let last: Vec<*const ITEMIDLIST> = items.iter().map(|i| ILFindLastID(i.0).cast_const()).collect();
                SHOpenFolderAndSelectItems(folder.0, last.len() as u32, last.as_ptr(), 0)
            };
            if r < 0 {
                return Err(format!("Eksplorator nie otworzył {} (kod {r:#x})", dir.display()));
            }
        }
        Ok(by.len().saturating_sub(MAX_FOLDERS))
    })?
}

/// Otwiera plik w domyślnym programie, a gdy go nie ma, pyta o wybór.
pub fn open(path: &Path) -> Result<(), String> {
    const NO_PROGRAM: isize = 31;
    if !path.is_file() {
        return Err(format!("Nie ma już pliku {}", path.display()));
    }
    on_shell_thread(|| {
        let file = wide(path);
        let run = |verb: *const u16| {
            // SAFETY: tekst zakończony zerem, pozostałe argumenty mogą być puste.
            unsafe { ShellExecuteW(null_mut(), verb, file.as_ptr(), null(), null(), SW_SHOWNORMAL) as isize }
        };
        let mut r = run(null());
        if r == NO_PROGRAM {
            r = run(windows_sys::w!("openas"));
        }
        if r > 32 { Ok(()) } else { Err(format!("Windows nie otworzył {} (kod {r})", path.display())) }
    })?
}

/// Otwiera stronę w domyślnej przeglądarce. Adres zawsze pochodzi z programu, nigdy z sieci.
pub fn browse(url: &str) -> Result<(), String> {
    on_shell_thread(|| {
        let url = wide(Path::new(url));
        // SAFETY: tekst zakończony zerem, pozostałe argumenty mogą być puste.
        let r = unsafe { ShellExecuteW(null_mut(), null(), url.as_ptr(), null(), null(), SW_SHOWNORMAL) as isize };
        if r > 32 { Ok(()) } else { Err(format!("Windows nie otworzył przeglądarki (kod {r})")) }
    })?
}
