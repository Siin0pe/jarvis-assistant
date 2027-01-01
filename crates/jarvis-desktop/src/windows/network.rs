//! Windows: the connection profile of the Windows Runtime, whose calls are
//! safe.

use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};

use crate::contract::NetworkReader;

/// The system's network.
pub(crate) struct SystemNetwork;

impl NetworkReader for SystemNetwork {
    fn online(&self) -> Option<bool> {
        match NetworkInformation::GetInternetConnectionProfile() {
            Ok(profile) => profile
                .GetNetworkConnectivityLevel()
                .ok()
                .map(reaches_internet),
            // No profile is a null object, which comes as an error whose
            // code is a success: nothing leads to the internet.
            Err(error) if error.code().is_ok() => Some(false),
            Err(_) => None,
        }
    }
}

/// A captive portal (`ConstrainedInternetAccess`) counts as online: only
/// what surely has no internet is said offline.
fn reaches_internet(level: NetworkConnectivityLevel) -> bool {
    level != NetworkConnectivityLevel::None && level != NetworkConnectivityLevel::LocalAccess
}

#[cfg(test)]
mod tests {
    use super::{NetworkConnectivityLevel, reaches_internet};

    #[test]
    fn only_a_network_without_internet_is_offline() {
        assert!(!reaches_internet(NetworkConnectivityLevel::None));
        assert!(!reaches_internet(NetworkConnectivityLevel::LocalAccess));
        assert!(reaches_internet(
            NetworkConnectivityLevel::ConstrainedInternetAccess
        ));
        assert!(reaches_internet(NetworkConnectivityLevel::InternetAccess));
    }
}
