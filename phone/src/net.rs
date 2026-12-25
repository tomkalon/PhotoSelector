//! Nazwa sieci, w której jest komputer. Windows podaje ją z profilu połączenia, bez pytania o położenie.

#[cfg(windows)]
pub fn name() -> Option<String> {
    use windows::Networking::Connectivity::NetworkInformation;
    let name = NetworkInformation::GetInternetConnectionProfile().ok()?.ProfileName().ok()?.to_string();
    let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    (!name.trim().is_empty()).then_some(name)
}
#[cfg(not(windows))]
pub fn name() -> Option<String> {
    None
}
