use western_core::BlockRegistry;
use western_sim::TickRate;

/// A running world: the world, its rules, and the clients watching it.
pub struct Session {
    blocks: BlockRegistry,
    tick_rate: TickRate,
    connected_clients: u32,
}

impl Session {
    /// Start a session with an empty world.
    ///
    /// A session with zero clients is still a valid single-player
    /// session waiting for its one client.
    pub fn new(blocks: BlockRegistry) -> Self {
        Self {
            blocks,
            tick_rate: TickRate::DEFAULT,
            connected_clients: 0,
        }
    }

    pub fn blocks(&self) -> &BlockRegistry {
        &self.blocks
    }

    pub fn tick_rate(&self) -> TickRate {
        self.tick_rate
    }

    /// A client connected to this session.
    pub fn client_connected(&mut self) {
        self.connected_clients += 1;
    }

    /// A client disconnected from this session.
    pub fn client_disconnected(&mut self) {
        self.connected_clients = self.connected_clients.saturating_sub(1);
    }

    pub fn connected_clients(&self) -> u32 {
        self.connected_clients
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use western_core::Block;

    #[test]
    fn a_session_starts_with_no_clients_but_is_valid() {
        let session = Session::new(BlockRegistry::new());
        assert_eq!(session.connected_clients(), 0);
    }

    #[test]
    fn clients_are_tracked() {
        let mut session = Session::new(BlockRegistry::new());
        session.client_connected();
        session.client_connected();
        assert_eq!(session.connected_clients(), 2);

        session.client_disconnected();
        assert_eq!(session.connected_clients(), 1);
    }

    #[test]
    fn disconnecting_more_than_connected_does_not_underflow() {
        let mut session = Session::new(BlockRegistry::new());
        session.client_disconnected();
        assert_eq!(session.connected_clients(), 0);
    }

    #[test]
    fn the_session_owns_the_block_registry() {
        let mut blocks = BlockRegistry::new();
        blocks.register(Block::solid("dirt")).unwrap();
        let session = Session::new(blocks);

        assert_eq!(session.blocks().lookup("dirt").map(|id| id.raw()), Some(0));
    }
}
