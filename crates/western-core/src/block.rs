use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// A compact, stable handle to a block type.
///
/// `BlockId` is `Copy` and 16 bits wide so it packs cheaply into a
/// chunk's block array.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BlockId(u16);

impl BlockId {
    /// Build an id from its raw numeric value.
    pub const fn from_raw(raw: u16) -> Self {
        Self(raw)
    }

    /// The raw numeric value, for packing into a chunk's block array.
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// Whether this is air.
    ///
    /// Block id 0 is air everywhere in the game — it is the registry's
    /// first entry, and the mesher, the lighting and the heightmap all
    /// assume it.
    pub const fn is_air(self) -> bool {
        self.0 == 0
    }
}

/// A block type. Deliberately minimal — rendering and behaviour live
/// behind the renderer trait and the entity systems, not here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub name: String,
    /// Does this block stop movement?
    pub solid: bool,
    /// Can light and sight pass through it?
    pub transparent: bool,
}

impl Block {
    /// A solid, opaque block.
    pub fn solid(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            solid: true,
            transparent: false,
        }
    }

    /// A non-solid block that does not obscure sight — air, water, tall
    /// grass.
    pub fn transparent(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            solid: false,
            transparent: true,
        }
    }
}

/// Why a registry refused a registration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    /// Two blocks tried to claim the same name.
    DuplicateName(String),
    /// The registry is full; no more ids are available.
    Full,
}

impl std::error::Error for RegistryError {}

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RegistryError::DuplicateName(name) => {
                write!(f, "a block named '{name}' is already registered")
            }
            RegistryError::Full => write!(f, "the block registry is full"),
        }
    }
}

/// Layer 1's block registry.
///
/// This is *the seam* the spec calls for: Layer 2 content registers into
/// it, and Layer 1 never learns what was registered. Adding a revolver
/// is a registration, not a change to this crate.
#[derive(Debug, Default)]
pub struct BlockRegistry {
    blocks: Vec<Block>,
    by_name: HashMap<String, BlockId>,
}

impl BlockRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a block and return its id.
    pub fn register(&mut self, block: Block) -> Result<BlockId, RegistryError> {
        if self.by_name.contains_key(&block.name) {
            return Err(RegistryError::DuplicateName(block.name));
        }
        let raw = u16::try_from(self.blocks.len()).map_err(|_| RegistryError::Full)?;
        let id = BlockId::from_raw(raw);
        self.by_name.insert(block.name.clone(), id);
        self.blocks.push(block);
        Ok(id)
    }

    /// Look a block up by id.
    pub fn get(&self, id: BlockId) -> Option<&Block> {
        self.blocks.get(id.raw() as usize)
    }

    /// Look a block up by name.
    pub fn lookup(&self, name: &str) -> Option<BlockId> {
        self.by_name.get(name).copied()
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_and_looks_up_by_id_and_name() {
        let mut registry = BlockRegistry::new();
        let dirt = registry.register(Block::solid("dirt")).unwrap();

        assert_eq!(dirt.raw(), 0);
        assert_eq!(registry.lookup("dirt"), Some(dirt));
        assert_eq!(registry.get(dirt).map(|b| b.solid), Some(true));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn rejects_a_duplicate_name() {
        let mut registry = BlockRegistry::new();
        registry.register(Block::solid("dirt")).unwrap();

        let err = registry.register(Block::solid("dirt")).unwrap_err();
        assert_eq!(err, RegistryError::DuplicateName("dirt".to_string()));
        // The failed registration must not have consumed an id.
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn unknown_names_resolve_to_nothing() {
        let registry = BlockRegistry::new();
        assert_eq!(registry.lookup("revolver"), None);
        assert_eq!(registry.get(BlockId::from_raw(7)), None);
    }
}
