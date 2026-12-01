//! The server binary.
//!
//! For now this boots a session and reports what it is. It does not
//! listen on a socket yet — that arrives with the netcode work, and a
//! stub port that pretends to be a server is worse than no port.

use western_core::Block;
use western_server::Session;

fn main() {
    let mut blocks = western_core::BlockRegistry::new();
    blocks
        .register(Block::solid("dirt"))
        .expect("dirt is a fresh registry");
    blocks
        .register(Block::transparent("air"))
        .expect("air is a fresh registry");

    let mut session = Session::new(blocks);
    session.client_connected();

    println!(
        "western server: session up — {} block types, {} client connected, {} Hz",
        session.blocks().len(),
        session.connected_clients(),
        session.tick_rate().ticks_per_second,
    );
}
