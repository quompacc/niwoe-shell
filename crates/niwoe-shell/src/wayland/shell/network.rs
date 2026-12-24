//! Network and Bluetooth: the controller and what it reported.

use crate::network::NetworkController;

pub(crate) struct NetworkUi {
    pub(crate) controller: NetworkController,
    pub(crate) profiles: Vec<crate::network::ConnectionProfile>,
    pub(crate) list_status: crate::network::ListStatus,
    pub(crate) wifi_networks: Vec<crate::network::WifiNetwork>,
    pub(crate) bluetooth: crate::bluetooth::BluetoothSnapshot,
    pub(crate) dirty: bool,
    pub(crate) reads: crate::network_watch::NetworkReads,
}
