//! Network and Bluetooth: the controller, what it reported, the popup's tab.

use crate::network::NetworkController;

pub(crate) struct NetworkUi {
    pub(crate) controller: NetworkController,
    pub(crate) profiles: Vec<crate::network::ConnectionProfile>,
    pub(crate) list_status: crate::network::ListStatus,
    pub(crate) wifi_networks: Vec<crate::network::WifiNetwork>,
    /// Which tab the network tray popup is showing (Status / WLAN list).
    pub(crate) popup_tab: crate::network_popup::NetworkTab,
    pub(crate) bluetooth: crate::bluetooth::BluetoothSnapshot,
    pub(crate) dirty: bool,
    pub(crate) reads: crate::network_watch::NetworkReads,
}
