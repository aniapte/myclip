use std::{
    collections::{HashMap, HashSet},
    io::{self, Read},
    os::fd::AsFd,
};

use wayland_client::{
    delegate_dispatch, event_created_child,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_registry::WlRegistry, wl_seat::{self, WlSeat}},
    ConnectError, Connection, Dispatch, DispatchError, EventQueue,
};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1::{self, ZwlrDataControlDeviceV1},
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1,
    zwlr_data_control_offer_v1::{self, ZwlrDataControlOfferV1},
};

/// Seat to operate on.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash, PartialOrd, Ord, Default)]
pub enum Seat {
    /// Operate on one of the existing seats depending on the order returned by the compositor.
    #[default]
    Unspecified,
}

#[derive(Default)]
pub struct SeatData {
    pub name: Option<String>,
    pub device: Option<ZwlrDataControlDeviceV1>,
    pub offer: Option<ZwlrDataControlOfferV1>,
}

impl SeatData {
    pub fn set_name(&mut self, name: String) {
        self.name = Some(name)
    }

    pub fn set_device(&mut self, device: Option<ZwlrDataControlDeviceV1>) {
        let old_device = self.device.take();
        self.device = device;
        if let Some(device) = old_device {
            device.destroy();
        }
    }

    pub fn set_offer(&mut self, new_offer: Option<ZwlrDataControlOfferV1>) {
        let old_offer = self.offer.take();
        self.offer = new_offer;
        if let Some(offer) = old_offer {
            offer.destroy();
        }
    }
}

pub struct CommonState {
    pub seats: Vec<(WlSeat, SeatData)>,
    pub clipboard_manager: ZwlrDataControlManagerV1,
}

impl CommonState {
    fn get_mut_seat(&mut self, seat: &WlSeat) -> Option<&mut SeatData> {
        self.seats
            .iter_mut()
            .find(|e| &e.0 == seat)
            .map(|e| &mut e.1)
    }
}

impl<S> Dispatch<WlSeat, (), S> for CommonState
where
    S: Dispatch<WlSeat, ()> + AsMut<CommonState>,
{
    fn event(
        parent: &mut S,
        seat: &WlSeat,
        event: <WlSeat as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &wayland_client::Connection,
        _qh: &wayland_client::QueueHandle<S>,
    ) {
        let state = parent.as_mut();
        if let wl_seat::Event::Name { name } = event {
            state.get_mut_seat(seat).unwrap().set_name(name);
        }
    }
}

struct State {
    common: CommonState,
    offers: HashMap<ZwlrDataControlOfferV1, HashSet<String>>,
}

delegate_dispatch!(State: [WlSeat: ()] => CommonState);

impl AsMut<CommonState> for State {
    fn as_mut(&mut self) -> &mut CommonState {
        &mut self.common
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _state: &mut Self,
        _proxy: &WlRegistry,
        _event: <WlRegistry as wayland_client::Proxy>::Event,
        _data: &GlobalListContents,
        _conn: &wayland_client::Connection,
        _qhandle: &wayland_client::QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrDataControlManagerV1, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &ZwlrDataControlManagerV1,
        _event: <ZwlrDataControlManagerV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &wayland_client::Connection,
        _qhandle: &wayland_client::QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrDataControlDeviceV1, WlSeat> for State {
    fn event(
        state: &mut Self,
        _device: &ZwlrDataControlDeviceV1,
        event: <ZwlrDataControlDeviceV1 as wayland_client::Proxy>::Event,
        seat: &WlSeat,
        _conn: &wayland_client::Connection,
        _qh: &wayland_client::QueueHandle<Self>,
    ) {
        match event {
            zwlr_data_control_device_v1::Event::DataOffer { id } => {
                state.offers.insert(id, HashSet::new());
            }
            zwlr_data_control_device_v1::Event::Selection { id } => {
                state.common.get_mut_seat(seat).unwrap().set_offer(id);
            }
            zwlr_data_control_device_v1::Event::Finished => {
                state.common.get_mut_seat(seat).unwrap().set_device(None);
            }
            zwlr_data_control_device_v1::Event::PrimarySelection { id: _ } => {
                // Ignore primary selection for now
            }
            _ => (),
        }
    }

    event_created_child!(State, ZwlrDataControlDeviceV1, [
        zwlr_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ZwlrDataControlOfferV1, ()),
    ]);
}

impl Dispatch<ZwlrDataControlOfferV1, ()> for State {
    fn event(
        state: &mut Self,
        offer: &ZwlrDataControlOfferV1,
        event: <ZwlrDataControlOfferV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &wayland_client::Connection,
        _qhandle: &wayland_client::QueueHandle<Self>,
    ) {
        if let zwlr_data_control_offer_v1::Event::Offer { mime_type } = event {
            state.offers.get_mut(offer).unwrap().insert(mime_type);
        }
    }
}

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("Couldn't connect to the Wayland compositor")]
    WaylandConnection(#[source] ConnectError),

    #[error("Wayland compositor communication error")]
    WaylandCommunication(#[source] DispatchError),

    #[error("A required Wayland protocol ({name} version {version}) is not supported by the compositor")]
    MissingProtocol { name: &'static str, version: u32 },

    #[error("There are no seats")]
    NoSeats,

    #[error("The clipboard of the requested seat is empty")]
    ClipboardEmpty,

    #[error("The requested seat was not found")]
    SeatNotFound,

    #[error("Couldn't create a pipe for content transfer")]
    PipeCreation(#[source] io::Error),
}

pub struct ClipboardData {
    pub mime_type: String,
    pub content: Vec<u8>,
}

pub struct Watcher {
    state: State,
    queue: EventQueue<State>,
}

impl Watcher {
    pub fn init() -> Result<Self, Error> {
        // Connect to the Wayland compositor
        let conn = Connection::connect_to_env().map_err(Error::WaylandConnection)?;

        // Retrieve the global interfaces
        let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|err| match err {
            wayland_client::globals::GlobalError::Backend(backend_err) => {
                Error::WaylandCommunication(DispatchError::Backend(backend_err))
            }
            wayland_client::globals::GlobalError::InvalidId(_) => {
                panic!("Invalid registry ID")
            }
        })?;
        let qh = &queue.handle();

        // Get the clipboard manager
        let clipboard_manager: ZwlrDataControlManagerV1 = globals
            .bind(qh, 1..=2, ())
            .map_err(|_| Error::MissingProtocol {
                name: "zwlr_data_control_manager_v1",
                version: 1,
            })?;

        let registry = globals.registry();
        let seats = globals.contents().with_list(|globals| {
            globals
                .iter()
                .filter(|global| global.interface == "wl_seat" && global.version >= 2)
                .map(|global| {
                    let seat = registry.bind(global.name, 2, qh, ());
                    (seat, SeatData::default())
                })
                .collect()
        });

        let mut common = CommonState {
            seats,
            clipboard_manager,
        };

        // Check if there are no seats
        if common.seats.is_empty() {
            return Err(Error::NoSeats);
        }

        // Go through the seats and get their data devices
        for (seat, data) in &mut common.seats {
            let device = common
                .clipboard_manager
                .get_data_device(seat, &queue.handle(), seat.clone());
            data.set_device(Some(device));
        }

        let mut state = State {
            common,
            offers: HashMap::new(),
        };

        // Do a roundtrip to process initial events
        queue.roundtrip(&mut state).map_err(Error::WaylandCommunication)?;

        // Clear all offers from init - we only want NEW clipboard changes
        state.offers.clear();

        Ok(Watcher { state, queue })
    }

    pub fn watch_next(&mut self, seat: Seat) -> Result<Vec<ClipboardData>, Error> {
        // Blocking approach: wait for next event
        self.queue
            .blocking_dispatch(&mut self.state)
            .map_err(Error::WaylandCommunication)?;

        self.get_clipboard_data(seat)
    }

    fn get_clipboard_data(&mut self, seat: Seat) -> Result<Vec<ClipboardData>, Error> {

        // Figure out which offer we're interested in
        let data = match seat {
            Seat::Unspecified => self.state.common.seats.first().map(|e| &e.1),
        };

        let Some(data) = data else {
            return Err(Error::SeatNotFound);
        };

        let offer = &data.offer;

        // Check if we found anything
        match offer.clone() {
            Some(offer) => {
                let mime_types = self.state.offers.remove(&offer).unwrap_or_default();

                // Clean up other stale offers from the HashMap to prevent memory leak
                self.state.offers.clear();
                let mut results = Vec::new();

                for mime_type in mime_types {
                    // Create a pipe for content transfer
                    let (mut read, write) = std::io::pipe().map_err(Error::PipeCreation)?;

                    // Start the transfer
                    offer.receive(mime_type.clone(), write.as_fd());
                    drop(write);

                    // Flush the queue so compositor processes the receive request
                    self.queue.flush().map_err(|e| Error::WaylandCommunication(DispatchError::Backend(e)))?;

                    // Read the content
                    let mut contents = Vec::new();
                    if let Ok(len) = read.read_to_end(&mut contents) {
                        if len > 0 {
                            results.push(ClipboardData {
                                mime_type,
                                content: contents,
                            });
                        }
                    }
                }

                Ok(results)
            }
            None => Err(Error::ClipboardEmpty),
        }
    }
}
